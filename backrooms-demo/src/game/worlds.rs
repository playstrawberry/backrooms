//! Level 37 in a world per group at run time (the rules are in `crate::instances`).
//!
//! - **Made off the tick.** A world is made by an async task ([`prepare`]): when the group reaches
//!   the Echo Maze (the way into Level 37), or when a move into Level 37 finds none. Making a world
//!   inside the tick task would hold the tick, so the tick does not make one: a move into Level 37
//!   waits a few ticks for it (`flow::teleport_to_level`). Only a move that cannot wait (a respawn
//!   or a rejoin into a world that is gone) makes it on the tick, and says so in the log.
//! - **Its arrival chunks first.** A new world has no chunk yet: the maker puts plugin chunk
//!   tickets on the chunks around Level 37's arrival ([`WARM`]); they are generated off the tick,
//!   and the world is ready once they are loaded. The tickets go [`TICKET_TICKS`] after that, when
//!   the group's own view holds the chunks. Boat return points stay loaded, so a water recovery can
//!   put the player straight into a boat.
//! - **The game's blocks from the first chunk.** A world is created with the game's generator set,
//!   so no chunk, the spawn's included, is ever vanilla's; a folder of its name from before is
//!   deleted first, because creation would load it as it is. A group's progress is the game's own
//!   state, so a world made again finds it.
//! - **Every teleport of the game** goes through `flow::teleport`, which asks [`target`] for the
//!   world: a Level 37 spot is in the group's own world, any other spot in the main world.
//! - **Never a trap.** A world that cannot be made ([`failed`](GroupWorlds::failed)) is said once
//!   and not waited for: the move into Level 37 fails, the faller is back on his pit's rim, and it
//!   is asked for again only after [`RETRY_TICKS`]. A Level 37 spot is never reached
//!   in another world ([`Target::Refused`]).
//! - **Gone when left.** Leaving a group world schedules one check ([`Job::GroupWorldCheck`]); a
//!   world nobody is in is deleted (unloaded without saving) by an async task. Nothing runs per
//!   tick, and an idle world costs nothing here.

use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex};

use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::scheduler::SchedulerExt;
use strawberry_plugin_api::wit::strawberry::plugin::server::WorldOptions;
use strawberry_plugin_api::{Dimension, GeneratorManager, Player, Server, World};

use super::{Game, Job};
use crate::data::Id;
use crate::instances::{EMPTY_CHECK_TICKS, Instances, Owner, in_group_world, is_group_world};

/// A world the async task made (or could not make), for the tick to list.
type Made = (Owner, String, Result<(), String>);

/// What the async makers finished; the tick takes it ([`take_made`]) while a world is on its way.
static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());

/// A move into Level 37 waits this long (10 s) for its world before it is made on the tick.
pub const WAIT_TICKS: u64 = 200;
/// The chunks around Level 37's arrival spot loaded before the group comes: this many chunks
/// each way (a square of 7 x 7).
pub const WARM: i32 = 3;
/// The warming tickets go this long (10 s) after the world is ready.
pub const TICKET_TICKS: u64 = 200;
/// A group world that could not be made is asked for again at most this often (10 s): one try and
/// one warning, never one a round.
pub const RETRY_TICKS: u64 = 200;

/// The chunks warmed before the group comes, around Level 37's arrival spot.
#[must_use]
pub fn warm_chunks() -> Vec<(i32, i32)> {
    let spawn = crate::geom::level_spawn(crate::geom::Level::L37);
    let (x, _, z) = crate::geom::block_of(spawn.x, spawn.y, spawn.z);
    let (cx, cz) = (x >> 4, z >> 4);
    (-WARM..=WARM)
        .flat_map(|dx| (-WARM..=WARM).map(move |dz| (cx + dx, cz + dz)))
        .collect()
}

static RECOVERY_CHUNKS: LazyLock<BTreeSet<(i32, i32)>> = LazyLock::new(|| {
    crate::boats::WATER_RECOVERY
        .iter()
        .flatten()
        .flat_map(|spot| crate::geom::spawn_chunks(spot.x, spot.z))
        .collect()
});

static WARM_CHUNKS: LazyLock<BTreeSet<(i32, i32)>> = LazyLock::new(|| {
    warm_chunks()
        .into_iter()
        .chain(RECOVERY_CHUNKS.iter().copied())
        .collect()
});

/// The group worlds and what makes a new one like the main world.
#[derive(Default)]
pub struct GroupWorlds {
    /// The game's server handle (shared: a one-server `enter` uses it with the game's lock
    /// released).
    pub server: Option<std::sync::Arc<Server>>,
    /// The main world's name.
    pub main: String,
    /// The game's generator.
    pub generator: u32,
    pub list: Instances,
    /// The worlds on their way, by owner: the tick their making started.
    pub pending: HashMap<Owner, u64>,
    /// Made worlds whose arrival chunks are still loading, by owner: the name.
    pub warming: HashMap<Owner, String>,
    /// Worlds that could not be made, by owner: the tick it failed. A move into
    /// Level 37 does not wait for one, and it is not asked for again before [`RETRY_TICKS`].
    pub failed: HashMap<Owner, u64>,
}

/// What a move into Level 37 does about its group world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The world is there (or this game has none to make): he goes.
    Go,
    /// It is on its way: the move waits a few ticks.
    Wait,
    /// It cannot be made now: he does not go, and is told.
    Fails,
}

/// The world a teleport goes to ([`target`]).
pub enum Target {
    /// He stays in his world (it is the one, or the server cannot give the main world).
    Here,
    /// Into this world.
    To(World),
    /// A Level 37 spot whose group world is not there: he is not moved at all, never to Level 37's
    /// place in another world (that would break the group's own world).
    Refused,
}

/// The owner of `id`'s group world: his party's session, else himself.
fn owner(g: &Game, id: Id) -> Owner {
    g.parties
        .session_of(id)
        .map_or(Owner::Solo(id), Owner::Session)
}

/// Whether `id`'s group has its Level 37 world.
#[must_use]
pub fn ready(g: &Game, id: Id) -> bool {
    g.worlds.list.get(owner(g, id)).is_some()
}

/// Whether `id`'s group world is on its way and has been for less than [`WAIT_TICKS`].
#[must_use]
pub fn worth_waiting(g: &Game, id: Id) -> bool {
    g.worlds
        .pending
        .get(&owner(g, id))
        .is_some_and(|&since| g.tick.saturating_sub(since) < WAIT_TICKS)
}

/// Starts making `id`'s group's Level 37 world off the tick, unless it has one, one is on its
/// way (the first ask stands, so the wait for it expires once), or one could not be made less
/// than [`RETRY_TICKS`] ago: Level 37 by the game's generator, in its own world group, at most
/// the group's size.
pub fn prepare(g: &mut Game, id: Id) {
    let owner = owner(g, id);
    if g.worlds.list.get(owner).is_some() || g.worlds.pending.contains_key(&owner) {
        return;
    }
    if let Some(&at) = g.worlds.failed.get(&owner) {
        if g.tick.saturating_sub(at) < RETRY_TICKS {
            return;
        }
        g.worlds.failed.remove(&owner);
    }
    if g.worlds.server.is_none() {
        return;
    }
    let size = group_size(g, id);
    let name = g.worlds.list.new_name();
    let generator = g.worlds.generator;
    g.worlds.pending.insert(owner, g.tick);
    if let Some(server) = g.worlds.server.as_ref() {
        server.schedule_delayed_async_task(0, move |server| {
            let made = make_world(&server, &name, size, generator);
            MADE.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((owner, name.clone(), made));
        });
    }
}

fn group_size(g: &Game, id: Id) -> u32 {
    u32::try_from(g.parties.session_members(id).len().max(1)).unwrap_or(u32::MAX)
}

/// Makes the world `name` with the game's generator from its first chunk (a folder of that name
/// from before, a crash, goes first).
fn make_world(server: &Server, name: &str, size: u32, generator: u32) -> Result<(), String> {
    gone(server.delete_world(name))?;
    let world = GeneratorManager::create_world(
        server,
        name,
        Dimension::Overworld,
        &WorldOptions {
            group: Some(name.to_string()),
            max_players: Some(size),
        },
        generator,
    )?;
    crate::set_up_world(&world, generator, crate::L37_MORNING);
    for &(x, z) in WARM_CHUNKS.iter() {
        world.add_plugin_chunk_ticket(x, z);
    }
    Ok(())
}

/// What deleting a world's old folder answered: gone, or there was none. Anything else stops the
/// creation, which would load what is left as it is, and the next try takes a new name.
fn gone(deleted: Result<(), String>) -> Result<(), String> {
    match deleted {
        Err(reason) if !reason.contains("not found") => Err(reason),
        _ => Ok(()),
    }
}

/// The tick lists the worlds the async makers finished and the ones whose arrival chunks are
/// loaded (only while one is on its way: nothing otherwise).
pub fn take_made(g: &mut Game, server: &Server) {
    if g.worlds.pending.is_empty() {
        return;
    }
    let made = std::mem::take(
        &mut *MADE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    list_made(g, made);
    let warm: Vec<(Owner, String)> = g
        .worlds
        .warming
        .iter()
        .filter(|(_, name)| {
            server.get_world_by_name(name).is_none_or(|world| {
                warm_chunks()
                    .into_iter()
                    .all(|(x, z)| world.is_chunk_loaded(x, z))
            })
        })
        .map(|(owner, name)| (*owner, name.clone()))
        .collect();
    for (owner, name) in warm {
        g.worlds.warming.remove(&owner);
        let since = g.worlds.pending.remove(&owner).unwrap_or(g.tick);
        if g.worlds.list.get(owner).is_some() {
            delete_later(g, name);
            continue;
        }
        log(
            LogLevel::Info,
            &format!(
                "Backrooms Demo: Level 37 world {name} made off the tick, its arrival chunks loaded in {} ticks",
                g.tick.saturating_sub(since)
            ),
        );
        g.later(TICKET_TICKS, Job::GroupWorldTickets { name: name.clone() });
        g.worlds.list.insert(owner, name);
    }
}

/// What the async makers finished, listed on the tick.
pub(super) fn list_made(g: &mut Game, made: Vec<Made>) {
    for (owner, name, result) in made {
        match result {
            Ok(()) if g.worlds.list.get(owner).is_none() => {
                g.worlds.warming.insert(owner, name);
            }
            // Made on the tick meanwhile: this one is not needed.
            Ok(()) => {
                g.worlds.pending.remove(&owner);
                delete_later(g, name);
            }
            // The ask is answered, not dropped: it becomes a failure, so the moves that
            // wait for it stop waiting and `prepare` does not ask again at once.
            Err(reason) => {
                g.worlds.pending.remove(&owner);
                failed(g, owner, &reason);
            }
        }
    }
}

/// `owner`'s world could not be made: said once, and kept for [`RETRY_TICKS`].
fn failed(g: &mut Game, owner: Owner, reason: &str) {
    g.worlds.failed.insert(owner, g.tick);
    // Not the server's own call: the unit tests reach this with no server.
    super::host::log_warn(&format!(
        "Backrooms Demo: a group's Level 37 world was not made ({reason})"
    ));
}

/// A move of `id` into Level 37 and its group world: it goes when the world is there, waits while
/// it is on its way and for less than [`WAIT_TICKS`], and after that the world is made on the tick.
/// A world that could not be made is not waited for and not made again on the tick (it would fail
/// the same way and hold the tick): the move fails.
pub fn way(g: &mut Game, id: Id) -> Way {
    if ready(g, id) {
        return Way::Go;
    }
    prepare(g, id);
    if worth_waiting(g, id) {
        return Way::Wait;
    }
    if g.worlds.failed.contains_key(&owner(g, id)) {
        return Way::Fails;
    }
    // Without a server (a game with no worlds to make) the move stays in the main world.
    let Some(server) = g.worlds.server.take() else {
        return Way::Go;
    };
    let made = make_now(g, &server, id).is_some();
    g.worlds.server = Some(server);
    if made { Way::Go } else { Way::Fails }
}

/// [`Job::GroupWorldTickets`]: release the arrival tickets, keeping the boat return points
/// until the party's world is deleted.
pub fn drop_tickets(server: &Server, name: &str) {
    if let Some(world) = server.get_world_by_name(name) {
        for &(x, z) in WARM_CHUNKS.difference(&RECOVERY_CHUNKS) {
            world.remove_plugin_chunk_ticket(x, z);
        }
    }
}

/// The world a respawn at `pos` goes to, by name: his group's Level 37 world for a spot in it
/// (only one that exists: nothing is made in the respawn handler), the main world for any other.
/// `None`: his group has no Level 37 world; the engine's own world stands and the bar's arrival
/// moves him.
#[must_use]
pub fn respawn_world(g: &Game, id: Id, pos: (f64, f64, f64)) -> Option<String> {
    if in_group_world(pos) {
        g.worlds.list.get(owner(g, id)).map(ToString::to_string)
    } else {
        Some(g.worlds.main.clone())
    }
}

/// The world a teleport of `p` to `pos` goes to: his group's own world for a Level 37 spot, the
/// main world for any other; [`Target::Here`] when that is his world now (or the server cannot give
/// the main world); [`Target::Refused`] for a Level 37 spot whose group world cannot be had.
pub fn target(g: &mut Game, p: &Player, pos: (f64, f64, f64)) -> Target {
    // The server handle is lent out while the world is chosen (making one needs the game too).
    let Some(server) = g.worlds.server.take() else {
        return Target::Here;
    };
    let world = choose(g, &server, p, pos);
    g.worlds.server = Some(server);
    world
}

fn choose(g: &mut Game, server: &Server, p: &Player, pos: (f64, f64, f64)) -> Target {
    let id = super::host::id_of(p.get_id());
    let here = p.get_world().get_name();
    let group = in_group_world(pos);
    let wanted = if group {
        match g.worlds.list.get(owner(g, id)) {
            Some(name) => name.to_string(),
            None => match make_now(g, server, id) {
                Some(name) => name,
                None => return Target::Refused,
            },
        }
    } else {
        g.worlds.main.clone()
    };
    if wanted == here {
        return Target::Here;
    }
    let Some(world) = server.get_world_by_name(&wanted) else {
        return if group { Target::Refused } else { Target::Here };
    };
    if is_group_world(&here) {
        // He leaves a group world: it goes once nobody is in it.
        g.later(EMPTY_CHECK_TICKS, Job::GroupWorldCheck { name: here });
    }
    Target::To(world)
}

/// Recovery must use the player's current party world, even if a move ran after it was queued.
pub(super) fn current(g: &Game, id: Id, name: &str) -> bool {
    g.worlds.list.get(owner(g, id)) == Some(name)
}

/// A move into Level 37 that cannot wait for its world: made now, on the tick, and said. Not
/// tried again while a failure is fresh ([`RETRY_TICKS`]): it would fail the same way.
fn make_now(g: &mut Game, server: &Server, id: Id) -> Option<String> {
    let owner = owner(g, id);
    if g.worlds
        .failed
        .get(&owner)
        .is_some_and(|&at| g.tick.saturating_sub(at) < RETRY_TICKS)
    {
        return None;
    }
    let name = g.worlds.list.new_name();
    let started = std::time::Instant::now();
    match make_world(server, &name, group_size(g, id), g.worlds.generator) {
        Ok(()) => {
            log(
                LogLevel::Info,
                &format!(
                    "Backrooms Demo: Level 37 world {name} made on the tick in {} ms (a move that could not wait)",
                    started.elapsed().as_millis()
                ),
            );
            g.worlds.failed.remove(&owner);
            g.worlds.list.insert(owner, name.clone());
            g.later(TICKET_TICKS, Job::GroupWorldTickets { name: name.clone() });
            Some(name)
        }
        Err(reason) => {
            failed(g, owner, &reason);
            None
        }
    }
}

/// A player of a group world quit: it goes once nobody is in it.
pub fn left(g: &mut Game, p: &Player) {
    let here = p.get_world().get_name();
    if is_group_world(&here) {
        g.later(EMPTY_CHECK_TICKS, Job::GroupWorldCheck { name: here });
    }
}

/// [`Job::GroupWorldCheck`]: the group world `name` goes when nobody is in it; while someone is,
/// it stays and the next leave checks again.
pub fn check(g: &mut Game, server: &Server, name: &str) {
    let loaded = server.get_world_by_name(name);
    if loaded
        .as_ref()
        .is_some_and(|world| world.player_count() > 0)
    {
        return;
    }
    let listed = g.worlds.list.forget(name).is_some();
    // A second member's check after the world went: nothing left to do.
    if !listed && loaded.is_none() {
        return;
    }
    super::boats::forget_left(g);
    delete_later(g, name.to_string());
}

/// Deletes the world `name` (unloaded without saving) from an async task: never on the tick.
fn delete_later(g: &Game, name: String) {
    let Some(server) = g.worlds.server.as_ref() else {
        return;
    };
    server.schedule_delayed_async_task(0, move |server| match server.delete_world(&name) {
        Ok(()) => log(
            LogLevel::Info,
            &format!("Backrooms Demo: Level 37 world {name} left by its group; deleted"),
        ),
        Err(reason) => log(
            LogLevel::Warn,
            &format!("Backrooms Demo: Level 37 world {name} not deleted ({reason})"),
        ),
    });
}

/// At unload: every group world goes (a world with players in it, while the server stops, is
/// left to the next load's sweep).
pub fn shutdown(g: &mut Game, server: &Server) {
    let names: Vec<String> = g.worlds.list.names().map(str::to_string).collect();
    for name in names {
        g.worlds.list.forget(&name);
        let _ = server.delete_world(&name);
    }
}

/// At load: the group worlds a crash left behind are deleted (never loaded, so nothing of them is
/// read). Off the tick. The server answers a name without a folder as deleted too, so nothing is
/// counted; a name past [`crate::instances::SWEEP_MAX`] is deleted when it is made again
/// ([`make_world`] deletes any folder of its name first).
pub fn sweep_leftovers(server: &Server) {
    for n in 1..=u64::from(crate::instances::SWEEP_MAX) {
        let _ = server.delete_world(&crate::instances::world_name(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The warmed chunks are the 7 x 7 around Level 37's arrival spot, all inside Level 37's
    /// columns or next to them.
    #[test]
    fn the_arrival_chunks_are_warmed() {
        let chunks = warm_chunks();
        assert_eq!(chunks.len(), 49);
        let spawn = crate::geom::level_spawn(crate::geom::Level::L37);
        let (x, _, z) = crate::geom::block_of(spawn.x, spawn.y, spawn.z);
        assert!(chunks.contains(&(x >> 4, z >> 4)));
        let unique: std::collections::HashSet<_> = chunks.iter().collect();
        assert_eq!(unique.len(), 49);
    }

    /// A group world is made by the game's generator from its first chunk, the spawn's too, and in
    /// no other way: the creation call carries the generator, after the folder of its name from
    /// before is gone. The one-server game world is made the same way, with the generator
    /// registered first.
    #[test]
    fn every_world_the_game_makes_is_its_generators_from_the_first_chunk() {
        let worlds = include_str!("worlds.rs").replace("\r\n", "\n");
        let worlds = worlds.split("#[cfg(test)]").next().unwrap();
        let make = &worlds[worlds.find("fn make_world(").unwrap()..];
        let make: String = make[..make.find("\n}\n").unwrap()]
            .split_whitespace()
            .collect();
        let removed = make.find("gone(server.delete_world(name))?;").unwrap();
        let created = make
            .find("GeneratorManager::create_world(server,name,")
            .unwrap();
        assert!(removed < created);
        assert!(make[created..].contains("max_players:Some(size),},generator,)?;"));
        let lib = include_str!("../lib.rs").replace("\r\n", "\n");
        let lib = lib.split("\n#[cfg(test)]\nmod tests {").next().unwrap();
        for code in [worlds, lib] {
            for other in [
                "create_world_with(",
                ".create_world(",
                "create_world_job(",
                "create_world_from_template",
            ] {
                assert!(!code.contains(other), "{other}");
            }
        }
        let on_load = &lib[lib.find("fn on_load(").unwrap()..];
        let registered = on_load.find("GeneratorManager::register(").unwrap();
        assert!(registered < on_load.find("GeneratorManager::create_world(").unwrap());
    }

    /// An old folder that does not go stops the creation: creation would load it, vanilla chunks
    /// and all.
    #[test]
    fn an_old_world_that_does_not_go_stops_the_creation() {
        assert_eq!(gone(Ok(())), Ok(()));
        assert_eq!(gone(Err("World 'br-l37-1' not found".into())), Ok(()));
        assert_eq!(gone(Err("denied".into())), Err("denied".to_owned()));
    }
}

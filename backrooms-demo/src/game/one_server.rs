//! One server: on the Creator plan a lobby and a game are ONE server. The lobby script's worlds and
//! this game's worlds are in the same server, each in its own world group (chat, tab and the join
//! lines stay apart); the move between them is a world change, never a transfer, and no ticket is
//! needed inside one server. Picked by `config.toml` (`lobby_world`); without it the game is the
//! two-server one it was, and nothing here runs.
//!
//! - **Lobby to game:** the lobby script asks `enter` (IPC) with the group it launches, the same
//!   group id and ordered members a ticket would carry. The game moves the player into its world and
//!   starts him exactly as a join with that ticket starts him ([`flow::joined_with`]): the same
//!   party, the same session. Always a new game; a launch never takes up a kept run and
//!   never puts a player who dropped back with his old party.
//! - **Game to lobby:** "Return to hub" ends his part of the game exactly as a leave does
//!   ([`super::events::leave_game`]), then hands him to the lobby script (`enter`, after the game's
//!   lock is released); the lobby script moves him into its world as it takes in a join.
//! - **`/continue`** is the lobby's command only: the lobby script asks `continue` (IPC)
//!   for a player in its world, and the game takes up his drop return with the same rules, through
//!   the same join path as after a transfer (dead stays dead, alive at the very start, otherwise
//!   watching until the next stop), or his kept run. The `continue` message is
//!   the only arrival that does (`returning` in [`flow::joined_with`], as a return ticket is in two
//!   servers).
//! - **Kept apart:** a player in the lobby's world is not the game's: every handler of the game
//!   ignores him ([`ours`]); his events are the lobby script's.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError, TryLockError};

use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::wit::strawberry::plugin::ipc;
use strawberry_plugin_api::{Player, Server};

use super::{Game, flow, host, with_game};
use crate::data::{Id, id_to_string, parse_id};
use crate::geom::{self, Level};
use crate::settings::Group;

/// Whether the game runs in one server with its lobby (set once at load).
static ONE_SERVER: AtomicBool = AtomicBool::new(false);
/// The lobby script in one server, read without the game's lock.
static LOBBY_SCRIPT: Mutex<Option<String>> = Mutex::new(None);
/// Players moved into the game's world whose start found the game's state locked: started at the
/// game's next tick, with their group and whether they came by `/continue`.
static LATE: Mutex<Vec<(Id, Option<Group>, bool)>> = Mutex::new(Vec::new());

/// The lobby in this same server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneServer {
    /// The lobby's world (its first one); the fallback when the lobby script cannot take a player.
    pub lobby_world: String,
    /// The lobby script: the only one whose `enter` is accepted, and the one a player going back is
    /// handed to.
    pub lobby_script: String,
}

/// Marks the game as one-server with this lobby script, or as two-server (at load).
pub fn set_one_server(lobby_script: Option<String>) {
    ONE_SERVER.store(lobby_script.is_some(), Ordering::Relaxed);
    *LOBBY_SCRIPT.lock().unwrap_or_else(PoisonError::into_inner) = lobby_script;
}

/// Whether `from` is the lobby script of one server.
fn from_lobby(from: &str) -> bool {
    is_from(
        LOBBY_SCRIPT
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_deref(),
        from,
    )
}

/// Whether `from` is exactly the configured script (none: two servers, nobody is).
fn is_from(configured: Option<&str>, from: &str) -> bool {
    configured == Some(from)
}

/// Whether the game runs in one server with its lobby.
#[must_use]
pub fn one_server() -> bool {
    ONE_SERVER.load(Ordering::Relaxed)
}

/// Whether an event of player `id` is the game's: always in two servers; in one server only for a
/// player the game has taken in (one in its worlds), never one in the lobby's world. No host call.
#[must_use]
pub fn ours(id: Id) -> bool {
    !one_server() || with_game(|g| g.online.contains_key(&id)).unwrap_or(false)
}

/// Whether `world` is one of the game's: its main world or a group's Level 37 world.
#[must_use]
pub fn is_game_world(g: &Game, world: &str) -> bool {
    game_world(&g.worlds.main, world)
}

fn game_world(main: &str, world: &str) -> bool {
    world == main || crate::instances::is_group_world(world)
}

/// What the lobby script asked to take in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enter {
    pub player: Id,
    /// The launched group (none: a player on his own).
    pub group: Option<Group>,
}

/// `{"op":"enter","player":"<uuid>","group":"<32 hex>","members":["<uuid>",...]}`; `group` and
/// `members` together or neither; every id valid, the player one of the members.
///
/// # Errors
/// What is wrong with the message.
pub fn parse_enter(text: &str) -> Result<Enter, String> {
    use crate::death::{Value, object};
    let fields = object(text).ok_or("not a JSON object")?;
    let get = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    if !matches!(get("op"), Some(Value::Str(op)) if op == "enter") {
        return Err("unknown op".into());
    }
    let Some(Value::Str(player)) = get("player") else {
        return Err("no player".into());
    };
    let player = parse_id(player).ok_or("bad player")?;
    let group = match (get("group"), members(text)?) {
        (None, None) => None,
        (Some(Value::Str(hex)), Some(members)) => {
            let id = (hex.len() == 32)
                .then(|| u128::from_str_radix(hex, 16).ok())
                .flatten()
                .ok_or("bad group")?;
            // The tickets' reserved return group is never a launch's.
            if id == 0 {
                return Err("group 0 is the return group".into());
            }
            if !members.contains(&player) || members.len() > crate::party::MAX_PARTNERS + 1 {
                return Err("bad members".into());
            }
            Some(Group { id, members })
        }
        _ => return Err("group and members go together".into()),
    };
    Ok(Enter { player, group })
}

/// `{"op":"continue","player":"<uuid>"}`, the lobby's `/continue` of a player in its
/// world (the game has no `/continue` of its own): the player.
///
/// # Errors
/// What is wrong with the message.
pub fn parse_continue(text: &str) -> Result<Id, String> {
    use crate::death::{Value, object};
    let fields = object(text).ok_or("not a JSON object")?;
    let get = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    if !matches!(get("op"), Some(Value::Str(op)) if op == "continue") {
        return Err("unknown op".into());
    }
    let Some(Value::Str(player)) = get("player") else {
        return Err("no player".into());
    };
    parse_id(player).ok_or_else(|| "bad player".into())
}

/// The `members` array of dashed ids, if the message has one.
fn members(text: &str) -> Result<Option<Vec<Id>>, String> {
    let Some(at) = text.find("\"members\"") else {
        return Ok(None);
    };
    let rest = text[at + "\"members\"".len()..].trim_start();
    let rest = rest.strip_prefix(':').ok_or("bad members")?.trim_start();
    let body = rest.strip_prefix('[').ok_or("bad members")?;
    let end = body.find(']').ok_or("bad members")?;
    let mut out = Vec::new();
    for item in body[..end]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let id = item
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .and_then(parse_id)
            .ok_or("bad members")?;
        if out.contains(&id) {
            return Err("bad members".into());
        }
        out.push(id);
    }
    if out.is_empty() {
        return Err("bad members".into());
    }
    Ok(Some(out))
}

/// Why the lobby's `enter` did not take him.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The game's state was locked just then (a nested call): the lobby asks again next tick.
    Busy,
    /// Not a valid `enter`, or he cannot be taken in (the reason).
    No(String),
}

impl From<&str> for Refused {
    fn from(reason: &str) -> Self {
        Self::No(reason.to_owned())
    }
}

/// The answer to the lobby script: `{"ok":true}`, `{"ok":false,"error":"<reason>"}`, or for a
/// busy game `{"ok":false,"error":"busy","busy":true}`. Never empty.
#[must_use]
pub fn answer(result: &Result<(), Refused>) -> Vec<u8> {
    match result {
        Ok(()) => br#"{"ok":true}"#.to_vec(),
        Err(Refused::Busy) => br#"{"ok":false,"error":"busy","busy":true}"#.to_vec(),
        Err(Refused::No(e)) => format!(
            r#"{{"ok":false,"error":"{}"}}"#,
            e.replace(['"', '\\'], "'")
        )
        .into_bytes(),
    }
}

/// The answer to an IPC message of the lobby script in one server (`enter`, `continue`); none for
/// a message of any other script (the game's other messages go their own way). Who sent it is known
/// without the game's lock, so a busy game still answers the lobby, explicitly.
#[must_use]
pub fn reply(from: &str, payload: &[u8]) -> Option<Vec<u8>> {
    if !one_server() || !from_lobby(from) {
        return None;
    }
    Some(answer(&message(payload)))
}

/// The game's state, or why it cannot be had: [`Refused::Busy`] when its lock is held (a nested
/// call), else not loaded.
fn locked<R>(state: &Mutex<Option<Game>>, f: impl FnOnce(&mut Game) -> R) -> Result<R, Refused> {
    let mut guard = match state.try_lock() {
        Ok(guard) => guard,
        Err(TryLockError::Poisoned(p)) => p.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(Refused::Busy),
    };
    guard
        .as_mut()
        .map(f)
        .ok_or_else(|| "the game is not loaded".into())
}

/// The lobby script's `enter` or `continue`.
///
/// # Errors
/// Not a valid message, the game busy, or he could not be taken in.
fn message(payload: &[u8]) -> Result<(), Refused> {
    let text = std::str::from_utf8(payload).map_err(|_| Refused::from("not UTF-8"))?;
    // `None`: a `continue`; else an `enter` with its group.
    let (player, enter) = match parse_continue(text) {
        Ok(id) => (id, None),
        Err(_) => {
            let enter = parse_enter(text).map_err(Refused::No)?;
            (enter.player, Some(enter.group))
        }
    };
    // The game's own server handle (the IPC call brings none), shared so no lock is held with it.
    let server =
        locked(&super::GAME, |g| g.worlds.server.clone())?.ok_or("the game is not loaded")?;
    let p = flow::player(&server, player).ok_or("not online")?;
    match enter {
        // A launch: a new game, never a way back.
        Some(group) => enter_from_lobby(&server, &p, group, false),
        None => continue_from_lobby(&server, &p),
    }
}

/// He comes from the lobby's world to the game's first room, then starts as a join with
/// `group` as its ticket.
/// `returning`: it is the lobby's `/continue` (a launch is never one).
///
/// The game's lock is never held across the world change: the change calls into the server, whose
/// events come back into the game and must find its state free.
///
/// # Errors
/// The game busy, he is the game's already, or the world change was refused.
fn enter_from_lobby(
    server: &Server,
    p: &Player,
    group: Option<Group>,
    returning: bool,
) -> Result<(), Refused> {
    let id = host::id_of(p.get_id());
    let entered = enter_with(
        &super::GAME,
        id,
        group,
        returning,
        |main| {
            let world = server
                .get_world_by_name(main)
                .ok_or("the game's world is not loaded")?;
            let spot = crate::start::landing_spot();
            p.change_world(
                world,
                (spot.x, spot.y, spot.z),
                Some(spot.yaw),
                Some(spot.pitch),
            )
            .map_err(|e| format!("{e:?}"))
        },
        |g, group, returning| start(g, server, p, group, returning),
        |main, warm| tickets(server, main, &warm, false),
    );
    // His command tree again, the game's now (no lobby `/continue`); lock released.
    if entered.is_ok() {
        p.update_commands();
    }
    entered
}

/// The three steps of [`enter_from_lobby`]: under the game's lock, is he new to the game and
/// which world is its; with the lock released, the move (`move_in`); under the lock again, his
/// start (`start`). If the state is locked at the start (it cannot be, as nothing up this call
/// holds it, but never silently), he is started at the game's next tick. `returning` (the lobby's
/// `/continue`) goes to his start with his group, also at that next tick.
fn enter_with(
    state: &Mutex<Option<Game>>,
    id: Id,
    group: Option<Group>,
    returning: bool,
    move_in: impl FnOnce(&str) -> Result<(), String>,
    start: impl FnOnce(&mut Game, Option<Group>, bool),
    release: impl FnOnce(&str, Vec<(i32, i32)>),
) -> Result<(), Refused> {
    let main = locked(state, |g| {
        if g.online.contains_key(&id) {
            Err(Refused::from("already in the game"))
        } else {
            Ok(g.worlds.main.clone())
        }
    })??;
    move_in(&main).map_err(Refused::No)?;
    let mut group = Some(group);
    let started = locked(state, |g| {
        start(g, group.take().flatten(), returning);
        g.warm.landed()
    });
    if let Ok(warm) = started {
        // A launch landed: the arrival chunks' tickets go (with the lock released).
        release(&main, warm);
    } else {
        LATE.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((id, group.flatten(), returning));
        host::log_error(
            "Backrooms Demo: a player moved in from the lobby found the game's state locked; he is \
             started at the next tick",
        );
    }
    Ok(())
}

/// His start in the game, as a join with `group` as its ticket (`returning`: by the lobby's
/// `/continue`, as a return ticket says it in two servers); nothing if something took him in
/// already while he moved.
fn start(g: &mut Game, server: &Server, p: &Player, group: Option<Group>, returning: bool) {
    if g.online.contains_key(&host::id_of(p.get_id())) {
        return;
    }
    let id = flow::joined_with(g, p, group, returning);
    show_again(g, id);
    flow::sync_visibility(g, server, id);
}

/// At the game's tick, after its own work: the players whose start found the state locked.
pub fn late_joins(server: &Server) {
    let late = std::mem::take(&mut *LATE.lock().unwrap_or_else(PoisonError::into_inner));
    for (id, group, returning) in late {
        if let Some(p) = flow::player(server, id) {
            with_game(|g| {
                start(g, server, &p, group, returning);
                let warm = g.warm.landed();
                tickets(server, &g.worlds.main, &warm, false);
            });
            p.update_commands();
        }
    }
}

/// A player who comes from another world group may still be hidden from those who should see him
/// (the server keeps a hide across a world change; his last part of the game may have left one):
/// every pair that should see each other is marked hidden, so the sync shows it explicitly.
fn show_again(g: &mut Game, id: Id) {
    let others: Vec<Id> = g.online.keys().copied().filter(|o| *o != id).collect();
    for other in others {
        let sees = |a: Id, b: Id| g.parties.same_session(a, b) && g.l0.red.sees(a, b);
        for pair in [(id, other), (other, id)] {
            if sees(pair.0, pair.1) {
                g.hidden.insert(pair);
            }
        }
    }
}

/// The arrival chunks of the game's world in one server, in chunk coordinates: the 3x3 around
/// the one point where the lobby's launch and `/continue` land a player (Level 0's spawn).
#[must_use]
pub fn arrival_chunks() -> Vec<(i32, i32)> {
    let spot = geom::level_spawn(Level::L0);
    let (x, _, z) = geom::block_of(spot.x, spot.y, spot.z);
    let (cx, cz) = (x >> 4, z >> 4);
    (-1..=1)
        .flat_map(|dx| (-1..=1).map(move |dz| (cx + dx, cz + dz)))
        .collect()
}

/// The arrival chunks this script keeps warm with plugin chunk tickets (one server only): the
/// first world change into the game's world then finds them loaded instead of waiting on their
/// generation. Held at load and whenever the game empties; released once a launch has landed
/// (players keep the chunks around them loaded from then on). A ticketed chunk ticks as a
/// force-loaded one, so the set stays this small.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Warm {
    held: Vec<(i32, i32)>,
}

impl Warm {
    /// The chunks to ticket now: the arrival chunks in one server with nobody in the game, when
    /// they are not held already; else none (always none in two servers).
    pub fn hold(&mut self, one_server: bool, empty: bool) -> Vec<(i32, i32)> {
        if !one_server || !empty || !self.held.is_empty() {
            return Vec::new();
        }
        self.held = arrival_chunks();
        self.held.clone()
    }

    /// A launch landed: the chunks whose tickets go (every held one, once).
    pub fn landed(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.held)
    }
}

/// Puts (`on`) or takes off this script's tickets of `chunks` in the game's world. Neither call
/// loads anything itself: the server does, off the tick.
fn tickets(server: &Server, main: &str, chunks: &[(i32, i32)], on: bool) {
    if chunks.is_empty() {
        return;
    }
    let Some(world) = server.get_world_by_name(main) else {
        return;
    };
    for &(x, z) in chunks {
        if on {
            world.add_plugin_chunk_ticket(x, z);
        } else {
            world.remove_plugin_chunk_ticket(x, z);
        }
    }
}

/// At load, and after the last player left the game (one server): its arrival chunks are
/// warmed, if they are not already.
pub fn warm(g: &mut Game, server: &Server) {
    let chunks = g.warm.hold(one_server(), g.online.is_empty());
    tickets(server, &g.worlds.main, &chunks, true);
}

/// "Return to hub" in one server: his part of the game ends as a leave ends it; he is handed to
/// the lobby script once the game's lock is released.
pub fn to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id) {
    // Whose story ended falls into the lobby from its sky (read before the leave
    // forgets it).
    let sky = g.city_end.story_ended(id);
    super::events::leave_game(g, server, p, id);
    g.to_lobby.push((id, sky));
}

/// The lobby's `enter` for a player going back; `sky` when his story ended.
#[must_use]
pub fn back_request(id: Id, sky: bool) -> String {
    if sky {
        format!(
            r#"{{"op":"enter","player":"{}","from":"sky"}}"#,
            id_to_string(id)
        )
    } else {
        format!(r#"{{"op":"enter","player":"{}"}}"#, id_to_string(id))
    }
}

/// After the game's lock: each player going back is handed to the lobby script (`enter`); if it
/// cannot take him, he is put into the lobby's world, whose script finds him there.
pub fn hand_over(server: &Server) {
    let Some((ids, one)) = with_game(|g| (std::mem::take(&mut g.to_lobby), g.one_server.clone()))
    else {
        return;
    };
    let Some(one) = one else { return };
    for (id, sky) in ids {
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        let request = back_request(id, sky);
        let refused = match ipc::send_ipc_message(&one.lobby_script, request.as_bytes()) {
            Ok(Ok(answer)) => (!answer.starts_with(br#"{"ok":true"#))
                .then(|| String::from_utf8_lossy(&answer).into_owned()),
            Ok(Err(e)) => Some(e),
            Err(()) => Some(format!("{} is not loaded", one.lobby_script)),
        };
        // Back in the lobby's world, his tree has the lobby's `/continue` again.
        let Some(why) = refused else {
            p.update_commands();
            continue;
        };
        log(
            LogLevel::Warn,
            &format!(
                "Backrooms Demo: the lobby did not take {} back ({why:.200}); he goes to its world",
                p.get_name()
            ),
        );
        if let Some(world) = server.get_world_by_name(&one.lobby_world) {
            let spawn = world.get_spawn_location().pos;
            let _ = p.change_world(
                world,
                (
                    f64::from(spawn.x) + 0.5,
                    f64::from(spawn.y),
                    f64::from(spawn.z) + 0.5,
                ),
                None,
                None,
            );
        }
        p.update_commands();
    }
}

/// The lobby's `/continue` of a player in its world (one server, the lobby's `continue` message),
/// called with the game's lock released:
/// - after a drop: back with his party, through the join path;
/// - his kept run, where it was left and only with the same group: alone at once; back
///   into the session that still plays it; or, for a group, he waits in the lobby until the others
///   type `/continue` too (5 minutes), and then they all go in together, in one session;
/// - with nothing to go on with he reads so and stays.
///
/// He reads every line here; the answer only says whether the game looked at all.
///
/// # Errors
/// The game busy (its state locked), or he is the game's already.
fn continue_from_lobby(server: &Server, p: &Player) -> Result<(), Refused> {
    use crate::runs::FromLobby;
    let id = host::id_of(p.get_id());
    let lang = crate::lang::Lang::of_locale(&p.get_locale());
    let (decided, said) = locked(&super::GAME, |g| {
        // The game's own player never asks by the lobby (the game has no `/continue`).
        if g.online.contains_key(&id) {
            return Err(Refused::from("already in the game"));
        }
        if let Some(session) = g.dropped.get(&id).copied() {
            // One who left dead comes back (a spectator) only while one of his party is
            // alive in the game; with the whole party dead there is no way back.
            if g.is_fallen(id) && !super::runs::runs_now(g, session, id) {
                g.dropped.remove(&id);
                return Ok((
                    Some(FromLobby::Nothing),
                    "backrooms.continue.party_dead".to_string(),
                ));
            }
            return Ok((None, String::new()));
        }
        // A member waits while he is on this server and not in the game (in the lobby's world).
        let here = |m: Id| !g.online.contains_key(&m) && flow::player(server, m).is_some();
        let here: Vec<Id> = g
            .runs
            .of(id)
            .and_then(|run| g.runs.get(run))
            .map(|r| r.members.iter().copied().filter(|m| here(*m)).collect())
            .unwrap_or_default();
        let decided = g.lobby_continue(id, &|m| here.contains(&m));
        // What he reads: the names he waits for, or the line for nothing to go on with (its own
        // one for a run that ended in death alone).
        let said = match &decided {
            FromLobby::Wait(missing) => g.run_names(missing),
            FromLobby::Nothing => g.nothing_key(id).to_string(),
            _ => String::new(),
        };
        Ok((Some(decided), said))
    })??;
    match decided {
        // The drop return.
        None => go_in(server, p, None),
        Some(FromLobby::Nothing) => host::say(p, lang, &said, &[]),
        Some(FromLobby::Wait(_)) => {
            host::say(p, lang, "backrooms.continue.wait", &[("players", &said)])
        }
        Some(FromLobby::Rejoin) => go_in(server, p, None),
        Some(FromLobby::Go { run, members }) => {
            let group = (members.len() > 1).then(|| crate::runs::resume_group(run, &members));
            for m in members {
                match flow::player(server, m) {
                    Some(mp) => go_in(server, &mp, group.clone()),
                    None => {
                        with_game(|g| g.continuing.remove(&m));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Into the game from the lobby by `/continue` (the only way back to a kept run or to
/// the party he dropped from); if that fails he reads so and stays.
fn go_in(server: &Server, p: &Player, group: Option<Group>) {
    if let Err(e) = enter_from_lobby(server, p, group, true) {
        let id = host::id_of(p.get_id());
        with_game(|g| g.continuing.remove(&id));
        log(
            LogLevel::Warn,
            &format!(
                "Backrooms Demo: {} could not continue ({e:?})",
                p.get_name()
            ),
        );
        host::say(
            p,
            crate::lang::Lang::of_locale(&p.get_locale()),
            "backrooms.continue.none",
            &[],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADA: &str = "0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a";
    const BEN: &str = "0b0b0b0b-0b0b-4b0b-8b0b-0b0b0b0b0b0b";

    /// The launch's `enter` carries the group a ticket would; `/continue`'s none.
    /// A player whose story ended goes back from the lobby's sky; any other as before.
    #[test]
    fn the_end_goes_back_from_the_sky() {
        let id = 0x8667_ba71_b85a_4004_af54_457a_9734_eed7;
        assert_eq!(
            back_request(id, false),
            r#"{"op":"enter","player":"8667ba71-b85a-4004-af54-457a9734eed7"}"#
        );
        assert_eq!(
            back_request(id, true),
            r#"{"op":"enter","player":"8667ba71-b85a-4004-af54-457a9734eed7","from":"sky"}"#
        );
        let me = include_str!("one_server.rs");
        let body = &me[me.find("pub fn to_lobby(").unwrap()..];
        let sky = body.find("g.city_end.story_ended(id)").unwrap();
        assert!(
            sky < body.find("leave_game(").unwrap(),
            "read before the leave forgets it"
        );
    }

    #[test]
    fn enter_reads_the_group_a_ticket_would_carry() {
        let msg = format!(
            r#"{{"op":"enter","player":"{BEN}","group":"000000000000000000000000000000ff","members":["{ADA}","{BEN}"]}}"#
        );
        let e = parse_enter(&msg).unwrap();
        assert_eq!(e.player, parse_id(BEN).unwrap());
        let g = e.group.unwrap();
        assert_eq!(g.id, 0xff);
        assert_eq!(
            g.members,
            vec![parse_id(ADA).unwrap(), parse_id(BEN).unwrap()]
        );
        let alone = parse_enter(&format!(r#"{{"op":"enter","player":"{ADA}"}}"#)).unwrap();
        assert!(alone.group.is_none());
        for bad in [
            r#"{"op":"leave","player":"x"}"#.to_string(),
            format!(r#"{{"op":"enter","player":"{ADA}","group":"ff"}}"#),
            format!(r#"{{"op":"enter","player":"{ADA}","group":"zz","members":["{ADA}"]}}"#),
            format!(
                r#"{{"op":"enter","player":"{ADA}","group":"000000000000000000000000000000ff","members":["{BEN}"]}}"#
            ),
            format!(
                r#"{{"op":"enter","player":"{ADA}","group":"000000000000000000000000000000ff","members":["{ADA}","{ADA}"]}}"#
            ),
            "not json".to_string(),
            // Group 0 is the tickets' reserved return group, never a launch.
            format!(
                r#"{{"op":"enter","player":"{ADA}","group":"00000000000000000000000000000000","members":["{ADA}"]}}"#
            ),
        ] {
            assert!(parse_enter(&bad).is_err(), "{bad}");
        }
    }

    /// The game has no `/continue`; the lobby's comes as its `continue` message, which
    /// names only the player and is never read as an `enter` (nor an `enter` as a `continue`).
    #[test]
    fn the_lobbys_continue_names_the_player() {
        let msg = format!(r#"{{"op":"continue","player":"{BEN}"}}"#);
        assert_eq!(parse_continue(&msg), Ok(parse_id(BEN).unwrap()));
        assert!(parse_enter(&msg).is_err());
        for bad in [
            format!(r#"{{"op":"enter","player":"{ADA}"}}"#),
            r#"{"op":"continue","player":"x"}"#.to_string(),
            r#"{"op":"continue"}"#.to_string(),
            "not json".to_string(),
        ] {
            assert!(parse_continue(&bad).is_err(), "{bad}");
        }
        // Handled with the game's lock released, as the move needs.
        let me = include_str!("one_server.rs");
        let message = body(me, "fn message(payload: &[u8]) -> Result<(), Refused> {");
        assert!(
            message.contains("continue_from_lobby(&server, &p)"),
            "{message}"
        );
    }

    /// The game takes the one-server messages only from the configured lobby script; another script
    /// on the same server (or any script in two servers) cannot admit or move a player.
    #[test]
    fn only_the_configured_lobby_script_may_send_players_in() {
        assert!(is_from(Some("backrooms-lobby"), "backrooms-lobby"));
        for other in [
            "npc-lite",
            "holograms",
            "user_interface",
            "backrooms-lobb",
            "another-lobby",
            "",
        ] {
            assert!(!is_from(Some("backrooms-lobby"), other), "{other}");
        }
        assert!(!is_from(None, "backrooms-lobby"), "two servers: nobody");
    }

    /// With no `lobby_script` in the config, the game takes hand-overs from
    /// `backrooms-lobby` only; another script's are refused. A config that names another script is
    /// the operator's own choice and works as before.
    #[test]
    fn a_hand_over_from_another_script_is_refused_by_default() {
        let settings = crate::settings::Settings::parse("lobby_world = \"world\"\n").unwrap();
        assert!(settings.one_server());
        assert_eq!(settings.lobby_script, crate::settings::DEFAULT_LOBBY_SCRIPT);
        let configured = Some(settings.lobby_script.as_str());
        assert!(is_from(configured, "backrooms-lobby"));
        assert!(!is_from(configured, "another-lobby"));
        let named = crate::settings::Settings::parse(
            "lobby_world = \"world\"\nlobby_script = \"another-lobby\"\n",
        )
        .unwrap();
        assert!(is_from(Some(named.lobby_script.as_str()), "another-lobby"));
        assert!(!is_from(Some(named.lobby_script.as_str()), "backrooms-lobby"));
    }

    #[test]
    fn the_answer_is_ok_or_an_error() {
        assert_eq!(answer(&Ok(())), br#"{"ok":true}"#.to_vec());
        assert_eq!(
            answer(&Err("world \"full\"".into())),
            br#"{"ok":false,"error":"world 'full'"}"#.to_vec()
        );
        // A busy game says so (the lobby asks again), never an empty answer.
        assert_eq!(
            answer(&Err(Refused::Busy)),
            br#"{"ok":false,"error":"busy","busy":true}"#.to_vec()
        );
    }

    /// In two servers every event is the game's, without asking the game; and no message is the
    /// lobby's.
    #[test]
    fn two_servers_ask_nothing() {
        set_one_server(None);
        assert!(ours(0xabc));
        assert!(!from_lobby("backrooms-lobby"));
        assert_eq!(reply("backrooms-lobby", b"{}"), None);
    }

    /// Against the game's real lock: a locked state is an explicit busy (nothing moved); otherwise
    /// the lock is free while he moves (the world change), and his start comes after the move,
    /// under the lock; one already in the game is refused unmoved.
    #[test]
    fn the_game_lock_is_never_held_across_the_move_and_a_locked_game_is_busy() {
        use std::cell::RefCell;
        let mut g = Game::new(
            std::sync::Arc::new(crate::build::Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            crate::data::Store::default(),
            "data/x".into(),
        );
        g.worlds.main = "backrooms".into();
        let state = Mutex::new(Some(g));

        let order = RefCell::new(Vec::new());
        {
            let _held = state.lock().unwrap();
            let got = enter_with(
                &state,
                7,
                None,
                false,
                |_| panic!("a busy game moves nobody"),
                |_, _, _| panic!("nor starts him"),
                |_, _| panic!("nor releases anything"),
            );
            assert_eq!(got, Err(Refused::Busy));
        }
        let got = enter_with(
            &state,
            7,
            None,
            false,
            |main| {
                assert_eq!(main, "backrooms");
                assert!(state.try_lock().is_ok(), "the lock is free during the move");
                order.borrow_mut().push("move");
                Ok(())
            },
            |g, _, _| {
                order.borrow_mut().push("start");
                g.online.insert(
                    7,
                    super::super::Online::new(
                        "a".into(),
                        crate::lang::Lang::En,
                        7,
                        super::super::Area::Level(Level::L0),
                    ),
                );
            },
            |_, warm| {
                order.borrow_mut().push("release");
                assert!(warm.is_empty(), "nothing was warmed in this test's game");
            },
        );
        assert_eq!(got, Ok(()));
        assert_eq!(*order.borrow(), vec!["move", "start", "release"]);
        let again = enter_with(
            &state,
            7,
            None,
            false,
            |_| panic!("not moved"),
            |_, _, _| panic!(),
            |_, _| panic!(),
        );
        assert_eq!(again, Err(Refused::from("already in the game")));
        let refused = enter_with(
            &state,
            8,
            None,
            false,
            |_| Err("full".into()),
            |_, _, _| panic!("not started"),
            |_, _| panic!("nothing landed"),
        );
        assert_eq!(refused, Err(Refused::from("full")));
    }

    /// The game's worlds: its main world and the groups' Level 37 worlds; never the lobby's.
    #[test]
    fn the_game_worlds_are_its_main_and_level37s() {
        assert!(game_world("backrooms", "backrooms"));
        assert!(game_world("backrooms", "br-l37-3"));
        assert!(!game_world("backrooms", "world"));
        assert!(!game_world("backrooms", "lobby-2"));
    }

    fn body<'a>(src: &'a str, head: &str) -> &'a str {
        src.split(head)
            .nth(1)
            .and_then(|r| {
                r.split(
                    "
}
",
                )
                .next()
            })
            .unwrap_or_else(|| panic!("{head}"))
    }

    /// Every handler that would act on a player in the lobby's world asks first whether he is the
    /// game's; the others are keyed by the game's own entities (boats, stalkers, owned drops, the
    /// players it took in).
    #[test]
    fn every_player_handler_leaves_the_lobbys_players_alone() {
        let events = include_str!("events.rs");
        for handler in [
            "ChangedWorld",
            "Teleport",
            "Interact",
            "Consume",
            "Drop",
            "InteractUnknown",
            "InteractEntity",
            "InventoryOpen",
            "Break",
            "Place",
            "BucketEmpty",
            "BucketFill",
            "PartyChat",
            "Commands",
            "Death",
            "Respawn",
            "Click",
            "Drag",
            "Close",
            "FormAnswer",
            "DialogClick",
        ] {
            let head = events
                .split(&format!(" for {handler} {{"))
                .nth(1)
                .unwrap_or_else(|| panic!("{handler}"));
            let start: String = head.lines().take(10).collect::<Vec<_>>().join(
                "
",
            );
            assert!(start.contains("one_server::ours("), "{handler}");
        }
        let join = body(events, "impl EventHandler<PlayerJoinEvent> for Join {");
        assert!(
            join.contains("is_game_world("),
            "a join into the lobby's world is not the game's"
        );
        let leave = body(events, "impl EventHandler<PlayerLeaveEvent> for Leave {");
        assert!(leave.contains("leave_game(g, &server, &event.player, id)"));
    }

    /// One path each: a join with a ticket and the lobby's hand-over both go through
    /// `joined_with`; a leave and "Return to hub" both through `leave_game`; in one server no
    /// ticket gate is installed and "Return to hub" is no transfer.
    #[test]
    fn one_path_for_joins_leaves_and_the_way_back() {
        let network = include_str!("server_move.rs");
        assert!(network.contains("flow::joined_with(g, &p, group, returning)"));
        let me = include_str!("one_server.rs");
        // The one-server join's own `start` (the old line named a `pub fn take_in(` that
        // is not in this file, so it only read its own text).
        assert!(
            body(me, "fn start(g: &mut Game, server")
                .contains("flow::joined_with(g, p, group, returning)")
        );
        assert!(body(me, "pub fn to_lobby(").contains("leave_game(g, server, p, id)"));
        let death = include_str!("death.rs");
        let back = body(death, "fn return_to_lobby(");
        assert!(back.contains("LobbyAt::World => {") && back.contains("one_server::to_lobby("));
        assert!(back.contains("LobbyAt::Server(target) => super::server_move::return_to_lobby("));
    }

    /// The warmed arrival: a 3x3 of chunks around Level 0's spawn (where a launch and
    /// `/continue` land), held only in one server and only while nobody is in the game, once.
    #[test]
    fn the_arrival_chunks_are_a_3x3_around_the_landing_and_only_in_one_server() {
        let spot = geom::level_spawn(Level::L0);
        let (x, _, z) = geom::block_of(spot.x, spot.y, spot.z);
        let centre = (x >> 4, z >> 4);
        let chunks = arrival_chunks();
        assert_eq!(chunks.len(), 9);
        assert!(chunks.contains(&centre), "the landing's own chunk");
        for &(cx, cz) in &chunks {
            assert!((cx - centre.0).abs() <= 1 && (cz - centre.1).abs() <= 1);
        }
        let mut sorted = chunks.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 9, "no chunk twice");

        let mut w = Warm::default();
        assert!(w.hold(false, true).is_empty(), "two servers: nothing");
        assert!(
            w.hold(true, false).is_empty(),
            "players in the game keep it loaded"
        );
        assert_eq!(w.hold(true, true), chunks, "one server, empty: the 3x3");
        assert!(w.hold(true, true).is_empty(), "held once, never twice");
    }

    /// The tickets go after the first launch landed, once; when the game empties again, the
    /// next launch is warmed the same way.
    #[test]
    fn the_warm_tickets_go_after_the_first_launch_and_come_back_when_the_game_empties() {
        let mut w = Warm::default();
        let held = w.hold(true, true);
        assert_eq!(w.landed(), held, "the first launch releases them all");
        assert!(w.landed().is_empty(), "a second launch releases nothing");
        assert!(w.hold(true, false).is_empty(), "not while players are in");
        assert_eq!(w.hold(true, true), held, "the game emptied: warmed again");

        // Through the enter: the release comes after the move and the start, with the lock
        // free, and carries the held chunks.
        let mut g = Game::new(
            std::sync::Arc::new(crate::build::Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            crate::data::Store::default(),
            "data/x".into(),
        );
        g.worlds.main = "backrooms".into();
        g.warm.hold(true, true);
        let state = Mutex::new(Some(g));
        let mut released = Vec::new();
        let got = enter_with(
            &state,
            9,
            None,
            false,
            |_| Ok(()),
            |_, _, _| {},
            |main, warm| {
                assert_eq!(main, "backrooms");
                assert!(state.try_lock().is_ok(), "released with the lock free");
                released = warm;
            },
        );
        assert_eq!(got, Ok(()));
        assert_eq!(released, arrival_chunks());
        let left = state.lock().unwrap().as_mut().unwrap().warm.landed();
        assert!(left.is_empty(), "nothing held after the launch");
    }

    /// One server: a launch (the lobby's `enter`, alone or with a group) is a new game
    /// and never a way back; the lobby's `/continue` (its `continue` message: the drop return,
    /// a kept run alone, a group that waited) is the only one that is. The flag reaches the join's
    /// start with the group, also when that start is made at the next tick; the decision it feeds,
    /// `runs::comeback`, is tested in `fresh_join_tests`.
    #[test]
    fn in_one_server_only_the_lobbys_continue_is_a_way_back() {
        use std::cell::RefCell;
        let launch = Group {
            id: 0xab,
            members: vec![1, 2],
        };
        for (returning, group) in [
            (false, None),
            (false, Some(launch.clone())),
            (true, None),
            (true, Some(launch)),
        ] {
            let mut g = Game::new(
                std::sync::Arc::new(crate::build::Template::build()),
                vec![0; crate::palette::COUNT],
                "minecraft:overworld".into(),
                crate::data::Store::default(),
                "data/x".into(),
            );
            g.worlds.main = "backrooms".into();
            let state = Mutex::new(Some(g));
            let seen = RefCell::new(None);
            let got = enter_with(
                &state,
                7,
                group.clone(),
                returning,
                |_| Ok(()),
                |_, started_with, back| *seen.borrow_mut() = Some((started_with, back)),
                |_, _| {},
            );
            assert_eq!(got, Ok(()));
            assert_eq!(seen.into_inner(), Some((group, returning)));
        }

        let me = include_str!("one_server.rs");
        // The lobby's `enter` is a launch; its `continue` goes the one way that says `true`.
        let message = body(me, "fn message(payload: &[u8]) -> Result<(), Refused> {");
        assert!(
            message.contains("Some(group) => enter_from_lobby(&server, &p, group, false)"),
            "{message}"
        );
        assert!(
            message.contains("None => continue_from_lobby(&server, &p)"),
            "{message}"
        );
        let go_in = body(
            me,
            "fn go_in(server: &Server, p: &Player, group: Option<Group>) {",
        );
        assert!(
            go_in.contains("enter_from_lobby(server, p, group, true)"),
            "{go_in}"
        );
        let continued = body(
            me,
            "fn continue_from_lobby(server: &Server, p: &Player) -> Result<(), Refused> {",
        );
        assert!(
            !continued.contains("enter_from_lobby("),
            "`continue` enters only through go_in: {continued}"
        );
        // A start made at the next tick keeps what it was.
        let with = body(me, "fn enter_with(");
        assert!(
            with.contains(".push((id, group.flatten(), returning));"),
            "{with}"
        );
        let late = body(me, "pub fn late_joins(server: &Server) {");
        assert!(
            late.contains("for (id, group, returning) in late {"),
            "{late}"
        );
        assert!(
            late.contains("start(g, server, &p, group, returning);"),
            "{late}"
        );
    }
}

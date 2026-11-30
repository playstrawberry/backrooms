//! One stop for the whole party (`design/game.md` "One stop for the whole party"): a
//! party that went in together is always in one stop. A stop ends for it only when every member
//! who plays in it has reached its exit; then they all go on together, at once, and the watching
//! members follow. Alone, the exit takes him as before.
//!
//! - **Who plays in a stop** ([`playing`]): the members of his session online, alive (not dead,
//!   not fallen on his bar, not spectating), not away, whose stop is this one. A member who dies
//!   stops counting (he watches and follows); one who left for the lobby or dropped out is not
//!   waited for.
//! - **The exits:** Level 0's hole, the Dark's pits, Level 37's basin, Level 4's line on the
//!   skywalk, Level 188's circle. Each exit's move handler asks [`reach`]: the member is written
//!   down as waiting at it, and either the whole party goes on ([`Gate::Go`], the exit's way on
//!   already queued for each of them by [`go_on`]) or he waits there, still in the stop
//!   ([`Gate::Wait`]): the hole lets him stand in its tunnel, a pit puts him back on its rim, the
//!   basin lets him stand in it, the line on the skywalk holds him on Level 4's side, the circle
//!   holds under him.
//! - **Waiting is standing there** ([`at_exit`]): he may step away to help and come back; once a
//!   second he is looked at, and one who walked away from the exit waits no more.
//! - **The bars:** a waiting member reads who is missing ("Waiting for Mira, Deniz"), the missing
//!   members read who is at the exit ("Paco is at the exit", one name each round). Neither says
//!   where the exit is.
//!
//! Cost: nothing per tick while no party waits. While one does, once a second ([`PERIOD`]) a walk
//! over the waiting parties' members (at most a party's size each) and, every two seconds, one
//! action bar to each of them. On an exit's move only the mover's party is looked at, and a member
//! already waiting there costs a lookup.

use std::collections::HashMap;

use strawberry_plugin_api::{Player, Server};

use super::flow::{self, player};
use super::{Entering, Game, host};
use crate::data::Id;
use crate::geom::{self, Level, Section};
use crate::spectate::Stop;

/// The waiting parties are looked at once a second.
const PERIOD: u64 = 20;
/// Their bars are said again every two seconds (an action bar stays about three).
const BAR_PERIOD: u64 = 40;

/// What a waiting member reads: who is missing.
pub const WAITING_FOR: &str = "backrooms.party.waiting_for";
/// What a missing member reads: who is at the exit.
pub const AT_EXIT: &str = "backrooms.party.at_exit";
/// What a member of a party reads when he asks to travel alone.
pub const TRAVELS_TOGETHER: &str = "backrooms.party.travels_together";

/// The members of each session waiting at their stop's exit.
#[derive(Debug, Default)]
pub struct Exits {
    waiting: HashMap<u64, Waiting>,
}

/// One session's members at the exit of `stop`, in the order they reached it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Waiting {
    stop: Stop,
    at: Vec<Id>,
}

/// What reaching an exit did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// The party goes on: these members (every one who plays in the stop), their way on queued.
    Go(Vec<Id>),
    /// He waits at the exit for the others; `new` the first time he reached it.
    Wait { new: bool },
}

// ------------------------------------------------------------------ who plays where

/// The stop `m` plays in: his area's, and Level 4's side of the skywalk is the city once his
/// party is there.
fn stop_of(g: &Game, m: Id) -> Option<Stop> {
    let o = g.online.get(&m)?;
    let here = o.area.stop()?;
    let story = g.progress(m).story_completed;
    Some(g.city.onward(g.parties.session_of(m), m, here, story))
}

/// Whether `m` plays in `stop`: online, alive, not watching, not away, and there.
fn plays_in(g: &Game, m: Id, stop: Stop) -> bool {
    !g.parties.is_away(m)
        && !g.fallen.contains_key(&m)
        && !g.spectators.is_spectating(m)
        && g.online.get(&m).is_some_and(|o| !o.dead)
        && stop_of(g, m) == Some(stop)
}

/// The members of `id`'s session who play in `stop` (him included when he does), ticket order.
#[must_use]
pub fn playing(g: &Game, id: Id, stop: Stop) -> Vec<Id> {
    g.parties
        .ticket_order(id)
        .into_iter()
        .filter(|m| plays_in(g, *m, stop))
        .collect()
}

/// Whether `pos` is at the exit of `stop`: in the hole's tunnel or just before it, in the pit
/// room, in the basin, in Level 4's skywalk lobby or its mouth, on the circle.
#[must_use]
pub fn at_exit(stop: Stop, pos: (f64, f64, f64)) -> bool {
    let (x, y, z) = pos;
    let (bx, by, bz) = geom::block_of(x, y, z);
    match stop {
        Stop::Level(Level::L0) => crate::places::Hole::region(bx, by, bz),
        Stop::Section(Section::EchoMaze) => crate::echo_maze::in_pit_room(bx, bz),
        Stop::Level(Level::L37) => geom::is_l37_final_room(x, z),
        Stop::Level(Level::L4) => {
            geom::is_l4_completion_room(x, y, z)
                || (geom::level_at(bx, bz) == Some(Level::L4)
                    && bx >= crate::build::level188::BORDER_X - 1)
        }
        Stop::Level(Level::L188) => {
            crate::build::level188::circle(bx, bz)
                && y >= f64::from(crate::build::level188::STREET_Y) + 0.5
        }
    }
}

/// Whether `m` stands at the exit of `stop` now.
fn stands_at_exit(g: &Game, m: Id, stop: Stop) -> bool {
    g.online.get(&m).is_some_and(|o| at_exit(stop, o.pos))
}

// ------------------------------------------------------------------ the gate

/// `id` reached the exit of `stop`. Alone in it, or the last of his party to come, the party goes
/// on ([`go_on`] is done); otherwise he waits there.
pub fn reach(g: &mut Game, id: Id, stop: Stop) -> Gate {
    let session = g.parties.session_of(id);
    if let Some(s) = session
        && let Some(w) = g.exits.waiting.get(&s)
        && w.stop == stop
        && w.at.contains(&id)
    {
        // Waiting already: only an arrival or the second's look changes anything.
        return Gate::Wait { new: false };
    }
    let mut players = playing(g, id, stop);
    if !players.contains(&id) {
        // The move handler may already have him past the line he is held at.
        players.insert(0, id);
    }
    let Some(session) = session.filter(|_| players.len() > 1) else {
        if let Some(s) = session {
            g.exits.waiting.remove(&s);
        }
        go_on(g, id, stop, &players);
        return Gate::Go(players);
    };
    let mut at = match g.exits.waiting.remove(&session) {
        Some(w) if w.stop == stop => w.at,
        _ => Vec::new(),
    };
    at.retain(|m| players.contains(m) && stands_at_exit(g, *m, stop));
    at.push(id);
    if players.iter().all(|m| at.contains(m)) {
        go_on(g, id, stop, &players);
        return Gate::Go(players);
    }
    g.exits.waiting.insert(session, Waiting { stop, at });
    Gate::Wait { new: true }
}

/// The exit's way on for `ids`, every member who plays in `stop` (`by` reached it last), and the
/// party's watchers follow. Nothing here needs a player handle; [`effects`] does the rest.
pub(super) fn go_on(g: &mut Game, by: Id, stop: Stop, ids: &[Id]) {
    match stop {
        Stop::Level(Level::L0) => {
            for m in ids {
                flow::queue_to_section(g, *m, Section::EchoMaze);
            }
        }
        Stop::Section(Section::EchoMaze) => {
            for m in ids {
                if let Some(o) = g.online.get_mut(m) {
                    o.entering = Some(Entering::FallIn);
                }
                flow::queue_to_level_in(g, *m, Level::L37, flow::PIT_FALL_TICKS);
            }
        }
        Stop::Level(Level::L37) => {
            let ready = g.tick + flow::TRANSITION_TICKS;
            for m in ids {
                if let Some(o) = g.online.get_mut(m) {
                    o.transition_ready_at = ready;
                }
                flow::queue_to_level_in(g, *m, Level::L4, flow::BASIN_DARK_TICKS);
            }
        }
        Stop::Level(Level::L4) => {
            // Nobody is moved: they stand at the line and walk on into the city, whose stop is
            // the party's from now on.
            if let Some(s) = g.parties.session_of(by) {
                let now = g.tick;
                g.city.party_reached(s, by, now);
            }
        }
        Stop::Level(Level::L188) => {
            // The circle gives way under them; each one's fall ends the story for him, and the
            // first fall takes the watchers out (`city_end::fell`).
            if let Some(s) = g.parties.session_of(by) {
                super::city_end::open_circle(g, s);
            }
            return;
        }
    }
    flow::party_leaves_forward(g, by, stop);
}

/// What the way on shows each member who goes (a player handle's work): the basin's dark.
pub fn effects(g: &mut Game, server: &Server, stop: Stop, ids: &[Id]) {
    if stop == Stop::Level(Level::L37) {
        for m in ids {
            flow::basin_dark(g, server, *m);
        }
    }
}

/// Once a second while a party waits: those who no longer play there or walked away from the exit
/// wait no more, and a party whose missing members died or left goes on. The parties that went
/// on, for [`effects`].
pub(super) fn settle(g: &mut Game) -> Vec<(Stop, Vec<Id>)> {
    let mut out = Vec::new();
    let sessions: Vec<u64> = g.exits.waiting.keys().copied().collect();
    for s in sessions {
        let Some(mut w) = g.exits.waiting.remove(&s) else {
            continue;
        };
        w.at.retain(|m| plays_in(g, *m, w.stop) && stands_at_exit(g, *m, w.stop));
        let Some(&first) = w.at.first() else {
            continue;
        };
        let players = playing(g, first, w.stop);
        if players.iter().all(|m| w.at.contains(m)) {
            go_on(g, first, w.stop, &players);
            out.push((w.stop, players));
        } else {
            g.exits.waiting.insert(s, w);
        }
    }
    out
}

/// The system of the tick: [`settle`] once a second, the bars every two.
pub fn tick(g: &mut Game, server: &Server) {
    if g.exits.waiting.is_empty() || !g.tick.is_multiple_of(PERIOD) {
        return;
    }
    for (stop, ids) in settle(g) {
        effects(g, server, stop, &ids);
    }
    if g.tick.is_multiple_of(BAR_PERIOD) {
        bars(g, server);
    }
}

/// The members of `id`'s party who play in his waiting stop and have not reached its exit.
fn missing(g: &Game, w: &Waiting) -> Vec<Id> {
    let Some(&first) = w.at.first() else {
        return Vec::new();
    };
    playing(g, first, w.stop)
        .into_iter()
        .filter(|m| !w.at.contains(m))
        .collect()
}

/// Each waiting party's bars: who is missing to those at the exit, one of those at the exit (in
/// turn) to the missing.
fn bars(g: &Game, server: &Server) {
    for w in g.exits.waiting.values() {
        let missing = missing(g, w);
        if missing.is_empty() || w.at.is_empty() {
            continue;
        }
        let names = g.run_names(&missing);
        for m in &w.at {
            if let Some(p) = player(server, *m) {
                host::bar_text(&p, g.lang(*m), WAITING_FOR, &[("players", &names)]);
            }
        }
        let turn = usize::try_from(g.tick / BAR_PERIOD).unwrap_or(0) % w.at.len();
        let name = g.name_of(w.at[turn]).unwrap_or_default();
        for m in &missing {
            if let Some(p) = player(server, *m) {
                host::bar_text(&p, g.lang(*m), AT_EXIT, &[("player", &name)]);
            }
        }
    }
}

/// His bar the moment he reached the exit first: who is missing.
pub fn waiting_bar(g: &Game, p: &Player, id: Id) {
    let Some(w) = g
        .parties
        .session_of(id)
        .and_then(|s| g.exits.waiting.get(&s))
    else {
        return;
    };
    let missing = missing(g, w);
    if !missing.is_empty() {
        let names = g.run_names(&missing);
        host::bar_text(p, g.lang(id), WAITING_FOR, &[("players", &names)]);
    }
}

// ------------------------------------------------------------------ for the windows and the rest

/// Whether `id` waits at his stop's exit for the rest of his party (the windows' "at the exit").
#[must_use]
pub fn waiting_at_exit(g: &Game, id: Id) -> bool {
    g.parties
        .session_of(id)
        .and_then(|s| g.exits.waiting.get(&s))
        .is_some_and(|w| w.at.contains(&id))
}

/// The stop `id`'s party plays in: his own when he plays in one, else the one of the first member
/// of his session alive in a stop (a dead member's death stop when none is). None outside the game.
#[must_use]
pub fn party_stop(g: &Game, id: Id) -> Option<Stop> {
    stop_of(g, id)
        .filter(|s| plays_in(g, id, *s))
        .or_else(|| super::runs::party_stop(g, id))
}

/// Whether `id` may travel by the level list or `/backrooms level…`: only a player who plays
/// alone; a party travels together, through its exits.
#[must_use]
pub fn may_travel(g: &Game, id: Id) -> bool {
    g.alone(id)
}

/// `id` lands in `stop`, his party's: the credit of the stops before it is his (a late member's
/// record is new, a returning member's may be shorter), so the stop and its way on are open to
/// him. Nothing he did not do is counted as done by him (no achievement, no record).
pub fn credit_to(g: &mut Game, id: Id, stop: Stop) {
    let (l0, l37, story) = match stop {
        Stop::Level(Level::L0) => (false, false, false),
        Stop::Section(Section::EchoMaze) | Stop::Level(Level::L37) => (true, false, false),
        Stop::Level(Level::L4) => (true, true, false),
        Stop::Level(Level::L188) => (true, true, true),
    };
    let p = g.progress(id);
    if (l0 && !p.l0_done) || (l37 && !p.l37_done) || (story && !p.story_completed) {
        let p = g.progress_mut(id);
        p.l0_done |= l0;
        p.l37_done |= l37;
        p.story_completed |= story;
        g.mark_players_dirty();
    }
}

/// The order of the stops on the path.
const fn rank(stop: Stop) -> u8 {
    match stop {
        Stop::Level(Level::L0) => 0,
        Stop::Section(Section::EchoMaze) => 1,
        Stop::Level(Level::L37) => 2,
        Stop::Level(Level::L4) => 3,
        Stop::Level(Level::L188) => 4,
    }
}

/// The one stop a party that resumes goes to (`/continue`): the furthest of its members' stops
/// that every one of them may enter (`may`), as a party starts; Level 0 when there is none.
#[must_use]
pub fn common_stop(stops: &[Stop], may: impl Fn(Stop) -> bool) -> Stop {
    let mut sorted = stops.to_vec();
    sorted.sort_by_key(|s| std::cmp::Reverse(rank(*s)));
    sorted
        .into_iter()
        .find(|s| may(*s))
        .unwrap_or(Stop::Level(Level::L0))
}

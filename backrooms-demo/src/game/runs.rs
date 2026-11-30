//! Runs at run time: a quit keeps the run he leaves alive, a join tells him he can go on with it,
//! and `/continue` takes it up with the same group (the pure rules are in `crate::runs`).
//!
//! **After a drop:** a member who leaves his party's game while it still runs (a lost
//! connection, a crash, a quit: the server cannot tell them apart) is written down
//! (`Game::dropped`, and the shared key `continue_group` = 1 for the lobby). He lands in the lobby
//! when he comes back; its `/continue` sends him here (two servers: with a return ticket; one
//! server: by its `continue` message), and his join puts him back with his party ([`back`]): dead
//! if he was dead (only the paid respawn), alive at once beside them at the very start, else a
//! spectator of his party who comes back alive at its next stop. If the game ended meanwhile he
//! reads so and starts a new game.
//!
//! **Only `/continue` goes back:** every other arrival is a new game, with no ticket
//! (a client without cookies, a cookie request that failed, a script that restarted at the join)
//! or with a group's: his drop record goes and he starts at Level 0's landing ([`comeback`]).

use strawberry_plugin_api::{Player, Server};

use strawberry_plugin_api::common::GameMode;
use strawberry_plugin_api::player_data::{self, Value};

use super::flow::{self, player};
use super::{Game, host};
use crate::data::Id;
use crate::geom::Level;
use crate::runs::{CONTINUE_GROUP, Continue, ReturnAs};
use crate::spectate::{Effect, Living, Stop};

/// He quits: alive in a stop, his run is kept; fallen (a death not paid for), it ends. A paid
/// respawn's invulnerability ends too.
pub fn quit(g: &mut Game, p: &Player, id: Id) {
    dropped(g, p, id);
    super::death::drop_invulnerability(g, p, id);
    if g.is_fallen(id) {
        super::death::quit(g, p, id);
    } else {
        g.keep_run(id);
        // The lobby's `/continue` (two servers) reads that he has a run to go on with.
        if g.has_seat(id) {
            let _ = player_data::set(p, CONTINUE_GROUP, &Value::Int(1));
        }
    }
}

/// The server stops (the plugin unloads): every player alive in a stop keeps his run.
pub fn keep_all(g: &mut Game) {
    let ids: Vec<Id> = g.online.keys().copied().collect();
    for id in ids {
        g.keep_run(id);
    }
}

/// After a join: a player with a kept run reads that `/continue` takes it up (and with whom);
/// with a lobby in this server, that he types it there next time. Nothing for one who
/// came in by the lobby's `/continue`: his run is taken up now.
pub fn join_hint(g: &Game, p: &Player, id: Id) {
    if g.continuing.contains(&id) {
        return;
    }
    let Some(run) = g.runs.of(id) else { return };
    if !g.runs.get(run).is_some_and(|r| r.seats.contains_key(&id)) {
        return;
    }
    let partners = g.runs.partners(id);
    let lang = g.lang(id);
    let lobby = g.continue_in_lobby();
    if partners.is_empty() {
        let key = if lobby {
            "backrooms.run.fresh_lobby"
        } else {
            "backrooms.run.fresh"
        };
        host::say(p, lang, key, &[]);
    } else {
        let key = if lobby {
            "backrooms.run.fresh_group_lobby"
        } else {
            "backrooms.run.fresh_group"
        };
        let names = g.run_names(&partners);
        host::say(p, lang, key, &[("players", &names)]);
    }
}

/// An authenticated lobby return takes up its kept run after the player is available.
pub(super) fn continue_arrived(g: &mut Game, server: &Server, p: &Player, id: Id) -> bool {
    if !g.continuing.remove(&id) {
        return false;
    }
    let lang = g.lang(id);
    if g.is_fallen(id) || g.spectators.is_spectating(id) || g.online.get(&id).is_none_or(|o| o.dead)
    {
        host::say(p, lang, "backrooms.run.not_now", &[]);
        return false;
    }
    match g.continue_check(id) {
        Continue::Nothing => host::say(p, lang, g.nothing_key(id), &[]),
        Continue::Missing(ids) => {
            let names = g.run_names(&ids);
            host::say(p, lang, "backrooms.run.missing", &[("players", &names)]);
        }
        Continue::Strangers { group } => {
            let names = g.run_names(&group);
            host::say(p, lang, "backrooms.run.strangers", &[("players", &names)]);
        }
        Continue::Rejoin { run, session } => {
            // In the session first: a refused join keeps his saved seat.
            if !g.parties.join_session(id, session) {
                host::say(p, lang, "backrooms.run.nothing", &[]);
                return false;
            }
            let seat = g.runs.take_seat(run, id);
            // The map on Tab he had opened comes back with his seat.
            g.tab_maps.resume(run, id);
            // The run he takes up is no new game.
            super::records::continued(g, id);
            g.continue_clear.insert(id, true);
            g.mark_runs_dirty();
            restart(g, server, id);
            let own = seat.map(|s| g.take_up(id, s));
            // Into his party's game as one back after a drop (alive at the very start, else a
            // spectator until the next stop); with nobody there, where he was.
            if party_stop(g, id).is_some() {
                back(g, server, id);
                return true;
            }
            let stop = own.unwrap_or(Stop::Level(Level::L0));
            go_to(g, server, p, id, stop);
            host::say(p, lang, "backrooms.run.rejoined", &[]);
            return true;
        }
        Continue::Resume(run) => {
            let Some(saved) = g.runs.get(run) else {
                return false;
            };
            let mut players = Vec::with_capacity(saved.members.len());
            let mut missing = Vec::new();
            for &m in &saved.members {
                if (m == id || g.continuing.contains(&m))
                    && !g.pending_joins.contains_key(&m)
                    && let Some(member) = player(server, m)
                {
                    players.push((m, member));
                } else {
                    missing.push(m);
                }
            }
            if !missing.is_empty() {
                let names = g.run_names(&missing);
                host::say(p, lang, "backrooms.run.missing", &[("players", &names)]);
                return false;
            }
            let Some(kept) = g.runs.take(run) else {
                return false;
            };
            g.mark_runs_dirty();
            let mut going = Vec::with_capacity(players.len());
            for (m, mp) in players {
                g.continuing.remove(&m);
                if m != id {
                    flow::finish_join(g, server, &mp, m);
                }
                super::records::continued(g, m);
                g.continue_clear.insert(m, true);
                restart(g, server, m);
                // His map on Tab comes back with his seat.
                g.tab_maps.resume(run, m);
                let stop = kept
                    .seats
                    .get(&m)
                    .map_or(Stop::Level(Level::L0), |s| g.take_up(m, *s));
                going.push((m, mp, stop));
            }
            // A party that resumes goes to one stop, the furthest of theirs every member
            // may enter (as a party starts), at its last checkpoint there.
            let stop = resume_stop(
                g,
                &going.iter().map(|(m, _, s)| (*m, *s)).collect::<Vec<_>>(),
            );
            for (m, mp, _) in going {
                go_to(g, server, &mp, m, stop);
                host::say(&mp, g.lang(m), "backrooms.run.continued", &[]);
            }
            return true;
        }
    }
    false
}

/// The one stop of a party that resumes, from each member's own (`members`, his flags
/// taken up already): the furthest of them that every member may enter.
pub(super) fn resume_stop(g: &Game, members: &[(Id, Stop)]) -> Stop {
    let stops: Vec<Stop> = members.iter().map(|(_, s)| *s).collect();
    super::one_stop::common_stop(&stops, |stop| {
        members.iter().all(|(m, _)| flow::may_enter(g, *m, stop))
    })
}

/// The run he plays now gives way: its run-time state and node clicks go.
fn restart(g: &mut Game, server: &Server, id: Id) {
    flow::cleanup_runtime(g, server, id);
    g.stories.remove(&id);
}

/// Into `stop` at his party's last checkpoint there, its start at the first (Level 0's
/// start when he may not enter it).
fn go_to(g: &mut Game, server: &Server, p: &Player, id: Id, stop: Stop) {
    let stop = if flow::may_enter(g, id, stop) {
        stop
    } else {
        Stop::Level(Level::L0)
    };
    match stop {
        Stop::Level(level) => {
            flow::unlock(g, p, id);
            if let Some(o) = g.online.get_mut(&id) {
                o.entering = Some(super::Entering::Checkpoint);
            }
            if !flow::teleport_to_level(g, p, id, level)
                && let Some(o) = g.online.get_mut(&id)
                && o.entering == Some(super::Entering::Checkpoint)
            {
                o.entering = None;
            }
        }
        Stop::Section(section) => flow::teleport_to_section(g, p, id, section),
    }
    flow::sync_visibility(g, server, id);
}

// ------------------------------------------------------------------ after a drop

/// Whether `session` still runs a game for a member coming back: another member of it is online
/// and in a stop of the path (alive or dead). For one who left dead, a member must be
/// alive in it (he only watches them); with the whole party dead there is no way back.
pub(super) fn runs_now(g: &Game, session: u64, id: Id) -> bool {
    let dead = g.is_fallen(id);
    g.parties.members_of(session).into_iter().any(|m| {
        m != id
            && !g.parties.is_away(m)
            && g.online
                .get(&m)
                .is_some_and(|o| o.area.stop().is_some() && (!dead || (!o.dead && !g.is_fallen(m))))
    })
}

/// He leaves (the leave handler, first): out of a party game that still runs, he is written down
/// with its session and his `continue_group` key is 1 for the lobby's `/continue`.
fn dropped(g: &mut Game, p: &Player, id: Id) {
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    let in_game = g.is_fallen(id) || g.area(id).stop().is_some();
    if !in_game || !runs_now(g, session, id) {
        return;
    }
    g.dropped.insert(id, session);
    g.continue_clear.remove(&id);
    // Saved by the server at the leave; without player data the lobby cannot ask, and his next
    // join here still takes him back.
    let _ = player_data::set(p, CONTINUE_GROUP, &Value::Int(1));
}

/// What his join does with the drop record he may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Comeback {
    /// Back with his party's running game; his seat in its session is taken again.
    Back,
    /// A new game: he did not come by the lobby's `/continue`, or a kept seat is taken up.
    Fresh,
    /// A new game: he came by `/continue`, and the game holds nothing to go back to.
    Nothing,
    /// A new game: he came by `/continue`, but his party's game ended meanwhile (he reads so).
    Ended,
}

/// His join and his drop record (`flow::joined_with`). He goes back to his party's game only when
/// `returning` (the lobby's `/continue`, and no group of another game) and it still runs, whose
/// seat he takes again; his key goes back to 0 either way. Without a drop record (a restart lost
/// it) his key, once read, says whether to tell him. An arrival that is no `/continue` ends the
/// record: his join is a new game.
pub(super) fn comeback(g: &mut Game, id: Id, returning: bool) -> Comeback {
    let Some(session) = g.dropped.remove(&id) else {
        g.continue_clear.insert(id, false);
        let nothing = returning && !g.continuing.contains(&id) && !g.has_seat(id);
        return if nothing {
            Comeback::Nothing
        } else {
            Comeback::Fresh
        };
    };
    g.continue_clear.insert(id, true);
    if !returning {
        return Comeback::Fresh;
    }
    if !runs_now(g, session, id) {
        return Comeback::Ended;
    }
    if !g.parties.rejoin(id) && !g.parties.join_session(id, session) {
        return Comeback::Ended;
    }
    g.away_area.remove(&id);
    Comeback::Back
}

/// His join (`flow::joined_with`): `true` when he comes back to his party's game ([`comeback`]);
/// a game that ended meanwhile, or a `/continue` with nothing to go back to, is said, and his join
/// is a fresh start.
pub fn joined_back(g: &mut Game, p: &Player, id: Id, returning: bool) -> bool {
    match comeback(g, id, returning) {
        Comeback::Back => true,
        Comeback::Fresh => false,
        Comeback::Nothing => {
            // The lobby sends every `/continue` on while it cannot read the player-data store, so
            // he reads here that there is nothing. A key that can be read and is still 1 says more
            // (his friends' game ended): `records::flush` tells that, and only one line is said.
            if !super::records::continue_still_set(p) {
                host::say(p, g.lang(id), "backrooms.run.nothing", &[]);
                g.continue_clear.insert(id, true);
            }
            false
        }
        Comeback::Ended => {
            host::say(p, g.lang(id), "backrooms.continue.ended", &[]);
            false
        }
    }
}

/// The stop his party plays now: the first online member of his session (ticket order) in a stop.
pub(super) fn party_stop(g: &Game, id: Id) -> Option<Stop> {
    // An alive member's stop; with none alive, a dead member's death stop, which follows the party,
    // never a dead or spectating member's old area.
    flow::alive_stop(g, id).or_else(|| {
        g.parties
            .ticket_order(id)
            .into_iter()
            .filter(|m| *m != id && g.online.contains_key(m))
            .find_map(|m| g.fallen.get(&m).map(|f| f.stop))
    })
}

/// He is with his party again, as [`crate::runs::back_as`] says.
pub fn back(g: &mut Game, server: &Server, id: Id) {
    let Some(p) = player(server, id) else { return };
    let lang = g.lang(id);
    let Some(stop) = party_stop(g, id) else {
        // They left in the meantime: a fresh start.
        host::say(&p, lang, "backrooms.continue.ended", &[]);
        g.parties.leave_session(id);
        g.spectators.forget(id);
        g.fallen.remove(&id);
        g.stories.remove(&id);
        g.fresh_start(id);
        flow::lands_anew(g, id);
        return;
    };
    flow::refresh_entity(g, server, &p, id);
    let at = p.get_position();
    let living: Vec<Living> = g
        .living_ids(id, stop)
        .into_iter()
        .filter(|(m, _)| *m != id)
        .map(|(m, online)| Living {
            id: m,
            online,
            pos: player(server, m)
                .filter(|_| online)
                .map_or(at, |mp| mp.get_position()),
        })
        .collect();
    match crate::runs::back_as(g.is_fallen(id), stop, g.l0_events(id), !living.is_empty()) {
        ReturnAs::Dead => {
            // Dead where his party is: a spectator of them, with only the paid respawn.
            g.spectators.forget(id);
            let spot = flow::checkpoint(g, id, stop);
            if let Some(f) = g.fallen.get_mut(&id) {
                f.stop = stop;
                f.spot = spot;
                f.watching = false;
                f.shown = None;
                f.generation = None;
            }
            host::say(&p, lang, "backrooms.continue.back_dead", &[]);
            super::death::arrived(g, server, id);
            super::death::spectate(g, server, &p, id);
        }
        ReturnAs::Alive => {
            go_to(g, server, &p, id, stop);
            if let Some(spot) = beside_party(g, server, id, stop) {
                flow::teleport(g, &p, spot);
                flow::fake_arrived(g, id, (spot.x, spot.y, spot.z));
            }
            host::say(&p, lang, "backrooms.continue.back_alive", &[]);
        }
        ReturnAs::WaitUntilNextStage => {
            if g.spectators.wait(id, stop, at, &living) {
                flow::cleanup_runtime(g, server, id);
                p.set_gamemode(GameMode::Spectator);
                g.set_area(id, flow::stop_area(stop));
                if let Some(target) = g.spectators.get(id).and_then(|w| w.target) {
                    flow::apply_spectating(
                        g,
                        server,
                        Effect::Watch {
                            spectator: id,
                            target,
                        },
                    );
                }
                host::say(&p, lang, "backrooms.continue.back_watch", &[]);
            } else {
                // Nobody alive to watch there: alive with them at once.
                go_to(g, server, &p, id, stop);
                host::say(&p, lang, "backrooms.continue.back_alive", &[]);
            }
        }
    }
    flow::sync_visibility(g, server, id);
}

/// A safe block beside the first alive, online member of his party in `stop`.
fn beside_party(g: &Game, server: &Server, id: Id, stop: Stop) -> Option<crate::geom::Spot> {
    g.living_ids(id, stop)
        .into_iter()
        .filter(|(m, online)| *m != id && *online)
        .find_map(|(m, _)| super::death::beside_member(g, server, stop, m))
}

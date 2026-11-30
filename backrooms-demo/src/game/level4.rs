//! Level 4's run-time side: the exit that leaves, the window's blinds, the
//! camp's notes and cases. The rules are pure in `crate::level4`; this module makes the host calls.
//!
//! - **The exit**: each party's lit sign and, once it opened, its open door are fake blocks of the
//!   party's view of Level 4. Four times a second, for each party with a living member in Level 4,
//!   the lit sign (one sign, never four) is looked for from each living member's eyes until one
//!   sees it: two host calls a member (his yaw and pitch), and a walk through the built template
//!   (no host call) for at most ten points of the sign. Nothing runs for a party whose door is
//!   open.
//! - **The blinds**: a cord's click shows the window as blinds to the party (fake blocks) for
//!   25 s; four times a second their end is looked at, and in their last 3 s the members in the
//!   hall hear them rattle. Every two seconds, a member in the hall with the blinds up
//!   loses a point of his mind (his food bar): one host call to read it and one to write it.
//! - **The camp**: a click on a note opens its sheet (`notebook::show_note`), a click on
//!   a case gives its juice and its keepsake.
//!
//! Nothing of this is saved: a restart or a reload ends every party's run in Level 4 (their
//! `/continue` brings them back to the level's start, and a sign lights again).

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::common::GameMode;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Server};

use super::host;
use super::pack_sounds::Ears;
use super::{Area, Game, flow};
use crate::data::Id;
use crate::fake_blocks::{Pos, State};
use crate::geom::{L4_EXITS, Level, Spot};
use crate::level4::{
    self, CASE_CLAIM, ExitRun, HALL_DRAIN_TICKS, LOOK_TICKS, Look, SWEEP_TICKS, cord_at, in_hall,
    look_vector, near_door, sees_sign,
};
use crate::spectate::Stop;

/// The eyes over the feet of a player standing.
const EYE: f64 = 1.62;
/// The rattle is heard every half second.
const RATTLE_EVERY: u64 = 10;

/// One game tick: work only on its own ticks, and only for parties in Level 4.
pub fn tick(g: &mut Game, server: &Server) {
    let now = g.tick;
    if now.is_multiple_of(LOOK_TICKS) {
        let here = living_here(g);
        look_tick(g, server, &here);
        blinds_tick(g, server, &here);
        if now.is_multiple_of(HALL_DRAIN_TICKS) {
            hall_tick(g, server, &here);
        }
        if now.is_multiple_of(SWEEP_TICKS) {
            // A party none of whose members is in Level 4 any more: its run there is over.
            let in_l4: HashSet<u64> = g
                .online
                .iter()
                .filter(|(_, o)| o.area == Area::Level(Level::L4))
                .filter_map(|(id, _)| g.parties.session_of(*id))
                .collect();
            g.l4.retain(|s| in_l4.contains(&s));
        }
    }
}

/// The living members in Level 4 (online, not dead, not watching), with their party and feet.
fn living_here(g: &Game) -> Vec<(Id, u64, (f64, f64, f64))> {
    g.online
        .iter()
        .filter(|(id, o)| {
            o.area == Area::Level(Level::L4)
                && !o.dead
                && !g.spectators.is_spectating(**id)
                && !g.fallen.contains_key(*id)
        })
        .filter_map(|(id, o)| g.parties.session_of(*id).map(|s| (*id, s, o.pos)))
        .collect()
}

/// The party's run in Level 4 begins, if it has not: a new order of the signs, the first lit.
/// `true` when it began now.
pub fn begin(g: &mut Game, session: u64) -> bool {
    if g.l4.exit(session).is_some() {
        return false;
    }
    let order = level4::order(&mut |n| g.random(n));
    let now = g.tick;
    g.l4.begin(session, ExitRun::new(order, now))
}

/// The party's whole view of Level 4: its lit sign, its open door, its blinds.
#[must_use]
pub fn view(g: &Game, session: u64) -> Vec<(Pos, Option<State>)> {
    let mut out = Vec::new();
    if let Some(run) = g.l4.exit(session) {
        out.extend(level4::exit_view(run.lit(), run.open()));
    }
    out.extend(level4::blinds_view(g.l4.blinds_down(session, g.tick)));
    out.into_iter()
        .map(|(p, b)| (p, b.map(|b| g.states[usize::from(b)])))
        .collect()
}

/// The party's exit as it sees it now (the four signs and doors).
fn exit_changes(g: &Game, run: &ExitRun) -> Vec<(Pos, Option<State>)> {
    level4::exit_view(run.lit(), run.open())
        .into_iter()
        .map(|(p, b)| (p, b.map(|b| g.states[usize::from(b)])))
        .collect()
}

/// Whether `id`'s party opened its exit in this run.
#[must_use]
pub fn exit_open(g: &Game, id: Id) -> bool {
    g.parties.session_of(id).is_some_and(|s| g.l4.opened(s))
}

/// Where a move to `to` takes him: through his party's open door, into the dark lobby, he is at
/// the stair's foot, facing the way he faced.
#[must_use]
pub fn through_the_door(
    g: &Game,
    id: Id,
    to: (f64, f64, f64),
    (yaw, pitch): (f32, f32),
) -> Option<Spot> {
    let session = g.parties.session_of(id)?;
    let run = g.l4.exit(session).filter(|r| r.open())?;
    level4::steps_in(&L4_EXITS[run.lit()], to).then(|| level4::stair_foot(yaw, pitch))
}

/// Four times a second, for each party with a living member here: is its lit sign in sight, is
/// its door reached.
fn look_tick(g: &mut Game, server: &Server, here: &[(Id, u64, (f64, f64, f64))]) {
    let now = g.tick;
    let mut parties: HashMap<u64, Vec<(Id, (f64, f64, f64))>> = HashMap::new();
    for &(id, session, pos) in here {
        parties.entry(session).or_default().push((id, pos));
    }
    let template = g.template.clone();
    let block = |x, y, z| template.block_at(x, y, z);
    for (session, members) in parties {
        // The signs have no power until the party sets the panel.
        if g.survey.office_powered(session) && begin(g, session) {
            // A party here with no run (none of its members came in through an arrival): its
            // whole view.
            let changes = view(g, session);
            g.fake_change((session, Stop::Level(Level::L4)), &changes);
        }
        let Some(run) = g.l4.exit(session).copied() else {
            continue;
        };
        if run.open() {
            continue;
        }
        let exit = &L4_EXITS[run.lit()];
        let reached = members.iter().any(|(_, pos)| near_door(exit, *pos));
        let seen = members.iter().any(|(m, pos)| {
            flow::player(server, *m).is_some_and(|p| {
                let eye = (pos.0, pos.1 + EYE, pos.2);
                sees_sign(&block, eye, look_vector(p.get_yaw(), p.get_pitch()), exit)
            })
        });
        let Some(look) = g.l4.exit_mut(session).map(|r| r.look(now, seen, reached)) else {
            continue;
        };
        if look == Look::Same {
            continue;
        }
        let Some(run) = g.l4.exit(session).copied() else {
            continue;
        };
        let changes = exit_changes(g, &run);
        g.fake_change((session, Stop::Level(Level::L4)), &changes);
        if let Look::Opened(i) = look {
            let (x, z) = L4_EXITS[i].door[0];
            let (wx, wy, wz) = crate::geom::l4_world((x, crate::geom::FLOOR_Y + 1, z));
            let at = (
                f64::from(wx) + 0.5,
                f64::from(wy) + 1.0,
                f64::from(wz) + 0.5,
            );
            for (m, _) in &members {
                if let Some(p) = flow::player(server, *m) {
                    host::sound_at_pos(&p, at, Sound::BlockIronDoorOpen, 1.0, 0.8);
                }
            }
        }
    }
}

/// The blinds' end and their rattle in the last 3 s, for the members in the hall.
fn blinds_tick(g: &mut Game, server: &Server, here: &[(Id, u64, (f64, f64, f64))]) {
    let now = g.tick;
    for session in g.l4.blinds_up(now) {
        let changes = view_of_blinds(g, false);
        g.fake_change((session, Stop::Level(Level::L4)), &changes);
        for &(id, s, pos) in here {
            if s == session
                && in_hall(pos)
                && let Some(p) = flow::player(server, id)
            {
                host::sound_at(&p, Sound::BlockBambooWoodTrapdoorOpen, 0.9, 0.7);
            }
        }
    }
    if !now.is_multiple_of(RATTLE_EVERY) {
        return;
    }
    for &(id, session, pos) in here {
        if in_hall(pos)
            && g.l4.rattling(session, now)
            && let Some(p) = flow::player(server, id)
        {
            host::sound_at(&p, Sound::BlockBambooWoodTrapdoorClose, 0.5, 1.6);
        }
    }
}

fn view_of_blinds(g: &Game, down: bool) -> Vec<(Pos, Option<State>)> {
    level4::blinds_view(down)
        .into_iter()
        .map(|(p, b)| (p, b.map(|b| g.states[usize::from(b)])))
        .collect()
}

/// Every two seconds (`HALL_DRAIN_TICKS`): a member in the hall whose party's blinds are up loses a point of his
/// mind. Nothing is kept per player: every member falls on the same ticks.
fn hall_tick(g: &mut Game, server: &Server, here: &[(Id, u64, (f64, f64, f64))]) {
    let now = g.tick;
    for &(id, session, pos) in here {
        if !in_hall(pos) || g.l4.blinds_down(session, now) {
            continue;
        }
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if matches!(p.get_gamemode(), GameMode::Creative | GameMode::Spectator) {
            continue;
        }
        let food = p.get_food_level();
        let after = level4::mind_after(food, true, false);
        if after != food {
            p.set_food_level(after);
            if p.get_saturation() > f32::from(after) {
                p.set_saturation(f32::from(after));
            }
        }
    }
}

/// A right click on one of Level 4's things: a case, a cord, a door (a note is the notebook's).
/// `true` when it was one (the click is the game's).
pub fn interact(g: &mut Game, server: &Server, p: &Player, id: Id, pos: Pos) -> bool {
    if g.area(id) != Area::Level(Level::L4) {
        return false;
    }
    let lang = g.lang(id);
    if let Some(i) = level4::case_at(pos) {
        open_case(g, p, id, i);
        return true;
    }
    if cord_at(pos) {
        pull_cord(g, server, p, id, pos);
        return true;
    }
    let door = level4::exit_door_at(pos);
    if door.is_some() || level4::locked_door_at(pos) {
        let open = door.is_some_and(|i| {
            g.parties
                .session_of(id)
                .and_then(|s| g.l4.exit(s))
                .is_some_and(|r| r.open() && r.lit() == i)
        });
        if !open {
            host::bar_text(p, lang, "backrooms.l4.locked", &[]);
            host::sound_at(p, Sound::BlockIronTrapdoorClose, 0.4, 0.6);
        }
        return true;
    }
    false
}

/// A case of the camp: its juice and its keepsake, once per player and run; both need room.
fn open_case(g: &mut Game, p: &Player, id: Id, case: usize) {
    let lang = g.lang(id);
    let claim = CASE_CLAIM + case;
    if g.juice.taken(id, claim) {
        host::bar_text(p, lang, "backrooms.l4.case_empty", &[]);
        return;
    }
    let free = host::main_items(p).iter().filter(|s| s.is_none()).count();
    if free < 2 {
        host::say(p, lang, "backrooms.l4.case_no_space", &[]);
        return;
    }
    super::survival::give_juice(g, p, id, claim);
    flow::add_flavour(p, flow::keepsake(case, lang));
    host::bar_text(p, lang, "backrooms.l4.case_found", &[]);
}

/// A cord: the blinds come down for his party for 25 s (again from now if they were down); his
/// party in the level hears them.
fn pull_cord(g: &mut Game, server: &Server, p: &Player, id: Id, (x, y, z): Pos) {
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    if g.l4.pull(session, g.tick) {
        let changes = view_of_blinds(g, true);
        g.fake_change((session, Stop::Level(Level::L4)), &changes);
    }
    let at = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
    host::sound_at_pos(p, at, Sound::BlockChainStep, 1.0, 1.0);
    // The blinds of the pack come down.
    for member in flow::group_here(g, server, id) {
        let ears = Ears::of(g, &member, host::id_of(member.get_id()));
        ears.blinds(&member, 0.9, 0.8);
    }
    host::bar_text(p, g.lang(id), "backrooms.l4.blinds_down", &[]);
}

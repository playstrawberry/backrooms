//! Level 188's doors and the cases in the rooms behind them, at run time. The
//! map says where every door stands and what is behind it (`level188::doors`); this module makes
//! the host calls.
//!
//! - **The world has no door.** Every doorway of the city is open in the world, with a room
//!   behind it. Each party sees every door shut by fake blocks of its view, from its first step
//!   into the city: four blocks a door, which the kit queues nearest first and only in the chunks
//!   a client holds. The safe direction is "shut", as for Level 37's grates.
//! - **A right click on a shut door** opens it for his party, for good: its four blocks go back
//!   to the world's (one change of the view), and the door is heard by each member in the city
//!   (one call each). Nothing else is sent and nothing in the world changes.
//! - **A right click on a case in a room** gives one juice, once per case per player and run, as
//!   the survey's three cases do (`juice::ROOM_CLAIM`).
//!
//! Nothing of this is saved: a restart or a reload shuts every party's doors again, as its
//! windows begin again.

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Server};

use super::{Area, Game, flow, host};
use crate::build::level188;
use crate::data::Id;
use crate::fake_blocks::{Pos, State};
use crate::geom::Level;
use crate::juice;
use crate::spectate::Stop;

/// A party's doors are looked after four times a second.
const STEP_TICKS: u64 = 5;
/// The parties whose session ended are forgotten once a second.
const FORGET_TICKS: u64 = 20;

/// The doors each party opened, by their number in `level188::doors`.
#[derive(Debug, Default)]
pub struct Doors {
    opened: HashMap<u64, HashSet<u16>>,
}

impl Doors {
    /// Whether `session` opened this door.
    #[must_use]
    pub fn is_open(&self, session: u64, door: usize) -> bool {
        u16::try_from(door)
            .is_ok_and(|d| self.opened.get(&session).is_some_and(|o| o.contains(&d)))
    }
}

/// The doors a party sees shut: every door of the city but those it opened, four blocks each
/// (palette indices).
#[must_use]
pub fn shut_view(opened: &HashSet<u16>) -> Vec<(Pos, Option<u8>)> {
    level188::doors()
        .iter()
        .enumerate()
        .filter(|(i, _)| !u16::try_from(*i).is_ok_and(|i| opened.contains(&i)))
        .flat_map(|(_, d)| d.blocks())
        .map(|(pos, b)| (pos, Some(b)))
        .collect()
}

/// A door opened: its four blocks are the world's again, the open doorway.
#[must_use]
pub fn open_view(door: usize) -> Vec<(Pos, Option<u8>)> {
    level188::doors()
        .get(door)
        .map(|d| d.blocks().into_iter().map(|(pos, _)| (pos, None)).collect())
        .unwrap_or_default()
}

/// Where a door is heard from: the middle of its two leaves.
#[must_use]
pub fn heard_at(door: &level188::Door) -> (f64, f64, f64) {
    let [(x1, y, z1), (x2, _, z2)] = door.leaves;
    (
        f64::from(x1 + x2) / 2.0 + 0.5,
        f64::from(y) + 1.0,
        f64::from(z1 + z2) / 2.0 + 0.5,
    )
}

fn change(g: &mut Game, session: u64, view: Vec<(Pos, Option<u8>)>) {
    let changes: Vec<(Pos, Option<State>)> = view
        .into_iter()
        .map(|(p, b)| (p, b.map(|b| g.states[usize::from(b)])))
        .collect();
    g.fake_change((session, Stop::Level(Level::L188)), &changes);
}

/// The party's doors begin, if they have not: every door shut. `true` when they began now.
pub fn begin(g: &mut Game, session: u64) -> bool {
    if g.city.doors.opened.contains_key(&session) {
        return false;
    }
    g.city.doors.opened.insert(session, HashSet::new());
    change(g, session, shut_view(&HashSet::new()));
    true
}

/// Every party with a member in the city sees its doors; the parties that ended are forgotten.
pub fn tick(g: &mut Game) {
    if !g.tick.is_multiple_of(STEP_TICKS) {
        return;
    }
    let mut sessions: Vec<u64> = g
        .online
        .iter()
        .filter(|(_, o)| o.area == Area::Level(Level::L188))
        .filter_map(|(id, _)| g.parties.session_of(*id))
        .collect();
    sessions.sort_unstable();
    sessions.dedup();
    for session in sessions {
        begin(g, session);
    }
    if g.tick.is_multiple_of(FORGET_TICKS) {
        let parties = &g.parties;
        g.city.doors.opened.retain(|s, _| parties.has_session(*s));
    }
}

/// A right click on a block of the city: a shut door opens for his party; a case in a room gives
/// its juice. `false`: neither, or he is not in the city.
pub fn clicked(g: &mut Game, server: &Server, p: &Player, id: Id, pos: Pos) -> bool {
    if !g.in_level(id, Level::L188) {
        return false;
    }
    let (x, y, z) = pos;
    if let Some(door) = level188::door_at(x, y, z) {
        let (Some(session), Ok(number)) = (g.parties.session_of(id), u16::try_from(door)) else {
            return true;
        };
        begin(g, session);
        // A second click on a door his party opened: his client still drew it. Nothing to do.
        if !g
            .city
            .doors
            .opened
            .entry(session)
            .or_default()
            .insert(number)
        {
            return true;
        }
        change(g, session, open_view(door));
        let at = heard_at(&level188::doors()[door]);
        for member in flow::group_here(g, server, id) {
            host::sound_at_pos(&member, at, Sound::BlockIronDoorOpen, 0.9, 0.7);
        }
        return true;
    }
    if let Some(door) = level188::case_at(x, y, z) {
        if !super::survival::give_juice(g, p, id, juice::ROOM_CLAIM + door) {
            host::bar_text(p, g.lang(id), "backrooms.l188.case_empty", &[]);
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A party sees every door of the city shut until it opens it. A door is four
    /// blocks of its view; an opened one is the world's open doorway again, and only that one.
    #[test]
    fn a_party_sees_every_door_shut_until_it_opens_it() {
        let doors = level188::doors();
        let all = shut_view(&HashSet::new());
        assert_eq!(all.len(), 4 * doors.len());
        let places: HashSet<Pos> = all.iter().map(|(p, _)| *p).collect();
        assert_eq!(places.len(), all.len(), "no block twice");
        for (pos, b) in &all {
            let b = b.expect("a shut door's block");
            assert!(
                crate::palette::iron_door_through(b).is_some(),
                "{pos:?} is shown as a door"
            );
            assert_eq!(level188::door_at(pos.0, pos.1, pos.2).map(|_| ()), Some(()));
        }
        let open = 7.min(doors.len() - 1);
        let opened = HashSet::from([u16::try_from(open).unwrap()]);
        let left = shut_view(&opened);
        assert_eq!(left.len(), all.len() - 4);
        let gone = open_view(open);
        assert_eq!(gone.len(), 4);
        for (pos, b) in &gone {
            assert_eq!(*b, None, "back to the world's");
            assert!(!left.iter().any(|(p, _)| p == pos));
            assert_eq!(level188::door_at(pos.0, pos.1, pos.2), Some(open));
        }
        assert!(open_view(doors.len()).is_empty(), "no such door");
        let mut d = Doors::default();
        d.opened.insert(3, opened);
        assert!(d.is_open(3, open) && !d.is_open(3, open + 1) && !d.is_open(4, open));
    }

    /// The door is heard from between its leaves, at a player's head.
    #[test]
    fn a_door_is_heard_from_its_middle() {
        for d in level188::doors().iter().take(40) {
            let (x, y, z) = heard_at(d);
            let [a, b] = d.leaves;
            assert!((x - 0.5 - f64::from(a.0)).abs() <= 0.5 && (x - 0.5 - f64::from(b.0)).abs() <= 0.5);
            assert!((z - 0.5 - f64::from(a.2)).abs() <= 0.5 && (z - 0.5 - f64::from(b.2)).abs() <= 0.5);
            assert!((y - f64::from(a.1) - 1.0).abs() < 1e-9);
        }
    }

    /// The world never changes and a door costs one change of the view: this module sets no block
    /// and keeps nothing on disk; the click is taken before the city's other clicks.
    #[test]
    fn a_door_is_packets_only_and_its_click_is_the_citys_first() {
        let me = include_str!("city_doors.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        for word in ["set_block", "place_block", "save(", "persist"] {
            assert!(!code.contains(word), "{word}");
        }
        assert_eq!(code.matches("g.fake_change(").count(), 1, "one way to the view");
        let events = include_str!("events.rs");
        let doors = events.find("city_doors::clicked").expect("the doors' click");
        let cases = events.find("super::city::clicked").expect("the survey's cases");
        assert!(doors < cases);
        let city = include_str!("city.rs");
        assert!(city.contains("super::city_doors::tick(g)"));
    }
}

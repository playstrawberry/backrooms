//! Tests only: declared under #[cfg(test)] in game/mod.rs.
//! One stop for the whole party. Every exit of the path waits for each member who plays
//! in its stop (alive, in the game, not away); the dead and the away are not waited for; late and
//! returning members land in the party's stop at its last checkpoint; Continue takes a party to
//! one stop; travel is for one who plays alone.

use std::sync::Arc;

use super::flow::{self, Pit};
use super::one_stop::{self, Gate};
use super::{Area, Game, Job, Online};
use crate::build::Template;
use crate::build::level188;
use crate::data::{Id, Store};
use crate::geom::{self, Level, Section, Spot};
use crate::lang::Lang;
use crate::spectate::Stop;

const L0: Stop = Stop::Level(Level::L0);
const DARK: Stop = Stop::Section(Section::EchoMaze);
const L37: Stop = Stop::Level(Level::L37);
const L4: Stop = Stop::Level(Level::L4);
const CITY: Stop = Stop::Level(Level::L188);

fn game() -> Game {
    let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
    Game::new(
        Arc::new(Template::build()),
        states,
        "minecraft:overworld".into(),
        Store::default(),
        "data/x".into(),
    )
}

/// `ids` online in `area` at `pos`, one session (a lobby group), with the flags of `stop`.
fn party(g: &mut Game, ids: &[Id], area: Area, pos: (f64, f64, f64)) {
    for id in ids {
        let mut o = Online::new(
            format!("P{id}"),
            Lang::En,
            i32::try_from(*id).unwrap(),
            area,
        );
        o.pos = pos;
        g.online.insert(*id, o);
        g.store.entry(*id).name = format!("P{id}");
        g.store.entry(*id).unlocked = true;
        g.parties
            .start_group(*id, 0x7600 + u128::from(ids[0]), ids, 0);
        if let Some(stop) = area.stop() {
            one_stop::credit_to(g, *id, stop);
        }
    }
}

fn at(g: &mut Game, id: Id, pos: (f64, f64, f64)) {
    g.online.get_mut(&id).unwrap().pos = pos;
}

/// The jobs due over the next `ticks` ticks.
fn jobs(g: &mut Game, ticks: u64) -> Vec<Job> {
    let mut out = Vec::new();
    for _ in 0..ticks {
        g.tick += 1;
        out.extend(g.due());
    }
    out
}

fn to_section(jobs: &[Job]) -> Vec<Id> {
    let mut out: Vec<Id> = jobs
        .iter()
        .filter_map(|j| match j {
            Job::ToSection {
                id,
                section: Section::EchoMaze,
            } => Some(*id),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out
}

fn to_level(jobs: &[Job], level: Level) -> Vec<Id> {
    let mut out: Vec<Id> = jobs
        .iter()
        .filter_map(|j| match j {
            Job::ToLevel { id, level: l } if *l == level => Some(*id),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out
}

/// In the hole's tunnel (Level 0's exit).
const HOLE: (f64, f64, f64) = (170.5, 68.0, 24.5);
/// Far from it, in Level 0.
const ROOM: (f64, f64, f64) = (40.5, 65.0, 41.5);

fn pit_room() -> (f64, f64, f64) {
    let (px, pz) = crate::echo_maze::PITS[4];
    (
        f64::from(px) + 0.5,
        f64::from(geom::FLOOR_Y) - 0.5,
        f64::from(pz) + 0.5,
    )
}

fn basin() -> (f64, f64, f64) {
    let [x1, z1, ..] = geom::L37_BASIN;
    (f64::from(256 + x1) + 2.5, 65.0, f64::from(z1) + 2.5)
}

/// At the line on the skywalk, on Level 4's side.
fn line() -> (f64, f64, f64) {
    (
        f64::from(level188::BORDER_X) - 0.5,
        f64::from(level188::SKYWALK_FLOOR_Y + 1),
        f64::from(level188::SKYWALK_Z) + 0.5,
    )
}

/// On the circle.
fn circle() -> (f64, f64, f64) {
    (
        f64::from(level188::CIRCLE.0 + level188::X0) + 0.5,
        f64::from(level188::STREET_Y) + 1.0,
        f64::from(level188::CIRCLE.1 + level188::Z0) + 0.5,
    )
}

/// The places stand where the exits are.
#[test]
fn the_exits_are_where_the_map_has_them() {
    assert!(one_stop::at_exit(L0, HOLE));
    assert!(!one_stop::at_exit(L0, ROOM));
    assert!(one_stop::at_exit(DARK, pit_room()));
    assert!(!one_stop::at_exit(DARK, crate::echo_maze::ENTRY));
    assert!(one_stop::at_exit(L37, basin()));
    assert!(one_stop::at_exit(L4, line()));
    assert!(!one_stop::at_exit(L4, (600.5, 70.0, 60.5)));
    assert!(one_stop::at_exit(CITY, circle()));
    let (x, y, z) = circle();
    assert!(!one_stop::at_exit(CITY, (x + 30.0, y, z)));
    assert_eq!(
        Area::at(line().0, line().1, line().2),
        Area::Level(Level::L4)
    );
}

/// Alone, the hole takes him at once, as before.
#[test]
fn alone_the_exit_takes_him_at_once() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L0), HOLE);
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Go(vec![1]));
    assert_eq!(to_section(&jobs(&mut g, 2)), vec![1]);
    assert!(!one_stop::waiting_at_exit(&g, 1));
}

/// Two members: the first at the hole waits in its tunnel, still in Level 0, and nobody is moved;
/// the second's arrival takes both on at once.
#[test]
fn two_members_leave_level_0_together_through_the_hole() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0), ROOM);
    at(&mut g, 1, HOLE);
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Wait { new: true });
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Wait { new: false });
    assert!(one_stop::waiting_at_exit(&g, 1));
    assert!(!one_stop::waiting_at_exit(&g, 2));
    assert!(to_section(&jobs(&mut g, 5)).is_empty(), "nobody goes alone");
    assert_eq!(one_stop::party_stop(&g, 1), Some(L0));
    at(&mut g, 2, HOLE);
    assert_eq!(one_stop::reach(&mut g, 2, L0), Gate::Go(vec![1, 2]));
    assert_eq!(to_section(&jobs(&mut g, 2)), vec![1, 2], "both at once");
    assert!(!one_stop::waiting_at_exit(&g, 1));
}

/// Three members at the Dark's pits: the first two wait on the rim (put back out of the pit), the
/// third's drop takes all three into Level 37, falling in.
#[test]
fn three_members_drop_into_level_37_only_with_the_third() {
    let mut g = game();
    party(
        &mut g,
        &[1, 2, 3],
        Area::Section(Section::EchoMaze),
        crate::echo_maze::ENTRY,
    );
    let (x, y, z) = pit_room();
    for id in [1, 2] {
        match flow::maze_moved(&mut g, id, x, y, z) {
            Pit::Waits { rim, new } => {
                assert!(new);
                assert!(one_stop::at_exit(DARK, rim), "the rim is in the pit room");
                assert!(!crate::echo_maze::in_pit(rim.0, rim.1, rim.2));
                at(&mut g, id, rim);
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(to_level(&jobs(&mut g, 10), Level::L37).is_empty());
    assert_eq!(flow::maze_moved(&mut g, 3, x, y, z), Pit::Goes);
    for id in [1, 2, 3] {
        assert_eq!(g.online[&id].entering, Some(super::Entering::FallIn));
        assert!(g.online[&id].teleport_pending);
    }
    assert_eq!(
        to_level(&jobs(&mut g, flow::PIT_FALL_TICKS), Level::L37),
        vec![1, 2, 3]
    );
}

/// A dead member is not waited for: at the basin, the two living members go on together; the
/// dead one watches and follows.
#[test]
fn a_dead_member_is_not_waited_for_at_the_basin() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L37), basin());
    g.fall(3, L37, Spot::at(0.0, 65.0, 0.0));
    assert_eq!(one_stop::playing(&g, 1, L37), vec![1, 2]);
    assert_eq!(one_stop::reach(&mut g, 1, L37), Gate::Wait { new: true });
    assert_eq!(one_stop::reach(&mut g, 2, L37), Gate::Go(vec![1, 2]));
    assert!(g.online[&1].transition_ready_at > g.tick, "once");
    assert_eq!(
        to_level(&jobs(&mut g, flow::BASIN_DARK_TICKS), Level::L4),
        vec![1, 2],
        "after the dark, both"
    );
}

/// A member away (he quit, his seat kept) is not waited for at the line on the skywalk; once the
/// others are there the party's stop is the city.
#[test]
fn an_away_member_is_not_waited_for_at_the_line() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L4), line());
    for id in [1, 2, 3] {
        g.store.entry(id).story_completed = true;
    }
    g.online.remove(&3);
    g.parties.on_quit(3, 10, &|_| false);
    assert!(g.parties.is_away(3));
    assert_eq!(one_stop::reach(&mut g, 1, L4), Gate::Wait { new: true });
    let session = g.parties.session_of(1).unwrap();
    assert!(g.city.party(session).is_none(), "1 is held at the line");
    assert_eq!(one_stop::party_stop(&g, 2), Some(L4));
    assert_eq!(one_stop::reach(&mut g, 2, L4), Gate::Go(vec![1, 2]));
    assert!(g.city.party(session).is_some());
    assert_eq!(
        one_stop::party_stop(&g, 1),
        Some(CITY),
        "they walk on into the city"
    );
}

/// A missing member who dies while the others wait: the second's look lets the party go on.
#[test]
fn the_others_go_on_when_the_missing_member_dies() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L0), HOLE);
    at(&mut g, 3, ROOM);
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Wait { new: true });
    assert_eq!(one_stop::reach(&mut g, 2, L0), Gate::Wait { new: true });
    assert!(one_stop::settle(&mut g).is_empty(), "3 lives: they wait");
    g.fall(3, L0, Spot::at(0.0, 65.0, 0.0));
    assert_eq!(one_stop::settle(&mut g), vec![(L0, vec![1, 2])]);
    assert_eq!(to_section(&jobs(&mut g, 2)), vec![1, 2]);
    assert!(one_stop::settle(&mut g).is_empty(), "once");
}

/// A waiting member who walks away from the exit (to help) waits no more; he comes back and the
/// last arrival takes them on.
#[test]
fn a_member_who_steps_away_waits_again_when_he_comes_back() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0), ROOM);
    at(&mut g, 1, HOLE);
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Wait { new: true });
    at(&mut g, 1, ROOM);
    assert!(one_stop::settle(&mut g).is_empty());
    assert!(!one_stop::waiting_at_exit(&g, 1), "he stepped away");
    at(&mut g, 2, HOLE);
    assert_eq!(one_stop::reach(&mut g, 2, L0), Gate::Wait { new: true });
    assert!(to_section(&jobs(&mut g, 3)).is_empty(), "1 is missing now");
    at(&mut g, 1, HOLE);
    assert_eq!(one_stop::reach(&mut g, 1, L0), Gate::Go(vec![1, 2]));
}

/// The circle gives way only under the whole party: the first who stands on it waits, it holds.
#[test]
fn the_circle_gives_way_only_under_the_whole_party() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L188), circle());
    let session = g.parties.session_of(1).unwrap();
    assert_eq!(one_stop::reach(&mut g, 1, CITY), Gate::Wait { new: true });
    assert!(!g.city_end.is_open(session));
    assert_eq!(one_stop::reach(&mut g, 2, CITY), Gate::Go(vec![1, 2]));
    assert!(g.city_end.is_open(session));
}

/// An explicit return can reuse the party's earned credit and checkpoint.
#[test]
fn a_party_return_can_reuse_the_partys_checkpoint() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L4), ROOM);
    g.story(2).reach_checkpoint(L4, 1);
    // 3 returns to an active run with no progress of his own.
    g.online.get_mut(&3).unwrap().area = Area::Office;
    g.fresh_start(3);
    assert!(!flow::may_enter(&g, 3, L4), "his own record");
    assert_eq!(flow::alive_stop(&g, 3), Some(L4), "his party's stop");
    one_stop::credit_to(&mut g, 3, L4);
    g.store.entry(3).unlocked = true;
    assert!(flow::may_enter(&g, 3, L4));
    let p = g.progress(3);
    assert!(p.l0_done && p.l37_done && !p.story_completed);
    assert_eq!(g.checkpoint_index(3, L4), 1, "the party's last checkpoint");
}

/// Travel (the level list, `/backrooms level…`) is for a player who plays alone.
#[test]
fn a_party_member_does_not_travel_alone() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L37), ROOM);
    assert!(!one_stop::may_travel(&g, 1));
    party(&mut g, &[5], Area::Level(Level::L37), ROOM);
    assert!(one_stop::may_travel(&g, 5));
    assert!(one_stop::may_travel(&g, 9), "no session at all");
}

/// Continue takes a party to one stop: the furthest of theirs every member may enter.
#[test]
fn a_resumed_party_goes_to_one_stop() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Office, ROOM);
    one_stop::credit_to(&mut g, 1, L4);
    one_stop::credit_to(&mut g, 2, L37);
    assert_eq!(super::runs::resume_stop(&g, &[(1, L4), (2, L37)]), L37);
    one_stop::credit_to(&mut g, 2, L4);
    assert_eq!(super::runs::resume_stop(&g, &[(1, L4), (2, L37)]), L4);
    assert_eq!(super::runs::resume_stop(&g, &[(1, DARK), (2, L0)]), DARK);
    assert_eq!(one_stop::common_stop(&[CITY, L4], |_| false), L0);
}

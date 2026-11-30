//! Tests only: declared under #[cfg(test)] in game/mod.rs.
//! Runs and the death bar inside the game (BACKROOMS-RUN1): what a join, a quit, a death and
//! `/continue` do to the game's state, without a server.

use std::sync::Arc;

use super::flow::{checkpoint, reach_checkpoint, respawn_spot};
use super::{Area, Game, Online};
use crate::build::Template;
use crate::data::{Id, Store};
use crate::death::Second;
use crate::geom::{self, Level, Section, Spot};
use crate::lang::Lang;
use crate::runs::Continue;
use crate::spectate::Stop;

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

/// `ids` online in `area`, one session (a lobby group).
fn party(g: &mut Game, ids: &[Id], area: Area) {
    for id in ids {
        let mut o = Online::new(
            format!("P{id}"),
            Lang::En,
            i32::try_from(*id).unwrap(),
            area,
        );
        o.pos = (40.5, 65.0, 41.5);
        g.online.insert(*id, o);
        g.store.entry(*id).name = format!("P{id}");
        g.parties.start_group(*id, 0x77, ids, 0);
    }
}

fn done_l0(g: &mut Game, id: Id) {
    let p = g.store.entry(id);
    p.unlocked = true;
    p.l0_done = true;
}

/// Every join starts from the beginning: the level flags (the run) go; what is his for good (the
/// unlock, the Pool tag, the story finished, the first clicks of the nodes) stays.
#[test]
fn a_join_clears_the_run_but_keeps_what_is_his() {
    let mut g = game();
    let p = g.store.entry(1);
    p.unlocked = true;
    p.l0_done = true;
    p.l37_done = true;
    p.story_completed = true;
    p.pool = true;
    p.finished = true;
    p.claims = 0b101;
    g.fresh_start(1);
    let p = g.progress(1);
    assert!(!p.l0_done && !p.l37_done && !p.story_completed, "{p:?}");
    assert!(
        p.unlocked && p.pool && p.finished && p.claims == 0b101,
        "{p:?}"
    );
    assert!(g.dirty);
}

/// The story ends in its last stop, Level 188.
/// The end finishes the Backrooms once (the Finished tag and achievement), and reality is the
/// office for everyone, before the end and after it: no room is left that only the end leads to.
#[test]
fn the_story_ends_once_and_reality_is_the_office() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L188));
    g.store.entry(1).story_completed = true;
    let office = geom::office_spawn();
    let s = super::flow::reality_spot(&g, 1);
    assert_eq!((s.x, s.y, s.z), (office.x, office.y, office.z));
    assert!(super::flow::finish_story(&mut g, 1), "the first time");
    assert!(g.progress(1).finished && g.dirty);
    assert!(!super::flow::finish_story(&mut g, 1), "only once");
    // Before the story is over, the end finishes nothing.
    g.store.entry(2).story_completed = false;
    assert!(!super::flow::finish_story(&mut g, 2));
    assert!(!g.progress(2).finished);
}

/// The newer rule (it was: "a respawn without a death bar lands at Level 0"): a death with no bar to
/// fall in never begins a run at Level 0, whatever the flags said; only a join does. He stands in
/// the office's room until the lobby takes him.
#[test]
fn a_respawn_without_a_death_bar_never_lands_at_level_0() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    g.parties.leave_session(1);
    let s = respawn_spot(&g, 1);
    let l0 = geom::level_spawn(Level::L0);
    let office = geom::office_spawn();
    assert_ne!((s.x, s.y, s.z), (l0.x, l0.y, l0.z));
    assert_eq!((s.x, s.y, s.z), (office.x, office.y, office.z));
}

/// Two quit alive in Level 37: their run is kept for the two of them.
#[test]
fn a_quit_alive_keeps_the_run_for_its_group() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    done_l0(&mut g, 2);
    let run = g.keep_run(1).unwrap();
    g.parties.on_quit(1, 10, &|_| false);
    g.online.remove(&1);
    assert_eq!(
        g.continue_check(1),
        Continue::Rejoin {
            run,
            session: g.parties.session_of(2).unwrap()
        }
    );
    assert_eq!(g.keep_run(2), Some(run));
    g.parties.on_quit(2, 11, &|_| false);
    g.online.remove(&2);
    // Both come back on their own: each one alone is refused, the friend named.
    g.parties.leave_session(1);
    g.parties.leave_session(2);
    g.runs.retain_live(&|s| g.parties.has_session(s));
    party(&mut g, &[1], Area::Level(Level::L0));
    assert_eq!(g.continue_check(1), Continue::Missing(vec![2]));
    assert_eq!(g.run_names(&[2]), "P2");
    // Together in one party: it goes on.
    g.parties.leave_session(1);
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    assert_eq!(g.continue_check(2), Continue::Resume(run));
}

/// Leaving in the office, or before the run got anywhere, keeps nothing.
#[test]
fn only_a_run_in_a_stop_that_got_somewhere_is_kept() {
    let mut g = game();
    party(&mut g, &[1], Area::Office);
    done_l0(&mut g, 1);
    assert_eq!(g.keep_run(1), None, "in reality");
    g.set_area(1, Area::Level(Level::L0));
    g.store.entry(1).l0_done = false;
    assert_eq!(g.keep_run(1), None, "nothing done in Level 0");
    g.set_area(1, Area::Section(Section::EchoMaze));
    assert!(g.keep_run(1).is_some());
}

/// A fallen player is not alive: the bar's second button follows who of his group is alive in the
/// stop, and a fallen player keeps no run.
#[test]
fn a_fallen_member_is_not_alive_and_keeps_no_run() {
    let mut g = game();
    let stop = Stop::Level(Level::L0);
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    done_l0(&mut g, 1);
    done_l0(&mut g, 2);
    let spot = Spot {
        x: 12.5,
        y: 65.0,
        z: 30.5,
        yaw: 90.0,
        pitch: 10.0,
    };
    g.fall(2, stop, spot);
    assert!(g.is_fallen(2));
    assert_eq!(g.living_ids(1, stop), vec![(1, true)]);
    assert_eq!(g.second_button(2), Second::Spectate, "1 is alive");
    assert_eq!(g.keep_run(2), None);
    g.fall(1, stop, spot);
    assert_eq!(g.second_button(2), Second::Lobby, "nobody alive");
    assert_eq!(g.second_button(1), Second::Lobby);
    // Alone from the start: the lobby.
    let mut g = game();
    party(&mut g, &[5], Area::Level(Level::L37));
    g.fall(5, Stop::Level(Level::L37), spot);
    assert_eq!(g.second_button(5), Second::Lobby);
}

/// The game's part of dying and going back to the lobby: nobody of his group alive, the
/// bar offers the lobby; pressed, his run ends and he leaves the game for the lobby server at the
/// game's lobby address (the lobby's own test takes him from there). He is out of the game, so his
/// leave is no drop and the lobby's `/continue` has nothing to bring him back to. In one server,
/// the lobby's world takes him instead.
#[test]
fn a_dead_player_who_presses_back_to_the_lobby_goes_to_the_lobby() {
    use super::death::{LobbyAt, leave_for_lobby};
    let mut g = game();
    g.lobby = Some("Lobby".into());
    party(&mut g, &[1], Area::Level(Level::L0));
    done_l0(&mut g, 1);
    let spot = Spot {
        x: 12.5,
        y: 65.0,
        z: 30.5,
        yaw: 0.0,
        pitch: 0.0,
    };
    g.fall(1, Stop::Level(Level::L0), spot);
    assert_eq!(g.second_button(1), Second::Lobby);
    assert_eq!(leave_for_lobby(&mut g, 1), LobbyAt::Server("Lobby".into()));
    assert!(!g.is_fallen(1));
    assert_eq!(g.area(1), Area::Office);
    assert!(
        g.area(1).stop().is_none(),
        "out of the game: his leave is no drop"
    );
    assert!(!g.dropped.contains_key(&1));
    assert!(!g.has_seat(1), "no run to continue");
    assert_eq!(g.keep_run(1), None);
    // One server: into the lobby's world, no transfer.
    let mut g = game();
    g.one_server = Some(super::one_server::OneServer {
        lobby_world: "world".into(),
        lobby_script: "backrooms-lobby".into(),
    });
    party(&mut g, &[2], Area::Level(Level::L37));
    g.fall(2, Stop::Level(Level::L37), spot);
    assert_eq!(leave_for_lobby(&mut g, 2), LobbyAt::World);
    assert!(!g.is_fallen(2));
}

/// The death screen gives way to the bar: the respawn puts him where he died, rotation and all.
#[test]
fn a_fallen_player_respawns_where_he_died() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L4));
    let spot = Spot {
        x: 600.5,
        y: 65.0,
        z: 90.5,
        yaw: -45.0,
        pitch: 20.0,
    };
    g.fall(1, Stop::Level(Level::L4), spot);
    assert_eq!(respawn_spot(&g, 1), spot);
}

fn xyz(s: Spot) -> (f64, f64, f64) {
    (s.x, s.y, s.z)
}

/// The last checkpoint is the map's (`kit::checkpoint_spot`): before any is reached the
/// first of his stop's table (Level 0 and the Echo Maze: their start), then the furthest his party
/// reached there in this run (a member away after leaving alive too), never back.
#[test]
fn the_checkpoint_is_the_maps_and_the_partys() {
    let mut g = game();
    for stop in crate::kit::STOPS {
        assert_eq!(
            checkpoint(&g, 1, stop),
            crate::kit::checkpoint_spot(stop, 0)
        );
    }
    for stop in [Stop::Level(Level::L0), Stop::Section(Section::EchoMaze)] {
        assert_eq!(
            xyz(checkpoint(&g, 1, stop)),
            xyz(crate::kit::stop_start(stop))
        );
    }
    let l4 = Stop::Level(Level::L4);
    let at = |(x, y, z): (i32, i32, i32)| (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
    party(&mut g, &[1, 2], Area::Level(Level::L4));
    assert_eq!(
        xyz(checkpoint(&g, 1, l4)),
        at(geom::l4_world(geom::L4_CHECKPOINTS[0])),
        "the lift lobby"
    );
    reach_checkpoint(&mut g, 2, l4, 1);
    assert_eq!(
        xyz(checkpoint(&g, 1, l4)),
        at(geom::l4_world(geom::L4_CHECKPOINTS[1])),
        "his friend's: the stair's foot"
    );
    reach_checkpoint(&mut g, 1, l4, 0);
    assert_eq!(g.checkpoint_index(1, l4), 1, "never back");
    assert_eq!(
        g.checkpoint_index(1, Stop::Level(Level::L188)),
        0,
        "another stop's"
    );
    // Player 2 quits alive: his checkpoint still counts until his seat expires.
    g.online.remove(&2);
    g.parties.on_quit(2, 10, &|_| false);
    assert_eq!(g.checkpoint_index(1, l4), 1);
    g.parties.tick(10 + crate::party::SEAT_TICKS, &|_| false);
    assert_eq!(g.checkpoint_index(1, l4), 0, "the seat expired");
    // Level 37's follow the party's valves.
    let l37 = Stop::Level(Level::L37);
    let mut g = game();
    party(&mut g, &[3], Area::Level(Level::L37));
    let progress = g.progress(3);
    for valve in &Level::L37.nodes()[..2] {
        g.story(3).activate(Level::L37, valve, &progress);
    }
    assert_eq!(g.checkpoint_index(3, l37), 2);
    assert_eq!(checkpoint(&g, 3, l37), crate::kit::checkpoint_spot(l37, 2));
}

/// Every checkpoint of every stop is safe by the game's own rule for a respawn (solid
/// floor, air for the feet and the head, no water, inside its stop, no red zone's middle).
#[test]
fn every_checkpoint_is_safe_to_respawn_at() {
    let g = game();
    for stop in crate::kit::STOPS {
        for i in 0..crate::kit::checkpoint_count(stop) {
            let s = crate::kit::checkpoint_spot(stop, i);
            let (x, y, z) = (s.x.floor() as i32, s.y.floor() as i32, s.z.floor() as i32);
            assert!(
                super::death::safe_at(&g, stop, x, y, z),
                "{stop:?} checkpoint {i} at {x} {y} {z}"
            );
        }
    }
}

/// A kept seat keeps his party's last checkpoint, and `/continue` takes it up with it:
/// in Level 37 with the valves it stands for, and the move into the level lands there (its usual
/// way in at the first checkpoint).
#[test]
fn a_kept_seat_keeps_the_checkpoint_and_continue_lands_there() {
    let mut g = game();
    let l37 = Stop::Level(Level::L37);
    party(&mut g, &[1], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    let progress = g.progress(1);
    for valve in &Level::L37.nodes()[..3] {
        g.story(1).activate(Level::L37, valve, &progress);
    }
    let run = g.keep_run(1).unwrap();
    assert_eq!(g.runs.get(run).unwrap().seats[&1].checkpoint, 3);
    // A new join: the run's state goes.
    g.stories.remove(&1);
    g.fresh_start(1);
    assert_eq!(g.valve_progress(1), 0);
    let taken = g.runs.take(run).unwrap();
    assert_eq!(g.take_up(1, taken.seats[&1]), l37);
    assert_eq!(g.valve_progress(1), 3, "the valves come back with it");
    let usual = geom::level_spawn(Level::L37);
    g.online.get_mut(&1).unwrap().entering = Some(super::Entering::Checkpoint);
    let spot = super::flow::way_in(&mut g, 1, Level::L37, usual);
    assert_eq!(spot, crate::kit::checkpoint_spot(l37, 3));
    assert_eq!(g.online[&1].entering, None, "used up");

    // The city: the furthest checkpoint reached on foot.
    let city = Stop::Level(Level::L188);
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L188));
    done_l0(&mut g, 1);
    reach_checkpoint(&mut g, 1, city, 5);
    let run = g.keep_run(1).unwrap();
    assert_eq!(g.runs.get(run).unwrap().seats[&1].checkpoint, 5);
    g.stories.remove(&1);
    let taken = g.runs.take(run).unwrap();
    g.take_up(1, taken.seats[&1]);
    assert_eq!(g.checkpoint_index(1, city), 5);

    // A seat at its stop's start: the usual way in.
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L4));
    g.online.get_mut(&1).unwrap().entering = Some(super::Entering::Checkpoint);
    let usual = geom::level_spawn(Level::L4);
    assert_eq!(super::flow::way_in(&mut g, 1, Level::L4, usual), usual);
}

/// A run ends for a member at a death not paid for (or the lobby): the friend goes on alone.
#[test]
fn a_run_ends_for_the_member_who_died() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    done_l0(&mut g, 2);
    let run = g.keep_run(1).unwrap();
    g.end_run(2);
    g.parties.on_quit(1, 10, &|_| false);
    g.online.remove(&1);
    g.parties.leave_session(1);
    g.parties.leave_session(2);
    party(&mut g, &[1], Area::Level(Level::L0));
    assert_eq!(g.continue_check(1), Continue::Resume(run));
}

/// Died, and back: nothing to continue.
#[test]
fn a_death_leaves_nothing_to_continue() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    g.fall(1, Stop::Level(Level::L37), Spot::at(0.0, 0.0, 0.0));
    assert_eq!(g.keep_run(1), None);
    g.end_run(1);
    assert_eq!(g.continue_check(1), Continue::Nothing);
}

/// A seat taken up puts back his flags and his stop.
#[test]
fn a_resumed_seat_gives_back_the_flags() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L4));
    let p = g.store.entry(1);
    p.unlocked = true;
    p.l0_done = true;
    p.l37_done = true;
    let run = g.keep_run(1).unwrap();
    g.fresh_start(1);
    assert!(!g.progress(1).l37_done);
    let taken = g.runs.take(run).unwrap();
    let stop = g.take_up(1, taken.seats[&1]);
    assert_eq!(stop, Stop::Level(Level::L4));
    let p = g.progress(1);
    assert!(p.l0_done && p.l37_done && !p.story_completed);
}

/// A barrel taken in one run is full again in the next. The run's start (every fresh join goes
/// through `Game::fresh_start`) and its end clear his claims, and a quitter's claims go with his
/// seat, so the claims never outlive the run.
#[test]
fn juice_barrels_fill_again_for_each_new_run_and_go_with_the_seat() {
    use crate::juice::Barrel;
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L4));
    assert_eq!(g.juice.claim(1, 3), Barrel::Juice);
    assert_eq!(g.juice.claim(1, 3), Barrel::Empty, "once per run");
    g.fresh_start(1);
    assert_eq!(
        g.juice.claim(1, 3),
        Barrel::Juice,
        "a new run fills it again"
    );
    g.end_run(1);
    assert_eq!(g.juice.claim(1, 3), Barrel::Juice, "his run ended");
    g.juice.claim(2, 4);
    assert_eq!(g.juice.players(), 2);
    g.online.remove(&2);
    g.seat_expired(2);
    assert_eq!(g.juice.players(), 1, "a quitter's claims go with his seat");
}

/// The red state ends on the move out of Level 0 itself (a level or section teleport, the way out)
/// and on any world change away from the main world (Level 0 lives only there), not a second later
/// by coordinates.
#[test]
fn red_ends_on_the_move_out_of_level0_and_on_a_world_change() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    g.l0.red.lock(1);
    assert!(!g.l0.red.sees(2, 1));
    assert!(super::level0::leaves_level0(&mut g, None, 1));
    assert!(!g.l0.red.is_red(1) && g.l0.red.sees(2, 1) && g.l0.red.sees(1, 2));
    assert!(!super::level0::leaves_level0(&mut g, None, 1), "once");
    let partial = crate::red_zone::FilterStep::before_middle(0.6);
    assert!(g.l0.red.update(1, partial, 0).is_some());
    assert!(!super::level0::leaves_level0(&mut g, None, 1));
    assert!(g.l0.red.end(1).is_none(), "leaving clears a partial tint too");
    let flow = include_str!("flow.rs");
    for f in [
        "pub fn teleport_to_level(",
        "pub fn teleport_to_section(",
        "pub fn exit(",
    ] {
        let body = flow
            .split(f)
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(body.contains("level0::leaves_level0("), "{f}");
    }
    let events = include_str!("events.rs");
    let changed = events
        .split("impl EventHandler<PlayerChangedWorldEvent> for ChangedWorld")
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap();
    assert!(
        changed.contains("level0::end_red("),
        "a world change ends it"
    );
}

/// A player's own walk sets his tint, on either edition; nobody else of his party and no other
/// party is told anything.
#[test]
fn the_red_tint_follows_each_players_own_walk() {
    use crate::edition::Edition;

    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L0));
    party(&mut g, &[4], Area::Level(Level::L0));
    g.parties.start_group(4, 0x99, &[4], 0);
    let session = g.parties.session_of(1).unwrap();
    assert_ne!(g.parties.session_of(4), Some(session), "a party of its own");
    g.red_light.put(session, (0, 72, 0), 1);
    let y = f64::from(geom::FLOOR_Y + 1);
    let inside = (10.5, y, 0.5);

    g.online.get_mut(&3).unwrap().edition = Edition::Bedrock;
    for id in [1, 3] {
        let change = super::level0::update_red_state(&mut g, id, inside).unwrap();
        assert_eq!(change.player, id, "Java and Bedrock alike");
        assert!(change.step > change.previous);
    }
    assert!(
        super::level0::update_red_state(&mut g, 4, inside).is_none(),
        "another party's patch is not his"
    );
    assert!(g.l0.red.players().eq([1, 3]), "the one who did not walk has none");
}

/// A walk to the middle locks the tint at full; walking out keeps it; death and a way out of
/// Level 0 take it off.
#[test]
fn the_red_tint_holds_after_the_lock_and_clears_on_death_or_exit() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L0));
    let session = g.parties.session_of(1).unwrap();
    g.red_light.put(session, (0, 72, 0), 1);
    let y = f64::from(geom::FLOOR_Y + 1);
    let middle = (0.5, y, 0.5);
    let outside = (23.5, y, 0.5);

    let walk = |g: &mut Game| while super::level0::update_red_state(g, 1, middle).is_some() {};
    walk(&mut g);
    assert!(g.l0.red.is_red(1));
    assert!(
        super::level0::update_red_state(&mut g, 1, outside).is_none(),
        "walking away changes nothing"
    );
    assert!(g.l0.red.is_red(1));

    let off = super::level0::clear_red(&mut g, 1).unwrap();
    assert_eq!(off.step, crate::red_zone::FilterStep::CLEAR, "death");
    assert!(!g.l0.red.is_red(1));

    walk(&mut g);
    assert!(super::level0::leaves_level0(&mut g, None, 1));
    assert!(!g.l0.red.is_red(1));
    assert!(g.l0.red.players().next().is_none());
}

/// A dead player who watches his party may pay from there: a paid order is used at once for him,
/// not saved "for the next death".
#[test]
fn a_watching_dead_player_uses_his_paid_respawn_at_once() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    let spot = Spot::at(40.5, 65.0, 41.5);
    g.fall(1, Stop::Level(Level::L0), spot);
    assert!(super::shop::on_bar(&g, 1), "on his bar");
    g.fallen.get_mut(&1).unwrap().watching = true;
    assert!(super::shop::on_bar(&g, 1), "watching his party");
    g.online.get_mut(&1).unwrap().dead = true;
    assert!(!super::shop::on_bar(&g, 1), "not before his respawn");
    assert!(!super::shop::on_bar(&g, 2), "alive");
}

/// The door a party's members see is the party's: an iron door in plain sight from the
/// start, a member who found nothing himself passes with his party's key (a late member catches
/// up), and a new run (a join's fresh start) shuts it again.
#[test]
fn the_door_view_is_the_partys_and_a_new_run_shuts_it_again() {
    use super::level0::{door_view, may_pass};
    use crate::places::Event;
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L0));
    let iron = g.states[usize::from(crate::palette::IRON_DOOR_LOWER)];
    let shown = |g: &Game, id: Id| door_view(g, id)[0].1;
    assert_eq!(shown(&g, 3), Some(iron), "in plain sight");
    assert!(!may_pass(g.l0_events(3)), "no key");
    let p = crate::data::Progress::default();
    let party = g.l0_events(2);
    g.story(2).activate_with(Level::L0, "manila_key", &p, party);
    assert!(may_pass(g.l0_events(3)), "the party's key");
    let party = g.l0_events(3);
    assert!(matches!(
        g.story(3).activate_with(Level::L0, "door", &p, party),
        crate::story::NodeOutcome::Activated { done: 2, .. }
    ));
    assert_eq!(shown(&g, 1), None, "open for the whole party");
    assert_eq!(g.l0_events(1) & Event::Door.bit(), Event::Door.bit());
    // A new run: each member's join starts Level 0 again.
    for id in [1, 2, 3] {
        g.stories.remove(&id);
        g.fresh_start(id);
    }
    assert_eq!(g.l0_events(1), 0);
    assert_eq!(shown(&g, 2), Some(iron), "shut again");
}

/// A member holds the Old Key from the find until the door opens. An arrival in Level 0
/// (a rejoin, `/continue`) gives it back only to a member who had it; a late member's comes from
/// the table. A quit keeps him a holder; leaving Level 0, the lock and a new run forget him.
#[test]
fn the_old_key_comes_back_only_to_a_holder_until_the_door_opens() {
    use super::level0::{key_back, take_key};
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L0));
    let p = crate::data::Progress::default();
    g.l0.keyed.insert(1);
    assert!(
        !key_back(&mut g, 1),
        "no key found: a key of an old run goes"
    );
    assert!(!g.l0.keyed.contains(&1));
    let party = g.l0_events(1);
    g.story(1).activate_with(Level::L0, "manila_key", &p, party);
    // The find gives each member his key (a host call); what it leaves behind is this.
    g.l0.keyed.extend([1, 2]);
    assert!(key_back(&mut g, 1) && key_back(&mut g, 2));
    assert!(
        !key_back(&mut g, 3),
        "a late member's comes from the table"
    );
    super::level0::left(&mut g, None, 2);
    assert!(key_back(&mut g, 2), "a quit keeps him a holder");
    take_key(&mut g, None, 1);
    assert!(!key_back(&mut g, 1));
    super::level0::leaves_level0(&mut g, None, 2);
    assert!(!key_back(&mut g, 2), "he left Level 0");
    g.l0.keyed.insert(2);
    let party = g.l0_events(3);
    g.story(3).activate_with(Level::L0, "door", &p, party);
    assert!(!key_back(&mut g, 2), "it stays in the lock");
    assert!(!g.l0.keyed.contains(&2), "forgotten");
}

/// The Manila table's almond water: one per player and run, a late member's too.
#[test]
fn the_manila_table_gives_one_juice_per_player_and_run() {
    use crate::juice::{Barrel, MANILA_CLAIM};
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    assert_eq!(g.juice.claim(1, MANILA_CLAIM), Barrel::Juice);
    assert_eq!(g.juice.claim(1, MANILA_CLAIM), Barrel::Empty);
    assert_eq!(
        g.juice.claim(2, MANILA_CLAIM),
        Barrel::Juice,
        "the late member"
    );
    g.fresh_start(1);
    assert_eq!(g.juice.claim(1, MANILA_CLAIM), Barrel::Juice, "a new run");
    let flow = include_str!("flow.rs");
    assert!(flow.contains("super::level0::late_at_table(g, p, id);"));
    let level0 = include_str!("level0.rs");
    assert!(level0.contains("give_juice(g, &mp, member, crate::juice::MANILA_CLAIM)"));
}

/// The game's own boats and stalkers are never saved with their chunk. Each is spawned only as a
/// kit prop (`Entities::spawn`, the kit's `spawn_tracked`): the Creator Kit's spawn makes an entity
/// that is not persistent and carries this run's tag (its documented behaviour; seeing it takes a
/// running server). The sweep still knows an older version's tags.
#[test]
fn boats_and_stalkers_are_spawned_only_through_the_kit() {
    for (file, src, legacy) in [
        (
            "boats.rs",
            include_str!("boats.rs"),
            "reconcile(boats, TAG_BOAT)",
        ),
        (
            "stalker.rs",
            include_str!("stalker.rs"),
            "reconcile(stalkers, TAG_STALKER)",
        ),
    ] {
        let code = src.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(
            !code.contains(".spawn_entity("),
            "{file}: only through the kit"
        );
        assert!(code.contains("g.entities.spawn("), "{file}");
        assert!(code.contains(legacy), "{file}: the old tag is still swept");
    }
    let kit = include_str!("../kit.rs");
    assert!(kit.contains("self.handles.spawn_tracked("));
}

/// The entity scan covers every world of the game (the main one and each group's Level 37 world),
/// so a boat or stalker in a group world is known alive (no new boat every 5 s) and one that left
/// with its chunk is seen gone and made again.
#[test]
fn the_entity_scan_covers_every_world_of_the_game() {
    assert!(super::flow::scanned_world("world", "world"));
    assert!(super::flow::scanned_world("br-l37-1", "world"));
    assert!(!super::flow::scanned_world("someone_elses", "world"));
    let flow = include_str!("flow.rs");
    let scan = flow
        .split("pub fn entity_scan(g: &mut Game, server: &Server) {")
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap();
    assert!(scan.contains("scanned_world("), "{scan}");
    assert!(
        !scan.contains(".into_iter().next()"),
        "not the first world only"
    );
}

/// The script subscribes to no event that comes for every chunk load (the server dropped its
/// events).
#[test]
fn no_event_for_every_chunk_load() {
    let events = include_str!("events.rs");
    for every_chunk in ["EntitiesLoadEvent", "ChunkLoadEvent", "EntitySpawnEvent"] {
        assert!(!events.contains(every_chunk), "{every_chunk}");
    }
}

/// Fail closed: a saved respawn whose use cannot be written gives no revive; the credit stays and
/// he reads that it could not be used now; the next press, once the write works, uses exactly one.
#[test]
fn a_saved_respawn_that_cannot_be_written_is_not_used() {
    use super::shop::{Spend, spend_saved};
    let mut g = game();
    g.paid.add_respawn(1);
    g.paid.add_respawn(1);
    g.paid.file = String::new(); // every commit fails
    let (spend, logged) = spend_saved(&mut g, 1);
    assert_eq!(spend, Spend::Failed("backrooms.death.saved_failed"));
    assert!(logged.is_some(), "the error is logged");
    assert_eq!(g.paid.respawns(1), 2, "the credit is kept");
    let (spend, logged) = spend_saved(&mut g, 1);
    assert_eq!(spend, Spend::Failed("backrooms.death.saved_failed"));
    assert!(logged.is_none(), "once");
    assert_eq!(
        g.paid.respawns(1),
        2,
        "a second failure takes nothing either"
    );
    let dir = std::env::temp_dir().join(format!("br-b05-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    g.paid.file = dir.join("paid.tsv").to_string_lossy().into_owned();
    assert_eq!(
        spend_saved(&mut g, 1).0,
        Spend::Spent,
        "the next press works"
    );
    assert_eq!(g.paid.respawns(1), 1, "exactly one used");
    assert!(std::fs::read_to_string(&g.paid.file).unwrap().contains('r'));
    assert_eq!(spend_saved(&mut g, 2).0, Spend::NoneSaved);
    let _ = std::fs::remove_dir_all(&dir);
    let shop = include_str!("shop.rs");
    let body = shop
        .split("fn use_saved(")
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap();
    assert!(
        body.contains("Spend::Spent =>"),
        "only a written use revives"
    );
}

// ------------------------------------------------------------------ more cases

fn body_of<'a>(src: &'a str, head: &str) -> &'a str {
    src.split(head)
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap_or_else(|| panic!("{head}"))
}

/// The story's end takes a dead watcher out with the party (allowed: the run is over), and that
/// path clears his bad effects, fire and freeze too.
#[test]
fn the_story_end_clears_a_dead_watchers_bad_effects() {
    let flow = include_str!("flow.rs");
    let advance = body_of(
        flow,
        "fn advance(g: &mut Game, server: &Server, id: Id, stop: Stop, away: bool) {",
    );
    assert!(advance.contains("super::death::clear_bad("), "{advance}");
}

/// An expired away seat keeps a dead player's death while his drop record lives, so a late
/// `/continue` brings him back dead; without a drop record it is forgotten.
#[test]
fn an_expired_seat_keeps_the_death_of_a_dropped_player() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L37));
    let spot = Spot::at(40.5, 65.0, 41.5);
    g.fall(1, Stop::Level(Level::L37), spot);
    g.dropped.insert(1, g.parties.session_of(1).unwrap());
    g.online.remove(&1);
    g.seat_expired(1);
    assert!(g.is_fallen(1), "still dead for his return");
    g.fall(3, Stop::Level(Level::L37), spot);
    g.online.remove(&3);
    g.seat_expired(3);
    assert!(!g.is_fallen(3), "no drop record: forgotten");
}

/// Intended: a returning player who never died comes back alive when nobody of his party is alive
/// in that stop (watching an all-dead party would block the run); dead stays dead.
#[test]
fn a_return_with_nobody_alive_there_is_alive_and_dead_stays_dead() {
    use crate::runs::{ReturnAs, back_as};
    let l37 = Stop::Level(Level::L37);
    assert_eq!(back_as(false, l37, 0b1111, false), ReturnAs::Alive);
    assert_eq!(
        back_as(false, l37, 0b1111, true),
        ReturnAs::WaitUntilNextStage
    );
    assert_eq!(back_as(true, l37, 0b1111, false), ReturnAs::Dead);
    let runs = include_str!("runs.rs");
    let back = body_of(runs, "pub fn back(g: &mut Game, server: &Server, id: Id) {");
    assert!(
        back.contains("ReturnAs::Alive =>") && back.contains("\"backrooms.continue.back_alive\"")
    );
}

/// The sanity switch on the once-a-second check: off outside Level 4 (any way out, also one that
/// had no player handle), restored in Level 4 when the effect went (milk, a clear), forgotten after
/// a quit; a way out without a handle leaves it to that check.
#[test]
fn the_sanity_effect_is_off_outside_level4_and_back_inside() {
    use super::survival::{SanityStep, sanity_off, sanity_step};
    let l4 = Area::Level(Level::L4);
    let maze = Area::Section(Section::EchoMaze);
    assert_eq!(sanity_step(None, false), SanityStep::Forget);
    assert_eq!(sanity_step(Some((maze, false)), true), SanityStep::Off);
    assert_eq!(
        sanity_step(Some((Area::Office, false)), true),
        SanityStep::Off
    );
    assert_eq!(
        sanity_step(Some((Area::Level(Level::L0), false)), true),
        SanityStep::Off
    );
    assert_eq!(sanity_step(Some((l4, false)), false), SanityStep::Restore);
    assert_eq!(sanity_step(Some((l4, false)), true), SanityStep::Keep);
    // The mind goes on in the city, with the same icons.
    let city = Area::Level(Level::L188);
    assert_eq!(sanity_step(Some((city, false)), false), SanityStep::Restore);
    assert_eq!(sanity_step(Some((city, false)), true), SanityStep::Keep);
    assert_eq!(
        sanity_step(Some((maze, true)), true),
        SanityStep::Keep,
        "dead: after the respawn"
    );
    let mut g = game();
    g.sanity.step(1, true);
    sanity_off(&mut g, None, 1);
    assert!(
        g.sanity.is_on(1),
        "no handle: the check turns it off with one"
    );
}

/// The red state ending on the move out of Level 0 undoes the hiding on the next tick (a sync job),
/// not only on an arrival that may never come.
#[test]
fn leaving_level0_red_syncs_visibility_next_tick() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    g.l0.red.lock(1);
    assert!(super::level0::leaves_level0(&mut g, None, 1));
    assert!(g.l0.red.sees(1, 2) && g.l0.red.sees(2, 1));
    g.tick += 1;
    let due = g.due();
    assert!(
        due.iter().any(|j| matches!(j, super::Job::Sync { id: 1 })),
        "{due:?}"
    );
}

/// The party's stop comes from an alive member, never a dead or spectating one's old area; with
/// none alive, from a dead member's death stop (which follows the party).
#[test]
fn the_party_stop_comes_from_alive_members() {
    let maze = Stop::Section(Section::EchoMaze);
    let mut g = game();
    party(&mut g, &[1, 2, 3, 4], Area::Level(Level::L0));
    g.online.get_mut(&3).unwrap().area = Area::Section(Section::EchoMaze);
    g.fall(1, maze, Spot::at(0.0, 65.0, 0.0));
    let watching = [crate::spectate::Living {
        id: 3,
        online: true,
        pos: (0.0, 65.0, 0.0),
    }];
    assert!(
        g.spectators
            .wait(2, Stop::Level(Level::L0), (0.0, 65.0, 0.0), &watching)
    );
    g.online.remove(&4);
    g.store.entry(4).unlocked = true;
    g.store.entry(4).l0_done = true;
    assert_eq!(
        super::runs::party_stop(&g, 4),
        Some(maze),
        "3 is the one alive"
    );
    assert_eq!(super::flow::alive_stop(&g, 4), Some(maze));
    g.online.get_mut(&3).unwrap().area = Area::Level(Level::L0);
    g.fall(3, maze, Spot::at(0.0, 65.0, 0.0));
    g.spectators.forget(2);
    g.fall(2, maze, Spot::at(0.0, 65.0, 0.0));
    assert_eq!(
        super::runs::party_stop(&g, 4),
        Some(maze),
        "all dead: their death stop"
    );
}

/// The middle of a red patch is never a safe respawn spot.
#[test]
fn a_red_patchs_middle_is_no_respawn_spot() {
    let y = geom::FLOOR_Y + 1;
    let mut g = game();
    let (x, z) = (96, 40);
    assert!(
        super::death::safe_at(&g, Stop::Level(Level::L0), x, y, z),
        "an ordinary open spot is safe"
    );
    g.red_light.put(1, (x, 72, z), 1);
    assert!(!super::death::safe_at(&g, Stop::Level(Level::L0), x, y, z));
    assert!(!super::death::safe_at(&g, Stop::Level(Level::L0), x + 2, y, z));
}

/// Level 0 has places for its red patches (open floor under a light, away from the
/// rooms and the landing), a session gets its patches there, the lights of a patch are told red
/// unless the session is dark, and the lights elsewhere are the real ones.
#[test]
fn a_session_gets_red_patches_on_real_lights_and_they_are_told_red() {
    use crate::red_light as rl;
    let mut g = game();
    assert!(g.red_candidates.len() > 100, "{}", g.red_candidates.len());
    let table: std::collections::HashSet<_> = g.light_table.iter().copied().collect();
    for &(x, y, z) in &g.red_candidates {
        assert!(table.contains(&(x, y, z)), "on a light");
        assert!(crate::places::room_at(x, z).is_none(), "no room's");
        assert!(g.template.block_at(x, geom::FLOOR_Y + 1, z) == crate::palette::AIR);
    }
    let s = geom::level_spawn(Level::L0);
    let landing = (s.x.floor() as i32, s.z.floor() as i32);
    assert!(
        (landing.0 - rl::ARRIVAL.0).abs() <= 1 && (landing.1 - rl::ARRIVAL.1).abs() <= 1,
        "the landing the patches keep away from is Level 0's: {landing:?}"
    );
    let candidates = g.red_candidates.clone();
    let mut tick = 0;
    let moves = g.red_light.tick(
        tick,
        &[(1, vec![(landing.0, 65, landing.1)])],
        &candidates,
        &mut |n| {
            tick += 7;
            (tick * 2_654_435_761) % n.max(1)
        },
    );
    assert_eq!(moves.len(), rl::SPOTS);
    let centre = moves[0].on;
    // A redstone light, sent by packets (magma gives no red light). The patch's lamp is
    // the blackout's lamp, lit.
    let lamp = g.states[usize::from(crate::palette::REDSTONE_LAMP)];
    let lit = g.states[usize::from(crate::palette::REDSTONE_LAMP_LIT)];
    assert_ne!(lamp, lit);
    assert_eq!(
        crate::palette::describe(crate::palette::REDSTONE_LAMP_LIT),
        Some((
            "minecraft:redstone_lamp",
            vec![("lit".to_owned(), "true".to_owned())]
        ))
    );
    assert_eq!(super::flow::light_view(&g, 1, centre, false), Some(lit));
    assert_eq!(super::flow::light_view(&g, 1, centre, true), Some(lamp), "dark wins");
    assert_eq!(super::flow::light_view(&g, 2, centre, false), None, "another session's");
    let far = g
        .light_table
        .iter()
        .copied()
        .find(|p| {
            g.red_light
                .spots(1)
                .iter()
                .all(|s| !rl::in_patch(s.center, *p))
        })
        .unwrap();
    assert_eq!(super::flow::light_view(&g, 1, far, false), None, "a real light");
    // Only the session that owns the patch gets a tint for standing under it.
    let pos = (
        f64::from(centre.0) + 0.5,
        f64::from(geom::FLOOR_Y + 1),
        f64::from(centre.2) + 0.5,
    );
    use crate::red_zone::FilterStep;
    assert_eq!(g.red_light.filter_step(1, pos), FilterStep::FULL);
    assert_eq!(g.red_light.filter_step(2, pos), FilterStep::CLEAR);
}

/// A `/continue` whose game no longer knows him (a restart lost the drop record) tells him his
/// friends' game ended instead of a silent fresh start; a real return says nothing of it.
#[test]
fn a_continue_the_game_forgot_says_the_game_ended() {
    use crate::runs::continue_ended;
    assert!(continue_ended(Some(1), false, false));
    assert!(!continue_ended(Some(1), true, false), "he came back");
    assert!(!continue_ended(Some(0), false, false));
    assert!(!continue_ended(None, false, false));
}

/// `/continue` is typed in the lobby, before going in.
#[test]
fn with_a_lobby_continue_is_the_lobbys() {
    let mut g = game();
    assert!(!g.continue_in_lobby(), "a dev server");
    g.one_server = Some(super::one_server::OneServer {
        lobby_world: "world".into(),
        lobby_script: "backrooms-lobby".into(),
    });
    assert!(g.continue_in_lobby(), "one server");
}

/// The game registers no `/continue` at all, so in the game it is an unknown command and
/// never in the tab completion, on every server. The lobby's `/continue` stays (in one server it
/// hands the player to the game by the `continue` message).
#[test]
fn the_game_registers_no_continue() {
    let commands = include_str!("commands.rs");
    let register = body_of(
        commands,
        "pub fn register(context: &Context, require_ticket: bool)",
    );
    assert!(register.contains("\"party\""), "{register}");
    assert!(!register.contains("\"continue\""), "{register}");
    assert!(!commands.contains("ContinueCmd"));
    assert!(!crate::rules::PLAYER_COMMANDS.contains(&"continue"));
    for typed in [
        "continue",
        "/continue",
        "backrooms-demo:continue",
        "backrooms-lobby:continue",
        "another-lobby:continue",
    ] {
        assert!(!crate::rules::command_allowed(typed, false), "{typed}");
    }
}

/// The paid respawn is only on the bar before he goes back to the lobby. One who left
/// dead and came back to his party watches it and cannot buy his life back.
#[test]
fn back_from_the_lobby_dead_there_is_no_paid_respawn() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L37));
    let spot = geom::level_spawn(Level::L37);
    g.fall(1, Stop::Level(Level::L37), spot);
    assert!(g.may_respawn(1), "on the bar, before the lobby");
    g.left_dead(1);
    assert!(g.is_fallen(1), "still dead");
    assert!(!g.may_respawn(1), "not after the lobby");
    assert!(!g.may_respawn(2), "not dead");
    let death = include_str!("death.rs");
    let choose = body_of(death, "pub fn choose(");
    assert!(choose.contains("g.may_respawn(id)"), "{choose}");
    let quit = body_of(death, "pub fn quit(");
    assert!(quit.contains("g.left_dead(id)"), "{quit}");
    let open = body_of(death, "pub fn open(");
    assert!(open.contains("g.may_respawn(id)"), "{open}");
}

/// In the lobby, a run kept alone goes on at once; a group's first member waits for the
/// others, and they go in together. Those who go are marked so that their join takes up the run
/// instead of a fresh start, and nothing tells them to type `/continue` again.
#[test]
fn the_lobbys_continue_takes_up_the_last_run() {
    use crate::runs::FromLobby;
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    let solo = g.keep_run(1).unwrap();
    g.parties.on_quit(1, 10, &|_| false);
    g.online.remove(&1);
    g.parties.leave_session(1);
    g.runs.retain_live(&|s| g.parties.has_session(s));
    assert!(g.has_seat(1));
    assert_eq!(
        g.lobby_continue(1, &|_| true),
        FromLobby::Go {
            run: solo,
            members: vec![1]
        }
    );
    assert!(g.continuing.contains(&1), "his join takes up the run");
    assert_eq!(g.lobby_continue(5, &|_| true), FromLobby::Nothing);
    assert!(!g.continuing.contains(&5));

    party(&mut g, &[2, 3], Area::Level(Level::L37));
    done_l0(&mut g, 2);
    done_l0(&mut g, 3);
    let duo = g.keep_run(2).unwrap();
    g.keep_run(3);
    for id in [2, 3] {
        g.parties.on_quit(id, 10, &|_| false);
        g.online.remove(&id);
        g.parties.leave_session(id);
    }
    g.runs.retain_live(&|s| g.parties.has_session(s));
    assert_eq!(g.lobby_continue(2, &|_| true), FromLobby::Wait(vec![3]));
    assert!(!g.continuing.contains(&2), "he waits in the lobby");
    assert_eq!(
        g.lobby_continue(3, &|_| true),
        FromLobby::Go {
            run: duo,
            members: vec![2, 3]
        }
    );
    assert!(g.continuing.contains(&2) && g.continuing.contains(&3));
    let hint = body_of(include_str!("runs.rs"), "pub fn join_hint(");
    assert!(hint.contains("g.continuing.contains(&id)"), "{hint}");
}

/// The dead man is never asked of npc-lite from the move handler: the door queues a job.
#[test]
fn the_dead_man_is_asked_from_a_job_not_the_move_handler() {
    let level0 = include_str!("level0.rs");
    let moved = body_of(level0, "pub fn moved(");
    assert!(!moved.contains("ensure_dead_man("), "{moved}");
    assert!(moved.contains("Job::DeadMan"));
}

/// In-game `/continue` keeps the saved seat until he is in the session.
#[test]
fn continue_takes_the_seat_only_after_joining() {
    let runs = include_str!("runs.rs");
    let rejoin = runs
        .split("Continue::Rejoin { run, session } => {")
        .nth(1)
        .unwrap();
    let join = rejoin.find("join_session(").unwrap();
    let take = rejoin.find("take_seat(").unwrap();
    assert!(join < take, "the seat is taken after the join");
}

/// `continue_clear` goes with a quit.
#[test]
fn continue_clear_goes_with_a_quit() {
    let mut g = game();
    g.continue_clear.insert(1, false);
    g.continuing.insert(1);
    g.pending_joins.insert(
        1,
        super::PendingJoin {
            entry: super::JoinEntry::Continue,
            until: 100,
            expected: vec![1, 2],
        },
    );
    g.quit_continue(1);
    assert!(g.continue_clear.is_empty());
    assert!(g.continuing.is_empty());
    assert!(g.pending_joins.is_empty());
    let flow = include_str!("flow.rs");
    assert!(
        body_of(flow, "pub fn left(g: &mut Game, server: &Server, id: Id) {")
            .contains("g.quit_continue(id)")
    );
}

/// No compass in any language value but Level 0's compass item; no air timer constant or
/// comment.
#[test]
fn no_compass_line_and_no_air_leftovers() {
    for text in [
        include_str!("../../lang/en.lang"),
        include_str!("../../lang/fr.lang"),
        include_str!("../../lang/es.lang"),
        include_str!("../../lang/tr.lang"),
    ] {
        for line in text.lines() {
            if line.starts_with("backrooms.item.compass") {
                continue;
            }
            let low = line.to_lowercase();
            for word in ["compass", "boussole", "brújula", "pusula"] {
                assert!(!low.contains(word), "{line}");
            }
        }
    }
    assert!(!include_str!("../survival.rs").contains(["MAX", "_AIR"].concat().as_str()));
    assert!(!include_str!("mod.rs").contains(["Level 4's air", " runs"].concat().as_str()));
}

/// Level 4's rules work four times a second only (the sight check, the blinds), the
/// mind in the hall every two seconds and the sweep of finished runs once a second;
/// nothing on the other ticks.
#[test]
fn level4_works_on_its_own_ticks_only() {
    let m = include_str!("mod.rs");
    assert!(m.contains("level4::tick,"));
    let tick = body_of(
        include_str!("level4.rs"),
        "pub fn tick(g: &mut Game, server: &Server) {",
    );
    assert!(tick.contains("if now.is_multiple_of(LOOK_TICKS) {"));
    assert!(tick.contains("if now.is_multiple_of(HALL_DRAIN_TICKS) {"));
    assert!(tick.contains("if now.is_multiple_of(SWEEP_TICKS) {"));
    // Both are inside the sight check's block, so they cost one more modulo on its ticks and nothing elsewhere.
    let look_at = tick.find("if now.is_multiple_of(LOOK_TICKS) {").unwrap();
    for later in ["HALL_DRAIN_TICKS", "SWEEP_TICKS"] {
        let at = tick
            .find(&format!("if now.is_multiple_of({later}) {{"))
            .unwrap();
        assert!(at > look_at, "{later} works inside the sight check's ticks");
    }
    assert_eq!(crate::level4::LOOK_TICKS, 5);
    for every in [crate::level4::HALL_DRAIN_TICKS, crate::level4::SWEEP_TICKS] {
        assert_eq!(every % crate::level4::LOOK_TICKS, 0);
    }
}

/// The respawn spot is the engine's (no flash at the world spawn): the respawn handler is
/// blocking and fills the world, the position, the yaw and the pitch; the death bar's arrival
/// teleports him a tick later only when the engine did not put him there (a missing group world);
/// the handler holds the game only for the lookup.
#[test]
fn the_respawn_handler_is_blocking_and_sets_the_spot() {
    let events = include_str!("events.rs");
    let registered = events
        .split("register_event_handler_with_options::<PlayerRespawnEvent, _>(")
        .nth(1)
        .and_then(|r| r.split(")?;").next())
        .unwrap();
    assert!(
        registered.contains("options(Normal, true, Allow)"),
        "{registered}"
    );
    let handler = body_of(
        events,
        "impl EventHandler<PlayerRespawnEvent> for Respawn {",
    );
    for field in [
        "event.respawned_world =",
        "event.position =",
        "event.yaw =",
        "event.pitch =",
    ] {
        assert!(handler.contains(field), "{field}");
    }
    let lock = handler.split("with_game(").nth(1).unwrap();
    let lock = lock.split("});").next().unwrap();
    assert!(
        !lock.contains("get_world_by_name"),
        "the world is looked up outside the lock"
    );
    let death = include_str!("death.rs");
    let arrived = body_of(
        death,
        "pub fn arrived(g: &mut Game, server: &Server, id: Id) {",
    );
    assert!(arrived.contains("if at_spot(&p, f.spot)"), "{arrived}");
    assert!(
        !arrived.contains("teleport("),
        "only the fallback `stand` moves him"
    );
}

/// The world a respawn at a spot goes to: the main world, or his group's Level 37 world when the
/// spot is in it and the world exists; never made in the handler.
#[test]
fn the_respawn_world_is_main_or_his_groups_existing_one() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L0));
    let main = g.worlds.main.clone();
    assert_eq!(
        super::worlds::respawn_world(&g, 1, (80.5, 65.0, 19.5)).as_deref(),
        Some(main.as_str())
    );
    let l37 = geom::level_spawn(Level::L37);
    assert_eq!(
        super::worlds::respawn_world(&g, 1, (l37.x, l37.y, l37.z)),
        None,
        "no group world yet: the engine's own choice, never made here"
    );
}

/// The city is a level of the game like the others at run time: never rebuilt (always
/// ready, so a walk or a teleport into it is not refused), its entry narrated once per session.
#[test]
fn the_city_is_ready_and_narrated_once() {
    let g = game();
    assert!(!g.unavailable(Level::L188));
    assert_eq!(g.level_state(Level::L188), super::LevelState::Ready);
    let mut s = crate::story::Story::default();
    assert!(s.first_entry(Level::L188));
    assert!(!s.first_entry(Level::L188));
    s.reset_level_session(Level::L188);
    assert!(s.first_entry(Level::L188), "a new session");
}

/// A player who reached the city keeps his seat there, also after walking back onto
/// Level 4's side; a member who rejoins his party goes where its stop is. The line holds
/// the first member who reaches it on Level 4's side; the party's stop is the city only once every
/// member who plays in Level 4 reached it.
#[test]
fn the_party_stop_is_the_city_once_the_whole_party_reached_the_line() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L4));
    for id in [1, 2, 3] {
        let p = g.store.entry(id);
        p.unlocked = true;
        p.l0_done = true;
        p.l37_done = true;
        p.story_completed = true;
    }
    let (l4, city) = (Stop::Level(Level::L4), Stop::Level(Level::L188));
    assert_eq!(super::flow::alive_stop(&g, 3), Some(l4));
    let line = (
        f64::from(crate::build::level188::BORDER_X) - 0.5,
        73.0,
        f64::from(crate::build::level188::SKYWALK_Z) + 0.5,
    );
    for id in [1, 2, 3] {
        g.online.get_mut(&id).unwrap().pos = line;
    }
    // Member 2 reaches the line first: it holds him; the party is still in Level 4.
    let session = g.parties.session_of(2).unwrap();
    assert_eq!(
        super::one_stop::reach(&mut g, 2, l4),
        super::one_stop::Gate::Wait { new: true }
    );
    assert!(g.city.party(session).is_none());
    assert_eq!(super::flow::alive_stop(&g, 3), Some(l4));
    // Members 1 and 3 reach it: the party's stop is the city, and they walk on.
    assert_eq!(
        super::one_stop::reach(&mut g, 1, l4),
        super::one_stop::Gate::Wait { new: true }
    );
    assert!(matches!(
        super::one_stop::reach(&mut g, 3, l4),
        super::one_stop::Gate::Go(_)
    ));
    g.set_area(2, Area::Level(Level::L188));
    assert_eq!(super::flow::alive_stop(&g, 3), Some(city));
    assert_eq!(
        g.seat_of(1).map(|s| s.stop),
        Some(city),
        "his party is in the city"
    );
    // Member 2 walks back: nothing changes.
    g.city.player_reached(2);
    g.set_area(2, Area::Level(Level::L4));
    assert_eq!(g.seat_of(2).map(|s| s.stop), Some(city));
    // One who has not finished Level 4 stays where he is.
    g.store.entry(1).story_completed = false;
    assert_eq!(g.seat_of(1).map(|s| s.stop), Some(l4));
}

/// A new run's way in is the landing: three blocks above the first room's carpet, the
/// room's lights dark for his party for a second, two seconds of flicker, lit for good; no title;
/// the bar ten seconds later. A second member of the party landing meanwhile does not start the
/// lights again, and the landing is used up: his next arrival is at the spawn.
#[test]
fn a_new_run_lands_in_the_dark_and_the_lights_flicker_on() {
    use super::{Entering, Job};
    use crate::start::{LANDING_BAR_TICKS, LANDING_FLICKER, landing_lights, landing_spot};
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    for id in [1, 2] {
        super::flow::lands_anew(&mut g, id);
    }
    g.tick = 500;
    let spawn = geom::level_spawn(Level::L0);
    let spot = super::flow::way_in(&mut g, 1, Level::L0, spawn);
    assert_eq!(spot, landing_spot());
    assert_eq!(spot.y, spawn.y + 3.0);
    assert_eq!(g.online[&1].entering, None, "used up");
    assert_eq!(g.online[&1].bar_from, 500 + LANDING_BAR_TICKS);
    assert!(!g.story(1).first_entry(Level::L0), "no title");
    let lights = landing_lights(&g.light_table);
    assert!(
        lights.len() >= 4,
        "the first room has its lights: {}",
        lights.len()
    );
    let view = (g.parties.session_of(1).unwrap(), Stop::Level(Level::L0));
    let lamp = g.states[usize::from(crate::palette::REDSTONE_LAMP)];
    assert!(
        lights.iter().all(|p| g.fake.get(&view, *p) == Some(lamp)),
        "dark"
    );
    g.tick += 5;
    assert_eq!(
        super::flow::way_in(&mut g, 2, Level::L0, spawn),
        landing_spot()
    );
    let mut steps = Vec::new();
    let mut bars = Vec::new();
    for _ in 0..=LANDING_BAR_TICKS + 5 {
        g.tick += 1;
        for job in g.due() {
            match job {
                Job::FakeChange { view: v, changes } => {
                    assert_eq!(v, view);
                    steps.push((g.tick - 500, changes[0].1.is_none()));
                    g.fake_change(v, &changes);
                }
                Job::LandingBar { id } => bars.push((g.tick - 500, id)),
                _ => {}
            }
        }
    }
    assert_eq!(steps, LANDING_FLICKER.to_vec(), "one flicker for the party");
    assert!(
        lights.iter().all(|p| g.fake.get(&view, *p).is_none()),
        "lit"
    );
    assert_eq!(bars, vec![(200, 1), (205, 2)]);
    assert_eq!(super::flow::way_in(&mut g, 1, Level::L0, spawn), spawn);
    g.online.get_mut(&1).unwrap().entering = Some(Entering::Landing);
    assert_eq!(
        super::flow::way_in(&mut g, 1, Level::L37, geom::level_spawn(Level::L37)),
        geom::level_spawn(Level::L37),
        "a landing is Level 0's only"
    );
}

/// Only a new run lands: the fresh join (not one that takes up a kept run by
/// `/continue`) and the fresh start after a drop whose party is gone; a rejoin to the party, a
/// respawn and `/continue` never set it, and a landing the join did not use is not kept.
#[test]
fn only_a_new_run_lands() {
    let flow = include_str!("flow.rs");
    let joined = flow
        .split("pub fn joined_with(")
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap();
    assert!(joined.contains("if g.continuing.contains(&id) {\n        queue_join(g, id, JoinEntry::Continue, expected);\n    } else {\n        lands_anew_with(g, id, expected);"));
    let back = include_str!("runs.rs")
        .split("pub fn back(")
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap();
    assert_eq!(back.matches("lands_anew(").count(), 1);
    assert!(back.find("lands_anew(") < back.find("flow::refresh_entity("));
    assert!(!body_of(flow, "pub fn respawned(").contains("lands_anew"));
}

/// Each party has its own lit sign, its own door and its own blinds, all by
/// fake blocks of its own view; an open door takes only its own party through, to the stair's
/// foot, facing the same way.
#[test]
fn level4s_exit_and_blinds_are_each_partys_own() {
    use crate::geom::{FLOOR_Y, L4_EXITS, L4_SIGN_Y, l4_world};
    use crate::palette::{AIR, BLINDS, EXIT_SIGN_LIT};
    let mut g = game();
    let l4 = Area::Level(Level::L4);
    for (ids, group) in [([1, 2], 0x41), ([3, 4], 0x42)] {
        for id in ids {
            let mut o = Online::new(format!("P{id}"), Lang::En, i32::try_from(id).unwrap(), l4);
            o.pos = (620.5, 65.0, 112.5);
            g.online.insert(id, o);
            g.parties.start_group(id, group, &ids, 0);
        }
    }
    let (a, b) = (
        g.parties.session_of(1).unwrap(),
        g.parties.session_of(3).unwrap(),
    );
    assert_ne!(a, b);
    assert_eq!(g.parties.session_of(2), Some(a));
    assert!(super::level4::begin(&mut g, a));
    assert!(super::level4::begin(&mut g, b));
    assert!(!super::level4::begin(&mut g, a), "once a run");
    let lit_a = g.l4.exit(a).unwrap().lit();
    let shown = |g: &Game, s: u64, b: u16| {
        super::level4::view(g, s)
            .into_iter()
            .filter(|(_, v)| *v == Some(b))
            .count()
    };
    let lit = u16::from(EXIT_SIGN_LIT);
    assert_eq!(shown(&g, a, lit), 2, "one sign lit, two blocks");
    assert_eq!(shown(&g, b, lit), 2);
    let sign = L4_EXITS[lit_a].door[0];
    assert!(
        super::level4::view(&g, a).contains(&(l4_world((sign.0, L4_SIGN_Y, sign.1)), Some(lit)))
    );
    // Party A opens its door; B's stays shut.
    let now = g.tick;
    assert_eq!(
        g.l4.exit_mut(a).unwrap().look(now, true, true),
        crate::level4::Look::Opened(lit_a)
    );
    assert!(super::level4::exit_open(&g, 1) && super::level4::exit_open(&g, 2));
    assert!(!super::level4::exit_open(&g, 3));
    assert_eq!(shown(&g, a, u16::from(AIR)), 4, "its door stands open");
    assert_eq!(shown(&g, b, u16::from(AIR)), 0);
    // Into A's dark lobby: the stair's foot, facing the same way. B's member goes nowhere.
    let e = &L4_EXITS[lit_a];
    let (lx, lz) = ((e.lobby[0] + e.lobby[2]) / 2, e.lobby[1] + 1);
    let (wx, _, wz) = l4_world((lx, FLOOR_Y + 1, lz));
    let inside = (
        f64::from(wx) + 0.5,
        f64::from(FLOOR_Y + 1),
        f64::from(wz) + 0.5,
    );
    let spot = super::level4::through_the_door(&g, 2, inside, (35.0, 4.0)).unwrap();
    assert_eq!((spot.yaw, spot.pitch), (35.0, 4.0));
    assert_eq!(spot, crate::level4::stair_foot(35.0, 4.0));
    assert_eq!(
        super::level4::through_the_door(&g, 3, inside, (0.0, 0.0)),
        None
    );
    // The blinds: B pulls; only B's window shows them.
    let blinds = u16::from(BLINDS);
    assert!(g.l4.pull(b, g.tick));
    assert_eq!(shown(&g, b, blinds), 88 * 3);
    assert_eq!(shown(&g, a, blinds), 0);
    // A run ends with its party's last member out of Level 4.
    g.l4.retain(|s| s == b);
    assert!(g.l4.exit(a).is_none() && !super::level4::exit_open(&g, 1));
}

// ------------------------------------------------------------------ a death ends in the lobby

/// The jobs due on the next tick (a fresh game's tick is 0, so a job queued with delay 1 is due at 1).
fn due_next(g: &mut Game) -> Vec<super::Job> {
    g.tick = 1;
    g.due()
}

/// After a death on each level (Level 0, the Echo Maze, 37, 4, 188) and with no choice
/// made: the engine's respawn puts him where he died, in the stop he died in, and the paid respawn's
/// last checkpoint is in that stop too. Level 0's start is the place of nobody who died elsewhere.
#[test]
fn a_death_on_each_level_keeps_him_in_that_level_until_he_chooses() {
    for stop in crate::kit::STOPS {
        let mut g = game();
        party(&mut g, &[1], super::flow::stop_area(stop));
        let died = crate::kit::stop_start(stop);
        g.fall(1, stop, died);
        let s = respawn_spot(&g, 1);
        assert_eq!(s, died, "{stop:?}: no choice: where he died");
        assert_eq!(Area::at(s.x, s.y, s.z).stop(), Some(stop), "{stop:?}");
        let c = checkpoint(&g, 1, stop);
        assert_eq!(
            Area::at(c.x, c.y, c.z).stop(),
            Some(stop),
            "{stop:?}: the paid respawn's checkpoint"
        );
        if stop != Stop::Level(Level::L0) {
            for at in [s, c] {
                assert_ne!(
                    Area::at(at.x, at.y, at.z),
                    Area::Level(Level::L0),
                    "{stop:?}: never Level 0"
                );
            }
        }
        // His respawn queues his bar, nothing that would begin a run.
        super::flow::respawned(&mut g, 1);
        let jobs = due_next(&mut g);
        assert!(
            jobs.iter()
                .any(|j| matches!(j, super::Job::Fallen { id: 1 })),
            "{stop:?}: {jobs:?}"
        );
        assert!(
            !g.pending_joins.contains_key(&1)
                && !jobs
                    .iter()
                    .any(|j| matches!(j, super::Job::DiedOutside { .. })),
            "{stop:?}: {jobs:?}"
        );
    }
}

/// "Return to hub" from each level names the lobby's address (two servers) or the lobby's
/// world (one server); he is out of the game, so his leave is no drop and no seat is kept; and if he
/// dies again before the transfer took him, his respawn is no Level 0: it queues the lobby job.
#[test]
fn a_refused_move_to_the_lobby_keeps_the_death_and_party() {
    use strawberry_plugin_api::sub_servers::Refusal;

    let mut g = game();
    g.lobby = Some("Lobby".into());
    let stop = Stop::Level(Level::L0);
    let area = super::flow::stop_area(stop);
    party(&mut g, &[1, 2], area);
    g.fall(1, stop, crate::kit::stop_start(stop));
    let session = g.parties.session_of(1);
    for reason in [Refusal::NoPermission, Refusal::NotRunning, Refusal::Offline] {
        super::server_move::conclude_return(&mut g, None, 1, true, Err(reason));
        assert!(g.is_fallen(1));
        assert_eq!(g.area(1), area);
        assert_eq!(g.parties.session_of(1), session);
        assert_eq!(g.parties.session_of(2), session);
    }
    for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
        let key = "backrooms.lobby.refused";
        assert_ne!(crate::lang::text(lang, key, &[]), key);
    }
}

#[test]
fn return_to_hub_after_a_death_on_each_level_goes_to_the_lobby_never_to_level_0() {
    use super::death::{LobbyAt, leave_for_lobby};
    let l0 = geom::level_spawn(Level::L0);
    for stop in crate::kit::STOPS {
        let mut g = game();
        g.lobby = Some("Lobby".into());
        party(&mut g, &[1], super::flow::stop_area(stop));
        g.fall(1, stop, crate::kit::stop_start(stop));
        assert_eq!(g.second_button(1), Second::Lobby, "{stop:?}: alone");
        assert_eq!(
            leave_for_lobby(&mut g, 1),
            LobbyAt::Server("Lobby".into()),
            "{stop:?}"
        );
        assert!(!g.is_fallen(1), "{stop:?}");
        assert_eq!(g.area(1), Area::Office, "{stop:?}");
        assert!(!g.dropped.contains_key(&1), "{stop:?}: no drop");
        assert_eq!(g.keep_run(1), None, "{stop:?}: no seat");
        // A second death before the transfer took him: the spot is no Level 0 start, and the job is
        // the lobby's, never a reconcile into a new run.
        let s = respawn_spot(&g, 1);
        assert_ne!((s.x, s.y, s.z), (l0.x, l0.y, l0.z), "{stop:?}");
        super::flow::respawned(&mut g, 1);
        let jobs = due_next(&mut g);
        assert!(
            jobs.iter()
                .any(|j| matches!(j, super::Job::DiedOutside { id: 1 })),
            "{stop:?}: {jobs:?}"
        );
        assert!(!g.pending_joins.contains_key(&1), "{stop:?}: {jobs:?}");
        // One server: the lobby's world, no transfer.
        let mut g = game();
        g.one_server = Some(super::one_server::OneServer {
            lobby_world: "world".into(),
            lobby_script: "backrooms-lobby".into(),
        });
        party(&mut g, &[2], super::flow::stop_area(stop));
        g.fall(2, stop, crate::kit::stop_start(stop));
        assert_eq!(leave_for_lobby(&mut g, 2), LobbyAt::World, "{stop:?}");
    }
}

/// A death with no run to fall in (outside every stop: the office, or between levels)
/// ends in the lobby too: his respawn is in the office's room, and the job is the lobby's; a spectator
/// and a fallen player keep their own jobs.
#[test]
fn a_death_outside_every_stop_ends_in_the_lobby_never_in_a_new_run() {
    let l0 = geom::level_spawn(Level::L0);
    let office = geom::office_spawn();
    for area in [Area::Office, Area::Elsewhere] {
        let mut g = game();
        party(&mut g, &[1], area);
        done_l0(&mut g, 1);
        let s = respawn_spot(&g, 1);
        assert_eq!((s.x, s.y, s.z), (office.x, office.y, office.z), "{area:?}");
        assert_ne!((s.x, s.y, s.z), (l0.x, l0.y, l0.z), "{area:?}");
        super::flow::respawned(&mut g, 1);
        let jobs = due_next(&mut g);
        assert!(
            jobs.iter()
                .any(|j| matches!(j, super::Job::DiedOutside { id: 1 })),
            "{area:?}: {jobs:?}"
        );
        assert!(
            !g.pending_joins.contains_key(&1)
                && !jobs.iter().any(|j| matches!(j, super::Job::Fallen { .. })),
            "{area:?}: {jobs:?}"
        );
    }
    // His party plays on in Level 0: still no new run for him, nor a landing in their stop.
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    g.online.get_mut(&1).unwrap().area = Area::Elsewhere;
    let s = respawn_spot(&g, 1);
    assert_eq!((s.x, s.y, s.z), (office.x, office.y, office.z));
    super::flow::respawned(&mut g, 1);
    let jobs = due_next(&mut g);
    assert!(
        jobs.iter()
            .any(|j| matches!(j, super::Job::DiedOutside { id: 1 })),
        "{jobs:?}"
    );
    // The spectator choice: a member watching his group keeps his own job and spot.
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    let living = [crate::spectate::Living {
        id: 1,
        online: true,
        pos: (40.5, 65.0, 41.5),
    }];
    assert!(g.spectators.died(2, Stop::Level(Level::L0), (0.0, 0.0, 0.0), &living));
    let beside = respawn_spot(&g, 2);
    assert_eq!((beside.x, beside.y, beside.z), (40.5, 65.0, 41.5));
    super::flow::respawned(&mut g, 2);
    let jobs = due_next(&mut g);
    assert!(
        jobs.iter()
            .any(|j| matches!(j, super::Job::Spectate { id: 2 })),
        "{jobs:?}"
    );
    assert!(
        !jobs
            .iter()
            .any(|j| matches!(j, super::Job::DiedOutside { .. })),
        "{jobs:?}"
    );
}

/// In the Dark each member's party is shown one invisible light ahead of him on his way
/// to the pit room, through the fake-block layer; as he walks it moves with him (the old place is
/// given back, the new one lit); two members have two; a party that left the Dark has none.
#[test]
fn the_dark_shows_each_member_a_light_ahead_of_him() {
    use crate::echo_maze::{ENTRY, guide};
    let maze = Area::Section(geom::Section::EchoMaze);
    let mut g = game();
    party(&mut g, &[1, 2], maze);
    let session = g.parties.session_of(1).unwrap();
    let view = (session, Stop::Section(geom::Section::EchoMaze));
    let light = g.states[usize::from(crate::palette::LIGHT_11)];
    let feet = |x: i32, z: i32| (f64::from(x) + 0.5, 65.0, f64::from(z) + 0.5);
    #[allow(clippy::cast_possible_truncation)]
    let (ex, ez) = (ENTRY.0.floor() as i32, ENTRY.2.floor() as i32);
    let first = guide().light(ex, ez).unwrap();
    super::flow::maze_guide(&mut g, &[(1, feet(ex, ez))]);
    assert_eq!(g.fake.get(&view, first), Some(light));
    assert_eq!(g.maze_lights[&session].len(), 1);
    // He stands still: nothing changes. Then he walks on to where his way's next block is.
    super::flow::maze_guide(&mut g, &[(1, feet(ex, ez))]);
    assert_eq!(g.fake.get(&view, first), Some(light));
    let next = (ex..=ex + 1)
        .flat_map(|x| (ez..=ez + 1).map(move |z| (x, z)))
        .find(|&(x, z)| {
            guide()
                .steps(x, z)
                .is_some_and(|s| Some(s) < guide().steps(ex, ez))
        })
        .unwrap();
    let second = guide().light(next.0, next.1).unwrap();
    assert_ne!(first, second);
    super::flow::maze_guide(&mut g, &[(1, feet(next.0, next.1))]);
    assert_eq!(g.fake.get(&view, first), None, "the old place is the world's again");
    assert_eq!(g.fake.get(&view, second), Some(light));
    // His friend, still at the entry, has his own light; the party sees both.
    super::flow::maze_guide(&mut g, &[(1, feet(next.0, next.1)), (2, feet(ex, ez))]);
    assert_eq!(g.fake.get(&view, first), Some(light));
    assert_eq!(g.fake.get(&view, second), Some(light));
    assert_eq!(g.maze_lights[&session].len(), 2);
    // Nobody of the party is in the Dark any more: its lights go.
    super::flow::maze_guide(&mut g, &[]);
    assert_eq!(g.fake.get(&view, first), None);
    assert_eq!(g.fake.get(&view, second), None);
    assert!(g.maze_lights.is_empty());
    // The trail of sparks behind a member is gone from the game.
    let flow = include_str!("flow.rs");
    let tick = &flow[flow.find("pub fn maze_tick(").unwrap()..];
    let tick = &tick[..tick.find("\n}\n").unwrap()];
    assert!(!tick.contains("spawn_particles") && tick.contains("maze_guide(g, &here)"));
}

/// One run, one objective bar. A boss bar is the server's own handle and no host test
/// can make one, so this reads the paths: a bar is made only for a player who has none, shown only
/// to him, kept in one place and taken off when that place lets go of it. The other way to two bars
/// was a script restart leaving the old ones (a server bug, since fixed).
#[test]
fn one_run_shows_one_objective_bar_to_its_own_player_only() {
    let flow = include_str!("flow.rs").replace("\r\n", "\n");
    let body = |head: &str| {
        let from = &flow[flow.find(head).unwrap()..];
        &from[..from.find("\n}\n").unwrap()]
    };
    let show = body("pub fn show_bar(");
    assert_eq!(show.matches("BossBar::new(").count(), 1);
    let existing = show
        .find("if let Some(existing) = g.bars.get(&id) {")
        .unwrap();
    let made = show.find("BossBar::new(").unwrap();
    assert!(show[existing..made].contains("return;"), "kept, not made again");
    assert!(show[made..].contains("g.bars.insert(id, new);"));
    // Both additions are of the player the bar is kept under.
    assert_eq!(show.matches(".add_player(p)").count(), 2);
    assert_eq!(show.matches(".add_player(").count(), 2);
    assert_eq!(show.matches("= player(server, id)").count(), 2);
    let hide = body("pub fn hide_bar(");
    assert!(hide.contains("g.bars.remove(&id)") && hide.contains("bar.remove_all();"));

    // No other path of the game writes the bars, and a clean unload takes every one off.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (mut made, mut kept, mut dropped) = (0, 0, 0);
    for dir in [src.clone(), src.join("game")] {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "rs")
                || path.file_name().is_some_and(|n| n == "run_tests.rs")
            {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            made += code.matches("BossBar::new(").count();
            kept += code.matches(".bars.insert(").count();
            dropped += code.matches(".bars.remove(").count();
        }
    }
    assert_eq!((made, kept, dropped), (1, 1, 1));
    let unload = include_str!("../lib.rs").replace("\r\n", "\n");
    let all = &unload[unload.find("for bar in g.bars.values() {").unwrap()..];
    assert!(all[..all.find('}').unwrap()].contains("bar.remove_all();"));
}

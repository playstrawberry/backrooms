//! Tests only: declared under #[cfg(test)] in game/mod.rs.
//! The fixes that came out of a review, without a server.

use std::sync::Arc;

use super::{Area, Game, Online};
use crate::build::Template;
use crate::data::{Id, Store};
use crate::geom::Level;
use crate::lang::Lang;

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

/// `ids` online in `area` (entity id = player id), one session.
fn party(g: &mut Game, ids: &[Id], area: Area) {
    for id in ids {
        let o = Online::new(
            format!("P{id}"),
            Lang::En,
            i32::try_from(*id).unwrap(),
            area,
        );
        g.online.insert(*id, o);
        g.store.entry(*id).name = format!("P{id}");
        g.parties.start_group(*id, 0x77, ids, 0);
    }
}

fn body_of<'a>(src: &'a str, head: &str) -> &'a str {
    src.split(head)
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap_or_else(|| panic!("{head}"))
}

// ------------------------------------------------------------------ the wind charge

/// A projectile launched by a player of the game is refused (the game itself launches none); one
/// with no shooter, or by an entity that is not a player of the game, is left alone.
#[test]
fn a_players_projectile_is_refused() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L0));
    party(&mut g, &[2], Area::Level(Level::L37));
    assert!(super::flow::launch_refused(&g, Some(1)));
    assert!(super::flow::launch_refused(&g, Some(2)));
    assert!(!super::flow::launch_refused(&g, Some(99)));
    assert!(!super::flow::launch_refused(&g, None));
}

/// The swap key does not move a tagged charge to the off hand, and the launch handler is
/// registered; both handlers cancel.
#[test]
fn the_charge_stays_out_of_the_off_hand() {
    let events = include_str!("events.rs");
    let swap = body_of(
        events,
        "impl EventHandler<PlayerSwapHandsEvent> for SwapHands {",
    );
    for part in [
        "get_item_in_hand(Hand::Right)",
        "get_off_hand()",
        "host::TAG_WIND_CHARGE",
        "event.cancelled = true",
    ] {
        assert!(swap.contains(part), "{part}");
    }
    let launch = body_of(
        events,
        "impl EventHandler<ProjectileLaunchEvent> for Launch {",
    );
    assert!(launch.contains("flow::launch_refused(g, event.shooter_id)"));
    assert!(launch.contains("event.cancelled = true"));
    let register = body_of(events, "pub fn register(context: &Context) -> Result<()> {");
    assert!(register.contains("PlayerSwapHandsEvent, _>(\n        SwapHands,"));
    assert!(register.contains("ProjectileLaunchEvent, _>(\n        Launch,"));
}

/// No charge goes on past Level 0: the game's move out of it takes them with the compass.
#[test]
fn no_charge_after_level0() {
    let level0 = include_str!("level0.rs");
    let leaves = body_of(level0, "pub fn leaves_level0(");
    assert!(leaves.contains("host::remove_tagged(p, host::TAG_WIND_CHARGE);"));
}

// ------------------------------------------------------------------ the death rules

fn fall(g: &mut Game, id: Id, level: Level) {
    let spot = crate::geom::level_spawn(level);
    g.fall(id, crate::spectate::Stop::Level(level), spot);
}

/// A run that ended in death while he played alone is over for good: no seat, `/continue` finds
/// nothing and says why; a fresh game clears that line.
#[test]
fn a_death_alone_ends_the_run_for_good() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    g.progress_mut(1).l0_done = true;
    assert!(g.alone(1));
    fall(&mut g, 1, Level::L37);
    assert!(g.keep_run(1).is_none(), "a dead player keeps no seat");
    assert!(g.end_dead_run(1), "alone");
    assert!(!g.has_seat(1));
    assert_eq!(g.continue_check(1), crate::runs::Continue::Nothing);
    assert_eq!(g.nothing_key(1), "backrooms.death.alone_over");
    // The bar's "Return to hub" and a leave while dead both end it this way, and say it.
    let death = include_str!("death.rs");
    let to_lobby = body_of(
        death,
        "fn died_to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id) {",
    );
    assert!(
        to_lobby.contains("return_to_lobby(g, server, p, id, true);"),
        "{to_lobby}"
    );
    let finish = body_of(death, "pub(super) fn finish_lobby_departure(");
    assert!(finish.contains("g.end_dead_run(id)"), "{finish}");
    assert!(finish.contains("\"backrooms.death.alone_over\""));
    // The story's end goes to the lobby by `to_lobby` too, and is no death.
    assert!(death.contains("bar::LOBBY if second == Second::Lobby => died_to_lobby("));
    assert!(
        !body_of(
            death,
            "pub(super) fn to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id) {"
        )
        .contains("end_dead_run")
    );
    assert!(
        body_of(death, "pub fn quit(g: &mut Game, p: &Player, id: Id) {")
            .contains("g.end_dead_run(id)")
    );
    // `/continue` (the game's and the lobby's) says it instead of "nothing".
    assert!(include_str!("runs.rs").contains("g.nothing_key(id)"));
    assert!(include_str!("one_server.rs").contains(".nothing_key(id)"));
    // A fresh game: the line goes.
    let flow = include_str!("flow.rs");
    assert!(flow.contains("g.died_alone.remove(&id);"));
}

/// A death in a party is no death alone: the line is not his.
#[test]
fn a_death_in_a_party_is_not_alone() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    assert!(!g.alone(1));
    fall(&mut g, 1, Level::L0);
    assert!(!g.end_dead_run(1));
    assert_eq!(g.nothing_key(1), "backrooms.run.nothing");
}

/// A dead member who left for the lobby comes back to his party's game (as a spectator, still
/// dead) only while a member is alive in it; with the whole party dead there is no way back.
#[test]
fn a_dead_member_comes_back_only_to_a_living_party() {
    let mut g = game();
    party(&mut g, &[1, 2, 3], Area::Level(Level::L0));
    let session = g.parties.session_of(1).unwrap();
    fall(&mut g, 1, Level::L0);
    g.online.remove(&1);
    assert!(super::runs::runs_now(&g, session, 1), "friends alive");
    fall(&mut g, 2, Level::L0);
    assert!(super::runs::runs_now(&g, session, 1), "one friend alive");
    fall(&mut g, 3, Level::L0);
    assert!(
        !super::runs::runs_now(&g, session, 1),
        "the whole party is dead: no join"
    );
    // One who left alive still comes back to a party whose members are all dead (he is alive).
    g.fallen.remove(&1);
    assert!(super::runs::runs_now(&g, session, 1));
    // He comes back dead, a spectator: never alive, never with his body.
    assert_eq!(
        crate::runs::back_as(true, crate::spectate::Stop::Level(Level::L0), 0, true),
        crate::runs::ReturnAs::Dead
    );
    // The lobby's `/continue` asks the same before he goes in, and says why he stays.
    let lobby = include_str!("one_server.rs");
    assert!(lobby.contains("super::runs::runs_now(g, session, id)"));
    assert!(lobby.contains("\"backrooms.continue.party_dead\""));
}

// ------------------------------------------------------------------ clue nodes

/// A clue node counts only for a player whose area is the node's level: a click on a Level 0
/// node from the office or from Level 37 does nothing.
#[test]
fn a_node_counts_only_from_its_level() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L0));
    party(&mut g, &[2], Area::Office);
    party(&mut g, &[3], Area::Level(Level::L37));
    assert!(super::flow::may_click_node(&g, 1, Level::L0));
    assert!(!super::flow::may_click_node(&g, 2, Level::L0));
    assert!(!super::flow::may_click_node(&g, 3, Level::L0));
    assert!(super::flow::may_click_node(&g, 3, Level::L37));
    let flow = include_str!("flow.rs");
    let click = body_of(flow, "pub fn click_node(");
    let gate = click
        .find("if !may_click_node(g, id, level) {")
        .expect("the gate");
    assert!(
        gate < click.find("activate_node(").unwrap(),
        "before anything counts"
    );
}

// ------------------------------------------------------------------ the paid ledger

/// The ledger sells only while it can write what it sells: not with no file (a damaged
/// `paid.tsv` at load is kept and gives none), not at its player bound, and the press asks it.
#[test]
fn a_blocked_ledger_sells_nothing() {
    use crate::data::{MAX_PAID_PLAYERS, Paid};
    let damaged = Paid::default();
    assert!(!damaged.may_sell(), "no file: nothing is sold");
    let mut fine = Paid::default();
    fine.file = "data/paid.tsv".into();
    assert!(fine.may_sell());
    let mut text = String::from("backrooms-demo paid 1\n");
    for n in 0..MAX_PAID_PLAYERS {
        text.push_str(&format!(
            "r\t{}\t1\n",
            crate::data::id_to_string(u128::try_from(n + 1).unwrap())
        ));
    }
    text.push_str("orders\no1\n");
    let mut full = Paid::from_text(&text).unwrap();
    full.file = "data/paid.tsv".into();
    assert!(!full.may_sell(), "at its bound");
    let shop = include_str!("shop.rs");
    let press = body_of(
        shop,
        "pub fn press(g: &mut Game, server: &Server, p: &Player, id: Id) {",
    );
    assert!(press.contains("g.paid.may_sell()"), "{press}");
    assert!(press.contains("Click::Unavailable =>"));
    // A damaged file at load is kept: its path is never set, so nothing is written over it.
    let lib = include_str!("../lib.rs");
    let load = body_of(lib, "fn load_paid() -> data::Paid {");
    assert!(load.contains("Err(problem) =>"));
}

// ------------------------------------------------------------------ runs and crashes

/// The seat for `/continue` is kept at each stop the run reaches (a level or a section entered),
/// not only at a quit: a crash costs at most the current stop.
#[test]
fn a_run_is_kept_at_each_stop() {
    let flow = include_str!("flow.rs");
    let arrival = flow
        .split("Job::Arrival { id, level, ambient } => {")
        .nth(1)
        .and_then(|r| r.split("\n        }\n").next())
        .unwrap();
    let gate = arrival.find("if !g.in_level(id, level) {").unwrap();
    assert!(
        arrival.find("g.keep_run(id);").is_some_and(|k| k > gate),
        "{arrival}"
    );
    let section = body_of(
        flow,
        "fn section_arrival(g: &mut Game, server: &Server, id: Id, section: geom::Section) {",
    );
    assert!(section.contains("g.keep_run(id);"), "{section}");
    // What a keep at a stop leaves: his seat, as a quit would.
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    g.progress_mut(1).l0_done = true;
    assert!(g.keep_run(1).is_some());
    assert!(g.has_seat(1));
}

/// His death takes his kept seat at once (a crash while he is dead never brings him back alive at
/// his last stop); a paid respawn's arrival keeps it again.
#[test]
fn a_death_takes_the_kept_seat() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    g.progress_mut(1).l0_done = true;
    g.keep_run(1);
    g.runs_dirty = false;
    fall(&mut g, 1, Level::L37);
    assert!(!g.has_seat(1));
    assert!(g.runs_dirty, "the runs file is written again");
    assert_eq!(g.continue_check(1), crate::runs::Continue::Nothing);
    // Without a session (a dev server) too.
    let mut g = game();
    g.online.insert(
        2,
        Online::new("P2".into(), Lang::En, 2, Area::Level(Level::L37)),
    );
    g.progress_mut(2).l0_done = true;
    g.keep_run(2);
    assert!(g.has_seat(2));
    fall(&mut g, 2, Level::L37);
    assert!(!g.has_seat(2));
}

/// A damaged players file blocks only itself: the runs file is still saved.
#[test]
fn a_damaged_players_file_still_saves_the_runs() {
    let mut g = game();
    g.save_blocked = true;
    g.mark_dirty();
    let files: Vec<String> = g.snapshot().into_iter().map(|(p, _)| p).collect();
    assert_eq!(files, [super::RUNS_FILE]);
}

// ------------------------------------------------------------------ the save's cost

/// A join dirties only the players file, and its `last_seen` at most once a minute: a busy server
/// does not rewrite the runs at every join, nor the players at every rejoin.
#[test]
fn a_join_rewrites_only_the_players_and_not_often() {
    let mut g = game();
    g.seen(1, "P1", 1_000);
    let files: Vec<String> = g.snapshot().into_iter().map(|(p, _)| p).collect();
    assert_eq!(files, ["data/x"], "a new player: the players only");
    g.seen(1, "P1", 1_030);
    assert!(g.snapshot().is_empty(), "back within the minute: nothing");
    assert_eq!(g.progress(1).last_seen, 1_000, "kept until it is written");
    g.seen(1, "P1", 1_000 + super::SEEN_PERIOD_SECS);
    assert_eq!(g.snapshot().len(), 1);
    g.seen(1, "P1b", 1_000 + super::SEEN_PERIOD_SECS + 1);
    assert_eq!(g.snapshot().len(), 1, "a new name is written at once");
    assert_eq!(g.progress(1).name, "P1b");
    // `mark_dirty` still writes both (a progress change marks only the players now).
    g.mark_dirty();
    assert_eq!(g.snapshot().len(), 2);
    // The join uses it.
    let flow = include_str!("flow.rs");
    let join = body_of(flow, "pub fn joined_with(");
    assert!(join.contains("g.seen(id, &name, now);"), "{join}");
    assert!(!join.contains("entry.last_seen ="));
}

/// A file the server is still writing is left out of the save and stays dirty (no
/// second job for it); the other file is taken; a failed write makes its file dirty again, and
/// only that one.
#[test]
fn a_file_still_being_written_stays_dirty_and_a_failed_one_is_written_again() {
    let mut g = game();
    g.mark_dirty();
    let busy = |p: &str| p == "data/x";
    let files: Vec<String> = g.snapshot_except(busy).into_iter().map(|(p, _)| p).collect();
    assert_eq!(files, [super::RUNS_FILE], "the players file is still being written");
    assert!(g.dirty && !g.runs_dirty);
    assert!(g.snapshot_except(busy).is_empty(), "no second write while the first runs");
    assert_eq!(g.snapshot_except(|_| false).len(), 1, "taken once it is done");
    assert!(!g.dirty);
    g.mark_file_dirty(super::RUNS_FILE);
    assert!(g.runs_dirty && !g.dirty, "a failed runs write: the runs only");
    g.mark_file_dirty("data/x");
    assert!(g.dirty);
    let lib = include_str!("../lib.rs");
    let save = body_of(lib, "fn save_now() {");
    assert!(save.contains("writes.poll()") && save.contains("g.snapshot_except(busy)"));
    let take = body_of(lib, "fn take_files");
    assert!(take.contains("g.mark_file_dirty(path)") && take.contains("forget_acknowledged("));
    // The unload writes in its call, its result known (`game::writes::at_unload`).
    let unload = body_of(lib, "fn on_unload(");
    assert!(unload.contains("save_at_unload();") && !unload.contains("save_now();"));
    let last = body_of(lib, "fn save_at_unload() {");
    assert!(last.contains("game::save_durably(&path, &text)") && last.contains("snapshot_at_unload"));
    // At unload: a busy file is taken with its text, and says whether it changed since its write
    // started (the dirty flag the periodic save left on it).
    let mut g = game();
    g.mark_dirty();
    assert_eq!(g.snapshot_except(|p| p == "data/x").len(), 1, "the runs");
    let files = g.snapshot_at_unload(|p| p == super::RUNS_FILE);
    let taken: Vec<(&str, bool)> = files.iter().map(|(p, _, c)| (p.as_str(), *c)).collect();
    assert_eq!(taken, [("data/x", true), (super::RUNS_FILE, false)]);
    assert!(!g.dirty && !g.runs_dirty);
    assert!(g.snapshot_at_unload(|_| false).is_empty(), "nothing changed, nothing runs");
}

/// A progress change dirties only the players file, a run's change only the runs file:
/// neither is rewritten for the other's change.
#[test]
fn a_progress_change_dirties_only_the_players_and_a_run_only_the_runs() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    g.dirty = false;
    g.runs_dirty = false;
    assert!(!super::flow::finish_story(&mut g, 1), "nothing to finish yet");
    assert!(!g.dirty);
    g.store.entry(1).story_completed = true;
    assert!(super::flow::finish_story(&mut g, 1));
    assert!(g.dirty && !g.runs_dirty, "progress: the players only");
    g.dirty = false;
    g.progress_mut(1).l0_done = true;
    assert!(g.keep_run(1).is_some());
    assert!(g.runs_dirty && !g.dirty, "a kept run: the runs only");
    g.runs_dirty = false;
    g.end_run(1);
    assert!(!g.dirty, "a run's end: never the players");
    // Every saved change marks its own file; the old mark of both is left to tests.
    for (name, code) in [
        ("mod.rs", include_str!("mod.rs")),
        ("flow.rs", include_str!("flow.rs")),
        ("runs.rs", include_str!("runs.rs")),
        ("one_stop.rs", include_str!("one_stop.rs")),
        ("commands.rs", include_str!("commands.rs")),
    ] {
        // mod.rs: its own code, before its tests; the others have no test that marks both.
        let code = if name == "mod.rs" {
            code.split("#[cfg(test)]\nmod tests").next().unwrap()
        } else {
            code
        };
        let both = code.matches(".mark_dirty();").count();
        assert_eq!(both, usize::from(name == "mod.rs"), "{name}: only mark_file_dirty's fallback");
    }
}

/// The save is timed with the per-system timer, and a slow one is said.
#[test]
fn a_slow_save_is_said() {
    let mut g = game();
    let quick = std::time::Duration::from_micros(800);
    assert!(g.saved_in(quick, quick).is_none());
    let slow = std::time::Duration::from_millis(super::SLOW_SAVE_MS + 1);
    let line = g.saved_in(quick, slow).expect("a slow save is said");
    assert!(line.contains("save"), "{line}");
    let lib = include_str!("../lib.rs");
    let save = body_of(lib, "fn save_now() {");
    assert!(save.contains("saved_in("), "{save}");
}

// ------------------------------------------------------------------ the dead man

/// The dead man goes at unload, as the lobby's figures do (npc-lite's `remove` of his key), and
/// a create npc-lite refuses (a figure of his key left by a load that never unloaded: a crash) is
/// followed by that `remove` and one more create.
#[test]
fn the_dead_man_goes_at_unload_and_comes_back_at_load() {
    let r = super::level0::dead_man_remove_request();
    assert_eq!(r, r#"{"op":"remove","key":"dead_man"}"#);
    let mut g = game();
    g.l0.dead_man = Some(7);
    let sent = std::cell::RefCell::new(Vec::new());
    super::level0::remove_dead_man(&mut g, &mut |req: &str| {
        sent.borrow_mut().push(req.to_owned())
    });
    assert_eq!(*sent.borrow(), [r.clone()]);
    assert!(g.l0.dead_man.is_none());
    // Nothing to remove: nothing is sent.
    super::level0::remove_dead_man(&mut g, &mut |req: &str| {
        sent.borrow_mut().push(req.to_owned())
    });
    assert_eq!(sent.borrow().len(), 1);
    let lib = include_str!("../lib.rs");
    let unload = body_of(
        lib,
        "    fn on_unload(&self, context: Context) -> Result<()> {",
    );
    assert!(
        unload.contains("game::level0::remove_dead_man(&mut g,"),
        "{unload}"
    );
    let level0 = include_str!("level0.rs");
    let ensure = body_of(
        level0,
        "fn ensure_dead_man(g: &mut Game, p: &Player, at_door: bool) {",
    );
    assert!(ensure.contains("dead_man_remove_request()"), "{ensure}");
}

// ------------------------------------------------------------------ a death ends in the lobby

/// No respawn reconciles a dead player into a new run (that is a join's), and the places
/// that put a dead or a respawned player somewhere never name Level 0's start or a landing; the job
/// that takes the player without a bar to the lobby is wired and ends in the same `died_to_lobby` as
/// the bar's "Return to hub".
#[test]
fn a_respawn_never_begins_a_run_and_a_death_without_a_bar_goes_to_the_lobby() {
    let flow = include_str!("flow.rs");
    let respawned = body_of(flow, "pub fn respawned(g: &mut Game, id: Id) {");
    assert!(!respawned.contains("lands_anew"), "{respawned}");
    assert!(respawned.contains("Job::DiedOutside { id }"), "{respawned}");
    let spot = body_of(flow, "pub fn respawn_spot(g: &Game, id: Id) -> Spot {");
    for run in ["landing(", "Landing::", "stop_start", "level_spawn"] {
        assert!(!spot.contains(run), "{run}: {spot}");
    }
    assert!(
        flow.contains("Job::DiedOutside { id } => super::death::outside(g, server, id),"),
        "the job runs"
    );
    let death = include_str!("death.rs");
    let outside = body_of(
        death,
        "pub fn outside(g: &mut Game, server: &Server, id: Id) {",
    );
    assert!(
        outside.contains("died_to_lobby(g, server, &p, id)"),
        "{outside}"
    );
    // A fallen or a watching player is not this job's.
    assert!(outside.contains("g.fallen.contains_key(&id)"), "{outside}");
    assert!(
        outside.contains("g.spectators.is_spectating(id)"),
        "{outside}"
    );
    let target = body_of(death, "pub(super) fn lobby_at(g: &Game) -> LobbyAt {");
    assert!(target.contains("&g.lobby") && target.contains("LobbyAt::Server(target.clone())"));
}

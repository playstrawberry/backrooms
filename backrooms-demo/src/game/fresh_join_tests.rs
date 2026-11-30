//! Tests only: declared under #[cfg(test)] in game/mod.rs.
//! A new game from the lobby always starts fresh; only the lobby's `/continue` takes up a
//! kept run or puts a player who dropped back with his party. What a join decides, without a
//! server.

use std::collections::HashSet;
use std::sync::Arc;

use super::flow::{
    begin_run, fresh_landing_confirmed, lands_anew, lands_anew_with, takes_up_kept_run,
    waiting_for_fresh_party,
};
use super::runs::{Comeback, comeback};
use super::{Area, Entering, Game, Online};
use crate::build::Template;
use crate::data::{Id, Store};
use crate::geom::Level;
use crate::lang::Lang;
use crate::settings::Group;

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

fn online(id: Id, area: Area) -> Online {
    Online::new(format!("P{id}"), Lang::En, i32::try_from(id).unwrap(), area)
}

/// `ids` online in `area`, one session (a lobby group).
fn party(g: &mut Game, ids: &[Id], area: Area) {
    for id in ids {
        g.online.insert(*id, online(*id, area));
        g.store.entry(*id).name = format!("P{id}");
        g.parties.start_group(*id, 0x77, ids, 0);
    }
}

fn done_l0(g: &mut Game, id: Id) {
    let p = g.store.entry(id);
    p.unlocked = true;
    p.l0_done = true;
}

/// 1 and 2 play Level 0 together; 1's connection broke (what `runs::quit` and `runs::dropped`
/// leave behind: his seat kept away, the drop written down, his client gone) and 2 plays on, so
/// their game still runs. The session is the one they share.
fn dropped_from_a_running_game() -> (Game, u64) {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L0));
    done_l0(&mut g, 1);
    let session = g.parties.session_of(1).unwrap();
    g.parties.on_quit(1, 10, &|_| false);
    g.online.remove(&1);
    g.dropped.insert(1, session);
    (g, session)
}

/// A join as `flow::joined_with` takes it, without the server's calls: he is online, the comeback
/// is asked first (only a `/continue` without a group can say yes), and anything else is a new
/// run with its landing (the order is pinned by `the_join_asks_the_comeback_before_a_new_run`).
fn join(g: &mut Game, id: Id, ticket: Option<Group>, returning: bool) -> Comeback {
    g.online.insert(id, online(id, Area::Level(Level::L0)));
    let back = comeback(g, id, returning && ticket.is_none());
    if back == Comeback::Back {
        return back;
    }
    begin_run(g, id, ticket);
    if !g.continuing.contains(&id) {
        lands_anew(g, id);
    }
    back
}

/// (a) He dropped from his friends' running game and arrives from the lobby without a ticket (a
/// cookie request that failed, a Bedrock client, a plain launch): a new run at Level 0's landing,
/// his drop record gone, in none of the old session, nothing of the old run's flags.
#[test]
fn a_dropped_player_without_a_ticket_starts_fresh_and_is_not_in_the_old_session() {
    let (mut g, old) = dropped_from_a_running_game();
    assert!(g.progress(1).l0_done, "his old run had got past Level 0");
    assert_eq!(join(&mut g, 1, None, false), Comeback::Fresh);
    assert!(
        !g.dropped.contains_key(&1),
        "the record ends with the new game"
    );
    assert_eq!(g.parties.session_of(1), None, "on his own, in no session");
    assert!(!g.parties.same_session(1, 2));
    assert_eq!(g.parties.members_of(old), vec![2], "the old session is 2's");
    assert!(!g.progress(1).l0_done, "none of the old run's flags");
    assert_eq!(
        g.online[&1].entering,
        Some(Entering::Landing),
        "at Level 0's landing"
    );
    assert!(!g.continuing.contains(&1), "no run is taken up");
    assert_eq!(
        g.continue_clear.get(&1),
        Some(&true),
        "his key is settled: no way back is left for the lobby's /continue"
    );
}

/// (b) The same player arrives by the lobby's `/continue` (a return ticket, or in one server its
/// `continue` message): back in his party's session, no new landing. With the game ended meanwhile
/// he reads so and starts a new one.
#[test]
fn the_lobbys_continue_puts_a_dropped_player_back_with_his_party() {
    let (mut g, old) = dropped_from_a_running_game();
    assert_eq!(join(&mut g, 1, None, true), Comeback::Back);
    assert_eq!(g.parties.session_of(1), Some(old), "in his party's session");
    assert!(g.parties.same_session(1, 2));
    assert!(!g.parties.is_away(1), "his kept seat is taken again");
    assert!(!g.dropped.contains_key(&1));
    assert_eq!(g.online[&1].entering, None, "no new run's landing");

    // The game ended while he was away: nobody of his party is in it any more.
    let (mut g, old) = dropped_from_a_running_game();
    g.online.remove(&2);
    assert_eq!(join(&mut g, 1, None, true), Comeback::Ended);
    assert!(!g.dropped.contains_key(&1));
    assert_ne!(g.parties.session_of(1), Some(old), "a new game, not theirs");
    assert_eq!(g.online[&1].entering, Some(Entering::Landing));
}

/// (c) A lobby group's ticket is a new game in the ticket's group: not the old session, also for
/// a player who dropped from a running game; and a group is never a way back, whatever the flag.
#[test]
fn a_group_ticket_starts_a_fresh_run_in_the_tickets_group() {
    for returning in [false, true] {
        let (mut g, old) = dropped_from_a_running_game();
        let group = Group {
            id: 0x99,
            members: vec![1, 3],
        };
        assert_eq!(
            join(&mut g, 1, Some(group), returning),
            Comeback::Fresh,
            "returning: {returning}"
        );
        let new = g.parties.session_of(1).expect("the ticket's session");
        assert_ne!(new, old);
        assert!(!g.parties.same_session(1, 2), "not his old party's");
        assert!(!g.dropped.contains_key(&1));
        // His friend of the same launch joins in the same window: the same new session.
        g.parties.start_group(3, 0x99, &[1, 3], 0);
        assert!(g.parties.same_session(1, 3));
        assert_eq!(g.online[&1].entering, Some(Entering::Landing));
    }
}

#[test]
fn a_fresh_pair_waits_for_both_landings_even_with_an_old_city_position() {
    let mut g = game();
    party(&mut g, &[1, 2], Area::Level(Level::L188));
    let old = g.parties.session_of(1);
    let group = Group {
        id: 0x99,
        members: vec![1, 2],
    };
    let city = crate::geom::level_spawn(Level::L188);
    for (id, waiting) in [(2, true), (1, false)] {
        g.online.get_mut(&id).unwrap().pos = (city.x, city.y, city.z);
        begin_run(&mut g, id, Some(group.clone()));
        lands_anew_with(&mut g, id, group.members.clone());
        assert_eq!(g.area(id), Area::Elsewhere);
        assert!(
            g.seat_of(id).is_none(),
            "the old position cannot become a saved seat"
        );
        assert!(waiting_for_fresh_party(
            &g,
            id,
            &[1, 2],
            &HashSet::from([id])
        ));
        assert_eq!(
            waiting_for_fresh_party(&g, id, &[1, 2], &HashSet::from([1, 2])),
            waiting
        );
    }
    assert!(g.parties.same_session(1, 2));
    assert_ne!(g.parties.session_of(1), old);
    assert!(super::flow::alive_stop(&g, 1).is_none());
}

#[test]
fn fresh_placement_requires_the_first_room_in_the_main_world() {
    let landing = crate::start::landing_spot();
    let main = "backrooms";
    let at = (landing.x, landing.y, landing.z);
    assert!(fresh_landing_confirmed(main, main, at));
    assert!(fresh_landing_confirmed(
        main,
        main,
        (at.0, at.1 - 3.0, at.2)
    ));
    assert!(!fresh_landing_confirmed(main, "br-l37-7", at));
    let city = crate::geom::level_spawn(Level::L188);
    assert!(!fresh_landing_confirmed(
        main,
        main,
        (city.x, city.y, city.z)
    ));
}

/// (d) A script restart during a join (the plugin failed and was restarted at 16:37:02): the new
/// load has the seats `runs.tsv` kept and nothing else, no drop record, no `/continue` mark, and
/// no ticket to read; every player online is taken in as a join without a ticket (`game::take_in`).
/// None of that takes a run up or goes back to a party: only a return ticket does.
#[test]
fn a_restarted_script_resumes_nothing_without_continue() {
    let mut before = game();
    party(&mut before, &[1, 2], Area::Level(Level::L37));
    done_l0(&mut before, 1);
    done_l0(&mut before, 2);
    // The unload keeps every run alive (`runs::keep_all`).
    before.keep_run(1).unwrap();
    before.keep_run(2);

    let mut now = game();
    now.runs = before.runs.clone();
    assert!(
        now.has_seat(1) && now.has_seat(2),
        "runs.tsv kept the seats"
    );
    assert!(now.dropped.is_empty() && now.continuing.is_empty());

    assert_eq!(join(&mut now, 1, None, false), Comeback::Fresh);
    assert!(now.continuing.is_empty(), "no kept run is taken up");
    assert_eq!(now.parties.session_of(1), None, "no party is joined");
    assert_eq!(now.online[&1].entering, Some(Entering::Landing));
    assert!(
        now.has_seat(1),
        "his run still waits for the lobby's /continue"
    );
    assert_eq!(
        now.continue_clear.get(&1),
        Some(&false),
        "no record: his key is read once, and says if his friends' game ended"
    );
}

/// What marks a join as the lobby's `/continue` of a kept run: a return ticket, a kept
/// seat, and no drop to go back to instead. A join without a ticket or with a group's never does.
#[test]
fn only_a_return_ticket_with_a_kept_seat_takes_a_kept_run_up() {
    let mut g = game();
    party(&mut g, &[1], Area::Level(Level::L37));
    done_l0(&mut g, 1);
    g.keep_run(1).unwrap();
    assert!(g.has_seat(1));
    assert!(takes_up_kept_run(&g, 1, true), "the lobby's /continue");
    assert!(!takes_up_kept_run(&g, 1, false), "any other arrival");
    assert!(
        !takes_up_kept_run(&g, 2, true),
        "no seat, nothing to take up"
    );
    g.dropped.insert(1, 5);
    assert!(
        !takes_up_kept_run(&g, 1, true),
        "a drop goes back to his party instead"
    );
}

/// Only the authenticated /continue arrival may go back before starting a new run.
#[test]
fn the_join_asks_the_comeback_before_a_new_run() {
    let network = include_str!("server_move.rs");
    let admission = body_of(network, "fn admit_ready(");
    // What each arrival maps to is `server_move`'s own test; here: the join asks it.
    assert!(admission.contains("let (group, returning) = admission(&entry);"));
    assert!(admission.contains("takes_up_kept_run(g, id, returning)"));
    assert!(admission.contains("flow::joined_with(g, &p, group, returning)"));
    let flow = include_str!("flow.rs");
    let join = body_of(flow, "pub fn joined_with(");
    let back = join
        .find("joined_back(g, p, id, returning && group.is_none())")
        .expect("only a /continue without a group may go back");
    let begin = join.find("begin_run(g, id, group);").expect("a new run");
    let landing = join
        .find("lands_anew_with(g, id, expected);")
        .expect("its landing");
    assert!(back < begin && begin < landing);
    let runs = include_str!("runs.rs");
    let joined_back = body_of(runs, "pub fn joined_back(");
    assert!(joined_back.contains("comeback(g, id, returning)"));
    assert!(
        !runs.contains("no_ticket"),
        "no arrival is a way back by default"
    );
}

fn body_of<'a>(src: &'a str, head: &str) -> &'a str {
    src.split(head)
        .nth(1)
        .and_then(|r| r.split("\n}\n").next())
        .unwrap_or_else(|| panic!("{head}"))
}

/// The lobby sends every `/continue` on while it cannot read the player-data store. A
/// player the game holds nothing for is told apart from a launch and from one with a kept seat, so
/// that he reads a line before his new game.
#[test]
fn a_continue_with_nothing_to_go_back_to_is_told_apart() {
    let mut g = game();
    assert_eq!(join(&mut g, 1, None, true), Comeback::Nothing);
    assert_eq!(g.online[&1].entering, Some(Entering::Landing), "a new game");

    // A launch is a new game with nothing to say.
    let mut g = game();
    assert_eq!(join(&mut g, 1, None, false), Comeback::Fresh);

    // A kept seat (he quit alive in a level): his run is taken up, and no such line, whether or
    // not the arrival marked him before the join.
    for marked in [true, false] {
        let mut g = game();
        party(&mut g, &[1], Area::Level(Level::L37));
        done_l0(&mut g, 1);
        g.keep_run(1).unwrap();
        g.parties.on_quit(1, 10, &|_| false);
        g.online.remove(&1);
        assert!(takes_up_kept_run(&g, 1, true));
        if marked {
            g.continuing.insert(1);
        }
        assert_eq!(join(&mut g, 1, None, true), Comeback::Fresh, "{marked}");
    }
}

/// The line is the one in all four languages, said once: not when a readable
/// `continue_group` still 1 says more (`records::flush`), and a said line settles the key.
#[test]
fn the_line_for_nothing_to_continue_is_said_once_in_four_languages() {
    let code = include_str!("runs.rs").replace("\r\n", "\n");
    let arm = code.split("Comeback::Nothing => {").nth(1).unwrap();
    let arm: String = arm
        .split("Comeback::Ended")
        .next()
        .unwrap()
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::split_whitespace)
        .collect();
    assert!(arm.starts_with(
        "if!super::records::continue_still_set(p){\
         host::say(p,g.lang(id),\"backrooms.run.nothing\",&[]);\
         g.continue_clear.insert(id,true);}false"
    ));
    for words in [
        include_str!("../../lang/en.lang"),
        include_str!("../../lang/fr.lang"),
        include_str!("../../lang/es.lang"),
        include_str!("../../lang/tr.lang"),
    ] {
        assert!(words.contains("\nbackrooms.run.nothing="));
    }
}

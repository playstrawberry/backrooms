use super::*;

const A: Id = 0xa;
const B: Id = 0xb;
const C: Id = 0xc;

fn seat(stop: Stop, l0: bool) -> Seat {
    Seat {
        l0_done: l0,
        l37_done: false,
        story_completed: false,
        stop,
        checkpoint: 0,
    }
}

fn maze() -> Seat {
    seat(Stop::Section(Section::EchoMaze), true)
}

fn nobody(_: u64) -> bool {
    false
}

/// Alone: he quits alive, comes back, and `/continue` (alone) takes up his seat.
#[test]
fn a_solo_run_left_alive_is_continued_alone() {
    let mut r = empty();
    let run = r.keep(Some(1), A, &[A], maze(), 100).unwrap();
    assert_eq!(r.check(A, &[A], &nobody), Continue::Resume(run));
    let taken = r.take(run).unwrap();
    assert_eq!(taken.seats[&A], maze());
    assert_eq!(
        r.check(A, &[A], &nobody),
        Continue::Nothing,
        "taken up once"
    );
}

/// Nobody can continue a run that does not exist.
#[test]
fn without_a_kept_run_there_is_nothing_to_continue() {
    let r = empty();
    assert_eq!(r.check(A, &[A], &nobody), Continue::Nothing);
}

/// Started with his friend: alone he is told the friend must come first; together they go on.
#[test]
fn a_group_run_needs_the_whole_group() {
    let mut r = empty();
    let run = r.keep(Some(7), A, &[A, B], maze(), 1).unwrap();
    assert_eq!(
        r.keep(Some(7), B, &[B], maze(), 2),
        Some(run),
        "the same run"
    );
    assert_eq!(r.check(A, &[A], &nobody), Continue::Missing(vec![B]));
    assert_eq!(r.check(B, &[B], &nobody), Continue::Missing(vec![A]));
    assert_eq!(
        r.check(A, &[A, B, C], &nobody),
        Continue::Strangers { group: vec![A, B] }
    );
    assert_eq!(r.check(A, &[A, B], &nobody), Continue::Resume(run));
    assert_eq!(r.check(B, &[B, A], &nobody), Continue::Resume(run));
}

/// While a member of the group still plays the run, `/continue` takes the one who left back into
/// that session.
#[test]
fn a_run_still_played_takes_him_back() {
    let mut r = empty();
    let run = r.keep(Some(7), A, &[A, B], maze(), 1).unwrap();
    assert_eq!(
        r.check(A, &[A], &|s| s == 7),
        Continue::Rejoin { run, session: 7 }
    );
    assert_eq!(r.take_seat(run, A), Some(maze()));
    assert_eq!(
        r.check(A, &[A], &nobody),
        Continue::Nothing,
        "no seat any more"
    );
}

/// A death not paid for, the lobby or the story's end take him out of the group: his friend can go
/// on alone then.
#[test]
fn a_member_who_died_leaves_the_group() {
    let mut r = empty();
    let run = r.keep(Some(7), A, &[A, B], maze(), 1).unwrap();
    assert!(r.end(B, Some(7)), "B died in the run session 7 plays");
    assert_eq!(r.check(A, &[A], &nobody), Continue::Resume(run));
    assert!(!r.end(C, Some(7)), "not a member");
    assert!(!r.end(A, Some(8)), "another session plays another run");
    assert!(r.end(A, Some(7)));
    assert!(r.is_empty(), "nobody left: the run goes");
}

/// A death in a session whose run nobody left yet ends nothing kept: a run kept earlier stays his.
#[test]
fn a_death_in_a_new_run_keeps_the_old_one() {
    let mut r = empty();
    let run = r.keep(Some(1), A, &[A], maze(), 1).unwrap();
    assert!(!r.end(A, Some(2)));
    assert_eq!(r.check(A, &[A], &nobody), Continue::Resume(run));
}

/// Joining and leaving at once (nothing done, still in Level 0) loses no older run; a new run that
/// got somewhere replaces it.
#[test]
fn only_a_run_that_got_somewhere_replaces_the_old_one() {
    let mut r = empty();
    let old = r.keep(Some(1), A, &[A], maze(), 1).unwrap();
    let start = seat(Stop::Level(Level::L0), false);
    assert!(!start.progressed());
    assert_eq!(
        r.keep(Some(2), A, &[A], start, 2),
        Some(old),
        "the old one stays"
    );
    assert_eq!(r.check(A, &[A], &nobody), Continue::Resume(old));
    let new = r
        .keep(Some(3), A, &[A], seat(Stop::Level(Level::L0), true), 3)
        .unwrap();
    assert_ne!(new, old);
    assert_eq!(r.check(A, &[A], &nobody), Continue::Resume(new));
    assert!(r.get(old).is_none(), "the old run had only him");
    assert_eq!(r.len(), 1);
}

/// A member of the live run's group who has an older run of his own keeps it until he leaves this
/// one alive himself.
#[test]
fn a_group_members_older_run_stays_until_he_leaves_alive() {
    let mut r = empty();
    let b_old = r.keep(Some(1), B, &[B], maze(), 1).unwrap();
    let run = r.keep(Some(2), A, &[A, B], maze(), 2).unwrap();
    assert_eq!(r.of(B), Some(b_old));
    assert_eq!(r.keep(Some(2), B, &[B], maze(), 3), Some(run));
    assert_eq!(r.of(B), Some(run));
    assert!(r.get(b_old).is_none());
    assert_eq!(r.partners(A), vec![B]);
}

/// The file round-trips, keeps only runs someone holds a seat of, and a damaged one is refused
/// whole.
#[test]
fn the_file_round_trips_and_damage_is_refused() {
    let mut r = empty();
    r.keep(Some(7), A, &[A, B], maze(), 11).unwrap();
    r.keep(
        Some(9),
        C,
        &[C],
        Seat {
            l0_done: true,
            l37_done: true,
            story_completed: false,
            stop: Stop::Level(Level::L4),
            checkpoint: 0,
        },
        12,
    )
    .unwrap();
    let text = save_text(&r);
    assert!(text.starts_with(creator_kit::runs::HEADER));
    let back = load(&text).unwrap();
    assert_eq!(save_text(&back), text);
    assert_eq!(
        back.check(A, &[A, B], &nobody),
        r.check(A, &[A, B], &nobody)
    );
    assert_eq!(back.check(C, &[C], &nobody), r.check(C, &[C], &nobody));
    let none = load(&save_text(&empty())).unwrap();
    assert!(none.is_empty());
    for bad in [
        text.replace(creator_kit::runs::HEADER, "backrooms-demo runs 2"),
        text.replace(" level4", " level5"),
        text.replace("r\t2\t", "r\t0\t"),
        format!("{text}s\t1\t{C:032x}\t1 level0\n"),
        format!("{text}x\n"),
        text.replace("\t3 level4", "\t9 level4"),
    ] {
        assert!(load(&bad).is_err(), "{bad:?}");
    }
}

#[test]
fn every_stop_has_a_name_in_the_file() {
    for stop in Level::ALL
        .into_iter()
        .map(Stop::Level)
        .chain(Section::ALL.into_iter().map(Stop::Section))
    {
        assert_eq!(parse_stop(stop_token(stop)), Some(stop));
    }
    // A run kept in a room that left goes on at the stop after it.
    assert_eq!(
        parse_stop(&["closing", "_room"].concat()),
        Some(Stop::Level(Level::L4))
    );
    assert_eq!(
        parse_stop(&["switch", "board"].concat()),
        Some(Stop::Level(Level::L188))
    );
    assert_eq!(parse_stop("nowhere"), None);
}

/// Past the cap the run kept longest ago goes, never the new one (the kit's runs with a small
/// cap; the game's own cap is [`MAX_RUNS`]).
#[test]
fn the_runs_are_bounded() {
    assert_eq!(LIMITS.max_runs, MAX_RUNS);
    assert_eq!(LIMITS.max_members, 8);
    let mut r = Runs::with_limits(creator_kit::runs::RunLimits {
        max_runs: 4,
        ..LIMITS
    });
    for i in 0..4u64 {
        r.keep(Some(i), Id::from(i) + 100, &[], maze(), 10 + i)
            .unwrap();
    }
    let new = r.keep(Some(999), A, &[A], maze(), 99).unwrap();
    assert_eq!(r.len(), 4);
    assert!(r.get(new).is_some());
    assert_eq!(r.of(100), None, "the oldest went");
    assert!(r.of(101).is_some());
}

/// The three ways back after a drop. Dead stays dead; the party at the very start (Level 0, no
/// event found) takes him alive at once; anywhere later he watches until the next stop.
#[test]
fn a_dropped_player_comes_back_dead_alive_or_watching() {
    use crate::geom::{Level, Section};
    use crate::runs::{ReturnAs, back_as, very_start};
    let l0 = Stop::Level(Level::L0);
    assert_eq!(
        back_as(true, l0, 0, true),
        ReturnAs::Dead,
        "dead stays dead, even at the start"
    );
    assert_eq!(
        back_as(true, Stop::Level(Level::L37), 0, true),
        ReturnAs::Dead
    );
    assert_eq!(
        back_as(false, l0, 0, true),
        ReturnAs::Alive,
        "the very start"
    );
    assert_eq!(
        back_as(false, l0, 0b1, true),
        ReturnAs::WaitUntilNextStage,
        "an event found: past the start"
    );
    assert_eq!(
        back_as(false, Stop::Section(Section::EchoMaze), 0, true),
        ReturnAs::WaitUntilNextStage
    );
    assert_eq!(
        back_as(false, Stop::Level(Level::L4), 0, true),
        ReturnAs::WaitUntilNextStage
    );
    assert!(very_start(l0, 0) && !very_start(l0, 0b1000));
    assert_eq!(
        crate::runs::CONTINUE_GROUP,
        "continue_group",
        "the key the lobby reads"
    );
}

/// The lobby's `/continue`. A run kept alone goes on at once; a group's first member
/// waits and reads who must come first; when the last one types it too, all go, together.
#[test]
fn the_lobbys_continue_goes_alone_or_waits_for_the_whole_group() {
    let here = |_: Id| true;
    let mut r = empty();
    let mut w = Waits::default();
    assert_eq!(
        from_lobby(&r, &mut w, A, 0, &here, &nobody),
        FromLobby::Nothing
    );
    let solo = r.keep(Some(1), A, &[A], maze(), 100).unwrap();
    assert_eq!(
        from_lobby(&r, &mut w, A, 0, &here, &nobody),
        FromLobby::Go {
            run: solo,
            members: vec![A]
        }
    );
    let duo = r.keep(Some(2), B, &[B, C], maze(), 100).unwrap();
    r.keep(Some(2), C, &[B, C], maze(), 100);
    r.retain_live(&|_| false);
    assert_eq!(
        from_lobby(&r, &mut w, B, 10, &here, &nobody),
        FromLobby::Wait(vec![C])
    );
    assert_eq!(
        from_lobby(&r, &mut w, C, 20, &here, &nobody),
        FromLobby::Go {
            run: duo,
            members: vec![B, C]
        }
    );
    // Once gone, nobody waits any more: the next press of one of them waits again.
    assert_eq!(
        from_lobby(&r, &mut w, C, 30, &here, &nobody),
        FromLobby::Wait(vec![B])
    );
    // A wait counts only while he is still in the lobby and for WAIT_TICKS.
    let gone = |m: Id| m != C;
    assert_eq!(
        from_lobby(&r, &mut w, B, 40, &gone, &nobody),
        FromLobby::Wait(vec![C])
    );
    assert_eq!(
        from_lobby(&r, &mut w, C, 40 + WAIT_TICKS, &here, &nobody),
        FromLobby::Wait(vec![B]),
        "B's wait ran out"
    );
    // A member still playing the run: in alone, back into that session.
    let mut r = empty();
    let mut w = Waits::default();
    r.keep(Some(3), B, &[B, C], maze(), 100).unwrap();
    assert_eq!(
        from_lobby(&r, &mut w, B, 0, &here, &|s| s == 3),
        FromLobby::Rejoin
    );
}

/// A group that goes on together plays in one session, of an id no lobby ticket gives.
#[test]
fn a_group_going_on_together_has_its_own_session() {
    let g = resume_group(7, &[B, C]);
    assert_eq!(g.members, vec![B, C]);
    assert_eq!(g.id, resume_group(7, &[C]).id, "the same for every member");
    assert_ne!(g.id, resume_group(8, &[B, C]).id);
    assert!(g.id >> 127 == 1);
}

/// Between two servers the lobby reads `continue_group`: 1 while a `/continue` has a kept
/// seat to take him to; a join with a seat kept never reads that his friends' game ended.
#[test]
fn the_key_says_whether_a_seat_is_kept() {
    assert_eq!(continue_key(true), 1);
    assert_eq!(continue_key(false), 0);
    assert!(continue_ended(Some(1), false, false));
    assert!(!continue_ended(Some(1), false, true), "his own run is kept");
    assert!(!continue_ended(Some(1), true, false));
    assert!(!continue_ended(Some(0), false, false));
}

/// A seat keeps his party's last checkpoint; a seat at a stop's start is written as
/// before, and a seat written before (no checkpoint) is read at its stop's start.
#[test]
fn a_seat_keeps_its_checkpoint_and_old_seats_still_load() {
    use creator_kit::runs::Seat as _;
    let city = Seat {
        checkpoint: 4,
        ..seat(Stop::Level(Level::L188), true)
    };
    assert_eq!(city.to_field(), "1 level188 4");
    assert_eq!(Seat::from_field("1 level188 4"), Some(city));
    let start = seat(Stop::Level(Level::L37), true);
    assert_eq!(start.to_field(), "1 level37", "as before checkpoints");
    assert_eq!(Seat::from_field("1 level37"), Some(start));
    for bad in [
        "1 level37 0",
        "1 level37 x",
        "1 level37 2 3",
        "1 level37 256",
        "1",
    ] {
        assert_eq!(Seat::from_field(bad), None, "{bad}");
    }
    let mut r = empty();
    r.keep(Some(5), A, &[A], city, 10).unwrap();
    let text = save_text(&r);
    let back = load(&text).unwrap();
    assert_eq!(save_text(&back), text);
    let run = back.of(A).unwrap();
    assert_eq!(back.get(run).unwrap().seats[&A], city);
}

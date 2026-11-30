//! Today's saves, frozen. Synthetic files in the formats a running server has written so far
//! (`backrooms-demo runs 1`, `backrooms-demo paid 1`; no live data) must load the same after every
//! step of the move onto the Creator Kit: the same seats, flags, stops and groups; the same saved
//! respawns and applied orders; damaged files still refused (the game keeps them write-blocked). A
//! save written by the current code must read back the same too.

use strawberry_plugin_api::purchases::AppliedOrders;

use crate::data::{self, Id};
use crate::geom::{Level, Section};
use crate::runs::{self, Continue};
use crate::spectate::Stop;

const ADA: Id = 0x0a0a_0a0a_0a0a_4a0a_8a0a_0a0a_0a0a_0a0a;
const BEN: Id = 0x0b0b_0b0b_0b0b_4b0b_8b0b_0b0b_0b0b_0b0b;
const CEM: Id = 0x0c0c_0c0c_0c0c_4c0c_8c0c_0c0c_0c0c_0c0c;
const DAN: Id = 0x0d0d_0d0d_0d0d_4d0d_8d0d_0d0d_0d0d_0d0d;

/// A runs file as `backrooms-demo` 0.1.2 writes it: run 3 a duo (Ada left in the Echo Maze with
/// Level 0 done, Ben left in Level 37), run 8 Cem alone in Level 4 with two levels done, and run
/// 5 whose only seat-holder came back (an `r` line with no `s` line: nobody can continue it).
pub const OLD_RUNS: &str = "backrooms-demo runs 1\n\
r\t3\t1762600000\t0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a,0b0b0b0b-0b0b-4b0b-8b0b-0b0b0b0b0b0b\n\
s\t3\t0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a\t1\techo_maze\n\
s\t3\t0b0b0b0b-0b0b-4b0b-8b0b-0b0b0b0b0b0b\t1\tlevel37\n\
r\t5\t1762600100\t0d0d0d0d-0d0d-4d0d-8d0d-0d0d0d0d0d0d\n\
r\t8\t1762600200\t0c0c0c0c-0c0c-4c0c-8c0c-0c0c0c0c0c0c\n\
s\t8\t0c0c0c0c-0c0c-4c0c-8c0c-0c0c0c0c0c0c\t3\tlevel4\n";

/// A paid file as 0.1.2 writes it: Ada 2 saved respawns, Ben 1, three orders applied.
pub const OLD_PAID: &str = "backrooms-demo paid 1\n\
r\t0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a\t2\n\
r\t0b0b0b0b-0b0b-4b0b-8b0b-0b0b0b0b0b0b\t1\n\
orders\n\
order-a1\n\
order-a2\n\
order-b1\n";

fn nobody(_: u64) -> bool {
    false
}

fn check_old_runs(r: &runs::Runs) {
    let duo = r.of(ADA).expect("Ada's run");
    assert_eq!(duo, 3);
    assert_eq!(r.of(BEN), Some(3));
    assert_eq!(r.of(CEM), Some(8));
    assert_eq!(r.of(DAN), None, "no seat, no run");
    let run = r.get(3).expect("run 3");
    assert_eq!(run.members.iter().copied().collect::<Vec<_>>(), [ADA, BEN]);
    assert_eq!(run.kept_at, 1_762_600_000);
    let ada = run.seats[&ADA];
    assert!(ada.l0_done && !ada.l37_done && !ada.story_completed);
    assert_eq!(ada.stop, Stop::Section(Section::EchoMaze));
    assert_eq!(run.seats[&BEN].stop, Stop::Level(Level::L37));
    let cem = r.get(8).expect("run 8").seats[&CEM];
    assert!(cem.l0_done && cem.l37_done && !cem.story_completed);
    assert_eq!(cem.stop, Stop::Level(Level::L4));
    assert_eq!(r.check(ADA, &[ADA], &nobody), Continue::Missing(vec![BEN]));
    assert_eq!(r.check(ADA, &[ADA, BEN], &nobody), Continue::Resume(3));
    assert_eq!(r.check(CEM, &[CEM], &nobody), Continue::Resume(8));
    assert_eq!(r.check(DAN, &[DAN], &nobody), Continue::Nothing);
    assert_eq!(r.partners(ADA), vec![BEN]);
}

/// An old runs file loads with every seat, flag, stop and group, and `/continue` answers as before.
#[test]
fn an_old_runs_file_loads_the_same() {
    let r = runs::load(OLD_RUNS).expect("the old file loads");
    check_old_runs(&r);
}

/// What the game writes now reads back the same, and so does its own save again.
#[test]
fn a_saved_runs_file_reads_back_the_same() {
    let r = runs::load(OLD_RUNS).expect("the old file loads");
    let text = runs::save_text(&r);
    let back = runs::load(&text).expect("the new save loads");
    check_old_runs(&back);
    assert_eq!(runs::save_text(&back), text, "stable");
    // A new run after the import gets an id past every old one (run 5 included).
    let mut back = back;
    let new = back
        .keep(Some(99), DAN, &[DAN], old_seat(Stop::Level(Level::L37)), 1)
        .expect("kept");
    assert!(new > 8, "{new}");
}

fn old_seat(stop: Stop) -> runs::Seat {
    runs::Seat {
        l0_done: true,
        l37_done: false,
        story_completed: false,
        stop,
        checkpoint: 0,
    }
}

/// A damaged runs file is refused whole (the game then keeps it and writes nothing over it).
#[test]
fn a_damaged_old_runs_file_is_refused() {
    for bad in [
        OLD_RUNS.replace("runs 1", "runs 9"),
        OLD_RUNS.replace("r\t5\t", "r\t0\t"),
        OLD_RUNS.replace("r\t8\t", "r\t3\t"),
        OLD_RUNS.replace("\tlevel4", "\tlevel5"),
        OLD_RUNS.replace("\t3\tlevel4", "\t9\tlevel4"),
        format!("{OLD_RUNS}s\t8\t0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a\t1\tlevel0\n"),
        format!("{OLD_RUNS}garbage\n"),
    ] {
        assert!(runs::load(&bad).is_err(), "{bad:?}");
    }
}

fn check_old_paid(p: &data::Paid) {
    assert_eq!(p.respawns(ADA), 2);
    assert_eq!(p.respawns(BEN), 1);
    assert_eq!(p.respawns(CEM), 0);
    for order in ["order-a1", "order-a2", "order-b1"] {
        assert!(p.has_applied(order), "{order}");
    }
    assert!(!p.has_applied("order-new"));
}

/// An old paid file keeps every credit and every applied order.
#[test]
fn an_old_paid_file_keeps_its_credits_and_orders() {
    let p = data::load_paid(OLD_PAID).expect("the old file loads");
    check_old_paid(&p);
}

/// What the game writes now reads back the same; an applied order stays applied (a replay adds
/// nothing), a new one adds one saved respawn.
#[test]
fn a_saved_paid_file_reads_back_the_same_and_replays_add_nothing() {
    let p = data::load_paid(OLD_PAID).expect("the old file loads");
    let text = data::paid_text(&p);
    let mut back = data::load_paid(&text).expect("the new save loads");
    check_old_paid(&back);
    assert_eq!(data::paid_text(&back), text, "stable");
    assert!(back.has_applied("order-a1"));
    back.add_respawn(CEM);
    back.record_applied("order-c1");
    let again = data::load_paid(&data::paid_text(&back)).expect("loads");
    assert_eq!(again.respawns(CEM), 1);
    assert!(again.has_applied("order-c1"));
    assert_eq!(again.respawns(ADA), 2);
}

/// A damaged paid file is refused whole (kept, never written over: no credit is lost).
#[test]
fn a_damaged_old_paid_file_is_refused() {
    for bad in [
        OLD_PAID.replace("paid 1", "paid 2"),
        OLD_PAID.replace("\t2\n", "\t0\n"),
        OLD_PAID.replace("orders\n", ""),
        format!(
            "{}r\t0a0a0a0a-0a0a-4a0a-8a0a-0a0a0a0a0a0a\t1\n{}",
            &OLD_PAID[..OLD_PAID.find("orders").unwrap_or(0)],
            &OLD_PAID[OLD_PAID.find("orders").unwrap_or(0)..]
        ),
        OLD_PAID.replace("\t1\n", "\tone\n"),
    ] {
        assert!(data::load_paid(&bad).is_err(), "{bad:?}");
    }
}

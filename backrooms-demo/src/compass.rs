//! Level 0's compass: a player more than [`GIVE_BEYOND`]
//! blocks from the thing his party must get next finds a compass in his inventory, its needle on
//! that thing's place; closer than [`TAKE_UNDER`] it is gone. Between the two nothing changes. It
//! is his own: only the far player has it. Outside Level 0 the game has no compass.
//!
//! Pure: the target for a party's finds and the step for one player; `game::level0` makes the
//! calls once a second, on the server's position.

use crate::places::{BODY_FLOOR, Event, Hole};

/// Farther than this (blocks, flat) he gets the compass.
pub const GIVE_BEYOND: f64 = 100.0;
/// Closer than this (blocks, flat) it is gone.
pub const TAKE_UNDER: f64 = 80.0;
/// The compass's item.
pub const ITEM: &str = "minecraft:compass";

/// What the needle points to: the next thing of Level 0's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The key, on the Manila Room's table.
    Key,
    /// The wind charge, in the dead surveyor's hand behind the locked door.
    Charge,
    /// The hole in the wall, once the party has the charge.
    Hole,
}

impl Target {
    /// The next thing for a party that found `found` (a mask of `places::Event` bits).
    #[must_use]
    pub const fn of(found: u8) -> Self {
        if found & Event::ManilaKey.bit() == 0 {
            Self::Key
        } else if found & Event::Body.bit() == 0 {
            Self::Charge
        } else {
            Self::Hole
        }
    }

    /// Its place, world (x, y, z): the block the needle points at.
    #[must_use]
    pub const fn place(self) -> (i32, i32, i32) {
        match self {
            Self::Key => crate::manila::KEY_BLOCK,
            Self::Charge => BODY_FLOOR,
            Self::Hole => (Hole::FACE_X, Hole::Y.0, Hole::Z.0),
        }
    }

    /// The flat distance from `(x, z)` to its place's middle.
    #[must_use]
    pub fn distance(self, x: f64, z: f64) -> f64 {
        let (tx, _, tz) = self.place();
        (f64::from(tx) + 0.5 - x).hypot(f64::from(tz) + 0.5 - z)
    }
}

/// What to do with one player's compass now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Give,
    Take,
    Keep,
}

/// The step for a player who `has` the compass, `distance` blocks (flat) from his target.
#[must_use]
pub fn step(has: bool, distance: f64) -> Step {
    if !has && distance > GIVE_BEYOND {
        Step::Give
    } else if has && distance < TAKE_UNDER {
        Step::Take
    } else {
        Step::Keep
    }
}

/// Where the compass goes among his 36 main slots (`empty`, hotbar first): the last free slot of
/// the hotbar, so it is in sight and the items the game gives first keep their slots; else the
/// first free slot; none when all are full (the next second tries again).
#[must_use]
pub fn slot(empty: &[bool]) -> Option<u8> {
    let hotbar = empty.len().min(9);
    empty[..hotbar]
        .iter()
        .rposition(|e| *e)
        .or_else(|| empty.iter().position(|e| *e))
        .and_then(|i| u8::try_from(i).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The newer distances (replacing 140 and 120): at 101 he gets it, at 99 he does not;
    /// with it he keeps it at 81 and loses it at 79; once lost it does not come back at 99.
    #[test]
    fn the_compass_comes_beyond_100_and_goes_under_80() {
        assert_eq!(step(false, 101.0), Step::Give);
        assert_eq!(step(false, 99.0), Step::Keep);
        assert_eq!(step(true, 81.0), Step::Keep);
        assert_eq!(step(true, 79.0), Step::Take);
        assert_eq!(step(false, 99.0), Step::Keep, "not back at 99");
        assert_eq!(step(true, 500.0), Step::Keep);
        assert_eq!(step(false, 10.0), Step::Keep);
    }

    /// The key before the key, the dead surveyor's charge after it, the hole after the
    /// charge; the step changes at once with the party's finds.
    #[test]
    fn the_needle_follows_the_partys_step() {
        let (key, door, body) = (Event::ManilaKey.bit(), Event::Door.bit(), Event::Body.bit());
        assert_eq!(Target::of(0), Target::Key);
        assert_eq!(Target::of(key), Target::Charge);
        assert_eq!(Target::of(key | door), Target::Charge);
        assert_eq!(Target::of(key | door | body), Target::Hole);
        assert_eq!(Target::Key.place(), Event::ManilaKey.spot());
        assert_eq!(Target::Charge.place(), Event::Body.spot());
        let (x, _, z) = Target::Hole.place();
        assert!(Hole::use_area(x - 2, z), "the hole's own wall");
        // Flat: the height does not count.
        let (tx, _, tz) = Target::Key.place();
        let d = Target::Key.distance(f64::from(tx) + 0.5 + 3.0, f64::from(tz) + 0.5 + 4.0);
        assert!((d - 5.0).abs() < 1e-9);
    }

    /// The last free hotbar slot, else the first free slot, else none.
    #[test]
    fn the_compass_takes_the_last_free_hotbar_slot() {
        let mut empty = [true; 36];
        assert_eq!(slot(&empty), Some(8));
        empty[8] = false;
        assert_eq!(slot(&empty), Some(7));
        empty[..9].fill(false);
        assert_eq!(slot(&empty), Some(9), "the first free slot above");
        empty.fill(false);
        assert_eq!(slot(&empty), None);
    }

    /// Every target is in Level 0.
    #[test]
    fn every_target_is_in_level0() {
        for t in [Target::Key, Target::Charge, Target::Hole] {
            let (x, _, z) = t.place();
            assert_eq!(
                crate::geom::level_at(x, z),
                Some(crate::geom::Level::L0),
                "{t:?}"
            );
        }
    }
}

//! Where a player lands when he joins or respawns (pure).
//!
//! Nobody is left standing in a room not knowing what to do: every join starts the Backrooms from
//! the beginning, at Level 0's start, and a new player's first arrival is the noclip out of reality
//! (the game makes it happen to him). A run left without dying is taken up again with `/continue`
//! (`runs`).
//!
//! Two ways into a level do not end at its spawn: a new run's landing in Level 0 and the
//! fall from a pit of the Dark into Level 37's first pool.

use crate::data::Progress;
use crate::fake_blocks::Pos;
use crate::geom::{self, Level, Spot};

/// A new run begins this many blocks above the carpet of Level 0's first room.
pub const LANDING_DROP: f64 = 3.0;
/// The first room's lights are dark this long after he lands (1 s), then they flicker.
pub const LANDING_DARK_TICKS: u64 = 20;
/// The flicker after the dark: (ticks after the landing, lit), two seconds of it; the last step
/// lights them for good.
pub const LANDING_FLICKER: [(u64, bool); 11] = [
    (LANDING_DARK_TICKS, true),
    (23, false),
    (26, true),
    (31, false),
    (34, true),
    (40, false),
    (43, true),
    (50, false),
    (54, true),
    (57, false),
    (LANDING_DARK_TICKS + 40, true),
];
/// The boss bar shows this long after the landing (10 s).
pub const LANDING_BAR_TICKS: u64 = 200;
/// The lights that go dark and flicker: those of the first room and this far round it, whose
/// light reaches in through its doorways.
pub const LANDING_LIGHTS_REACH: i32 = 6;

/// A member who drops into a pit comes into Level 37 this many blocks above the hole in
/// its first room's ceiling, and falls through it into the round pool.
pub const FALL_IN_HEIGHT: i32 = 8;
/// After the fall in, a fall hurts nobody for this long (5 s): he lands in water, and an edge of
/// the pool must not hurt him either.
pub const FALL_SAFE_TICKS: u64 = 100;

/// Whether a teleport the game did not make (the join's own spawn, a command) may take him into
/// `level`: Level 0 is open to everyone, since every player starts there (a new player's join puts
/// him at its spawn before the game has taken him in); each other level needs the one before it.
#[must_use]
pub const fn may_enter_level(progress: &Progress, level: Level) -> bool {
    match level {
        Level::L0 => true,
        Level::L37 => progress.unlocked && progress.l0_done,
        Level::L4 => progress.unlocked && progress.l37_done,
        Level::L188 => progress.unlocked && progress.story_completed,
    }
}

/// Where a new run begins: three blocks above Level 0's spawn, in its first room.
#[must_use]
pub fn landing_spot() -> Spot {
    let spawn = geom::level_spawn(Level::L0);
    Spot {
        y: spawn.y + LANDING_DROP,
        ..spawn
    }
}

/// The first room of Level 0 in world columns, `[x1, z1, x2, z2]`.
#[must_use]
pub const fn first_room() -> [i32; 4] {
    let (x1, z1, x2, z2) = geom::level0_spawn_chamber();
    let (ox, oz) = (Level::L0.min_x(), Level::L0.min_z());
    [ox + x1, oz + z1, ox + x2, oz + z2]
}

/// The lights of `table` (Level 0's) over the first room and [`LANDING_LIGHTS_REACH`] round it.
#[must_use]
pub fn landing_lights(table: &[Pos]) -> Vec<Pos> {
    let [x1, z1, x2, z2] = first_room();
    let r = LANDING_LIGHTS_REACH;
    table
        .iter()
        .copied()
        .filter(|&(x, _, z)| x >= x1 - r && x <= x2 + r && z >= z1 - r && z <= z2 + r)
        .collect()
}

/// Where a member who dropped into a pit comes into Level 37: over the middle of the hole in the
/// first room's ceiling (`geom::L37_FALL_IN`), [`FALL_IN_HEIGHT`] blocks above it, looking east as
/// the level's spawn does.
#[must_use]
pub fn fall_in_spot() -> Spot {
    let (x, z) = geom::L37_FALL_IN;
    Spot {
        x: f64::from(Level::L37.min_x() + x) + 0.5,
        y: f64::from(geom::L37_SHAFT_TOP_Y + 1 + FALL_IN_HEIGHT),
        z: f64::from(Level::L37.min_z() + z) + 0.5,
        yaw: geom::level_spawn(Level::L37).yaw,
        pitch: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(l0: bool, l37: bool, story: bool) -> Progress {
        Progress {
            unlocked: l0 || l37 || story,
            l0_done: l0,
            l37_done: l37,
            story_completed: story,
            ..Progress::default()
        }
    }

    /// The join's own spawn is in Level 0: a new player is never refused there (and told to finish
    /// a level he never saw), while the later levels stay closed until the one before is done.
    #[test]
    fn a_new_player_may_be_put_into_level_0_and_no_further() {
        let new = Progress::default();
        assert!(may_enter_level(&new, Level::L0));
        assert!(!may_enter_level(&new, Level::L37));
        assert!(!may_enter_level(&new, Level::L4));
        let l0 = progress(true, false, false);
        assert!(may_enter_level(&l0, Level::L37) && !may_enter_level(&l0, Level::L4));
        assert!(may_enter_level(&progress(true, true, false), Level::L4));
    }

    /// Three blocks above the carpet of the first room; dark for one second, two seconds
    /// of flicker, lit at the end; the bar ten seconds after.
    #[test]
    fn a_new_run_lands_three_blocks_up_in_the_first_room() {
        let spawn = geom::level_spawn(Level::L0);
        let spot = landing_spot();
        assert_eq!(spot.y, f64::from(geom::FLOOR_Y + 1) + 3.0);
        assert_eq!((spot.x, spot.z), (spawn.x, spawn.z));
        let [x1, z1, x2, z2] = first_room();
        #[allow(clippy::cast_possible_truncation)]
        let (bx, bz) = (spot.x.floor() as i32, spot.z.floor() as i32);
        assert!(
            bx > x1 && bx < x2 && bz > z1 && bz < z2,
            "in the first room"
        );
        assert!(
            spot.y + 1.8 < f64::from(geom::CEILING_Y),
            "under the ceiling"
        );
        assert_eq!(LANDING_FLICKER[0], (20, true), "a second of dark");
        assert_eq!(
            LANDING_FLICKER.last(),
            Some(&(60, true)),
            "lit after two more"
        );
        assert!(
            LANDING_FLICKER
                .windows(2)
                .all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1)
        );
        assert_eq!(LANDING_BAR_TICKS, 200);
    }

    /// The fall in starts over the middle of the first room's hole, above its ceiling.
    #[test]
    fn the_fall_in_starts_over_the_first_hole() {
        let spot = fall_in_spot();
        let [x1, z1, x2, z2] = geom::L37_SHAFTS[0];
        let (lx, lz) = (
            spot.x - f64::from(Level::L37.min_x()),
            spot.z - f64::from(Level::L37.min_z()),
        );
        assert!(lx > f64::from(x1) + 3.0 && lx < f64::from(x2) - 3.0, "{lx}");
        assert!(lz > f64::from(z1) + 3.0 && lz < f64::from(z2) - 3.0, "{lz}");
        assert!(spot.y > f64::from(geom::L37_SHAFT_TOP_Y));
        #[allow(clippy::cast_possible_truncation)]
        let (bx, bz) = (spot.x.floor() as i32, spot.z.floor() as i32);
        assert_eq!(geom::level_at(bx, bz), Some(Level::L37));
    }

    /// From the fall-in spot the column is open down through the hole, and the first
    /// block under the air is the round pool's water: he lands in it.
    #[test]
    fn the_fall_in_drops_through_open_air_into_the_pool() {
        use crate::palette::{AIR, WATER, kind};
        let t = crate::build::Template::build();
        let g = t.level(Level::L37);
        let spot = fall_in_spot();
        let (bx, by, bz) = geom::block_of(spot.x, spot.y, spot.z);
        for (dx, dz) in [(0, 0), (-2, 0), (2, 0), (0, -2), (0, 2)] {
            let at = |y: i32| g.get(bx + dx - g.origin_x, y, bz + dz - g.origin_z);
            assert_eq!(at(by + 1), AIR, "room for his head");
            let mut y = by;
            while at(y) == AIR && y > g.min_y {
                y -= 1;
            }
            assert!(y < geom::L37_SHAFT_TOP_Y, "through the hole at {dx} {dz}");
            assert_eq!(kind(at(y)), WATER, "into the pool at {dx} {dz}, y {y}");
        }
    }
}

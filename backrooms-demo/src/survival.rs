//! The juice's items, and Level 37's water pressure: dirty water takes the air away faster
//! (pure rules). Level 4 has no air timer: it has hunger instead, with its sanity look
//! (`juice::SANITY_DRAIN`, `game::survival`).

use crate::geom;

/// The item tag of a juice.
pub const TAG_JUICE: &str = "juice";
/// The juice's item: the only honey bottle in the game, so a consume event's item name is enough.
pub const JUICE_ITEM: &str = "minecraft:honey_bottle";
/// What a juice leaves behind.
pub const BOTTLE_ITEM: &str = "minecraft:glass_bottle";

/// The water pressure runs every 10 ticks.
pub const PRESSURE_PERIOD: u64 = 10;
/// It takes 18 air each time (`LEVEL37_EXTRA_AIR_DRAIN_TICKS`) ...
const PRESSURE_AIR: i32 = 18;
/// ... down to the value at which vanilla's drowning hit comes.
const PRESSURE_FLOOR: i32 = -20;
/// A player's eyes above his feet, standing.
const EYE_HEIGHT: f64 = 1.62;

/// A player's air after one round of water pressure.
#[must_use]
pub const fn pressed_air(air: i32) -> i32 {
    let next = air - PRESSURE_AIR;
    if next < PRESSURE_FLOOR {
        PRESSURE_FLOOR
    } else {
        next
    }
}

/// Whether a player at this position has his feet or eyes in dirty water. Only dirty
/// water presses, so the clean pools and the swim through the culvert stay vanilla.
#[must_use]
pub fn in_dirty_water(pos: (f64, f64, f64)) -> bool {
    let (x, y, z) = geom::block_of(pos.0, pos.1, pos.2);
    let (_, eye, _) = geom::block_of(pos.0, pos.1 + EYE_HEIGHT, pos.2);
    geom::is_l37_dangerous_water(x, y, z) || geom::is_l37_dangerous_water(x, eye, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Level 4's air timer is gone, code and switch.
    #[test]
    fn there_is_no_air_timer() {
        let src = include_str!("survival.rs");
        for word in [
            ["BUDGET", "_TICKS"].concat(),
            ["L4", "_AIR"].concat(),
            ["air", "_now"].concat(),
        ] {
            assert!(!src.contains(word.as_str()), "{word}");
        }
        let game = include_str!("game/survival.rs");
        assert!(!game.contains(["MAX", "_AIR"].concat().as_str()));
    }

    /// Eighteen air per round, on top of vanilla's own, down to vanilla's drowning value.
    #[test]
    fn the_water_pressure_takes_eighteen_air_down_to_the_floor() {
        assert_eq!(pressed_air(300), 282);
        assert_eq!(pressed_air(0), -18);
        assert_eq!(pressed_air(-18), -20);
        assert_eq!(pressed_air(-20), -20);
    }

    /// Only dirty water presses: depth 3. Feet or eyes in it count; a clean pool and the dry floor do
    /// not, and neither does the air over the water.
    #[test]
    fn only_dirty_water_presses() {
        let dirty = (256.0 + 90.5, 64.0, 45.5);
        assert!(in_dirty_water(dirty));
        assert!(in_dirty_water((dirty.0, 62.5, dirty.2)), "under it");
        assert!(
            !in_dirty_water((dirty.0, 65.0, dirty.2)),
            "on a boat's height"
        );
        assert!(!in_dirty_water((256.0 + 40.5, 64.0, 27.5)), "a clean pool");
        assert!(!in_dirty_water((256.0 + 15.5, 65.0, 20.5)), "dry floor");
        assert!(!in_dirty_water((484.5, 61.0, 80.5)), "the culvert");
    }
}

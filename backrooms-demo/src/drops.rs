//! Dropped items (pure rules): in the Backrooms a drop belongs to the player who dropped it. Only
//! he sees it and only he picks it up. In Level 37 nothing may be lost to the dirty water: a throw
//! that would land in it is refused, and what falls in anyway comes back.

use crate::geom;

/// The entity custom data of an owned drop.
pub const TAG_DROP: &str = "owned_drop";
/// A drop is watched for dirty water while it can still be moving: 5 s.
pub const WATCH_TICKS: u64 = 100;
/// The dirty-water check runs with the water pressure, every 10 ticks.
pub const RESCUE_PERIOD: u64 = 10;

/// Whether the block at `pos` or the one below it is Level 37's dirty water.
#[must_use]
pub fn dirty_at_or_below(pos: (f64, f64, f64)) -> bool {
    let (x, y, z) = geom::block_of(pos.0, pos.1, pos.2);
    geom::is_l37_dangerous_water(x, y, z) || geom::is_l37_dangerous_water(x, y - 1, z)
}

/// Whether a throw's path hits dirty water: ten steps of half a tick's flight with gravity.
#[must_use]
pub fn path_hits_dirty(pos: (f64, f64, f64), velocity: (f64, f64, f64)) -> bool {
    let mut probe = pos;
    let mut step = (velocity.0 * 0.5, velocity.1 * 0.5, velocity.2 * 0.5);
    for _ in 0..10 {
        if dirty_at_or_below(probe) {
            return true;
        }
        probe = (probe.0 + step.0, probe.1 + step.1, probe.2 + step.2);
        step.1 -= 0.04;
    }
    false
}

/// Whether a drop is refused: the stored boat, everywhere; Level 0's compass and Old Key,
/// `kept`: the stack is one of them and carries its tag. Any other item, an ordinary
/// compass or trial key included, drops.
#[must_use]
pub fn never_dropped(item_name: &str, kept: bool) -> bool {
    let name = item_name.trim_start_matches("minecraft:");
    name == crate::boats::BOAT_ITEM.trim_start_matches("minecraft:") || kept
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIRTY: (f64, f64, f64) = (256.0 + 90.5, 65.2, 45.5);
    const CLEAN: (f64, f64, f64) = (256.0 + 40.5, 65.2, 27.5);
    /// On the Great Basin's south deck, just east of the dirty channel that leaves it.
    const SHORE: (f64, f64, f64) = (386.5, 66.0, 80.5);

    /// The stored boat, Level 0's compass and the Old Key (each known by its
    /// tag) are never dropped; anything else drops, an ordinary compass or trial key included.
    #[test]
    fn only_the_boat_and_the_games_compass_and_key_are_undroppable() {
        assert!(never_dropped("minecraft:birch_boat", false), "the boat");
        assert!(never_dropped("birch_boat", false));
        assert!(
            never_dropped(crate::compass::ITEM, true),
            "the game's compass"
        );
        assert!(
            !never_dropped(crate::compass::ITEM, false),
            "an ordinary one"
        );
        assert!(never_dropped("minecraft:trial_key", true), "the Old Key");
        assert!(!never_dropped("minecraft:trial_key", false), "a trial key");
        assert!(!never_dropped("minecraft:stone", false));
        let game = include_str!("game/drops.rs");
        assert!(game.contains("drops::never_dropped("));
        for tag in ["level0::TAG_COMPASS", "level0::TAG_KEY"] {
            assert!(game.contains(tag), "known by its tag: {tag}");
        }
        assert!(game.contains("crate::items::Item::OldKey.base()"));
    }

    #[test]
    fn dirty_water_counts_at_or_just_below_the_item() {
        assert!(dirty_at_or_below(DIRTY), "just above the surface");
        assert!(dirty_at_or_below((DIRTY.0, 63.5, DIRTY.2)), "in it");
        assert!(!dirty_at_or_below(CLEAN));
    }

    /// A throw over the dirty water is seen coming; one that stays over the dry floor or clean
    /// water is not stopped.
    #[test]
    fn a_throw_into_the_dirty_water_is_seen() {
        assert!(path_hits_dirty(DIRTY, (0.0, 0.0, 0.0)));
        assert!(
            path_hits_dirty(SHORE, (-0.3, 0.0, 0.0)),
            "thrown west, at the water"
        );
        assert!(
            !path_hits_dirty(SHORE, (0.1, 0.2, 0.0)),
            "thrown east, along the wall"
        );
        assert!(!path_hits_dirty(CLEAN, (0.3, 0.2, 0.0)));
    }
}

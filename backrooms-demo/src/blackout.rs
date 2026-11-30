//! Level 0's Blackout Zone, from the Backrooms wiki's Level 0: "Blackout Zones:
//! unlit sections where the floor may be recessed and flooded". An area of the outskirts, about
//! 25 x 25, with the outskirts' own walls, where every ceiling light is dead and the floor is one
//! block lower under a block of still water (world blocks, the same for everyone), with a dry tile
//! in a small clearing in its middle. Now nothing lies there and nothing is to be done
//! in it: it is a place only. Pure: the world builder makes the blocks (`build::outskirts`).

/// The zone `[x1, z1, x2, z2]`: 25 x 25 columns round a post of the outskirts' grid.
pub const ZONE: [i32; 4] = [-89, 93, -65, 117];
/// The zone's middle: the dry tile (its floor block stays at the level's floor, the water round it
/// one lower).
pub const MIDDLE: (i32, i32) = (-77, 105);
/// The clearing round the middle: no wall within this many blocks of it.
pub const CLEARING: i32 = 1;

/// Whether the column is in the zone.
#[must_use]
pub const fn contains(x: i32, z: i32) -> bool {
    x >= ZONE[0] && x <= ZONE[2] && z >= ZONE[1] && z <= ZONE[3]
}

/// Whether the column is the clearing round the middle (never a wall).
#[must_use]
pub const fn clearing(x: i32, z: i32) -> bool {
    let (dx, dz) = (x - MIDDLE.0, z - MIDDLE.1);
    dx >= -CLEARING && dx <= CLEARING && dz >= -CLEARING && dz <= CLEARING
}

/// Whether the column is the dry tile.
#[must_use]
pub const fn tile(x: i32, z: i32) -> bool {
    x == MIDDLE.0 && z == MIDDLE.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_is_about_25_by_25_with_its_tile_in_the_middle() {
        let (w, l) = (ZONE[2] - ZONE[0] + 1, ZONE[3] - ZONE[1] + 1);
        assert!(
            (24..=28).contains(&w) && (24..=28).contains(&l),
            "{w} x {l}"
        );
        assert_eq!(((ZONE[0] + ZONE[2]) / 2, (ZONE[1] + ZONE[3]) / 2), MIDDLE);
        assert!(contains(MIDDLE.0, MIDDLE.1) && tile(MIDDLE.0, MIDDLE.1));
        assert!(clearing(MIDDLE.0 + 1, MIDDLE.1 - 1) && !clearing(MIDDLE.0 + 2, MIDDLE.1));
        assert!(!contains(ZONE[0] - 1, MIDDLE.1) && !contains(MIDDLE.0, ZONE[3] + 1));
    }
}

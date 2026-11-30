//! Level 0 "The Lobby". Local coordinates; Level 0's corner is the world origin, so local and world
//! coordinates are the same here.
//!
//! The demo has no markers and no gate frame: the way on is a hole high in a thick wall where the
//! gate stood (`places::Hole`). The original game's build (`Look::JAVA`) keeps its markers and its
//! gate, as the reference the tests compare with.

use super::{Grid, Look};
use crate::geom::{CEILING_Y, FLOOR_Y, L0_JAVA_MARKERS, level0_spawn_chamber};
use crate::palette::{AIR, LODESTONE, OAK_SLAB, OCHRE_FROGLIGHT, YELLOW_TERRACOTTA, YELLOW_WOOL};
use crate::places::Hole;

const WIDTH: i32 = 176;
const LENGTH: i32 = 176;
const LIGHT_SPACING: i32 = 10;
const WALL: u8 = YELLOW_TERRACOTTA;
const CEILING: u8 = YELLOW_WOOL;
const LIGHT: u8 = OCHRE_FROGLIGHT;

const PARTITIONS: [[i32; 4]; 38] = [
    [14, 28, 54, 28],
    [66, 28, 108, 28],
    [124, 28, 164, 28],
    [28, 58, 76, 58],
    [92, 58, 136, 58],
    [150, 58, 170, 58],
    [10, 88, 44, 88],
    [60, 88, 104, 88],
    [122, 88, 166, 88],
    [24, 120, 70, 120],
    [88, 120, 126, 120],
    [142, 120, 168, 120],
    [12, 150, 52, 150],
    [70, 150, 112, 150],
    [128, 150, 166, 150],
    [38, 8, 38, 46],
    [82, 8, 82, 22],
    [82, 36, 82, 72],
    [122, 10, 122, 48],
    [154, 10, 154, 42],
    [20, 42, 20, 82],
    [56, 44, 56, 78],
    [112, 48, 112, 82],
    [144, 46, 144, 80],
    [48, 70, 48, 118],
    [92, 70, 92, 112],
    [132, 72, 132, 118],
    [36, 96, 36, 136],
    [76, 100, 76, 140],
    [116, 96, 116, 132],
    [154, 98, 154, 142],
    [18, 118, 18, 168],
    [66, 118, 66, 170],
    [112, 118, 112, 170],
    [150, 118, 150, 168],
    [52, 136, 52, 168],
    [98, 132, 98, 168],
    [136, 138, 136, 168],
];

const SHORT_FINS: [[i32; 4]; 21] = [
    [18, 16, 26, 16],
    [58, 18, 66, 18],
    [106, 18, 114, 18],
    [160, 16, 170, 16],
    [42, 44, 42, 52],
    [88, 44, 96, 44],
    [132, 44, 140, 44],
    [16, 70, 24, 70],
    [72, 72, 72, 80],
    [128, 72, 136, 72],
    [164, 76, 172, 76],
    [48, 108, 56, 108],
    [96, 108, 104, 108],
    [138, 108, 146, 108],
    [18, 134, 26, 134],
    [64, 134, 64, 142],
    [112, 142, 120, 142],
    [160, 132, 168, 132],
    [38, 164, 46, 164],
    [84, 166, 92, 166],
    [150, 162, 158, 162],
];

const COLUMNS: [[i32; 2]; 14] = [
    [30, 40],
    [70, 38],
    [104, 46],
    [138, 38],
    [24, 74],
    [92, 74],
    [162, 96],
    [54, 112],
    [104, 116],
    [146, 116],
    [34, 142],
    [82, 138],
    [126, 156],
    [160, 154],
];

/// Near a node or the gate, or within 3 blocks of the edge. The nodes are the original game's
/// places ([`L0_JAVA_MARKERS`]), so the core's maze stays the original one although the demo's
/// markers stand in the outskirts.
fn is_protected(x: i32, z: i32, radius: i32) -> bool {
    let points = [
        [80, 18],
        [88, 17],
        [124, 42],
        [44, 92],
        [136, 130],
        [WIDTH - 11, 24],
    ];
    points
        .iter()
        .any(|p| (x - p[0]).abs() <= radius && (z - p[1]).abs() <= radius)
        || x <= 2
        || z <= 2
        || x >= WIDTH - 3
        || z >= LENGTH - 3
}

/// The wall from Y 65 to 71.
fn wall_column(g: &mut Grid, x: i32, z: i32) {
    for y in FLOOR_Y + 1..CEILING_Y {
        g.place(x, y, z, WALL);
    }
}

/// A straight line of wall columns, skipping protected cells.
fn partition(g: &mut Grid, x1: i32, z1: i32, x2: i32, z2: i32) {
    let (dx, dz) = ((x2 - x1).signum(), (z2 - z1).signum());
    let (mut x, mut z) = (x1, z1);
    loop {
        if !is_protected(x, z, 4) {
            wall_column(g, x, z);
        }
        if x == x2 && z == z2 {
            break;
        }
        x += dx;
        z += dz;
    }
}

/// The original game's markers that are inside the grid, local (x, z); none in the demo's build.
fn markers_in(g: &Grid, look: &Look) -> Vec<(i32, i32)> {
    if look.l0_hole {
        return Vec::new();
    }
    L0_JAVA_MARKERS
        .into_iter()
        .map(|(x, z)| (x - g.origin_x, z - g.origin_z))
        .filter(|&(x, z)| x >= 0 && z >= 0 && x < g.width && z < g.length)
        .collect()
}

/// Lodestones at the four markers and the gate's compass target (the original game's build only).
pub fn guidance_anchors(g: &mut Grid, look: &Look) {
    if look.l0_hole {
        return;
    }
    for (x, z) in markers_in(g, look) {
        g.place(x, FLOOR_Y + 1, z, LODESTONE);
    }
    let (x, y, z) = JAVA_GATE_LODESTONE;
    g.place(x, y, z, LODESTONE);
}

/// The original game's gate lodestone, local.
const JAVA_GATE_LODESTONE: (i32, i32, i32) = (WIDTH - 13, FLOOR_Y + 3, 24);

/// The shell, Level 0's walls and the wind gate, in the original game's order, with the floor block
/// of `look`.
pub fn build(g: &mut Grid, look: &Look) {
    shell(g, look.l0_floor);
    for p in PARTITIONS {
        partition(g, p[0], p[1], p[2], p[3]);
    }
    for p in SHORT_FINS {
        partition(g, p[0], p[1], p[2], p[3]);
    }
    edge_breakers(g);
    for c in COLUMNS {
        for dx in 0..2 {
            for dz in 0..2 {
                if !is_protected(c[0] + dx, c[1] + dz, 4) {
                    wall_column(g, c[0] + dx, c[1] + dz);
                }
            }
        }
    }
    baffles(g);
    for i in 0..18_i32 {
        let x = 12 + (i * 23).rem_euclid(WIDTH - 24);
        let z = 18 + (i * 31).rem_euclid(LENGTH - 36);
        if !is_protected(x, z, 3) && g.get(x, FLOOR_Y + 1, z) == AIR {
            g.set(x, FLOOR_Y + 1, z, OAK_SLAB);
        }
    }
    for (x, z) in markers_in(g, look) {
        g.set(x, FLOOR_Y + 1, z, LODESTONE);
    }
    if look.l0_hole {
        hole(g);
    } else {
        wind_gate(g);
    }
}

/// The hole in the wall: a wall mass from the floor to the ceiling against the east wall,
/// where the gate stood, with a 2 x 2 hole high in its west face and a short tunnel behind it.
fn hole(g: &mut Grid) {
    let [x1, z1, x2, z2] = Hole::MASS;
    for x in x1..=x2 {
        for z in z1..=z2 {
            for y in FLOOR_Y + 1..CEILING_Y {
                let (lx, lz) = (x - g.origin_x, z - g.origin_z);
                if Hole::air(x, y, z) {
                    g.set(lx, y, lz, AIR);
                } else {
                    g.set(lx, y, lz, WALL);
                }
            }
        }
    }
}

fn shell(g: &mut Grid, floor: u8) {
    let (max_x, max_z) = (WIDTH - 1, LENGTH - 1);
    for x in 0..=max_x {
        for z in 0..=max_z {
            g.place(x, FLOOR_Y, z, floor);
            let light =
                x % LIGHT_SPACING == LIGHT_SPACING / 2 && z % LIGHT_SPACING == LIGHT_SPACING / 2;
            g.place(x, CEILING_Y, z, if light { LIGHT } else { CEILING });
            let edge = x == 0 || x == max_x || z == 0 || z == max_z;
            for y in FLOOR_Y + 1..CEILING_Y {
                if edge {
                    g.place(x, y, z, WALL);
                } else {
                    g.set(x, y, z, AIR);
                }
            }
        }
    }
}

/// Ribs from the outer walls, 8 blocks long (no protection check).
fn edge_breakers(g: &mut Grid) {
    let (max_x, max_z) = (WIDTH - 1, LENGTH - 1);
    for x in [16, 40, 64, 88, 112, 136, 160] {
        if x <= 1 || x >= max_x - 1 {
            continue;
        }
        for z in (1..=8).chain(max_z - 8..=max_z - 1) {
            wall_column(g, x, z);
        }
    }
    for z in [18, 44, 70, 96, 122, 148] {
        if z <= 1 || z >= max_z - 1 {
            continue;
        }
        for x in (1..=8).chain(max_x - 8..=max_x - 1) {
            wall_column(g, x, z);
        }
    }
}

/// Seeded short walls every 8 Z and 10 X.
fn baffles(g: &mut Grid) {
    let mut z = 10;
    while z < LENGTH - 10 {
        let x = 18 + (z * 37).rem_euclid(WIDTH - 36);
        partition(g, x, z, x, (LENGTH - 6).min(z + 5));
        let x2 = 18 + ((z + 29) * 41).rem_euclid(WIDTH - 36);
        partition(g, x2, z + 3, x2, (LENGTH - 6).min(z + 8));
        z += 8;
    }
    let mut x = 12;
    while x < WIDTH - 12 {
        let z = 14 + (x * 31).rem_euclid(LENGTH - 32);
        partition(g, x, z, (WIDTH - 6).min(x + 5), z);
        x += 10;
    }
}

/// The wind gate (the original game's build): a 6 x 9 x 5 wall frame with a 3 x 3 x 2 opening at Y
/// 67..68, sealed on every side, with the compass's lodestone inside it.
fn wind_gate(g: &mut Grid) {
    let base_x = WIDTH - 14;
    let center_z = 24;
    for dx in 0..=5 {
        for dz in -4..=4_i32 {
            for y in FLOOR_Y + 1..=FLOOR_Y + 5 {
                let opening = (2..=4).contains(&dx)
                    && dz.abs() <= 1
                    && (FLOOR_Y + 3..=FLOOR_Y + 4).contains(&y);
                if opening {
                    g.set(base_x + dx, y, center_z + dz, AIR);
                } else {
                    g.place(base_x + dx, y, center_z + dz, WALL);
                }
            }
        }
    }
    let (x, y, z) = JAVA_GATE_LODESTONE;
    g.set(x, y, z, LODESTONE);
}

/// The doorways into the outskirts: the outer wall cleared to air, the full height of the wall
/// (new for the demo: in the original game the level ends at its outer wall).
pub fn doors(g: &mut Grid) {
    for x in 0..WIDTH {
        for z in 0..LENGTH {
            if super::outskirts::core_door(x, z) {
                for y in FLOOR_Y + 1..CEILING_Y {
                    g.set(x, y, z, AIR);
                }
            }
        }
    }
}

/// The spawn chamber's outline cleared to air (Y 65..71).
pub fn spawn_chamber(g: &mut Grid) {
    let (x1, z1, x2, z2) = level0_spawn_chamber();
    for y in FLOOR_Y + 1..CEILING_Y {
        for (x, z) in [(x1, z1), (x2, z1), (x1, z2), (x2, z2)] {
            g.set(x, y, z, AIR);
        }
    }
    for x in x1 + 1..x2 {
        for y in FLOOR_Y + 1..CEILING_Y {
            g.set(x, y, z1, AIR);
            g.set(x, y, z2, AIR);
        }
    }
    for z in z1 + 1..z2 {
        for y in FLOOR_Y + 1..CEILING_Y {
            g.set(x1, y, z, AIR);
            g.set(x2, y, z, AIR);
        }
    }
}

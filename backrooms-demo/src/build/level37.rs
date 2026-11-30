//! Level 37, the pools (`design/level-37.md`). Every pool is closed on all sides, so the water
//! sources stay still.
//!
//! The level is its first version again, mended, with the two huge halls and the five
//! places that lead nowhere of the later rework in it. The first room, the second room, the Twin
//! Pools, the marble room, the channels and the whole east part are built as the first version
//! built them: the same tiles, the same raw prismarine under clean water, the same lanterns in the
//! ceilings, the same ribs over the channels, the same holes in a ceiling one block thick with a
//! rim of lanterns. What is mended there is in `geom` (the whole round pool, no ledge one block
//! wide, the columns down to the bed) and in the first hole's place, over the pool's middle.
//!
//! The level is built from `geom`'s maps: rooms and corridors are carved, every walkable column gets
//! its foundation, its air and its ceiling and every column beside one a wall (`seal`), the water is
//! filled in, and then come the lanterns, the ribs, the holes, the marble room, what the two huge
//! halls and the places that lead nowhere have of their own, the east part's own steps and the
//! valves.

use super::Grid;
use crate::geom::{
    CEILING_Y, FLOOR_Y, L37_BALCONY, L37_BALCONY_Y, L37_BASIN, L37_BRIDGE, L37_CORRIDORS_H,
    L37_CORRIDORS_V, L37_DRAINED, L37_EAST_CORRIDORS_H, L37_EAST_CORRIDORS_V, L37_EAST_ROOMS,
    L37_GIANT_PILLARS, L37_GRATE_Y, L37_GRATES, L37_GREAT_CEILING_Y, L37_HIGH_CEILING_Y,
    L37_LONG_BALCONY, L37_LONG_BALCONY_Y, L37_LONG_CEILING_Y, L37_LONG_LADDERS, L37_PIER,
    L37_PORTHOLE_Y, L37_PORTHOLES_Z, L37_ROOMS, L37_ROUND_ROOM, L37_SHAFT_BASES, L37_SHAFTS,
    L37_SIDE_CEILINGS, L37_SIDE_ROOMS, L37_STAIR_PILLAR, L37_STAIR_R2, L37_SUBMERGED, L37_TEETH_Z,
    L37_TOP_Y, L37_TUNNEL, L37_WET_LADDERS, L37Maps, Level, Water, l37, l37_buttress,
    l37_ceiling_y, l37_drained_slab, l37_giant_pillar, valve_anchor, valve_facing,
};
use crate::palette::{
    AIR, BLACK_WOOL, DARK_PRISMARINE, GLASS, IRON_BARS, IRON_BARS_EW, IRON_BARS_NS, LADDER,
    LADDER_WET, LEVER_N, PORTHOLE, PRISMARINE, QUARTZ_BLOCK, QUARTZ_BRICKS, QUARTZ_SLAB_BOTTOM,
    QUARTZ_SLAB_TOP, SEA_LANTERN, SMOOTH_QUARTZ, WATER, WHITE_CONCRETE, WHITE_GLASS, facing_offset,
};

/// The floor's tile: the decks, the foundation under them and so the sides of a pool under a deck.
const DECK: u8 = QUARTZ_BLOCK;
/// The wall's tile: walls, columns, pillars, and the side of a pool under a wall.
const TILE: u8 = SMOOTH_QUARTZ;
const CEILING: u8 = WHITE_CONCRETE;
/// The bottom of clean water, as it was: raw prismarine, which the water's own blue turns teal.
const CLEAN_BED: u8 = PRISMARINE;
/// The bottom of murky water.
const MURKY_BED: u8 = DARK_PRISMARINE;
const LIGHT: u8 = SEA_LANTERN;
/// What is behind a dark window and behind the arch's grate: black, with nothing lit near it.
const DARK: u8 = BLACK_WOOL;
/// The foundation's lowest layer.
const FOUNDATION_MIN_Y: i32 = FLOOR_Y - 8;
const WIDTH: i32 = Level::L37.width();
const LENGTH: i32 = Level::L37.length();
const N4: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// The first version's rooms with their ceiling lanterns: R1, R2, R4 and the marble room. (R3 and
/// R5 are the huge halls: a lantern 25 blocks up lights nothing, their light is the sky's.)
pub(super) const OLD_ROOMS: [usize; 4] = [0, 1, 3, 5];
/// The lanterns set by hand in the ceilings of R1, R2 and R4, where they were. (R1's fifth and
/// R4's fifth lie in their holes and are no lantern: the hole is cut after them, as it was.)
pub(super) const HAND_LANTERNS: [(i32, i32); 13] = [
    (15, 15),
    (39, 15),
    (15, 39),
    (39, 39),
    (27, 27),
    (54, 22),
    (70, 52),
    (62, 34),
    (104, 116),
    (146, 116),
    (104, 140),
    (146, 140),
    (125, 128),
];
/// The lanterns by rule, as they were: one every [`ROOM_GRID`] blocks in a room's ceiling, from 6
/// inside its box, and one every [`CORRIDOR_STEP`] along a corridor's middle line, from 4 inside
/// its end.
pub(super) const ROOM_GRID: usize = 12;
pub(super) const CORRIDOR_STEP: usize = 8;
/// The ribs over the three murky channels, as they were: a beam under the ceiling across the
/// channel, (along X, from, to, the channel's two wall lines, the step).
pub(super) const RIBS: [(bool, i32, i32, i32, i32, usize); 3] = [
    (true, 80, 104, 39, 51, 8),
    (false, 88, 108, 118, 130, 8),
    (true, 156, 170, 123, 137, 7),
];
/// The lanterns of the places that lead nowhere which have a ceiling one can light from: the
/// Showers' over the aisle, the Drained Pool's.
pub(super) const SIDE_LANTERNS: [(i32, i32); 12] = [
    (26, 55),
    (34, 55),
    (42, 55),
    (108, 157),
    (116, 157),
    (124, 157),
    (108, 165),
    (116, 165),
    (124, 165),
    (108, 173),
    (116, 173),
    (124, 173),
];
/// The light panels in a floor: where the Great Basin's bridge and its balcony pass under a
/// panel of the ceiling, their floor is a panel too and the light goes on down to the pier and
/// the deck (the middles; 3 x 3 at [`L37_BALCONY_Y`]).
pub(super) const FLOOR_PANELS: [(i32, i32); 2] = [(143, 69), (143, 80)];
/// The clean pools of the rework that are lit from their bottom on a grid of [`BOTTOM_GRID`]
/// through the pool's middle: the Long Hall's, the Shallows, the Round Room's. (The first version's
/// pools have no light under water but the east part's own.)
pub(super) const LIT_POOLS: [[i32; 4]; 3] = [
    [171, 154, 201, 174],
    [63, 101, 95, 123],
    [
        L37_ROUND_ROOM.0 - 5,
        L37_ROUND_ROOM.1 - 5,
        L37_ROUND_ROOM.0 + 5,
        L37_ROUND_ROOM.1 + 5,
    ],
];
pub(super) const BOTTOM_GRID: i32 = 8;
/// The Drained Pool's bed has its lanterns still, on a grid of this through the bed's middle.
pub(super) const DRAINED_GRID: i32 = 6;
/// The Lane Hall's three lines in its bottom: a lantern every [`LANE_STEP`] blocks, as they were.
pub(super) const LANES_X: [i32; 3] = [222, 228, 234];
pub(super) const LANES_Z: (i32, i32) = (151, 199);
pub(super) const LANE_STEP: usize = 4;
/// The north siphon's two lanterns, in the ceiling over valve 5.
pub(super) const NORTH_SIPHON_LIGHTS: [(i32, i32); 2] = [(235, 58), (237, 58)];
/// The marble room's floor of quartz bricks.
pub(super) const MARBLE: [i32; 4] = [181, 191, 201, 201];
/// The dark windows of the Great Basin's two long walls: two wide and two high, every
/// [`WINDOW_STEP`] blocks along the wall, in [`WINDOW_ROWS`] rows [`WINDOW_ROW_STEP`] apart from
/// [`WINDOW_Y`] up.
pub(super) const WINDOW_X: (i32, i32) = (110, 179);
pub(super) const WINDOW_STEP: i32 = 4;
pub(super) const WINDOW_Y: i32 = FLOOR_Y + 6;
pub(super) const WINDOW_ROWS: i32 = 4;
pub(super) const WINDOW_ROW_STEP: i32 = 5;
/// The Shallows' windows in its far (west) wall: two wide, one high, at eye height.
pub(super) const SHALLOWS_WINDOW_Z: (i32, i32) = (103, 121);
pub(super) const SHALLOWS_WINDOW_Y: i32 = FLOOR_Y + 2;

/// The middles of the light panels of the two huge halls: 3 x 3 of white glass in the ceiling, the
/// sky behind. The Great Basin's on a grid of 12, none over a pillar; four over the corners of the
/// Long Hall's clean pool. No other room has one: the first version's rooms have their lanterns.
pub(super) fn panels() -> Vec<(i32, i32)> {
    let mut all = Vec::new();
    for x in [107, 119, 131, 143, 155, 167, 179] {
        for z in [10, 21, 33, 45, 57, 69, 80] {
            if !L37_GIANT_PILLARS.contains(&(x, z)) {
                all.push((x, z));
            }
        }
    }
    all.extend([(174, 156), (198, 156), (174, 174), (198, 174)]);
    all
}

/// Level 37.
pub fn build(g: &mut Grid) {
    let maps = l37();
    let (low, high) = (CEILING_Y, L37_HIGH_CEILING_Y);
    // The places that lead nowhere first: where one shares a wall with a hall of the path, the
    // hall's wall is written over it.
    for (room, ceil) in L37_SIDE_ROOMS.iter().zip(L37_SIDE_CEILINGS) {
        carve_room(g, *room, ceil);
    }
    let ceilings = [
        high,
        low,
        L37_GREAT_CEILING_Y,
        high,
        L37_LONG_CEILING_Y,
        low,
    ];
    for (room, ceil) in L37_ROOMS.iter().zip(ceilings) {
        carve_room(g, *room, ceil);
    }
    for c in L37_CORRIDORS_H {
        carve_corridor(g, c, true, low);
    }
    for c in L37_CORRIDORS_V {
        carve_corridor(g, c, false, low);
    }
    for (room, ceil) in L37_EAST_ROOMS.iter().zip([high, high, high, low]) {
        carve_room(g, *room, ceil);
    }
    for c in L37_EAST_CORRIDORS_H {
        carve_corridor(g, c, true, low);
    }
    for c in L37_EAST_CORRIDORS_V.iter().chain([&L37_SUBMERGED]) {
        carve_corridor(g, *c, false, low);
    }
    seal(g, maps);
    fill_water(g, maps);

    // The first version's rooms, in its order.
    for (x, z) in HAND_LANTERNS {
        g.place(x, l37_ceiling_y(x, z), z, LIGHT);
    }
    for (along_x, from, to, w1, w2, step) in RIBS {
        ribs(g, along_x, from, to, w1, w2, low, step);
    }
    holes(g);
    marble_room(g);
    ruled_lanterns(g, maps);

    // The two huge halls and the places that lead nowhere.
    giant_pillars(g);
    roofs(g, maps);
    great_basin(g);
    long_hall(g);
    side_places(g);
    side_lights(g, maps);

    for id in ["valve_1", "valve_2", "valve_3"] {
        valve(g, id);
    }
    east_part(g, maps);
}

fn in_level(x: i32, z: i32) -> bool {
    (0..WIDTH).contains(&x) && (0..LENGTH).contains(&z)
}

fn inside(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// A room: floor, ceiling, walls on the box's edge, air inside.
fn carve_room(g: &mut Grid, r: [i32; 4], ceil: i32) {
    let [x1, z1, x2, z2] = r;
    for x in x1..=x2 {
        for z in z1..=z2 {
            if !in_level(x, z) {
                continue;
            }
            g.place(x, FLOOR_Y, z, DECK);
            g.place(x, ceil, z, CEILING);
            if x == x1 || x == x2 || z == z1 || z == z2 {
                for y in FLOOR_Y + 1..ceil {
                    g.place(x, y, z, TILE);
                }
            }
        }
    }
    for x in x1 + 1..x2 {
        for z in z1 + 1..z2 {
            for y in FLOOR_Y + 1..ceil {
                g.place(x, y, z, AIR);
            }
        }
    }
}

/// A corridor: walls on its two long sides only, so that it opens the walls it runs through.
fn carve_corridor(g: &mut Grid, c: [i32; 4], horizontal: bool, ceil: i32) {
    let [x1, z1, x2, z2] = c;
    for x in x1..=x2 {
        for z in z1..=z2 {
            if !in_level(x, z) {
                continue;
            }
            g.place(x, FLOOR_Y, z, DECK);
            g.place(x, ceil, z, CEILING);
            let edge = if horizontal {
                z == z1 || z == z2
            } else {
                x == x1 || x == x2
            };
            if edge {
                for y in FLOOR_Y + 1..ceil {
                    g.place(x, y, z, TILE);
                }
            }
        }
    }
    let (xs, zs) = if horizontal {
        (x1..=x2, z1 + 1..=z2 - 1)
    } else {
        (x1 + 1..=x2 - 1, z1..=z2)
    };
    for x in xs {
        for z in zs.clone() {
            for y in FLOOR_Y + 1..ceil {
                g.place(x, y, z, AIR);
            }
        }
    }
}

/// A column under the Round Room's dome.
fn dome(x: i32, z: i32) -> bool {
    let (mx, mz, r2, _) = L37_ROUND_ROOM;
    (x - mx) * (x - mx) + (z - mz) * (z - mz) <= r2
}

/// A column with air in it up to a ceiling of its own: one a player can be in, and a buttress
/// of the Long Hall, which stands in the hall's air.
fn open(maps: &L37Maps, x: i32, z: i32) -> bool {
    maps.reachable(x, z) || l37_buttress(x, z).is_some()
}

/// Every walkable column gets its foundation of floor tile up to its bed (to the deck where it is
/// dry), its air and its ceiling, and every column beside it that is not walkable a wall of wall
/// tile from the foundation's bottom to the ceiling: the level's walls, the columns, the pillars,
/// the partitions. Where a column's ceiling is two or more lower than a neighbour's (a doorway
/// into a higher hall, the high end of a tooth of the Long Hall's roof), tile closes the wall over
/// it. A buttress is tile up to its top and air from there.
fn seal(g: &mut Grid, maps: &L37Maps) {
    for x in 0..WIDTH {
        for z in 0..LENGTH {
            let air_from = if maps.reachable(x, z) {
                let bed = maps.bed_y(x, z);
                for y in FOUNDATION_MIN_Y..bed {
                    g.set(x, y, z, DECK);
                }
                if maps.depth(x, z) == 0 {
                    g.set(x, bed, z, DECK);
                }
                bed + 1
            } else if let Some(top) = l37_buttress(x, z) {
                for y in FOUNDATION_MIN_Y..=top {
                    g.set(x, y, z, TILE);
                }
                top + 1
            } else {
                continue;
            };
            let ceil = l37_ceiling_y(x, z);
            for y in air_from..ceil {
                g.set(x, y, z, AIR);
            }
            g.set(x, ceil, z, CEILING);
            for (dx, dz) in N4 {
                let (wx, wz) = (x + dx, z + dz);
                if !in_level(wx, wz) {
                    continue;
                }
                if open(maps, wx, wz) {
                    // A dome's steps are closed two thick: no ring of it hangs by its corners.
                    let over = l37_ceiling_y(wx, wz) - i32::from(!dome(x, z));
                    for y in ceil + 1..=over {
                        if g.get(x, y, z) == AIR {
                            g.set(x, y, z, TILE);
                        }
                    }
                    continue;
                }
                for y in FOUNDATION_MIN_Y..=ceil {
                    g.place(wx, y, wz, TILE);
                }
            }
        }
    }
}

/// The bed of every water column (raw prismarine under clean water, dark under murky) and water
/// from there up to the deck's level.
fn fill_water(g: &mut Grid, maps: &L37Maps) {
    for x in 0..WIDTH {
        for z in 0..LENGTH {
            let depth = maps.depth(x, z);
            if depth <= 0 {
                continue;
            }
            let bed = maps.bed_y(x, z);
            g.set(x, bed, z, if depth == 3 { MURKY_BED } else { CLEAN_BED });
            for y in bed + 1..=FLOOR_Y {
                g.set(x, y, z, WATER);
            }
        }
    }
}

/// The ribs over a channel, as they were: at every step a beam of tile under the ceiling from wall
/// to wall. (The original game set a column at each end of the beam too; both stand in the
/// channel's wall.)
#[allow(clippy::too_many_arguments)]
fn ribs(
    g: &mut Grid,
    along_x: bool,
    from: i32,
    to: i32,
    wall1: i32,
    wall2: i32,
    ceil: i32,
    step: usize,
) {
    for at in (from..=to).step_by(step) {
        for across in wall1..=wall2 {
            let (x, z) = if along_x { (at, across) } else { (across, at) };
            g.place(x, ceil - 1, z, TILE);
        }
    }
}

/// The three holes in the ceiling: the ceiling open to the sky and a rim of lanterns round the
/// opening, in the ceiling's own layer.
fn holes(g: &mut Grid) {
    for ([x1, z1, x2, z2], ceil) in L37_SHAFTS.into_iter().zip(L37_SHAFT_BASES) {
        for x in x1 - 1..=x2 + 1 {
            for z in z1 - 1..=z2 + 1 {
                let open = inside([x1, z1, x2, z2], x, z);
                g.set(x, ceil, z, if open { AIR } else { LIGHT });
            }
        }
    }
}

/// A floor of quartz bricks and a ceiling of wall tile with a lantern wherever `(x + z) & 3 == 0`:
/// the marble room's and the Last Bath's, as they were.
fn marble(g: &mut Grid, b: [i32; 4], skip: Option<[i32; 4]>) {
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            if !skip.is_some_and(|s| inside(s, x, z)) {
                g.place(x, FLOOR_Y, z, QUARTZ_BRICKS);
            }
            let block = if (x + z) & 3 == 0 { LIGHT } else { TILE };
            g.place(x, CEILING_Y, z, block);
        }
    }
}

/// The marble room: once the old game's ending, now a room on the way with nothing in it.
fn marble_room(g: &mut Grid) {
    marble(g, MARBLE, None);
}

/// The lanterns by rule, as they were: on each old room's grid and on each corridor's middle line,
/// only where the ceiling is still its own block (so none in a hole or beside a lantern set by
/// hand in the same place).
fn ruled_lanterns(g: &mut Grid, maps: &L37Maps) {
    let mut cells = Vec::new();
    for r in OLD_ROOMS.map(|i| L37_ROOMS[i]) {
        cells.extend(room_grid(r));
    }
    for c in L37_CORRIDORS_H {
        let z = (c[1] + c[3]) / 2;
        cells.extend(corridor_line(c[0], c[2]).map(|x| (x, z)));
    }
    for c in L37_CORRIDORS_V {
        let x = (c[0] + c[2]) / 2;
        cells.extend(corridor_line(c[1], c[3]).map(|z| (x, z)));
    }
    for (x, z) in cells {
        lantern_in_ceiling(g, maps, x, z);
    }
}

/// A lantern in a column's ceiling, if the column is walkable and its ceiling is still ceiling or
/// wall tile.
fn lantern_in_ceiling(g: &mut Grid, maps: &L37Maps, x: i32, z: i32) {
    if !maps.reachable(x, z) {
        return;
    }
    let ceil = l37_ceiling_y(x, z);
    let now = g.get(x, ceil, z);
    if now == CEILING || now == TILE {
        g.set(x, ceil, z, LIGHT);
    }
}

/// A room's lantern grid: every [`ROOM_GRID`] blocks from 6 inside its box.
pub(super) fn room_grid(r: [i32; 4]) -> impl Iterator<Item = (i32, i32)> {
    (r[0] + 6..r[2])
        .step_by(ROOM_GRID)
        .flat_map(move |x| (r[1] + 6..r[3]).step_by(ROOM_GRID).map(move |z| (x, z)))
}

/// Where a corridor's ceiling lanterns stand along it, from its first to its last block.
pub(super) fn corridor_line(from: i32, to: i32) -> impl Iterator<Item = i32> {
    (from + 4..=to - 4).step_by(CORRIDOR_STEP)
}

/// The Great Basin's giant pillars are tile through and through, from the foundation to the
/// ceiling (`seal` built their outer ring).
fn giant_pillars(g: &mut Grid) {
    for (px, pz) in L37_GIANT_PILLARS {
        for x in px - 4..=px + 4 {
            for z in pz - 4..=pz + 4 {
                if l37_giant_pillar(x, z) {
                    for y in FOUNDATION_MIN_Y..L37_GREAT_CEILING_Y {
                        g.set(x, y, z, TILE);
                    }
                }
            }
        }
    }
}

/// The roofs of glass: the two huge halls' light panels, the slopes of the Long Hall's teeth, the
/// Well's whole roof, the Round Room's round window.
fn roofs(g: &mut Grid, maps: &L37Maps) {
    for (mx, mz) in panels() {
        for x in mx - 1..=mx + 1 {
            for z in mz - 1..=mz + 1 {
                if maps.reachable(x, z) {
                    let ceil = l37_ceiling_y(x, z);
                    g.set(x, ceil, z, WHITE_GLASS);
                    // Nothing over a panel: the sky's light falls through it.
                    for y in ceil + 1..=L37_TOP_Y {
                        g.set(x, y, z, AIR);
                    }
                }
            }
        }
    }
    let hall = L37_ROOMS[4];
    for x in hall[0] + 1..hall[2] {
        for z in L37_TEETH_Z.0..=L37_TEETH_Z.1 {
            let roof = l37_ceiling_y(x, z);
            if roof > L37_LONG_CEILING_Y || l37_ceiling_y(x, z + 1) > roof {
                g.set(x, roof, z, GLASS);
            }
        }
    }
    let well = L37_SIDE_ROOMS[3];
    for x in well[0] + 1..well[2] {
        for z in well[1] + 1..well[3] {
            g.set(x, L37_SIDE_CEILINGS[3], z, GLASS);
        }
    }
    let (mx, mz, _, _) = L37_ROUND_ROOM;
    for x in mx - 2..=mx + 2 {
        for z in mz - 2..=mz + 2 {
            if (x - mx) * (x - mx) + (z - mz) * (z - mz) <= 8 {
                let ceil = l37_ceiling_y(x, z);
                for y in ceil + 1..=L37_TOP_Y {
                    g.set(x, y, z, AIR);
                }
                g.set(x, ceil, z, WHITE_GLASS);
            }
        }
    }
}

/// The wedge of the spiral stair a column lies in, of sixteen to a turn: 0 looks south from the
/// pillar (the pier), and they count on towards the east.
fn wedge(dx: i32, dz: i32) -> i32 {
    let turn = f64::from(dx).atan2(f64::from(dz)) / std::f64::consts::TAU;
    #[allow(clippy::cast_possible_truncation)]
    let sixteenth = (turn * 16.0).round() as i32;
    sixteenth.rem_euclid(16)
}

/// What the Great Basin has of its own: the spiral stair round its pillar, the bridge from the
/// stair's top to the balcony on the south wall, their rails, the dark windows of the two long
/// walls and the grate at the end of the arch's tunnel.
fn great_basin(g: &mut Grid) {
    let floor = L37_BALCONY_Y;
    // The stair: tread `k` of 32 lies half a block higher than tread `k - 1`; the deck of the pier
    // is tread 0 and the top landing tread 32. An odd tread is the lower half of a block, an even
    // one the upper half of the block under it.
    let (cx, cz) = L37_STAIR_PILLAR;
    for dx in -8..=8 {
        for dz in -8..=8_i32 {
            let d2 = dx * dx + dz * dz;
            if l37_giant_pillar(cx + dx, cz + dz) || d2 > L37_STAIR_R2 {
                continue;
            }
            let (x, z) = (cx + dx, cz + dz);
            if inside(L37_PIER, x, z) {
                g.set(x, FLOOR_Y + 8, z, QUARTZ_SLAB_TOP);
                g.set(x, floor, z, TILE);
                continue;
            }
            let first = wedge(dx, dz);
            for k in [first, first + 16] {
                if k == 0 {
                    continue;
                }
                if k % 2 == 1 {
                    g.set(x, FLOOR_Y + 1 + (k - 1) / 2, z, QUARTZ_SLAB_BOTTOM);
                } else {
                    g.set(x, FLOOR_Y + k / 2, z, QUARTZ_SLAB_TOP);
                }
            }
        }
    }
    // The landing's east side, over the stair's first treads: floor and rail.
    let [bx1, bz1, bx2, bz2] = L37_BRIDGE;
    for z in L37_PIER[1]..bz1 {
        g.set(bx2, floor, z, TILE);
        g.set(bx2, floor + 1, z, IRON_BARS_NS);
    }
    for x in bx1..=bx2 {
        for z in bz1..=bz2 {
            g.set(x, floor, z, TILE);
            if x == bx1 || x == bx2 {
                g.set(x, floor + 1, z, IRON_BARS_NS);
            }
        }
    }
    let [x1, z1, x2, z2] = L37_BALCONY;
    for x in x1..=x2 {
        for z in z1..=z2 {
            g.set(x, floor, z, TILE);
            if x == x1 || x == x2 {
                g.set(x, floor + 1, z, IRON_BARS_NS);
            } else if z == z1 && (x <= bx1 || x >= bx2) {
                g.set(x, floor + 1, z, IRON_BARS_EW);
            }
        }
    }
    for (mx, mz) in FLOOR_PANELS {
        for x in mx - 1..=mx + 1 {
            for z in mz - 1..=mz + 1 {
                g.set(x, floor, z, WHITE_GLASS);
            }
        }
    }
    // The windows: a hole one deep in the wall and black behind it. None where the channel C3
    // leaves through the south wall, none where the balcony hangs.
    let hall = L37_ROOMS[2];
    for x in WINDOW_X.0..=WINDOW_X.1 {
        if (x - WINDOW_X.0).rem_euclid(WINDOW_STEP) > 1 {
            continue;
        }
        for row in 0..WINDOW_ROWS {
            for y in [0, 1].map(|up| WINDOW_Y + row * WINDOW_ROW_STEP + up) {
                g.set(x, y, hall[1], AIR);
                g.set(x, y, hall[1] - 1, DARK);
                let channel = y <= CEILING_Y && x >= 117 && x <= 131;
                let balcony = y >= floor - 1 && y <= floor + 3 && x >= x1 - 3 && x <= x2 + 2;
                if !channel && !balcony {
                    g.set(x, y, hall[3], AIR);
                    g.set(x, y, hall[3] + 1, DARK);
                }
            }
        }
    }
    // The grate: bars in the tunnel's end wall from the water up to the vault, black behind.
    let [_, tz1, tx2, tz2] = L37_TUNNEL;
    for z in tz1 + 1..tz2 {
        for y in FLOOR_Y + 1..l37_ceiling_y(tx2, z) {
            g.set(tx2 + 1, y, z, IRON_BARS_NS);
            g.set(tx2 + 2, y, z, DARK);
        }
    }
}

/// What the Long Hall has of its own: the balcony over its north deck with its rail and its two
/// ladders, the portholes in its long walls, the two ladders with rails from the causeway into
/// the clean pool. (Its buttresses are `seal`'s, its roof's glass `roofs`'.)
fn long_hall(g: &mut Grid) {
    let [x1, z1, x2, z2] = L37_LONG_BALCONY;
    for x in x1..=x2 {
        for z in z1..=z2 {
            g.set(x, L37_LONG_BALCONY_Y, z, TILE);
        }
        g.set(x, L37_LONG_BALCONY_Y + 1, z2, IRON_BARS_EW);
    }
    for (x, z) in L37_LONG_LADDERS {
        for y in FLOOR_Y + 1..=L37_LONG_BALCONY_Y {
            g.set(x, y, z, LADDER);
        }
    }
    let hall = L37_ROOMS[4];
    for z in L37_PORTHOLES_Z {
        // None on the west wall where the channel C4 comes in.
        if !(122..=138).contains(&z) {
            g.set(hall[0], L37_PORTHOLE_Y, z, PORTHOLE);
        }
        g.set(hall[2], L37_PORTHOLE_Y, z, PORTHOLE);
    }
    for (x, z) in L37_WET_LADDERS {
        for y in FLOOR_Y - 1..=FLOOR_Y {
            g.set(x, y, z, LADDER_WET);
        }
        for post in [x - 1, x + 1] {
            for y in FLOOR_Y + 1..=FLOOR_Y + 2 {
                g.set(post, y, z - 1, IRON_BARS);
            }
        }
    }
}

/// What the places that lead nowhere have of their own: the half steps of the Drained Pool, the
/// Shallows' dark windows.
fn side_places(g: &mut Grid) {
    let [x1, z1, x2, z2] = L37_DRAINED;
    for z in z1..=z2 {
        if l37_drained_slab(z) {
            for x in x1..=x2 {
                g.set(x, crate::geom::l37_drained_y(z) + 1, z, QUARTZ_SLAB_BOTTOM);
            }
        }
    }
    let wall = L37_SIDE_ROOMS[1][0];
    for z in SHALLOWS_WINDOW_Z.0..=SHALLOWS_WINDOW_Z.1 {
        if (z - SHALLOWS_WINDOW_Z.0).rem_euclid(WINDOW_STEP) <= 1 {
            g.set(wall, SHALLOWS_WINDOW_Y, z, AIR);
            g.set(wall - 1, SHALLOWS_WINDOW_Y, z, DARK);
        }
    }
}

/// The light of the rework's own places: the ceiling lanterns of the Showers and the Drained
/// Pool, the lanterns in the bottom of the Long Hall's clean pool, the Shallows and the Round
/// Room's pool, and the Drained Pool's dry bed.
fn side_lights(g: &mut Grid, maps: &L37Maps) {
    for (x, z) in SIDE_LANTERNS {
        lantern_in_ceiling(g, maps, x, z);
    }
    for p in LIT_POOLS {
        let (mx, mz) = ((p[0] + p[2]) / 2, (p[1] + p[3]) / 2);
        for x in p[0]..=p[2] {
            for z in p[1]..=p[3] {
                if (x - mx) % BOTTOM_GRID == 0
                    && (z - mz) % BOTTOM_GRID == 0
                    && maps.water(x, z) == Some(Water::Clean)
                {
                    g.set(x, maps.bed_y(x, z), z, LIGHT);
                }
            }
        }
    }
    let [x1, z1, x2, z2] = L37_DRAINED;
    let (mx, mz) = ((x1 + x2) / 2, (z1 + z2) / 2);
    for x in x1..=x2 {
        for z in z1..=z2 {
            if (x - mx) % DRAINED_GRID == 0 && (z - mz) % DRAINED_GRID == 0 {
                g.set(x, maps.bed_y(x, z), z, LIGHT);
            }
        }
    }
}

/// The east part's own steps, as they were in the first version: the Lane Hall's lanes lit from
/// below and its island pillar, the dam over its dive and the dive's lit bottom, the lintels over
/// the three grated doorways, the Last Bath, the ceiling lanterns, valves 4 and 5.
fn east_part(g: &mut Grid, maps: &L37Maps) {
    let high = L37_HIGH_CEILING_Y;
    // The Lane Hall: lanterns in the pool's bottom along three lanes.
    for x in LANES_X {
        for z in (LANES_Z.0..=LANES_Z.1).step_by(LANE_STEP) {
            if maps.depth(x, z) == 2 {
                g.place(x, FLOOR_Y - 2, z, LIGHT);
            }
        }
    }
    for y in FLOOR_Y + 1..high {
        g.place(229, y, 175, TILE);
    }
    // The dam: solid from one block under the surface up to the ceiling, water under it, lit from
    // its bottom.
    let [cx1, cz1, cx2, cz2] = L37_SUBMERGED;
    for x in cx1 + 1..cx2 {
        for z in cz1..=cz2 {
            for y in FLOOR_Y - 1..high {
                g.place(x, y, z, TILE);
            }
            if (z - cz1) % 2 == 0 {
                g.place(x, FLOOR_Y - 4, z, LIGHT);
            }
        }
    }
    // Wall from over the doorway to under the ceiling, so that the bars fill the whole opening.
    for (x1, x2, z, _) in L37_GRATES {
        for x in x1..=x2 {
            for y in L37_GRATE_Y.1 + 1..l37_ceiling_y(x, z) {
                g.place(x, y, z, TILE);
            }
        }
    }
    // The Last Bath, as the marble room; its basin lit from its bottom.
    let r = L37_EAST_ROOMS[3];
    marble(g, [r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1], Some(L37_BASIN));
    let [bx1, bz1, bx2, bz2] = L37_BASIN;
    for x in bx1..=bx2 {
        for z in bz1..=bz2 {
            g.place(x, FLOOR_Y - 2, z, LIGHT);
        }
    }
    // The corridors keep the old corridors' lantern spacing, the south siphon the old rooms'. The
    // north siphon is lit only by the dive and two lanterns over valve 5.
    let mut cells = Vec::new();
    for c in L37_EAST_CORRIDORS_H {
        let z = (c[1] + c[3]) / 2;
        cells.extend(corridor_line(c[0], c[2]).map(|x| (x, z)));
    }
    for c in L37_EAST_CORRIDORS_V {
        let x = (c[0] + c[2]) / 2;
        cells.extend(corridor_line(c[1], c[3]).map(|z| (x, z)));
    }
    cells.extend(room_grid(L37_EAST_ROOMS[1]));
    for (x, z) in cells {
        g.place(x, l37_ceiling_y(x, z), z, LIGHT);
    }
    for (x, z) in NORTH_SIPHON_LIGHTS {
        g.place(x, high, z, LIGHT);
    }
    for id in ["valve_4", "valve_5"] {
        valve(g, id);
    }
}

/// A valve: a lever on the wall, two above the deck, its support a block of that wall.
fn valve(g: &mut Grid, id: &str) {
    let Some((lx, lz, sx, sz)) = valve_anchor(id) else {
        return;
    };
    let y = FLOOR_Y + 2;
    g.place(sx, y, sz, TILE);
    g.set(lx, y, lz, LEVER_N + facing_offset(valve_facing(id)));
}

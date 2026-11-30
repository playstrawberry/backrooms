//! Level 0's outskirts: the endless yellow rooms around the original level (new for Backrooms
//! Demo). The original 176 x 176 level, with the story's nodes and the rift, is the core; the
//! outskirts surround it on the west, the north and the south, and reach it through doorways in
//! its outer wall.
//!
//! Nothing is stored: every block is a pure function of its position and one fixed seed, so the
//! outskirts are the same for everyone, every day and on every server, and a chunk costs the same
//! wherever it is (the chunk generator asks for its columns, nothing else). The plan is a grid of
//! staggered 24-block areas, each with two parallel partitions, a crossing fin and sometimes
//! a 2 x 2 column. Floor between the areas and around fixed places keeps the plan connected.
//! The lights hang on the core's 10-block grid. The fixed rooms (`places`) own their boxes.
//! Round the Manila Room the yellow wallpaper turns into manila step by step
//! (`manila::manila_paper`); the Blackout Zone (`blackout`) keeps the plan's walls, but its lights
//! are dead and its floor is one lower under a block of still water.

use crate::geom::{CEILING_Y, FLOOR_Y};
use crate::palette::{
    AIR, BARRIER, MANILA_WALL, OCHRE_FROGLIGHT, WATER, YELLOW_CONCRETE, YELLOW_TERRACOTTA,
    YELLOW_WOOL,
};

/// The whole of Level 0, the core included: world `[x1, z1, x2, z2]`, outer wall on its edges.
/// 386 x 386 blocks, 4.8 times the core's area. Every edge lies on the cell grid.
pub const BOX: [i32; 4] = [-210, -112, 175, 273];
/// The core: the original level (`Level::L0`'s grid), walls on its edges.
pub const CORE: [i32; 4] = [0, 0, 175, 175];
/// Cells are this far apart, wall to wall. The core's walls (X 0, Z 0, Z 175) lie on the grid.
pub const CELL: i32 = 7;
/// The light grid of the core (`LIGHT_SPACING`), in world coordinates.
const LIGHT_SPACING: i32 = 10;
/// The fixed seed of the plan.
const SEED: u64 = 0x5b2e_0a17_9c4d_3f61;

pub const FLOOR: u8 = YELLOW_CONCRETE;
pub const WALL: u8 = YELLOW_TERRACOTTA;
pub const CEILING: u8 = YELLOW_WOOL;
pub const LIGHT: u8 = OCHRE_FROGLIGHT;

const fn inside(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// Whether the column is in the outskirts: in Level 0's box, outside the core.
#[must_use]
pub const fn contains(x: i32, z: i32) -> bool {
    inside(BOX, x, z) && !inside(CORE, x, z)
}

/// Whether the column is in the core.
#[must_use]
pub const fn in_core(x: i32, z: i32) -> bool {
    inside(CORE, x, z)
}

/// `SplitMix64`'s finaliser: a well-mixed 64-bit number from any input.
const fn mix(mut v: u64) -> u64 {
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^ (v >> 31)
}

/// The plan's number for a thing (`what`) at a grid place.
#[allow(clippy::cast_sign_loss)]
const fn hash(what: u64, a: i32, b: i32) -> u64 {
    mix(SEED
        ^ what.wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ ((a as u32 as u64) << 32)
        ^ (b as u32 as u64))
}

/// What stands between two posts, by the offset along the segment (1 to 6; 0 is a post).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Segment {
    Open,
    /// A wall with one centred doorway: its first offset and its width (2, 3 or 4).
    Door(i32, i32),
    /// A four-block wall with a one-block opening at each end.
    TwoDoors,
}

impl Segment {
    /// Whether the offset (1 to 6) is wall.
    #[must_use]
    const fn wall_at(self, offset: i32) -> bool {
        match self {
            Self::Open => false,
            Self::Door(from, width) => offset < from || offset >= from + width,
            Self::TwoDoors => offset != 1 && offset != CELL - 1,
        }
    }
}

/// The segment on the line `line` (X for a wall that runs along Z, and the other way round),
/// between posts `cell * CELL` and `(cell + 1) * CELL`.
#[must_use]
const fn segment(along_z: bool, line: i32, cell: i32) -> Segment {
    let h = hash(if along_z { 1 } else { 2 }, line, cell);
    #[allow(clippy::cast_possible_truncation)]
    let roll = (h % 100) as i32;
    if roll < 50 {
        Segment::Open
    } else if roll < 99 {
        #[allow(clippy::cast_possible_truncation)]
        let width = match (h >> 8) % 10 {
            0 => 2,
            1..=3 => 3,
            _ => 4,
        };
        let from = if width == 4 { 2 } else { 3 };
        Segment::Door(from, width)
    } else {
        Segment::TwoDoors
    }
}

/// The previous plan inside the Blackout Zone and the Manila wallpaper gradient.
const fn landmark_wall(x: i32, z: i32) -> bool {
    let (ox, oz) = (x.rem_euclid(CELL), z.rem_euclid(CELL));
    let (cx, cz) = (x.div_euclid(CELL), z.div_euclid(CELL));
    match (ox == 0, oz == 0) {
        (true, true) => {
            segment(true, cx, cz).wall_at(1)
                || segment(true, cx, cz - 1).wall_at(CELL - 1)
                || segment(false, cz, cx).wall_at(1)
                || segment(false, cz, cx - 1).wall_at(CELL - 1)
        }
        (true, false) => segment(true, cx, cz).wall_at(oz),
        (false, true) => segment(false, cz, cx).wall_at(ox),
        (false, false) => (ox == 3 || ox == 4) && (oz == 3 || oz == 4) && hash(3, cx, cz) % 100 < 2,
    }
}

/// Take a ten-bit draw from the area's seed.
const fn draw(seed: u64, shift: u32, range: u64) -> i32 {
    (((seed >> shift) & 1023) % range) as i32
}

/// Each area has open floor around its partitions. Stagger the rows of areas to break up
/// aligned sight lines. The two parallel partitions start at opposite ends of the area.
const fn partition_wall(x: i32, z: i32) -> bool {
    const SPAN: i32 = 24;
    let row = z.div_euclid(SPAN);
    let shifted_x = x - (hash(9, 0, row) % SPAN as u64) as i32;
    let col = shifted_x.div_euclid(SPAN);
    let (u, v) = (shifted_x.rem_euclid(SPAN), z.rem_euclid(SPAN));
    let seed = hash(12, col, row);
    let (u, v) = if seed & 1 == 0 { (u, v) } else { (v, u) };
    let (near_line, far_line) = (1 + draw(seed, 1, 11), 12 + draw(seed, 11, 11));
    let cross_line = 1 + draw(seed, 21, 22);
    let (near_len, far_len) = (13 + draw(seed, 31, 9), 13 + draw(seed, 41, 9));
    let fin_len = 14 + draw(seed, 51, 7);
    let fin_start = 1 + (hash(54, col, row) % (SPAN - fin_len - 1) as u64) as i32;
    let (pillar_x, pillar_z) = (4 + draw(seed, 21, 16), 4 + draw(seed, 11, 16));

    (v == near_line && u >= 1 && u <= near_len)
        || (v == far_line && u >= SPAN - far_len - 1 && u < SPAN - 1)
        || (u == cross_line && v >= fin_start && v < fin_start + fin_len)
        || ((seed >> 61) % 3 == 0
            && u >= pillar_x
            && u <= pillar_x + 1
            && v >= pillar_z
            && v <= pillar_z + 1)
}

const fn within_two(b: [i32; 4], x: i32, z: i32) -> bool {
    inside([b[0] - 2, b[1] - 2, b[2] + 2, b[3] + 2], x, z)
}

/// Floor between the new partitions and the fixed walls, wide enough for each doorway.
const fn clear_around_landmarks(x: i32, z: i32) -> bool {
    if x < BOX[0] + 2
        || x > BOX[2] - 2
        || z < BOX[1] + 2
        || z > BOX[3] - 2
        || within_two(CORE, x, z)
        || within_two(crate::blackout::ZONE, x, z)
        || crate::manila::distance(x, z) <= crate::manila::GRADIENT
    {
        return true;
    }
    let mut i = 0;
    while i < crate::places::ROOMS.len() {
        if within_two(crate::places::ROOMS[i].bounds, x, z) {
            return true;
        }
        i += 1;
    }
    false
}

/// The decoration draw for a lot that can contain a swallowed-object row, from
/// `props::Draw::new` with its row draw. Keep the same lots so the longer walls do
/// not make rows appear where none fit before.
#[allow(clippy::cast_sign_loss)]
const fn row_lot(lot_x: i32, lot_z: i32) -> bool {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    const ROW_SEED: u64 = 0x7a3c_51e9_04b2_d86f;
    const ROW_DRAW: u64 = 0x5000;
    let state = mix(ROW_SEED
        ^ ((lot_x as u32 as u64) << 32)
        ^ lot_z as u32 as u64
        ^ ROW_DRAW.wrapping_mul(STEP));
    mix(state.wrapping_add(STEP)) % 100 < crate::props::ROW_SHARE
}

const fn row_lot_edge(u: i32, v: i32, side: u64, start: i32) -> bool {
    let edge = if side.is_multiple_of(2) {
        1
    } else {
        crate::props::LOT - 2
    };
    let (along, across) = if side < 2 { (u, v) } else { (v, u) };
    across == edge && along >= start && along < start + ROW_LOT_WALL_LENGTH
}

const ROW_LOT_WALL_LENGTH: i32 = 20;

/// Preserve the approaches where rows use the existing core or outer wall.
/// In other row lots, partitions at the edges leave the row's anchor area open.
const fn row_lot_wall(x: i32, z: i32, lot_x: i32, lot_z: i32) -> bool {
    const LOT: i32 = crate::props::LOT;
    let (x0, z0) = (lot_x * LOT, lot_z * LOT);
    if !inside([BOX[0] + 1, BOX[1] + 1, BOX[2] - LOT, BOX[3] - LOT], x0, z0)
        || inside([CORE[0] - LOT, CORE[1] - LOT, CORE[2], CORE[3]], x0, z0)
    {
        return landmark_wall(x, z);
    }
    if clear_around_landmarks(x, z) {
        return false;
    }

    let (u, v) = (x - x0, z - z0);
    let seed = hash(21, lot_x, lot_z);
    let start = 1 + ((seed >> 4) % (LOT - ROW_LOT_WALL_LENGTH - 1) as u64) as i32;
    row_lot_edge(u, v, seed % 4, start) || row_lot_edge(u, v, (seed + 1) % 4, start)
}

/// Whether the column holds a wall from the floor to the ceiling.
#[must_use]
pub const fn wall(x: i32, z: i32) -> bool {
    if !contains(x, z) {
        return false;
    }
    if x == BOX[0] || x == BOX[2] || z == BOX[1] || z == BOX[3] {
        return true;
    }
    if let Some(room) = crate::places::room_wall(x, z) {
        return room;
    }
    if crate::blackout::contains(x, z) {
        return !crate::blackout::clearing(x, z) && landmark_wall(x, z);
    }
    if crate::manila::near(x, z) {
        return landmark_wall(x, z);
    }
    let (lot_x, lot_z) = (
        x.div_euclid(crate::props::LOT),
        z.div_euclid(crate::props::LOT),
    );
    if row_lot(lot_x, lot_z) {
        row_lot_wall(x, z, lot_x, lot_z)
    } else {
        partition_wall(x, z) && !clear_around_landmarks(x, z)
    }
}

/// Whether a ceiling place holds a light: the light grid's (about one in eight is dead; none in the
/// Blackout Zone or the Manila Room), and the Manila Room's own over its table.
#[must_use]
pub const fn light(x: i32, z: i32) -> bool {
    if crate::manila::in_room(x, z) {
        return crate::manila::room_light(x, z);
    }
    x.rem_euclid(LIGHT_SPACING) == LIGHT_SPACING / 2
        && z.rem_euclid(LIGHT_SPACING) == LIGHT_SPACING / 2
        && contains(x, z)
        && !hash(4, x, z).is_multiple_of(8)
        && !crate::blackout::contains(x, z)
}

/// The wallpaper of a wall block: yellow, or manila near the Manila Room.
#[allow(clippy::cast_sign_loss)]
const fn paper(x: i32, y: i32, z: i32) -> u8 {
    if crate::manila::near(x, z)
        && crate::manila::manila_paper(x, z, hash(5 + (y as u32 as u64), x, z) >> 7)
    {
        MANILA_WALL
    } else {
        WALL
    }
}

/// The block at a world position: air outside the outskirts. Level 0's rooms (`places`) are part
/// of it: a hall's barriers, the dead man's door's lintel, the Manila Room's walls, doors,
/// floorboards, table and chairs; and the Blackout Zone's lower floor, its water and the dry tile
/// in its middle.
#[must_use]
pub const fn block(x: i32, y: i32, z: i32) -> u8 {
    if !contains(x, z) {
        return AIR;
    }
    let blackout = crate::blackout::contains(x, z);
    let room = crate::places::room_at(x, z);
    let manila_inner = match room {
        Some(r) => matches!(r.kind, crate::places::Kind::Manila) && !r.on_edge(x, z),
        None => false,
    };
    if blackout && y == FLOOR_Y - 1 {
        FLOOR
    } else if y == FLOOR_Y {
        if blackout {
            if wall(x, z) {
                paper(x, y, z)
            } else if crate::blackout::tile(x, z) {
                FLOOR
            } else {
                WATER
            }
        } else if let Some(b) = crate::manila::floor(x, z) {
            b
        } else {
            FLOOR
        }
    } else if y == CEILING_Y {
        if light(x, z) { LIGHT } else { CEILING }
    } else if y > FLOOR_Y && y < CEILING_Y {
        if manila_inner {
            match crate::manila::inner(x, y, z) {
                Some(b) => b,
                None => AIR,
            }
        } else if wall(x, z) {
            paper(x, y, z)
        } else if crate::places::dead_door_lintel(x, y, z) {
            WALL
        } else if crate::places::barrier_column(x, z) {
            BARRIER
        } else {
            AIR
        }
    } else {
        AIR
    }
}

/// The column runs (y0, y1, block) of an outskirts column, bottom first; none outside them.
#[must_use]
pub fn column(x: i32, z: i32) -> Vec<(i32, i32, u8)> {
    if !contains(x, z) {
        return Vec::new();
    }
    if crate::places::room_at(x, z).is_none()
        && !crate::manila::near(x, z)
        && !crate::blackout::contains(x, z)
    {
        let mut runs = vec![(FLOOR_Y, FLOOR_Y, FLOOR)];
        if wall(x, z) {
            runs.push((FLOOR_Y + 1, CEILING_Y - 1, WALL));
        }
        runs.push((
            CEILING_Y,
            CEILING_Y,
            if light(x, z) { LIGHT } else { CEILING },
        ));
        return runs;
    }
    let mut runs: Vec<(i32, i32, u8)> = Vec::new();
    for y in FLOOR_Y - 1..=CEILING_Y {
        let b = block(x, y, z);
        match runs.last_mut() {
            Some(last) if last.2 == b && last.1 == y - 1 => last.1 = y,
            _ if b == AIR => {}
            _ => runs.push((y, y, b)),
        }
    }
    runs
}

/// Every light of the outskirts, in X then Z order.
#[must_use]
pub fn lights() -> Vec<(i32, i32, i32)> {
    let mut out = Vec::new();
    let first = |from: i32| from + (LIGHT_SPACING / 2 - from).rem_euclid(LIGHT_SPACING);
    let mut x = first(BOX[0]);
    while x <= BOX[2] {
        let mut z = first(BOX[1]);
        while z <= BOX[3] {
            if light(x, z) {
                out.push((x, CEILING_Y, z));
            }
            z += LIGHT_SPACING;
        }
        x += LIGHT_SPACING;
    }
    out
}

/// The doorways in the core's outer wall, each `(along_z, line, from, to)`: on the wall at X or Z
/// `line`, open from `from` to `to` (inclusive) along the other axis, the full height of the
/// wall. In the middle of a cell, so a door is never closed by a wall of the outskirts, and
/// between the ribs the original level builds from its outer walls.
pub const CORE_DOORS: [(bool, i32, i32, i32); 18] = {
    const X: [i32; 6] = [3, 7, 10, 14, 17, 20];
    const Z: [i32; 6] = [4, 8, 11, 15, 19, 22];
    let mut out = [(false, 0, 0, 0); 18];
    let mut i = 0;
    while i < 6 {
        let x = X[i] * CELL + 2;
        out[i] = (false, CORE[1], x, x + 2);
        out[6 + i] = (false, CORE[3], x, x + 2);
        let z = Z[i] * CELL + 2;
        out[12 + i] = (true, CORE[0], z, z + 2);
        i += 1;
    }
    out
};

/// Whether a column of the core's outer wall is a doorway.
#[must_use]
pub const fn core_door(x: i32, z: i32) -> bool {
    let mut i = 0;
    while i < CORE_DOORS.len() {
        let (along_z, line, from, to) = CORE_DOORS[i];
        let (on, at) = if along_z { (x, z) } else { (z, x) };
        if on == line && at >= from && at <= to {
            return true;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const DIRECTIONS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

    /// Interior floor and full-height partitions. The shell and fixed places do not
    /// contribute to wall density or run length, and they end a sight line.
    fn plan_metrics(
        core: &crate::build::Grid,
        in_core_region: bool,
    ) -> [f64; 3] {
        use crate::places::Hole;

        let bounds = if in_core_region { CORE } else { BOX };
        let [x1, z1, x2, z2] = bounds;
        let width = (x2 - x1 + 1) as usize;
        let length = (z2 - z1 + 1) as usize;
        let mut plan = vec![None; width * length];
        let index = |x: i32, z: i32| (x - x1) as usize * length + (z - z1) as usize;
        for x in x1 + 1..x2 {
            for z in z1 + 1..z2 {
                if in_core_region {
                    if inside(Hole::MASS, x, z) {
                        continue;
                    }
                    plan[index(x, z)] = Some(core.get(x, FLOOR_Y + 2, z) == WALL);
                } else if contains(x, z)
                    && crate::places::room_at(x, z).is_none()
                    && !crate::blackout::contains(x, z)
                {
                    plan[index(x, z)] = Some(wall(x, z));
                }
            }
        }
        let at = |x, z| plan[index(x, z)];
        let (mut walls, mut floor, mut runs, mut run_blocks) = (0, 0, 0, 0);
        let mut views = Vec::new();
        for x in x1 + 1..x2 {
            for z in z1 + 1..z2 {
                match at(x, z) {
                    Some(true) => {
                        walls += 1;
                        let mut isolated = true;
                        for (dx, dz) in [(1, 0), (0, 1)] {
                            let before = at(x - dx, z - dz) == Some(true);
                            let after = at(x + dx, z + dz) == Some(true);
                            isolated &= !before && !after;
                            if !before && after {
                                let mut len = 2;
                                while at(x + dx * len, z + dz * len) == Some(true) {
                                    len += 1;
                                }
                                runs += 1;
                                run_blocks += len;
                            }
                        }
                        if isolated {
                            runs += 1;
                            run_blocks += 1;
                        }
                    }
                    Some(false) => {
                        floor += 1;
                        // The same fixed, position-based sample in both regions.
                        if hash(30, x, z) % 16 == 0 {
                            let longest = DIRECTIONS
                                .into_iter()
                                .map(|(dx, dz)| {
                                    let mut distance = 1;
                                    while at(x + dx * distance, z + dz * distance) == Some(false) {
                                        distance += 1;
                                    }
                                    distance - 1
                                })
                                .max()
                                .unwrap_or(0);
                            views.push(longest);
                        }
                    }
                    None => {}
                }
            }
        }
        views.sort_unstable();
        let lo = views[(views.len() - 1) / 2];
        let hi = views[views.len() / 2];
        [
            100.0 * f64::from(walls) / f64::from(floor),
            f64::from(run_blocks) / f64::from(runs),
            f64::from(lo + hi) / 2.0,
        ]
    }

    #[test]
    fn the_box_is_more_than_four_times_the_core_and_lies_on_the_grid() {
        let area = |b: [i32; 4]| i64::from(b[2] - b[0] + 1) * i64::from(b[3] - b[1] + 1);
        assert!(
            area(BOX) >= 4 * area(CORE),
            "{} against {}",
            area(BOX),
            area(CORE)
        );
        for v in [BOX[0], BOX[1], BOX[2], BOX[3], CORE[0], CORE[1], CORE[3]] {
            assert_eq!(v.rem_euclid(CELL), 0, "{v}");
        }
        assert_eq!(
            CORE[2], BOX[2],
            "the east side is the core's: the rift's side stays as it is"
        );
    }

    /// The same plan everywhere and always: the blocks depend on the position only.
    #[test]
    fn the_plan_is_fixed() {
        let sample: Vec<u8> = (-60..-40)
            .flat_map(|x| (-30..-10).map(move |z| block(x, 66, z)))
            .collect();
        let again: Vec<u8> = (-60..-40)
            .flat_map(|x| (-30..-10).map(move |z| block(x, 66, z)))
            .collect();
        assert_eq!(sample, again);
    }

    #[test]
    fn the_outskirts_match_the_core_wall_density_runs_and_sight_lines() {
        let core = crate::build::build_level(crate::geom::Level::L0);
        let reference = plan_metrics(&core, true);
        let outskirts = plan_metrics(&core, false);
        let names = [
            "wall blocks per 100 floor blocks",
            "mean wall run",
            "median sight line",
        ];
        for ((name, core), outskirts) in names.into_iter().zip(reference).zip(outskirts) {
            assert!(
                (outskirts - core).abs() <= 0.2 * core,
                "{name}: outskirts {outskirts:.2}, core {core:.2}"
            );
        }
    }

    /// Every floor column of the outskirts and the core's doorways is reached from every other
    /// one, walking (one free block is enough: a player is 0.6 wide).
    #[test]
    fn every_room_of_the_outskirts_is_reached_from_the_core() {
        let free = |x: i32, z: i32| contains(x, z) && !wall(x, z);
        let entrances: Vec<(i32, i32)> = CORE_DOORS
            .iter()
            .flat_map(|&(along_z, line, from, to)| {
                (from..=to).map(move |at| {
                    if along_z {
                        (line - 1, at)
                    } else {
                        (at, line + if line == CORE[1] { -1 } else { 1 })
                    }
                })
            })
            .collect();
        assert_eq!(entrances.len(), 18 * 3);
        for &(x, z) in &entrances {
            assert!(free(x, z), "outside the door at {x} {z}");
        }
        let start = entrances[0];
        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some((x, z)) = queue.pop_front() {
            for (dx, dz) in DIRECTIONS {
                let n = (x + dx, z + dz);
                if free(n.0, n.1) && seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        let all = (BOX[0]..=BOX[2])
            .flat_map(|x| (BOX[1]..=BOX[3]).map(move |z| (x, z)))
            .filter(|&(x, z)| free(x, z))
            .count();
        assert_eq!(seen.len(), all, "every free column is reached");
    }

    #[test]
    fn all_eighteen_core_doorways_remain_open() {
        let core = crate::build::build_level(crate::geom::Level::L0);
        for &(along_z, line, from, to) in &CORE_DOORS {
            for at in from..=to {
                let (x, z) = if along_z { (line, at) } else { (at, line) };
                for y in FLOOR_Y + 1..CEILING_Y {
                    assert_eq!(core.get(x, y, z), AIR, "door at {x} {y} {z}");
                }
            }
        }
    }

    /// Fingerprint of every palette byte in the built core.
    /// This includes the floor, the 18 doorways, the hole, and the vents.
    #[test]
    fn the_core_plan_is_unchanged_block_for_block() {
        let core = crate::build::build_level(crate::geom::Level::L0);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for x in 0..core.width {
            for z in 0..core.length {
                for &block in core.column(x, z) {
                    hash = (hash ^ u64::from(block)).wrapping_mul(0x0100_0000_01b3);
                }
            }
        }
        assert_eq!(hash, 0x48f0_81e8_3308_422d);
    }

    /// Level 0's rooms stand in the outskirts as `places` says: each room's edge is wall but for
    /// its doorways, a hall's and the dead man's room's inside is open floor; the chunk generator's
    /// column runs say the same as the blocks.
    #[test]
    fn the_rooms_stand_in_the_outskirts() {
        for room in crate::places::rooms() {
            let b = room.bounds;
            for x in b[0]..=b[2] {
                for z in b[1]..=b[3] {
                    let mut runs = Vec::new();
                    for y in FLOOR_Y..=CEILING_Y {
                        let here = block(x, y, z);
                        if here != AIR {
                            match runs.last_mut() {
                                Some((_, y1, b1)) if *b1 == here && *y1 == y - 1 => *y1 = y,
                                _ => runs.push((y, y, here)),
                            }
                        }
                    }
                    assert_eq!(column(x, z), runs, "{} {x} {z}", room.name);
                    if room.on_edge(x, z) {
                        let door = room.door(x, z);
                        assert_eq!(wall(x, z), !door, "{} {x} {z}", room.name);
                        continue;
                    }
                    assert_eq!(
                        block(x, CEILING_Y, z) == LIGHT,
                        light(x, z),
                        "{} {x} {z}",
                        room.name
                    );
                    if room.kind == crate::places::Kind::Manila {
                        assert_eq!(wall(x, z), crate::manila::blocked(x, z), "{x} {z}");
                    } else {
                        assert!(!wall(x, z), "{} {x} {z} is open", room.name);
                    }
                }
            }
        }
    }

    /// The Blackout Zone keeps the plan's walls, but no light hangs over it, and every open
    /// column's floor is one lower under a block of water, but the dry tile in its middle, round
    /// which a small clearing is open. Its water is closed in: no open column outside it is lower.
    #[test]
    fn the_blackout_zone_is_dark_lower_and_flooded() {
        let [x1, z1, x2, z2] = crate::blackout::ZONE;
        let mut water = 0;
        for x in x1..=x2 {
            for z in z1..=z2 {
                assert!(!light(x, z), "a light at {x} {z}");
                assert_eq!(block(x, CEILING_Y, z), CEILING);
                assert_eq!(block(x, FLOOR_Y - 1, z), FLOOR, "the lower floor");
                let here = block(x, FLOOR_Y, z);
                if wall(x, z) {
                    assert_ne!(here, WATER);
                    assert_ne!(block(x, FLOOR_Y + 1, z), AIR);
                } else if crate::blackout::tile(x, z) {
                    assert_eq!(here, FLOOR, "the dry tile");
                    assert_eq!(block(x, FLOOR_Y + 1, z), AIR);
                } else {
                    assert_eq!(here, WATER, "{x} {z}");
                    assert_eq!(block(x, FLOOR_Y + 1, z), AIR);
                    water += 1;
                }
                if crate::blackout::clearing(x, z) {
                    assert!(!wall(x, z), "the clearing at {x} {z}");
                }
                // The runs of the chunk generator say the same.
                let from_runs = |y: i32| {
                    column(x, z)
                        .into_iter()
                        .find(|r| y >= r.0 && y <= r.1)
                        .map_or(AIR, |r| r.2)
                };
                for y in FLOOR_Y - 2..=CEILING_Y {
                    assert_eq!(from_runs(y), block(x, y, z), "{x} {y} {z}");
                }
            }
        }
        assert!(water > 300, "{water} flooded columns");
        // Closed in: round the zone every column has its floor at the level's floor.
        for x in x1 - 1..=x2 + 1 {
            for z in [z1 - 1, z2 + 1] {
                assert_ne!(block(x, FLOOR_Y, z), WATER);
                assert_ne!(block(x, FLOOR_Y, z), AIR);
            }
        }
        for z in z1 - 1..=z2 + 1 {
            for x in [x1 - 1, x2 + 1] {
                assert_ne!(block(x, FLOOR_Y, z), WATER);
                assert_ne!(block(x, FLOOR_Y, z), AIR);
            }
        }
    }

    /// Round the Manila Room the walls' wallpaper turns into manila step by step: none from 18
    /// blocks out, all within 2, and the share grows block by block between; the room's own walls
    /// are manila, its floor spruce boards, and its ceiling has one light.
    #[test]
    fn the_wallpaper_turns_manila_round_the_manila_room() {
        use crate::manila::{self, GRADIENT, ROOM};
        let mut by_distance: std::collections::BTreeMap<i32, (u32, u32)> =
            std::collections::BTreeMap::new();
        for x in ROOM[0] - GRADIENT - 4..=ROOM[2] + GRADIENT + 4 {
            for z in ROOM[1] - GRADIENT - 4..=ROOM[3] + GRADIENT + 4 {
                if !contains(x, z)
                    || crate::places::room_at(x, z)
                        .is_some_and(|r| r.kind != crate::places::Kind::Manila)
                {
                    continue;
                }
                for y in FLOOR_Y + 1..CEILING_Y {
                    let b = block(x, y, z);
                    if b == WALL || b == MANILA_WALL {
                        let d = manila::distance(x, z);
                        let e = by_distance.entry(d).or_default();
                        e.0 += 1;
                        e.1 += u32::from(b == MANILA_WALL);
                    }
                }
            }
        }
        for (d, (all, paper)) in &by_distance {
            if *d >= GRADIENT {
                assert_eq!(*paper, 0, "at {d}");
            } else if *d <= manila::GRADIENT_FULL {
                assert_eq!(paper, all, "at {d}");
            }
        }
        // The share grows towards the room (averaged over 4 blocks, the patches are random).
        let share = |from: i32| {
            let (a, p) = (from..from + 4)
                .filter_map(|d| by_distance.get(&d))
                .fold((0, 0), |s, v| (s.0 + v.0, s.1 + v.1));
            f64::from(p) / f64::from(a.max(1))
        };
        assert!(
            share(3) > share(8) && share(8) > share(13),
            "{} {} {}",
            share(3),
            share(8),
            share(13)
        );
        assert!(share(13) > 0.05 && share(3) < 1.0);
        let (lx, lz) = manila::LIGHT;
        assert_eq!(block(lx, CEILING_Y, lz), LIGHT);
        let lights = (ROOM[0] + 1..ROOM[2])
            .flat_map(|x| (ROOM[1] + 1..ROOM[3]).map(move |z| (x, z)))
            .filter(|&(x, z)| block(x, CEILING_Y, z) == LIGHT)
            .count();
        assert_eq!(lights, 1);
        assert_eq!(
            block(ROOM[0] + 1, FLOOR_Y, ROOM[1] + 1),
            crate::palette::SPRUCE_PLANKS
        );
        assert_eq!(block(ROOM[0], FLOOR_Y + 3, ROOM[1] + 2), MANILA_WALL);
        let (ex, ez) = manila::ENTRY;
        assert_eq!(
            block(ex + 1, FLOOR_Y + 1, ez),
            crate::palette::BROWN_TERRACOTTA
        );
        assert!(crate::palette::passable(block(ex, FLOOR_Y + 1, ez)));
    }

    #[test]
    fn a_column_is_floor_walls_and_ceiling_and_nothing_in_the_core() {
        assert!(column(50, 50).is_empty(), "the core");
        assert!(column(300, 50).is_empty(), "outside Level 0");
        let (x, z) = (BOX[0], 10);
        assert_eq!(
            column(x, z),
            vec![
                (FLOOR_Y, FLOOR_Y, FLOOR),
                (FLOOR_Y + 1, CEILING_Y - 1, WALL),
                (
                    CEILING_Y,
                    CEILING_Y,
                    if light(x, z) { LIGHT } else { CEILING }
                )
            ],
            "the outer wall"
        );
        for x in -30..0 {
            for z in -30..0 {
                for y in FLOOR_Y - 2..=CEILING_Y + 2 {
                    let from_runs = column(x, z)
                        .into_iter()
                        .find(|r| y >= r.0 && y <= r.1)
                        .map_or(AIR, |r| r.2);
                    assert_eq!(from_runs, block(x, y, z), "{x} {y} {z}");
                }
            }
        }
    }

    #[test]
    fn lights_hang_on_the_cores_grid_and_some_are_dead() {
        let all = lights();
        assert!(
            all.iter()
                .all(|&(x, y, z)| x.rem_euclid(10) == 5 && z.rem_euclid(10) == 5 && y == CEILING_Y)
        );
        assert!(all.iter().all(|&(x, _, z)| contains(x, z)));
        let places = (BOX[0]..=BOX[2])
            .filter(|x| x.rem_euclid(10) == 5)
            .flat_map(|x| {
                (BOX[1]..=BOX[3])
                    .filter(|z| z.rem_euclid(10) == 5)
                    .map(move |z| (x, z))
            })
            .filter(|&(x, z)| contains(x, z))
            .count();
        let dead = places - all.len();
        assert!(
            dead * 100 / places >= 8 && dead * 100 / places <= 17,
            "{dead} of {places} dead"
        );
    }

    #[test]
    fn the_core_doors_are_in_its_walls_between_its_ribs() {
        for (along_z, line, from, to) in CORE_DOORS {
            assert_eq!(to - from, 2);
            assert!([CORE[0], CORE[1], CORE[3]].contains(&line));
            for at in from - 1..=to + 1 {
                assert_ne!(
                    at.rem_euclid(CELL),
                    0,
                    "no line of the outskirts meets a door"
                );
            }
            let ribs: &[i32] = if along_z {
                &[18, 44, 70, 96, 122, 148]
            } else {
                &[16, 40, 64, 88, 112, 136, 160]
            };
            for at in from..=to {
                assert!(!ribs.contains(&at), "a rib at {at}");
            }
        }
        assert!(core_door(24, 0) && core_door(0, 31) && core_door(52, 175));
        assert!(!core_door(22, 0) && !core_door(24, 1));
    }
}

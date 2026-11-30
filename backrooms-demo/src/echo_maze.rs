//! The Echo Maze, the section after Level 0: a maze in Level 0's yellow with no
//! light, walked by ear towards dripping water and after a light that keeps ahead. This module is
//! pure: the layout and where each member's guiding light stands; the game carries it out.
//!
//! The maze is a grid of 15 by 15 walkable cells of 2 by 2 blocks with one-block walls on a
//! 3-block grid, carved once from a fixed seed by a depth-first walk, so it is the same for
//! everyone and has exactly one path between any two cells (a spanning tree).
//!
//! Its last three cells each way are one room, the pit room ([`PIT_ROOM`]): nine pits in
//! its floor ([`PITS`]) and the Dark's one lamp over the middle one. With the room taken as one
//! place the maze is still a spanning tree. Water drips below the middle pit, and a
//! member who drops into any pit ([`in_pit`]) goes on to Level 37's first pool. Nothing else leads
//! out of the Dark.

use std::collections::VecDeque;

use crate::geom::FLOOR_Y;

/// The section's box, world `[x1, z1, x2, z2]`, walls on its edges.
pub const BOX: [i32; 4] = [192, 80, 239, 127];
/// Cells along X and Z.
pub const CELLS: usize = 15;
/// The seed of the layout. Changing it changes the maze for everyone.
const SEED: u64 = 0x0EC4_0A2E;
/// Where a member arrives: in the north-west cell.
pub const ENTRY: (f64, f64, f64) = (194.5, 65.0, 82.5);
/// The pit room: the Dark's last three cells each way are one room, world
/// `[x1, z1, x2, z2]` with its walls (the west and north ones the maze's, the east and south ones
/// the Dark's outer wall); its inside is 10 x 10.
pub const PIT_ROOM: [i32; 4] = [228, 116, 239, 127];
/// The nine pits, each 2 x 2, by their north-west column: a grid of 3 x 3 with one block of
/// carpet between two pits and round them all.
pub const PITS: [(i32, i32); 9] = {
    let mut out = [(0, 0); 9];
    let mut i = 0;
    while i < 9 {
        out[i] = (
            PIT_ROOM[0] + 2 + 3 * (i as i32 % 3),
            PIT_ROOM[1] + 2 + 3 * (i as i32 / 3),
        );
        i += 1;
    }
    out
};
/// A pit's bottom: black, far under the height a fall is caught at (`geom::FALL_RESCUE_Y`), so
/// nobody ever lands on it. A pit is closed below: under an open one the noon sky would light it
/// and show through it.
pub const PIT_BOTTOM_Y: i32 = 24;
/// The pit room's lamp, the Dark's one working light: 2 x 2 blocks in the ceiling over the
/// middle pit, by its north-west column.
pub const PIT_LAMP: (i32, i32) = (PITS[4].0, PITS[4].1);
/// Ticks between two drips for one member (2 s).
pub const DRIP_TICKS: u64 = 40;
/// Ticks between two looks at where the guiding lights stand (a quarter of a second: a walking
/// member has moved one block).
pub const GUIDE_TICKS: u64 = 5;
/// How far ahead of a member his light stands: this many steps of one block along his way to the
/// pit room.
pub const GUIDE_AHEAD: u16 = 10;
/// The light's level at its own place (the game's `palette::LIGHT_11`, an invisible light block).
/// It falls by one a block, so ten blocks back, where the member stands, the floor is barely lit:
/// he walks at the dark edge of a glow he never reaches.
pub const GUIDE_LEVEL: u16 = 11;
/// The light hangs at a head's height, so floor and walls are lit alike.
pub const GUIDE_Y: i32 = FLOOR_Y + 2;

/// The first block (west and north) of a cell.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
pub const fn cell_origin(cx: usize, cz: usize) -> (i32, i32) {
    (BOX[0] + 1 + 3 * cx as i32, BOX[1] + 1 + 3 * cz as i32)
}

/// Whether the column is inside the pit room (its walls left out).
#[must_use]
pub const fn in_pit_room(x: i32, z: i32) -> bool {
    x > PIT_ROOM[0] && x < PIT_ROOM[2] && z > PIT_ROOM[1] && z < PIT_ROOM[3]
}

/// Whether the column is one of a pit's four.
#[must_use]
pub const fn pit_at(x: i32, z: i32) -> bool {
    let mut i = 0;
    while i < PITS.len() {
        let (px, pz) = PITS[i];
        if x >= px && x <= px + 1 && z >= pz && z <= pz + 1 {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether the ceiling block over the column is the pit room's lamp.
#[must_use]
pub const fn pit_lamp_at(x: i32, z: i32) -> bool {
    x >= PIT_LAMP.0 && x <= PIT_LAMP.0 + 1 && z >= PIT_LAMP.1 && z <= PIT_LAMP.1 + 1
}

/// Whether a member at `(x, y, z)` has dropped into a pit: his feet are under the carpet's layer
/// in one of a pit's columns. On the carpet between two pits, or over a pit's edge with
/// his feet still on the carpet, he has not.
#[must_use]
pub fn in_pit(x: f64, y: f64, z: f64) -> bool {
    #[allow(clippy::cast_possible_truncation)]
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    y < f64::from(FLOOR_Y) && pit_at(bx, bz)
}

/// Where the water drips that a party follows through the Dark: in the middle pit, under the
/// lamp, a block under the carpet.
#[must_use]
pub fn drip_at() -> (f64, f64, f64) {
    (
        f64::from(PIT_LAMP.0) + 1.0,
        f64::from(FLOOR_Y) - 1.0,
        f64::from(PIT_LAMP.1) + 1.0,
    )
}

/// Whether the cell is one of the pit room's nine.
#[must_use]
pub const fn pit_room_cell(cx: usize, cz: usize) -> bool {
    cx >= CELLS - 3 && cz >= CELLS - 3
}

/// The maze's passages: `east[cx][cz]` opens the wall between (cx, cz) and (cx + 1, cz),
/// `south[cx][cz]` the one between (cx, cz) and (cx, cz + 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maze {
    pub east: [[bool; CELLS]; CELLS],
    pub south: [[bool; CELLS]; CELLS],
}

impl Maze {
    /// The one layout, carved by a depth-first walk from the entry cell with a fixed seed.
    #[must_use]
    pub fn carve() -> Self {
        let mut maze = Self {
            east: [[false; CELLS]; CELLS],
            south: [[false; CELLS]; CELLS],
        };
        let mut seen = [[false; CELLS]; CELLS];
        let mut state = SEED;
        let mut next = |n: usize| {
            // A 64-bit linear congruential step (Knuth's MMIX constants), high bits used.
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(state >> 33).unwrap_or(0) % n
        };
        let mut stack = vec![(0_usize, 0_usize)];
        seen[0][0] = true;
        while let Some(&(cx, cz)) = stack.last() {
            let mut options = Vec::with_capacity(4);
            if cx + 1 < CELLS && !seen[cx + 1][cz] {
                options.push((cx + 1, cz));
            }
            if cx > 0 && !seen[cx - 1][cz] {
                options.push((cx - 1, cz));
            }
            if cz + 1 < CELLS && !seen[cx][cz + 1] {
                options.push((cx, cz + 1));
            }
            if cz > 0 && !seen[cx][cz - 1] {
                options.push((cx, cz - 1));
            }
            if options.is_empty() {
                stack.pop();
                continue;
            }
            let (nx, nz) = options[next(options.len())];
            if nx != cx {
                maze.east[cx.min(nx)][cz] = true;
            } else {
                maze.south[cx][cz.min(nz)] = true;
            }
            seen[nx][nz] = true;
            stack.push((nx, nz));
        }
        maze.join_pit_room();
        maze
    }

    /// The last three cells each way become one room. Without them the walk's tree
    /// falls into parts; each part keeps one of its passages into the room and the others are
    /// walled up, so there is still exactly one way between any two places outside the room.
    fn join_pit_room(&mut self) {
        const FIRST: usize = CELLS - 3;
        let inside = |cx: usize, cz: usize| cx >= FIRST && cz >= FIRST;
        let mut part = [[usize::MAX; CELLS]; CELLS];
        let mut parts = 0;
        for sx in 0..CELLS {
            for sz in 0..CELLS {
                if inside(sx, sz) || part[sx][sz] != usize::MAX {
                    continue;
                }
                part[sx][sz] = parts;
                let mut queue = VecDeque::from([(sx, sz)]);
                while let Some((cx, cz)) = queue.pop_front() {
                    for (nx, nz) in self.neighbours(cx, cz) {
                        if !inside(nx, nz) && part[nx][nz] == usize::MAX {
                            part[nx][nz] = parts;
                            queue.push_back((nx, nz));
                        }
                    }
                }
                parts += 1;
            }
        }
        let mut joined = vec![false; parts];
        for i in FIRST..CELLS {
            // The room's west wall at row `i`, then its north wall at column `i`.
            for (from, door) in [
                ((FIRST - 1, i), &mut self.east[FIRST - 1][i]),
                ((i, FIRST - 1), &mut self.south[i][FIRST - 1]),
            ] {
                if *door {
                    let p = part[from.0][from.1];
                    *door = !joined[p];
                    joined[p] = true;
                }
            }
        }
        for cx in FIRST..CELLS {
            for cz in FIRST..CELLS {
                self.east[cx][cz] = cx + 1 < CELLS;
                self.south[cx][cz] = cz + 1 < CELLS;
            }
        }
    }

    /// The cells next to (cx, cz) through an open passage.
    #[must_use]
    pub fn neighbours(&self, cx: usize, cz: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::with_capacity(4);
        if cx + 1 < CELLS && self.east[cx][cz] {
            out.push((cx + 1, cz));
        }
        if cx > 0 && self.east[cx - 1][cz] {
            out.push((cx - 1, cz));
        }
        if cz + 1 < CELLS && self.south[cx][cz] {
            out.push((cx, cz + 1));
        }
        if cz > 0 && self.south[cx][cz - 1] {
            out.push((cx, cz - 1));
        }
        out
    }

    /// The open passages.
    #[must_use]
    pub fn passages(&self) -> usize {
        self.east
            .iter()
            .chain(self.south.iter())
            .flatten()
            .filter(|&&o| o)
            .count()
    }

    /// Whether the block at world (x, z), inside the box, is walkable floor (a cell, an open
    /// passage or the pit room's inside, its pits included) rather than wall.
    #[must_use]
    pub fn open(&self, x: i32, z: i32) -> bool {
        if in_pit_room(x, z) {
            return true;
        }
        let (dx, dz) = (x - BOX[0], z - BOX[1]);
        if dx <= 0 || dz <= 0 || x >= BOX[2] || z >= BOX[3] {
            return false;
        }
        let (cx, rx) = (usize::try_from((dx - 1) / 3).unwrap_or(CELLS), (dx - 1) % 3);
        let (cz, rz) = (usize::try_from((dz - 1) / 3).unwrap_or(CELLS), (dz - 1) % 3);
        if cx >= CELLS || cz >= CELLS {
            return false;
        }
        match (rx, rz) {
            (0 | 1, 0 | 1) => true,
            (2, 0 | 1) => cx + 1 < CELLS && self.east[cx][cz],
            (0 | 1, 2) => cz + 1 < CELLS && self.south[cx][cz],
            _ => false,
        }
    }

    /// The cells on the path from the entry to the pit room, the entry first and the first cell
    /// of the room last.
    #[must_use]
    pub fn path_to_pits(&self) -> Vec<(usize, usize)> {
        let mut from = [[None; CELLS]; CELLS];
        let mut queue = VecDeque::from([(0, 0)]);
        from[0][0] = Some((0, 0));
        let mut room = None;
        while let Some((cx, cz)) = queue.pop_front() {
            if pit_room_cell(cx, cz) {
                room = Some((cx, cz));
                break;
            }
            for (nx, nz) in self.neighbours(cx, cz) {
                if from[nx][nz].is_none() {
                    from[nx][nz] = Some((cx, cz));
                    queue.push_back((nx, nz));
                }
            }
        }
        let Some(room) = room else {
            return Vec::new();
        };
        let mut path = vec![room];
        while let Some(&(cx, cz)) = path.last()
            && (cx, cz) != (0, 0)
        {
            let Some(prev) = from[cx][cz] else {
                return Vec::new();
            };
            path.push(prev);
        }
        path.reverse();
        path
    }
}

/// The way out of the Dark from every block of it.
///
/// The light must come out ahead of the player and show the way he will go, and lead him back if he
/// goes the wrong way; a trail behind him did not do that. So there is no trail, and each member
/// has one light: an invisible light block, shown to his party through the fake-block layer,
/// standing [`GUIDE_AHEAD`] blocks ahead of him on the one way from where he stands to the pit room
/// ([`Guide::light`]). As he walks on it moves on, a block for a block, so he never reaches it. If
/// he turns into a wrong passage, the way to the pit room leads back through where he came from:
/// the corridor before him is dark and the glow is behind him, down the right passage. No particle,
/// no sound, no word.
///
/// The field: for every block of the maze, the steps of one block (east, south, west or north)
/// to the pit room; the room's own blocks are 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guide {
    steps: Vec<u16>,
}

/// A wall, or a block no walk reaches.
const NO_WAY: u16 = u16::MAX;
/// The four ways a step goes, in the order a walk tries them.
const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

impl Guide {
    /// The field of `maze`, by a walk outwards from the pit room.
    #[must_use]
    pub fn of(maze: &Maze) -> Self {
        let side = usize::try_from(BOX[2] - BOX[0] + 1).unwrap_or(0);
        let mut guide = Self {
            steps: vec![NO_WAY; side * side],
        };
        let mut queue = VecDeque::new();
        for x in BOX[0]..=BOX[2] {
            for z in BOX[1]..=BOX[3] {
                if in_pit_room(x, z)
                    && let Some(i) = Self::index(x, z)
                {
                    guide.steps[i] = 0;
                    queue.push_back((x, z));
                }
            }
        }
        while let Some((x, z)) = queue.pop_front() {
            let here = guide.steps(x, z).unwrap_or(0);
            for (dx, dz) in WAYS {
                let (nx, nz) = (x + dx, z + dz);
                if maze.open(nx, nz)
                    && let Some(i) = Self::index(nx, nz)
                    && guide.steps[i] == NO_WAY
                {
                    guide.steps[i] = here + 1;
                    queue.push_back((nx, nz));
                }
            }
        }
        guide
    }

    fn index(x: i32, z: i32) -> Option<usize> {
        let side = BOX[2] - BOX[0] + 1;
        let (dx, dz) = (x - BOX[0], z - BOX[1]);
        if dx < 0 || dz < 0 || dx >= side || dz >= side {
            return None;
        }
        usize::try_from(dx * side + dz).ok()
    }

    /// The steps from the block at (x, z) to the pit room; `None` for a wall and outside the box.
    #[must_use]
    pub fn steps(&self, x: i32, z: i32) -> Option<u16> {
        Self::index(x, z)
            .map(|i| self.steps[i])
            .filter(|s| *s != NO_WAY)
    }

    /// Where the light of a member stands whose feet are in the block at (x, z): [`GUIDE_AHEAD`]
    /// steps down his way to the pit room, each step straight on where that leads down and else
    /// the first way that does. It never stands in the pit room (the room has the Dark's one
    /// lamp): near the room it waits in the doorway, and a member at the door or in the room has
    /// none. `None` too for a member who stands on no floor of the maze.
    #[must_use]
    pub fn light(&self, x: i32, z: i32) -> Option<(i32, i32, i32)> {
        let from = self.steps(x, z)?;
        if from <= 2 {
            return None;
        }
        let (mut cx, mut cz) = (x, z);
        let mut straight: Option<(i32, i32)> = None;
        for _ in 0..GUIDE_AHEAD.min(from - 1) {
            let down = self.steps(cx, cz)?.checked_sub(1)?;
            let way = straight
                .into_iter()
                .chain(WAYS)
                .find(|(dx, dz)| self.steps(cx + dx, cz + dz) == Some(down))?;
            cx += way.0;
            cz += way.1;
            straight = Some(way);
        }
        Some((cx, GUIDE_Y, cz))
    }
}

/// The field of the one maze, made once.
#[must_use]
pub fn guide() -> &'static Guide {
    static GUIDE: std::sync::OnceLock<Guide> = std::sync::OnceLock::new();
    GUIDE.get_or_init(|| Guide::of(&Maze::carve()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spanning tree of the 216 cells outside the pit room and the room (its nine
    /// cells are one place, all twelve passages between them open): 216 passages outside it and
    /// every cell reached from the entry, so exactly one path joins any two places.
    #[test]
    fn the_maze_has_exactly_one_path_between_any_two_cells() {
        let maze = Maze::carve();
        let room = |cx: usize, cz: usize| cx >= CELLS - 3 && cz >= CELLS - 3;
        let (mut within, mut outside) = (0, 0);
        for cx in 0..CELLS {
            for cz in 0..CELLS {
                for (open, next) in [
                    (maze.east[cx][cz], (cx + 1, cz)),
                    (maze.south[cx][cz], (cx, cz + 1)),
                ] {
                    if open && room(cx, cz) && room(next.0, next.1) {
                        within += 1;
                    } else if open {
                        outside += 1;
                    }
                }
            }
        }
        assert_eq!(within, 12, "the room is open inside");
        assert_eq!(
            outside,
            CELLS * CELLS - 9,
            "216 cells and the room, one passage less"
        );
        assert_eq!(maze.passages(), within + outside);
        let mut seen = [[false; CELLS]; CELLS];
        let mut queue = VecDeque::from([(0, 0)]);
        seen[0][0] = true;
        let mut count = 1;
        while let Some((cx, cz)) = queue.pop_front() {
            for (nx, nz) in maze.neighbours(cx, cz) {
                if !seen[nx][nz] {
                    seen[nx][nz] = true;
                    count += 1;
                    queue.push_back((nx, nz));
                }
            }
        }
        assert_eq!(count, CELLS * CELLS, "every cell is reached");
        let path = maze.path_to_pits();
        assert_eq!(path.first(), Some(&(0, 0)));
        assert!(path.last().is_some_and(|&(cx, cz)| pit_room_cell(cx, cz)));
        assert_eq!(
            path.iter()
                .filter(|&&(cx, cz)| pit_room_cell(cx, cz))
                .count(),
            1,
            "the path ends where it reaches the room"
        );
        assert!(
            path.len() > 2 * CELLS,
            "the way is not straight: {} cells",
            path.len()
        );
    }

    #[test]
    fn the_maze_is_the_same_every_time() {
        assert_eq!(Maze::carve(), Maze::carve());
    }

    #[test]
    fn the_blocks_follow_the_cells() {
        let maze = Maze::carve();
        let (ex, _, ez) = ENTRY;
        #[allow(clippy::cast_possible_truncation)]
        let (bx, bz) = (ex.floor() as i32, ez.floor() as i32);
        assert!(maze.open(bx, bz), "the entry stands in a cell");
        assert!(
            !maze.open(BOX[0], 100) && !maze.open(BOX[2], 100),
            "the outer walls"
        );
        assert!(!maze.open(195, 83), "a grid corner is always wall");
        assert_eq!(maze.open(195, 81), maze.east[0][0]);
        assert_eq!(maze.open(193, 83), maze.south[0][0]);
        assert!(
            !maze.open(238, 100) && !maze.open(200, 126),
            "past the last cells"
        );
        assert!(
            maze.open(229, 117) && maze.open(238, 126),
            "the pit room's corners"
        );
        assert!(
            !maze.open(239, 120) && !maze.open(233, 127),
            "its outer walls"
        );
        assert_eq!(
            maze.open(228, 117),
            maze.east[11][12],
            "its west wall is the maze's"
        );
        assert_eq!(
            maze.open(229, 116),
            maze.south[12][11],
            "its north wall is the maze's"
        );
    }

    /// A member whose feet are under the carpet in a pit's column has dropped in; on
    /// the carpet between the pits, at the carpet's own height or outside the room, he has not.
    #[test]
    fn a_member_under_the_carpet_in_a_pit_has_dropped_in() {
        let below = f64::from(FLOOR_Y) - 0.01;
        let on = f64::from(FLOOR_Y) + 1.0;
        for &(px, pz) in &PITS {
            for (dx, dz) in [(0.0, 0.0), (1.99, 1.99), (0.5, 1.5)] {
                let (x, z) = (f64::from(px) + dx, f64::from(pz) + dz);
                assert!(in_pit(x, below, z), "pit {px} {pz}");
                assert!(in_pit(x, 40.5, z), "deep in it");
                assert!(!in_pit(x, on, z), "his feet at the carpet's height");
                assert!(!in_pit(x, f64::from(FLOOR_Y), z), "not yet under it");
            }
        }
        for (x, z) in [
            (229.5, 117.5),
            (232.5, 120.5),
            (235.5, 123.5),
            (238.5, 126.5),
        ] {
            assert!(!in_pit(x, below, z), "carpet at {x} {z}");
        }
        assert!(!in_pit(200.5, below, 90.5), "in the maze outside the room");
        let (x, y, z) = drip_at();
        #[allow(clippy::cast_possible_truncation)]
        let (bx, bz) = (x.floor() as i32, z.floor() as i32);
        assert!(pit_at(bx, bz) && pit_at(bx - 1, bz - 1) && pit_lamp_at(bx, bz));
        assert!(y < f64::from(FLOOR_Y), "below the carpet");
    }

    /// From every floor block of the maze a walk leads down to the pit room, one step
    /// at a time; the room's blocks are 0 and walls have no way.
    #[test]
    fn every_block_of_the_maze_has_its_way_to_the_pit_room() {
        let maze = Maze::carve();
        let guide = Guide::of(&maze);
        assert_eq!(&guide, super::guide(), "the one field");
        let (mut floor, mut farthest) = (0, 0);
        for x in BOX[0]..=BOX[2] {
            for z in BOX[1]..=BOX[3] {
                let steps = guide.steps(x, z);
                assert_eq!(steps.is_some(), maze.open(x, z), "{x} {z}");
                let Some(steps) = steps else { continue };
                floor += 1;
                farthest = farthest.max(steps);
                assert_eq!(steps == 0, in_pit_room(x, z), "{x} {z}");
                if steps > 0 {
                    assert!(
                        WAYS.iter()
                            .any(|(dx, dz)| guide.steps(x + dx, z + dz) == Some(steps - 1)),
                        "{x} {z}: no step down"
                    );
                }
            }
        }
        assert!(floor > 1_000, "{floor} floor blocks");
        assert!(farthest > 60, "the longest way is {farthest} steps");
        assert_eq!(guide.steps(BOX[0], BOX[1]), None, "the outer wall");
        assert_eq!(guide.steps(BOX[0] - 1, BOX[1]), None, "outside the box");
    }

    /// The light of a member stands ten steps down his way, on the maze's floor and never in the
    /// pit room; near the room it waits in the doorway; at the door and in the room there is none.
    #[test]
    fn the_light_stands_ten_steps_ahead_on_the_way_to_the_pit_room() {
        let guide = super::guide();
        let maze = Maze::carve();
        let mut lights = 0;
        for x in BOX[0]..=BOX[2] {
            for z in BOX[1]..=BOX[3] {
                let Some(steps) = guide.steps(x, z) else {
                    assert_eq!(guide.light(x, z), None, "{x} {z}: a wall");
                    continue;
                };
                let Some((lx, ly, lz)) = guide.light(x, z) else {
                    assert!(steps <= 2, "{x} {z}: {steps} steps and no light");
                    continue;
                };
                lights += 1;
                assert_eq!(ly, GUIDE_Y);
                assert!(maze.open(lx, lz) && !in_pit_room(lx, lz), "{x} {z}");
                let ahead = GUIDE_AHEAD.min(steps - 1);
                assert_eq!(guide.steps(lx, lz), Some(steps - ahead), "{x} {z}");
                // Ten blocks back the floor is barely lit: he stands at the glow's dark edge.
                assert!(GUIDE_LEVEL - ahead >= 1, "{x} {z}");
            }
        }
        assert!(lights > 1_000, "{lights}");
        let (ex, ez) = (194, 82);
        #[allow(clippy::cast_possible_truncation)]
        let entry = (ENTRY.0.floor() as i32, ENTRY.2.floor() as i32);
        assert_eq!(entry, (ex, ez));
        assert!(guide.light(ex, ez).is_some(), "from the first step");
        assert_eq!(guide.light(PITS[4].0, PITS[4].1), None, "in the room");
    }

    /// Following his light, a member comes to the pit room: each time he stands where it stood,
    /// it stands further down the way, until the room's own lamp takes over at its door.
    #[test]
    fn following_the_light_leads_to_the_pit_room() {
        let guide = super::guide();
        let (mut x, mut z) = (194, 82);
        let mut walked = 0;
        while let Some((lx, _, lz)) = guide.light(x, z) {
            assert!(guide.steps(lx, lz) < guide.steps(x, z), "the light is down the way");
            (x, z) = (lx, lz);
            walked += 1;
            assert!(walked < 100, "it never ends");
        }
        assert!(guide.steps(x, z).is_some_and(|s| s <= 2), "at the room's door");
        assert!(walked > 5, "{walked} lights from the entry to the room");
    }

    /// Who goes the wrong way is led back. In a dead end (a cell with
    /// one passage that is not on the way from the entry to the room) the light stands behind the
    /// member, through the passage he came by; the blocks deeper in are further from the room.
    #[test]
    fn in_a_wrong_passage_the_light_is_behind_him() {
        let guide = super::guide();
        let maze = Maze::carve();
        let on_the_way = maze.path_to_pits();
        let mut dead_ends = 0;
        for cx in 0..CELLS {
            for cz in 0..CELLS {
                let ways = maze.neighbours(cx, cz);
                if ways.len() != 1 || pit_room_cell(cx, cz) || on_the_way.contains(&(cx, cz)) {
                    continue;
                }
                dead_ends += 1;
                let (x, z) = cell_origin(cx, cz);
                let here = guide.steps(x, z).unwrap();
                let (lx, _, lz) = guide.light(x, z).unwrap();
                assert!(guide.steps(lx, lz).unwrap() < here);
                // His light is outside his cell (ten steps, a cell is two blocks), so it lies
                // through the one passage out of it: back the way he came.
                let (ox, oz) = cell_origin(ways[0].0, ways[0].1);
                assert!(
                    !((x..=x + 1).contains(&lx) && (z..=z + 1).contains(&lz)),
                    "the light is in the dead end"
                );
                assert!(
                    guide.steps(ox, oz).unwrap() < here,
                    "the cell he came from is nearer the room"
                );
            }
        }
        assert!(dead_ends > 10, "{dead_ends} dead ends off the way");
    }
}

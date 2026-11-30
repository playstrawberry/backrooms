//! The levels, built block for block as the original game built them into an empty (void) world,
//! into an in-memory grid per level. The chunk generator copies the grids into new chunks; the
//! operator rebuild copies one grid back into the live world.
//!
//! The original game wrote blocks one by one with later writes winning, and read the world in a few
//! places (a write of an equal type was skipped, Level 0's slabs needed air, Level 37's extra
//! lights needed a ceiling block). The builders of Levels 0 and 37 run the same writes in the same
//! order on the grid, so those reads see what the original saw.
//!
//! Level 4 is not the original game's any more: it is the office of `design/level-4.md`,
//! built from the tables of `geom`'s Level 4 part.

mod level0;
pub mod level188;
mod level37;
pub mod level4;
mod office;
pub mod outskirts;
mod sections;
pub mod vents;

use crate::geom::{BUILD_MAX_Y, BUILD_MIN_Y, Level, Section};
use crate::palette::{self, AIR};

/// One level's blocks: a box of palette indices, columns contiguous in Y.
#[derive(Clone)]
pub struct Grid {
    pub origin_x: i32,
    pub origin_z: i32,
    pub width: i32,
    pub length: i32,
    pub min_y: i32,
    pub height: i32,
    cells: Vec<u8>,
}

impl Grid {
    #[must_use]
    pub fn new(
        origin_x: i32,
        origin_z: i32,
        width: i32,
        length: i32,
        min_y: i32,
        max_y: i32,
    ) -> Self {
        let height = max_y - min_y + 1;
        let size = usize::try_from(width * length * height).unwrap_or(0);
        Self {
            origin_x,
            origin_z,
            width,
            length,
            min_y,
            height,
            cells: vec![AIR; size],
        }
    }

    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        if x < 0
            || z < 0
            || x >= self.width
            || z >= self.length
            || y < self.min_y
            || y >= self.min_y + self.height
        {
            return None;
        }
        usize::try_from((x * self.length + z) * self.height + (y - self.min_y)).ok()
    }

    /// The palette index at local (x, y, z); air outside the box (the void around a level).
    #[must_use]
    pub fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        self.index(x, y, z).map_or(AIR, |i| self.cells[i])
    }

    /// Sets local (x, y, z). The builders never write outside the box (a test counts the misses).
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: u8) {
        if let Some(i) = self.index(x, y, z) {
            self.cells[i] = block;
        } else {
            debug_assert!(false, "write outside the grid at {x} {y} {z}");
        }
    }

    /// Write only when the type differs.
    pub fn place(&mut self, x: i32, y: i32, z: i32, block: u8) {
        if palette::kind(self.get(x, y, z)) != palette::kind(block) {
            self.set(x, y, z, block);
        }
    }

    /// The column of local (x, z), bottom first.
    #[must_use]
    pub fn column(&self, x: i32, z: i32) -> &[u8] {
        let h = usize::try_from(self.height).unwrap_or(0);
        self.index(x, self.min_y, z)
            .map_or(&[], |i| &self.cells[i..i + h])
    }

    /// Blocks that are not air.
    #[must_use]
    pub fn solid_count(&self) -> usize {
        self.cells.iter().filter(|&&b| b != AIR).count()
    }

    /// World X/Z box: (min x, min z, max x, max z).
    #[must_use]
    pub const fn world_box(&self) -> (i32, i32, i32, i32) {
        (
            self.origin_x,
            self.origin_z,
            self.origin_x + self.width - 1,
            self.origin_z + self.length - 1,
        )
    }
}

/// All built grids: the three built levels ([`Level::BUILT`]), the office and the section.
pub struct Template {
    pub levels: [Grid; 3],
    pub office: Grid,
    /// In [`Section::ALL`] order.
    pub sections: Vec<Grid>,
}

impl Template {
    /// Builds everything (a few tens of milliseconds natively).
    #[must_use]
    pub fn build() -> Self {
        Self {
            levels: [
                build_level(Level::L0),
                build_level(Level::L37),
                build_level(Level::L4),
            ],
            office: office::build(),
            sections: Section::ALL.iter().map(|s| sections::build(*s)).collect(),
        }
    }

    #[must_use]
    pub fn level(&self, level: Level) -> &Grid {
        &self.levels[level.index()]
    }

    #[must_use]
    pub fn section(&self, section: Section) -> &Grid {
        &self.sections[section.index()]
    }

    /// Every grid, the office and the sections included.
    pub fn grids(&self) -> impl Iterator<Item = &Grid> {
        self.levels
            .iter()
            .chain(std::iter::once(&self.office))
            .chain(self.sections.iter())
    }

    /// The palette index at a world block: a grid's, else Level 0's outskirts' or the city's (air
    /// outside them all).
    #[must_use]
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> u8 {
        self.grids()
            .find(|g| {
                let (x0, z0, x1, z1) = g.world_box();
                x >= x0 && x <= x1 && z >= z0 && z <= z1
            })
            .map_or_else(
                || {
                    if level188::contains(x, z) {
                        level188::block(x, y, z)
                    } else {
                        outskirts::block(x, y, z)
                    }
                },
                |g| g.get(x - g.origin_x, y, z - g.origin_z),
            )
    }
}

/// One level as it stands in a fresh void world after its build, with Level 0's spawn chamber
/// cleared, with the demo's blocks. Level 4 is its own design.
#[must_use]
pub fn build_level(level: Level) -> Grid {
    build_level_with(level, &Look::DEMO)
}

/// The blocks where the demo differs from the original game, so that each retextured block keeps
/// one role (see `palette::RETEXTURES`): Level 0's floor gets its own block (in the original game
/// the floor and the wall share yellow terracotta).
pub struct Look {
    pub l0_floor: u8,
    /// Level 0's way on is the hole in the wall, with no markers and no gate frame; else the
    /// original game's markers in the core and its sealed gate with the compass's lodestone.
    pub l0_hole: bool,
    /// Level 0's outer wall has doorways into the outskirts (`outskirts::CORE_DOORS`).
    pub l0_doors: bool,
    /// The levels have their vents (`vents::VENTS`).
    pub vents: bool,
}

impl Look {
    /// What the demo builds.
    pub const DEMO: Self = Self {
        l0_floor: palette::YELLOW_CONCRETE,
        l0_hole: true,
        l0_doors: true,
        vents: true,
    };
    /// What the original game builds.
    pub const JAVA: Self = Self {
        l0_floor: palette::YELLOW_TERRACOTTA,
        l0_hole: false,
        l0_doors: false,
        vents: false,
    };
}

/// A block of the demo's build of `level` as the original game's build has it: the inverse of
/// [`Look`].
/// The level uses the demo's replacement block nowhere else, which the test of the mapping proves
/// for every cell.
#[must_use]
pub const fn java_block(level: Level, block: u8) -> u8 {
    let (demo, java) = (Look::DEMO, Look::JAVA);
    match level {
        Level::L0 if block == demo.l0_floor => java.l0_floor,
        _ => block,
    }
}

/// [`build_level`] with the given blocks.
#[must_use]
pub fn build_level_with(level: Level, look: &Look) -> Grid {
    assert!(level.built(), "{level:?} has no built grid");
    // Level 37's halls are higher than the other levels: its grid has a top of its own, so that
    // theirs do not pay for it.
    let top = match level {
        Level::L37 => crate::geom::L37_TOP_Y,
        Level::L0 | Level::L4 | Level::L188 => BUILD_MAX_Y,
    };
    let mut grid = Grid::new(
        level.min_x(),
        level.min_z(),
        level.width(),
        level.length(),
        BUILD_MIN_Y,
        top,
    );
    match level {
        Level::L0 => {
            level0::guidance_anchors(&mut grid, look);
            level0::build(&mut grid, look);
            level0::guidance_anchors(&mut grid, look);
            level0::spawn_chamber(&mut grid);
            if look.l0_doors {
                level0::doors(&mut grid);
            }
        }
        Level::L37 => {
            level37::build(&mut grid);
            grid.place(2, crate::geom::FLOOR_Y - 7, 2, palette::QUARTZ_PILLAR);
        }
        Level::L4 => level4::build(&mut grid),
        Level::L188 => {}
    }
    if look.vents {
        vents::build(&mut grid, level);
    }
    grid
}

/// The idempotence markers and probes of the original game's repair check, local (x, y, z, block
/// type). Its "floor corner is not air" probe is kept only for Level 0: Level 37 builds nothing at
/// its corner, so in the original game that probe is always air and the level runs its (idempotent)
/// build again at every entry; its probes are a block of the first room's west wall, a block of the
/// marble room's floor and valve 1. Level 0 has no lodestone any more: its probes are the floor's
/// corner and two blocks of the hole's wall mass. Level 4's are three blocks of the office that
/// nothing else of it could leave there: the open lift's light, the west exit's sign and a link of
/// the blinds' cord.
#[must_use]
pub fn markers(level: Level) -> Vec<(i32, i32, i32, u8)> {
    let fy = crate::geom::FLOOR_Y;
    match level {
        Level::L0 => vec![
            (0, fy, 0, Look::DEMO.l0_floor),
            (170, fy + 2, 22, palette::YELLOW_TERRACOTTA),
            (171, fy + 6, 24, palette::YELLOW_TERRACOTTA),
        ],
        Level::L37 => vec![
            (2, fy - 7, 2, palette::QUARTZ_PILLAR),
            (10, fy - 3, 27, palette::SMOOTH_QUARTZ),
            (190, fy, 196, palette::QUARTZ_BRICKS),
            (62, fy + 2, 57, palette::LEVER_N),
        ],
        Level::L4 => {
            use crate::geom::{L4_CORD_Y, L4_CORDS, L4_EXITS, L4_LIFT_LIGHT, L4_SIGN_Y};
            let (sign, cord) = (L4_EXITS[0].door[0], L4_CORDS[0]);
            vec![
                (
                    L4_LIFT_LIGHT.0,
                    L4_LIFT_LIGHT.1,
                    L4_LIFT_LIGHT.2,
                    palette::PEARLESCENT_FROGLIGHT,
                ),
                (sign.0, L4_SIGN_Y, sign.1, palette::EXIT_SIGN_DARK),
                (cord.0, L4_CORD_Y[1], cord.1, palette::CHAIN),
            ]
        }
        // No built grid, nothing to rebuild: the generator makes the city again by itself.
        Level::L188 => vec![],
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod level4_tests;

#[cfg(test)]
mod level37_tests;

#[cfg(test)]
mod level188_tests;

#[cfg(test)]
mod vents_tests;

#[cfg(test)]
mod doors_tests;

#[cfg(test)]
pub mod render;

#[cfg(test)]
mod pictures;

#[cfg(test)]
mod pictures_before_after;

/// Walking in Level 0 on the template, for the tests: a column is walkable when its floor is a
/// block and the two blocks above it are air or an open door (a player is 1.8 high and 0.6 wide, so
/// one free column is enough), inside Level 0's whole box. The Blackout Zone's floor is its water.
#[cfg(test)]
pub mod walk {
    use std::collections::{HashMap, HashSet, VecDeque};

    use super::Template;
    use crate::geom::{FLOOR_Y, Level};
    use crate::palette::{AIR, passable};

    #[must_use]
    pub fn free(t: &Template, x: i32, z: i32) -> bool {
        Level::L0.contains(x, z)
            && t.block_at(x, FLOOR_Y, z) != AIR
            && passable(t.block_at(x, FLOOR_Y + 1, z))
            && passable(t.block_at(x, FLOOR_Y + 2, z))
    }

    /// The walking distance (steps along the axes) from `from` to every walkable column reached,
    /// never through `blocked`.
    #[must_use]
    pub fn distances(
        t: &Template,
        from: (i32, i32),
        blocked: &HashSet<(i32, i32)>,
    ) -> HashMap<(i32, i32), u32> {
        let mut seen = HashMap::from([(from, 0_u32)]);
        let mut queue = VecDeque::from([from]);
        while let Some((x, z)) = queue.pop_front() {
            let d = seen[&(x, z)];
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (x + dx, z + dz);
                if !seen.contains_key(&n) && !blocked.contains(&n) && free(t, n.0, n.1) {
                    seen.insert(n, d + 1);
                    queue.push_back(n);
                }
            }
        }
        seen
    }

    /// The shortest walk to any of the four sides of a block (a marker, which is solid).
    #[must_use]
    pub fn to_block(d: &HashMap<(i32, i32), u32>, (x, z): (i32, i32)) -> Option<u32> {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(|(dx, dz)| d.get(&(x + dx, z + dz)).copied())
            .min()
    }
}

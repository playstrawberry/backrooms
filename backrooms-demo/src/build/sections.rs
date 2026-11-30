//! The sections of the main path: each one is a grid of its own, generated with the
//! levels by the chunk generator.

use super::Grid;
use crate::echo_maze::Maze;
use crate::geom::{CEILING_Y, FLOOR_Y, Section};
use crate::palette::{
    AIR, BLACK_WOOL, OCHRE_FROGLIGHT, YELLOW_CONCRETE, YELLOW_TERRACOTTA, YELLOW_WOOL,
};

/// The grid of a section.
#[must_use]
pub fn build(section: Section) -> Grid {
    let mut g = match section {
        Section::EchoMaze => echo_maze(),
    };
    // The section's juice barrels.
    for (x, z) in crate::juice::stations_of(crate::spectate::Stop::Section(section)) {
        g.set(
            x - g.origin_x,
            FLOOR_Y + 1,
            z - g.origin_z,
            crate::palette::BARREL,
        );
    }
    g
}

/// The Dark (the Echo Maze): Level 0's floor, wall and ceiling blocks and no light block but the
/// pit room's lamp; the cells and open passages are floor with air above, everything else wall up
/// to the ceiling. Its last cells are the pit room; a pit is the way on.
fn echo_maze() -> Grid {
    use crate::echo_maze::{BOX, PIT_BOTTOM_Y, in_pit_room, pit_at, pit_lamp_at};
    // The Dark's grid goes down to the pits' bottom.
    let mut g = Grid::new(
        BOX[0],
        BOX[1],
        BOX[2] - BOX[0] + 1,
        BOX[3] - BOX[1] + 1,
        PIT_BOTTOM_Y,
        crate::geom::BUILD_MAX_Y,
    );
    let maze = Maze::carve();
    let (ox, oz) = (g.origin_x, g.origin_z);
    for x in 0..g.width {
        for z in 0..g.length {
            g.set(x, FLOOR_Y, z, YELLOW_CONCRETE);
            g.set(x, CEILING_Y, z, YELLOW_WOOL);
            if !maze.open(ox + x, oz + z) {
                for y in FLOOR_Y + 1..CEILING_Y {
                    g.set(x, y, z, YELLOW_TERRACOTTA);
                }
            }
            // The pit room: a pit is open from the carpet's height down to one above its
            // black bottom; the rest of the room stands on black, so a pit's side is one block of
            // carpet and black below it, and nothing comes in from under the floor.
            if in_pit_room(ox + x, oz + z) {
                if pit_at(ox + x, oz + z) {
                    g.set(x, FLOOR_Y, z, AIR);
                    g.set(x, PIT_BOTTOM_Y, z, BLACK_WOOL);
                } else {
                    for y in PIT_BOTTOM_Y..FLOOR_Y {
                        g.set(x, y, z, BLACK_WOOL);
                    }
                }
                if pit_lamp_at(ox + x, oz + z) {
                    g.set(x, CEILING_Y, z, OCHRE_FROGLIGHT);
                }
            }
        }
    }
    g
}

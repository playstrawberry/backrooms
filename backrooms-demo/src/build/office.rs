//! Reality: the office (new for Backrooms Demo; in the original game this was the player's own
//! world), one room with void around it, where `/backrooms exit` goes and where the story's last
//! door leads: bookshelves and nothing else.
//!
//! It has the custom look of reality: Level 0's own textures in an ordinary office's colours (pale
//! wallpaper, a blue-grey carpet, white ceiling tiles), with lights in the ceiling. One wall section
//! in Level 0's yellow terracotta in its south wall is the wall the player noclips through, which
//! shows Level 0's yellow wallpaper, the Backrooms showing through.

use super::Grid;
use crate::geom::{
    BUILD_MAX_Y, BUILD_MIN_Y, OFFICE_CEILING_Y, OFFICE_FLOOR_Y, OFFICE_GLITCH_MAX_X,
    OFFICE_GLITCH_MIN_X, OFFICE_MAX_X, OFFICE_MAX_Z, OFFICE_MIN_X, OFFICE_MIN_Z,
};
use crate::palette::{
    BOOKSHELF, GRAY_WOOL, SEA_LANTERN, WHITE_TERRACOTTA, WHITE_WOOL, YELLOW_TERRACOTTA,
};

pub const FLOOR: u8 = GRAY_WOOL;
pub const WALL: u8 = WHITE_TERRACOTTA;
pub const CEILING: u8 = WHITE_WOOL;

pub fn build() -> Grid {
    let (w, l) = (
        OFFICE_MAX_X - OFFICE_MIN_X + 1,
        OFFICE_MAX_Z - OFFICE_MIN_Z + 1,
    );
    let mut g = Grid::new(OFFICE_MIN_X, OFFICE_MIN_Z, w, l, BUILD_MIN_Y, BUILD_MAX_Y);
    let office = (0, OFFICE_MAX_X - OFFICE_MIN_X);
    room(&mut g, office, (OFFICE_GLITCH_MIN_X, OFFICE_GLITCH_MAX_X));
    // Bookshelves by the north wall.
    for y in OFFICE_FLOOR_Y + 1..=OFFICE_FLOOR_Y + 2 {
        g.set(office.1 - 1, y, 1, BOOKSHELF);
        g.set(office.1 - 2, y, 1, BOOKSHELF);
    }
    g
}

/// One room between local X `x0..=x1`: floor, ceiling with lights, walls, and the wrong
/// wall at world X `glitch`, three blocks wide and high in the south wall.
fn room(g: &mut Grid, (x0, x1): (i32, i32), glitch: (i32, i32)) {
    let l = g.length;
    let (fy, cy) = (OFFICE_FLOOR_Y, OFFICE_CEILING_Y);
    for x in x0..=x1 {
        for z in 0..l {
            let edge = x == x0 || z == 0 || x == x1 || z == l - 1;
            g.set(x, fy, z, FLOOR);
            let light = !edge && (x - x0 - 3) % 4 == 0 && (z - 1) % 4 == 0;
            g.set(x, cy, z, if light { SEA_LANTERN } else { CEILING });
            if edge {
                for y in fy + 1..cy {
                    g.set(x, y, z, WALL);
                }
            }
        }
    }
    for wx in glitch.0..=glitch.1 {
        for y in fy + 1..=fy + 3 {
            g.set(wx - OFFICE_MIN_X, y, l - 1, YELLOW_TERRACOTTA);
        }
    }
}

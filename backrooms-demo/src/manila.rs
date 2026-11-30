//! Level 0's Manila Room, from the Backrooms wiki's "Manila Room": "an isolated
//! eight-by-eight-meter room" with "beige wallpaper resembling manila paper, with wooden
//! floorboards", "an octagonal table and two chairs", "a wooden door on each wall", "notes on the
//! table" and "cupboards under the table" (the game's table has none). Near it the level's "humming fades" and
//! "relaxing piano music" plays, and the way in is "a brown wall with a wooden door". Pure: what stands where, the
//! wallpaper's gradient, the hum's fade and the piano's notes; the world builder
//! (`build::outskirts`), the decorations (`decor`) and the game (`game::level0`) use it.
//!
//! - **The box** ([`BOX`]) is a room of `places` (three cells each way, on the outskirts' grid): its
//!   edge is a wall with a doorway in the middle of each side, and the room stands in its middle
//!   with a corridor all round.
//! - **The room** ([`ROOM`]): walls on its edge (manila wallpaper, [`palette::MANILA_WALL`]), 8 x 8
//!   inside, spruce floorboards, one light over the table. A wooden door in the middle of each wall;
//!   the north one is the way in, behind a brown wall one block outside it ([`BROWN_Z`]).
//! - **The table** ([`TABLE`]): 2 x 2 blocks of barriers one high (the same for everyone), drawn by
//!   displays as an octagonal top on four legs with the dead wanderer's paper on it; a chair west
//!   and one east of it (oak stairs). Nothing stands under the table, and a right click
//!   on the table lifts the paper: the key lies under it (`places::Event::ManilaKey`), and the
//!   party has it at once. A click after that reads the paper.

use crate::geom::FLOOR_Y;
use crate::palette;

/// The box `[x1, z1, x2, z2]` in the outskirts: 21 x 21 on the grid (`places::ROOMS`).
pub const BOX: [i32; 4] = [147, 245, 168, 266];
/// The room's walls `[x1, z1, x2, z2]`: local 6 and 15 of the box, 8 x 8 inside.
pub const ROOM: [i32; 4] = [BOX[0] + 6, BOX[1] + 6, BOX[0] + 15, BOX[1] + 15];
/// The door of each wall: one wide, local 10 of the box along the wall.
pub const DOOR_X: i32 = BOX[0] + 10;
pub const DOOR_Z: i32 = BOX[1] + 10;
/// The brown wall: the row just north of the room's north wall, as long as the room.
pub const BROWN_Z: i32 = ROOM[1] - 1;
/// The table's four blocks `[x1, z1, x2, z2]`: barriers one high.
pub const TABLE: [i32; 4] = [157, 255, 158, 256];
/// The key's block: the table's south-west block. It is where the key's place is told (the
/// compass points at it); a click on any of the table's four blocks gives the key.
pub const KEY_BLOCK: (i32, i32, i32) = (157, FLOOR_Y + 1, 256);
/// The chairs: west of the table (its back to the west) and east of it (its back to the east).
pub const CHAIR_WEST: (i32, i32) = (156, 255);
pub const CHAIR_EAST: (i32, i32) = (159, 256);
/// The room's one light, over the table.
pub const LIGHT: (i32, i32) = (157, 255);

/// The middle of the room's floor, world (x, z): the table's middle.
pub const MIDDLE: (f64, f64) = (158.0, 256.0);

const fn within(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// Whether the column is in the box (edge included).
#[must_use]
pub const fn in_box(x: i32, z: i32) -> bool {
    within(BOX, x, z)
}

/// Whether the column is inside the room (its walls excluded).
#[must_use]
pub const fn in_room(x: i32, z: i32) -> bool {
    x > ROOM[0] && x < ROOM[2] && z > ROOM[1] && z < ROOM[3]
}

/// Whether the column is on the room's wall line.
const fn on_room_wall(x: i32, z: i32) -> bool {
    within(ROOM, x, z) && (x == ROOM[0] || x == ROOM[2] || z == ROOM[1] || z == ROOM[3])
}

/// Whether the column of the room's wall line is its door: the middle of each side.
#[must_use]
pub const fn room_door(x: i32, z: i32) -> bool {
    on_room_wall(x, z)
        && ((x == DOOR_X && (z == ROOM[1] || z == ROOM[3]))
            || (z == DOOR_Z && (x == ROOM[0] || x == ROOM[2])))
}

/// Whether the column is the brown wall (its door included).
#[must_use]
pub const fn brown(x: i32, z: i32) -> bool {
    z == BROWN_Z && x >= ROOM[0] && x <= ROOM[2]
}

/// The brown wall's door: in front of the room's north door.
pub const ENTRY: (i32, i32) = (DOOR_X, BROWN_Z);

/// Whether the column is one of the table's blocks.
#[must_use]
pub const fn table(x: i32, z: i32) -> bool {
    within(TABLE, x, z)
}

/// Whether a column of the box inside its edge is closed at body height: the room's wall and the
/// brown wall (not their doors), the table and the chairs. Doors are open (a player walks through).
#[must_use]
pub const fn blocked(x: i32, z: i32) -> bool {
    (on_room_wall(x, z) && !room_door(x, z))
        || (brown(x, z) && !(x == ENTRY.0 && z == ENTRY.1))
        || table(x, z)
        || (x == CHAIR_WEST.0 && z == CHAIR_WEST.1)
        || (x == CHAIR_EAST.0 && z == CHAIR_EAST.1)
}

/// The block of the box inside its edge at a height between the floor and the ceiling (`None`:
/// air). A wall from the floor to the ceiling; a door two high with wall above it; the table's
/// barriers and the chairs one high.
#[must_use]
pub const fn inner(x: i32, y: i32, z: i32) -> Option<u8> {
    let door = room_door(x, z) || (x == ENTRY.0 && z == ENTRY.1);
    if door {
        // A door in a wall along Z (west, east) faces east; one along X (north, south, the
        // brown wall) faces south. Open: it stays open, a click on it changes nothing.
        let along_z = x == ROOM[0] || x == ROOM[2];
        return if y == FLOOR_Y + 1 {
            Some(if along_z {
                palette::OAK_DOOR_OPEN_X_LOWER
            } else {
                palette::OAK_DOOR_OPEN_Z_LOWER
            })
        } else if y == FLOOR_Y + 2 {
            Some(if along_z {
                palette::OAK_DOOR_OPEN_X_UPPER
            } else {
                palette::OAK_DOOR_OPEN_Z_UPPER
            })
        } else if brown(x, z) {
            Some(palette::BROWN_TERRACOTTA)
        } else {
            Some(palette::MANILA_WALL)
        };
    }
    if on_room_wall(x, z) {
        return Some(palette::MANILA_WALL);
    }
    if brown(x, z) {
        return Some(palette::BROWN_TERRACOTTA);
    }
    if y == FLOOR_Y + 1 {
        if table(x, z) {
            return Some(palette::BARRIER);
        }
        if x == CHAIR_WEST.0 && z == CHAIR_WEST.1 {
            return Some(palette::OAK_STAIRS_W);
        }
        if x == CHAIR_EAST.0 && z == CHAIR_EAST.1 {
            return Some(palette::OAK_STAIRS_E);
        }
    }
    None
}

/// The room's floor block: spruce floorboards inside the room.
#[must_use]
pub const fn floor(x: i32, z: i32) -> Option<u8> {
    if in_room(x, z) {
        Some(palette::SPRUCE_PLANKS)
    } else {
        None
    }
}

/// Whether a ceiling place inside the room is its light; the rest of the room's ceiling is dark.
#[must_use]
pub const fn room_light(x: i32, z: i32) -> bool {
    x == LIGHT.0 && z == LIGHT.1
}

/// Whether a click on this block is the table, any of its four blocks: the paper, with the key
/// under it until the party has it.
#[must_use]
pub const fn note_at(x: i32, y: i32, z: i32) -> bool {
    y == FLOOR_Y + 1 && table(x, z)
}

// ---------------------------------------------------------------- the wallpaper's gradient

/// The yellow wallpaper turns into manila over this many blocks round the room.
pub const GRADIENT: i32 = 18;
/// Within this many blocks of the room's walls the wallpaper is all manila.
pub const GRADIENT_FULL: i32 = 2;

/// The distance (blocks, the larger of the two axes) from the column to the room's walls; 0 on
/// or inside them.
#[must_use]
pub const fn distance(x: i32, z: i32) -> i32 {
    let dx = if x < ROOM[0] {
        ROOM[0] - x
    } else if x > ROOM[2] {
        x - ROOM[2]
    } else {
        0
    };
    let dz = if z < ROOM[1] {
        ROOM[1] - z
    } else if z > ROOM[3] {
        z - ROOM[3]
    } else {
        0
    };
    if dx > dz { dx } else { dz }
}

/// Whether the column is within the wallpaper's gradient (a wall here may be manila).
#[must_use]
pub const fn near(x: i32, z: i32) -> bool {
    distance(x, z) < GRADIENT
}

/// How many of 16 wallpaper blocks are manila at this distance: all of them within
/// [`GRADIENT_FULL`], one more for each block nearer from [`GRADIENT`] in.
#[must_use]
pub const fn manila_share(distance: i32) -> i32 {
    if distance <= GRADIENT_FULL {
        16
    } else if distance >= GRADIENT {
        0
    } else {
        GRADIENT - distance
    }
}

/// Whether a wallpaper block (yellow) at this place is manila: a fixed share of 16 for its
/// distance, picked by a fixed number of the place (`roll`, 0 to 15), so the paper changes step
/// by step in patches, the same for everyone.
#[must_use]
pub const fn manila_paper(x: i32, z: i32, roll: u64) -> bool {
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    let roll = (roll % 16) as i32;
    roll < manila_share(distance(x, z))
}

// ---------------------------------------------------------------- the hum and the piano

/// The quiet round the room: within this many blocks of its middle the level's hum is
/// no longer the bed heard everywhere but a sound at the quiet's edge ([`hum_from`]).
pub const HUM_FADE: f64 = 30.0;
/// He leaves the quiet only this far out, so that a player standing on its edge does not switch
/// between the bed and the edge's sound every second.
pub const QUIET_LEAVE: f64 = HUM_FADE + 2.0;
/// How far the edge's hum carries: a client fades it from full at its place to nothing this far
/// away (`ambience::LEVEL0_EDGE`, volume 1). Walking straight in, the hum is gone at
/// [`HUM_FADE`] - [`EDGE_REACH`] = 14 blocks from the middle: the room and most of its corridor.
pub const EDGE_REACH: f64 = 16.0;

/// The point of the quiet's edge nearest to (x, z): on the line from the room's middle through
/// it, [`HUM_FADE`] out (straight east of the middle for the middle itself).
#[must_use]
pub fn edge_point(x: f64, z: f64) -> (f64, f64) {
    let (dx, dz) = (x - MIDDLE.0, z - MIDDLE.1);
    let d = dx.hypot(dz);
    if d < 1e-6 {
        return (MIDDLE.0 + HUM_FADE, MIDDLE.1);
    }
    (MIDDLE.0 + dx / d * HUM_FADE, MIDDLE.1 + dz / d * HUM_FADE)
}

/// A place of the quiet's edge in the world: at about a player's ears.
#[must_use]
pub fn edge_at(edge: (f64, f64)) -> (f64, f64, f64) {
    (edge.0, f64::from(FLOOR_Y) + 2.5, edge.1)
}

/// Where Level 0's hum comes from for a player at (x, z) who hears it from `edge` now (`None`:
/// the bed): `None` the bed, `Some` the edge's sound at that place of the edge.
///
/// - Outside the quiet he hears the bed; as he comes within [`HUM_FADE`] the bed stops once and
///   the hum is heard from the edge where he came in, which his client fades as he walks on
///   towards the room. It is the halls behind him that hum; the room's surroundings do not.
/// - The edge's place stays while he is within its reach or deep in the quiet (where no place of
///   the edge would reach him). Only when he has walked out of its reach along the quiet, nearer
///   the edge somewhere else, is the hum heard from the edge nearest him: the halls beside him.
/// - Beyond [`QUIET_LEAVE`] the bed is back.
#[must_use]
pub fn hum_from(x: f64, z: f64, edge: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let d = (x - MIDDLE.0).hypot(z - MIDDLE.1);
    match edge {
        None if d >= HUM_FADE => None,
        Some(_) if d > QUIET_LEAVE => None,
        Some(e) if (x - e.0).hypot(z - e.1) <= EDGE_REACH || d <= HUM_FADE - EDGE_REACH => Some(e),
        _ => Some(edge_point(x, z)),
    }
}

/// Where the piano sounds from: over the table.
#[must_use]
pub fn piano_at() -> (f64, f64, f64) {
    (MIDDLE.0, f64::from(FLOOR_Y) + 2.5, MIDDLE.1)
}
/// A player within this many blocks of the piano hears it (its volume carries about this far).
pub const PIANO_REACH: f64 = 20.0;
/// The piano's volume: over 1, so it carries [`PIANO_REACH`] blocks, quiet near it.
pub const PIANO_VOLUME: f32 = 1.25;
/// The melody, one note a second (note block notes 0 to 24, `None` a rest): a short, calm phrase,
/// then a long rest. It starts again every [`MELODY`]`.len()` seconds.
pub const MELODY: [Option<u8>; 26] = [
    Some(10),
    Some(13),
    Some(18),
    Some(17),
    Some(15),
    Some(13),
    None,
    Some(8),
    Some(10),
    Some(6),
    None,
    Some(13),
    Some(11),
    Some(10),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
];

/// The note of second `second` (counted from any fixed start), if one sounds.
#[must_use]
pub fn piano_note(second: u64) -> Option<u8> {
    let len = MELODY.len() as u64;
    MELODY[usize::try_from(second % len).unwrap_or(0)]
}

/// A note block's pitch for a note (0 to 24): 0.5 to 2.
#[must_use]
pub fn note_pitch(note: u8) -> f32 {
    2.0_f32.powf((f32::from(note) - 12.0) / 12.0)
}

// ---------------------------------------------------------------- the table's displays

/// The table's displays (`props::Piece`, numbered from [`PIECE_IDS`]): an octagonal top (four
/// strips of stripped dark oak, [`top_strips`]), four fence legs and the dead wanderer's note (a
/// paper lying on the top, north-east). No cupboard, no barrel, nothing under the top
/// but its legs.
///
/// The numbers begin anew with this table: a display of the table before it (five boards, three
/// legs, a barrel) has another number, so a new piece never takes an old one for itself.
pub const PIECE_IDS: u32 = 0x4201_0000;
/// The top's height over the floor: its underside and its thickness.
pub const TOP_Y: f64 = 0.86;
pub const TOP_THICK: f64 = 0.1;
/// The top's width, flat side to flat side.
pub const TOP_WIDTH: f64 = 1.9;
/// Each strip of the top lies this much lower than the one before it (a millimetre and a half,
/// not seen), and its underside as much higher: no two faces of the top lie in one plane, where a
/// client would flicker between them.
pub const TOP_STEP: f64 = 0.0015;
/// The paper lies this far over the top (a flat item is a sixteenth of its own size thick, about
/// its middle): it rests on the wood and is not sunk into it.
pub const NOTE_OVER_TOP: f64 = 0.016;

/// The side of a regular octagon as wide as the top.
#[must_use]
pub fn top_side() -> f64 {
    TOP_WIDTH / (1.0 + std::f64::consts::SQRT_2)
}

/// The top's four strips: each one side of the octagon wide and the whole top long, turned about
/// the table's middle by 0, 90, 45 and 135 degrees. Together they are the regular octagon exactly
/// (every point of it lies in the strip between some two opposite sides), with straight edges
/// and no step in its outline. A strip is one block of wood with its grain along its length, so
/// the top reads as four boards laid across each other. As (degrees, steps under the first).
pub const TOP_STRIPS: [(f64, f64); 4] = [(0.0, 0.0), (90.0, 1.0), (45.0, 2.0), (135.0, 3.0)];

/// The note's item display, world (x, y, z): on the top, over the table's north-east block.
#[must_use]
pub fn note_item_at() -> (f64, f64, f64) {
    (
        f64::from(TABLE[2]) + 0.45,
        f64::from(FLOOR_Y + 1) + TOP_Y + TOP_THICK + NOTE_OVER_TOP,
        f64::from(TABLE[1]) + 0.55,
    )
}

#[allow(clippy::cast_possible_truncation)]
const fn f(v: f64) -> f32 {
    v as f32
}

/// The table's displays.
#[must_use]
pub fn pieces() -> Vec<crate::props::Piece> {
    use crate::props::{Look, Piece};
    let floor = f64::from(FLOOR_Y + 1);
    let none = [0.0_f32, 0.0, 0.0, 1.0];
    let (mx, mz) = MIDDLE;
    let origin = (mx, floor, mz);
    let mut out = Vec::new();
    let mut push = |look: Look, origin: (f64, f64, f64), t: [f64; 3], s: [f64; 3], r: [f32; 4]| {
        let id = PIECE_IDS + u32::try_from(out.len()).unwrap_or(0);
        out.push(Piece {
            look,
            origin,
            translation: [f(t[0]), f(t[1]), f(t[2])],
            scale: [f(s[0]), f(s[1]), f(s[2])],
            rotation: r,
            id,
        });
    };
    // The top: a display's block is turned about its own corner, so each strip is moved by its
    // turned half size to stand with its middle over the table's middle.
    let (half_side, half_width) = (top_side() / 2.0, TOP_WIDTH / 2.0);
    for (degrees, steps) in TOP_STRIPS {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let turn = crate::props::axis_angle((0.0, 1.0, 0.0), degrees);
        let lower = steps * TOP_STEP;
        push(
            Look::Block(palette::STRIPPED_DARK_OAK_WOOD),
            origin,
            [
                -(half_side * cos + half_width * sin),
                TOP_Y + lower,
                -(half_width * cos - half_side * sin),
            ],
            [top_side(), TOP_THICK - 2.0 * lower, TOP_WIDTH],
            [f(turn[0]), f(turn[1]), f(turn[2]), f(turn[3])],
        );
    }
    // Four legs: thin fence posts under the middles of the table's four blocks.
    for (lx, lz) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        push(
            Look::Block(palette::DARK_OAK_FENCE),
            origin,
            [lx - 0.5, 0.0, lz - 0.5],
            [1.0, TOP_Y, 1.0],
            none,
        );
    }
    // The note: a paper lying flat on the top.
    let flat = crate::props::axis_angle((1.0, 0.0, 0.0), -90.0);
    let note = note_item_at();
    push(
        Look::Item("minecraft:paper"),
        note,
        [0.0, 0.0, 0.0],
        [0.45, 0.45, 0.45],
        [f(flat[0]), f(flat[1]), f(flat[2]), f(flat[3])],
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_eight_by_eight_with_a_door_in_each_wall_and_a_brown_way_in() {
        assert_eq!(ROOM[2] - ROOM[0] - 1, 8);
        assert_eq!(ROOM[3] - ROOM[1] - 1, 8);
        let doors: Vec<(i32, i32)> = (ROOM[0]..=ROOM[2])
            .flat_map(|x| (ROOM[1]..=ROOM[3]).map(move |z| (x, z)))
            .filter(|&(x, z)| room_door(x, z))
            .collect();
        assert_eq!(doors.len(), 4, "{doors:?}");
        for (x, z) in &doors {
            assert!(!blocked(*x, *z), "a door is open");
            assert!(inner(*x, FLOOR_Y + 1, *z).is_some_and(palette::passable));
            assert!(inner(*x, FLOOR_Y + 2, *z).is_some_and(palette::passable));
            assert_eq!(inner(*x, FLOOR_Y + 3, *z), Some(palette::MANILA_WALL));
        }
        // The way in: the brown wall's door, right in front of the north door.
        assert!(room_door(ENTRY.0, ENTRY.1 + 1));
        assert_eq!(
            inner(ENTRY.0 + 1, FLOOR_Y + 2, ENTRY.1),
            Some(palette::BROWN_TERRACOTTA)
        );
        assert!(inner(ENTRY.0, FLOOR_Y + 1, ENTRY.1).is_some_and(palette::passable));
        // Manila wallpaper on the room's walls, spruce boards on its floor.
        assert_eq!(
            inner(ROOM[0], FLOOR_Y + 2, ROOM[1] + 2),
            Some(palette::MANILA_WALL)
        );
        assert_eq!(
            floor(ROOM[0] + 1, ROOM[1] + 1),
            Some(palette::SPRUCE_PLANKS)
        );
        assert_eq!(floor(ROOM[0], ROOM[1] + 1), None, "the wall's floor stays");
        // The box's edge is three cells of the grid; the room stands in its middle.
        for v in BOX {
            assert_eq!(v.rem_euclid(7), 0);
        }
        assert_eq!(BOX[2] - BOX[0], 21);
        assert!(in_room(LIGHT.0, LIGHT.1));
    }

    /// The table is its four blocks, every one of them the paper's (the key under it);
    /// no cupboard and no barrel; two chairs; an octagonal top, four legs and the note.
    #[test]
    fn the_table_has_its_paper_four_legs_and_two_chairs_and_no_barrel() {
        use crate::props::Look;
        let (kx, ky, kz) = KEY_BLOCK;
        assert!(table(kx, kz) && ky == FLOOR_Y + 1);
        assert_eq!(inner(kx, ky, kz), Some(palette::BARRIER));
        let papers = (TABLE[0]..=TABLE[2])
            .flat_map(|x| (TABLE[1]..=TABLE[3]).map(move |z| (x, z)))
            .filter(|&(x, z)| note_at(x, FLOOR_Y + 1, z))
            .count();
        assert_eq!(papers, 4, "a click anywhere on the table");
        assert!(!note_at(kx, FLOOR_Y + 2, kz));
        assert!(!note_at(kx - 1, FLOOR_Y + 1, kz), "the floor beside it");
        assert_eq!(
            inner(CHAIR_WEST.0, FLOOR_Y + 1, CHAIR_WEST.1),
            Some(palette::OAK_STAIRS_W)
        );
        assert_eq!(
            inner(CHAIR_EAST.0, FLOOR_Y + 1, CHAIR_EAST.1),
            Some(palette::OAK_STAIRS_E)
        );
        // The table is reached from the room's floor beside it.
        assert!(!blocked(kx - 1, kz) && !blocked(kx, kz + 1));
        for (x, z) in [(kx - 1, kz), (kx, kz + 1)] {
            assert!(in_room(x, z));
        }
        // The displays: four strips of the top, four legs, the note; nothing else.
        let p = pieces();
        assert_eq!(p.len(), 9);
        let ids: std::collections::HashSet<u32> = p.iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), p.len());
        let count = |look: Look| p.iter().filter(|x| x.look == look).count();
        assert_eq!(count(Look::Block(palette::STRIPPED_DARK_OAK_WOOD)), 4);
        assert_eq!(count(Look::Block(palette::DARK_OAK_FENCE)), 4);
        assert_eq!(count(Look::Item("minecraft:paper")), 1);
        assert_eq!(count(Look::Block(palette::BARREL)), 0, "no barrel under it");
        // No number of the table before it (0x4200_0000 to 0x4200_0009).
        assert!(p.iter().all(|x| x.id >= 0x4201_0000));
        // The note lies on the top, over a block of the table, resting on the wood.
        let (nx, ny, nz) = note_item_at();
        #[allow(clippy::cast_possible_truncation)]
        let (bx, bz) = (nx.floor() as i32, nz.floor() as i32);
        assert!(note_at(bx, FLOOR_Y + 1, bz));
        let top = f64::from(FLOOR_Y + 1) + TOP_Y + TOP_THICK;
        let half_sheet = 0.45 / 16.0 / 2.0;
        assert!(ny - half_sheet > top, "its underside is over the wood");
        assert!(ny - half_sheet < top + 0.005, "and lies on it");
        // The top stays over the table's four blocks.
        const { assert!(TOP_WIDTH <= 2.0) };
    }

    /// The top is a regular octagon: four strips, one side wide and the whole top long, about
    /// the table's middle at 0, 90, 45 and 135 degrees. Each strip's corners lie on the octagon's
    /// corners, so the outline is eight straight sides; and no two strips have a face in one
    /// plane (a client flickers between two faces that do), top or underside.
    #[test]
    fn the_tables_top_is_a_regular_octagon_of_four_strips_at_four_heights() {
        let p = pieces();
        let top: Vec<_> = p
            .iter()
            .filter(|x| x.look == crate::props::Look::Block(palette::STRIPPED_DARK_OAK_WOOD))
            .collect();
        assert_eq!(top.len(), 4);
        let corner = (TOP_WIDTH / 2.0).hypot(top_side() / 2.0);
        let mut corners: Vec<(i64, i64)> = Vec::new();
        let (mut tops, mut unders) = (Vec::new(), Vec::new());
        for (strip, (degrees, _)) in top.iter().zip(TOP_STRIPS) {
            let (sx, sy, sz) = (
                f64::from(strip.scale[0]),
                f64::from(strip.scale[1]),
                f64::from(strip.scale[2]),
            );
            assert!((sx - top_side()).abs() < 1e-6 && (sz - TOP_WIDTH).abs() < 1e-6);
            let (sin, cos) = degrees.to_radians().sin_cos();
            // The strip's four corners in the world, about the table's middle: the display's
            // block scaled, turned about its own corner (as a client turns it), then moved.
            for (cx, cz) in [(0.0, 0.0), (sx, 0.0), (0.0, sz), (sx, sz)] {
                let x = f64::from(strip.translation[0]) + cx * cos + cz * sin;
                let z = f64::from(strip.translation[2]) - cx * sin + cz * cos;
                assert!(
                    (x.hypot(z) - corner).abs() < 1e-4,
                    "{degrees}: a corner at {x} {z} is off the octagon"
                );
                assert!(x.abs() <= 1.0 && z.abs() <= 1.0, "over the table's blocks");
                #[allow(clippy::cast_possible_truncation)]
                corners.push(((x * 1_000.0).round() as i64, (z * 1_000.0).round() as i64));
            }
            let under = f64::from(strip.translation[1]);
            tops.push(under + sy);
            unders.push(under);
        }
        // Sixteen corners of four strips are the octagon's eight, each met by two strips.
        corners.sort_unstable();
        corners.dedup();
        assert_eq!(corners.len(), 8, "{corners:?}");
        for faces in [&tops, &unders] {
            for (i, a) in faces.iter().enumerate() {
                for b in &faces[i + 1..] {
                    assert!((a - b).abs() >= TOP_STEP - 1e-6, "two faces in one plane");
                }
            }
        }
        // The highest strip's top is the table's top, and the thinnest is still a board.
        assert!((tops[0] - (TOP_Y + TOP_THICK)).abs() < 1e-6);
        assert!(top.iter().all(|s| f64::from(s.scale[1]) > 0.09));
    }

    /// The wallpaper turns from yellow into manila step by step over the last 16 blocks: none
    /// from 18 out, all within 2, more the nearer.
    #[test]
    fn the_wallpaper_turns_manila_step_by_step() {
        assert_eq!(manila_share(GRADIENT), 0);
        assert_eq!(manila_share(GRADIENT + 5), 0);
        assert_eq!(manila_share(GRADIENT_FULL), 16);
        assert_eq!(manila_share(0), 16);
        for d in GRADIENT_FULL..GRADIENT {
            assert!(manila_share(d) >= manila_share(d + 1));
        }
        assert!(
            (15..=20).contains(&(GRADIENT - GRADIENT_FULL)),
            "the last 15 to 20 blocks"
        );
        // A share of 16 rolls: exactly that many of 0..16 are manila.
        let x = ROOM[2] + 9;
        let z = MIDDLE.1 as i32;
        let share = manila_share(distance(x, z));
        assert_eq!(
            (0..16).filter(|r| manila_paper(x, z, *r)).count(),
            usize::try_from(share).unwrap()
        );
        assert!(near(x, z) && !near(ROOM[2] + GRADIENT, z));
    }

    /// Walking in, the bed stops once at the quiet's edge and the hum is heard from
    /// the edge where he came in, out of its reach everywhere in the room; it stays there while he
    /// walks on, moves only when he has left its reach along the edge, and the bed is back two
    /// blocks out. The piano plays a short phrase from over the table, then rests longer than it
    /// played.
    #[test]
    fn the_hum_is_heard_from_the_quiets_edge_and_the_piano_plays_near_the_room() {
        let (mx, mz) = MIDDLE;
        assert_eq!(hum_from(mx + HUM_FADE + 1.0, mz, None), None, "the bed");
        let edge = hum_from(mx + HUM_FADE - 0.5, mz, None).expect("in the quiet");
        assert!((edge.0 - (mx + HUM_FADE)).abs() < 1e-9 && (edge.1 - mz).abs() < 1e-9);
        for x in [HUM_FADE - 1.0, 20.0, 10.0, 0.0, -10.0] {
            assert_eq!(
                hum_from(mx + x, mz, Some(edge)),
                Some(edge),
                "walking in at {x}"
            );
        }
        assert_eq!(
            hum_from(mx + HUM_FADE + 1.5, mz, Some(edge)),
            Some(edge),
            "on the edge"
        );
        assert_eq!(
            hum_from(mx + QUIET_LEAVE + 0.5, mz, Some(edge)),
            None,
            "the bed again"
        );
        // Round the quiet to its south side: the edge's place moves only out of its reach.
        let south = (mx, mz + HUM_FADE - 2.0);
        let moved = hum_from(south.0, south.1, Some(edge)).expect("still in the quiet");
        assert!((moved.0 - mx).abs() < 1e-9 && (moved.1 - (mz + HUM_FADE)).abs() < 1e-9);
        assert_eq!(edge_point(mx, mz), (mx + HUM_FADE, mz), "the middle itself");
        // Out of the edge's reach in the whole room, wherever he came in.
        for x in ROOM[0]..=ROOM[2] {
            for z in ROOM[1]..=ROOM[3] {
                let (px, pz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
                assert!((px - mx).hypot(pz - mz) <= HUM_FADE - EDGE_REACH, "{x} {z}");
                let e = hum_from(px, pz, Some(edge)).unwrap();
                assert!((px - e.0).hypot(pz - e.1) >= EDGE_REACH, "{x} {z}");
            }
        }
        let (px, _, pz) = piano_at();
        assert!(
            in_room(px.floor() as i32, pz.floor() as i32),
            "the piano is in the room"
        );
        const { assert!(PIANO_REACH <= HUM_FADE) };
        let notes = MELODY.iter().filter(|n| n.is_some()).count();
        assert!((6..=14).contains(&notes), "a short phrase");
        assert!(MELODY.len() - notes > notes, "a longer rest");
        assert!(MELODY.iter().flatten().all(|n| *n <= 24));
        assert_eq!(piano_note(0), MELODY[0]);
        assert_eq!(piano_note(MELODY.len() as u64), MELODY[0]);
        assert!((note_pitch(12) - 1.0).abs() < 1e-6 && (note_pitch(0) - 0.5).abs() < 1e-6);
    }
}

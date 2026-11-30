//! Level 188, the city (`design/level-188.md`): a box of 464 x 416 blocks east of Level 4,
//! streets at Y 22, sixteen blocks of towers, the Core in the middle with the Central Courtyard.
//!
//! Nothing of it is stored. Every block is a function of its position ([`block`]), the same for
//! everyone, so the chunk generator and the tests ask the same function. The city's own
//! coordinates are `u = x - 720` (0..463, west to east) and `v = z + 96` (0..415, north to south);
//! storey `k` of any building has its floor at Y `22 + 5k`.
//!
//! What a party sees differently (lit windows, blinds, the circle's wood, the figures, the things on
//! the tables) is packets and belongs to the game's code; the tables it needs are at the end of this
//! file.

use crate::geom::Face;
use crate::palette::{
    self, AIR, ANDESITE, ANDESITE_STAIRS_N, ANDESITE_STAIRS_S, BLACK_WOOL, CHAIN, CITY_CEILING,
    CITY_FLOOR, CITY_WALL, COLUMN, COLUMN_CAP, DARK_OAK_FENCE, DESK_N, EARTH, GLASS, IRON_BARS,
    KERB, LANTERN, LANTERN_HANGING, LAWN, LAWN_THIN, LODESTONE, OBSERVER, PAVEMENT, PAVING,
    PAVING_WORN, PEARLESCENT_FROGLIGHT, PLINTH, ROAD, ROAD_WORN, SHUTTER, SKY, SKY_STAR,
    TOWER_CONCRETE, WINDOW_LIT, WINDOW_SHUT,
};
use crate::palette::{CHAIR_N, GRASS_TUFT, LIGHT_11, LIGHT_15};
use crate::props::{Look, Piece, V3, axis_angle, rotate};

/// The city's north-west corner in the world.
pub const X0: i32 = 720;
pub const Z0: i32 = -96;
pub const WIDTH: i32 = 464;
pub const LENGTH: i32 = 416;
/// World X/Z box `[x1, z1, x2, z2]`, both ends inside: the painted sky stands on its four sides.
pub const BOX: [i32; 4] = [X0, Z0, X0 + WIDTH - 1, Z0 + LENGTH - 1];
/// The paving's block; a player in the street has his feet at `STREET_Y + 1`.
pub const STREET_Y: i32 = 22;
/// The lowest block of the ground.
pub const GROUND_Y: i32 = 21;
/// The painted sky ends at the top of the world.
pub const TOP_Y: i32 = 319;
/// The floor of the shaft under the circle.
pub const SHAFT_FLOOR_Y: i32 = -61;
/// Where the code ends the fall (the map only says the shaft is free down to here and below).
pub const FALL_END_Y: i32 = -40;
/// The storeys' pitch: a floor block, then four blocks to the next floor.
pub const STOREY: i32 = 5;

/// The floor block's Y of storey `k`.
#[must_use]
pub const fn floor_y(k: i32) -> i32 {
    STREET_Y + STOREY * k
}

/// Whether the world column is the city's.
#[must_use]
pub const fn contains(x: i32, z: i32) -> bool {
    x >= BOX[0] && x <= BOX[2] && z >= BOX[1] && z <= BOX[3]
}

/// A block of towers: its footprint in city coordinates and how many storeys it has.
pub struct Tower {
    pub name: &'static str,
    pub b: [i32; 4],
    pub storeys: i32,
}

const fn tower(name: &'static str, u: i32, v: i32, storeys: i32) -> Tower {
    Tower {
        name,
        b: [u, v, u + 79, v + 79],
        storeys,
    }
}

/// The twelve towers around the Core. A2 is the arrival tower.
pub static TOWERS: [Tower; 12] = [
    tower("A1", 60, 12, 28),
    tower("A2", 60, 116, 20),
    tower("A3", 60, 220, 36),
    tower("A4", 60, 324, 16),
    tower("B1", 164, 12, 44),
    tower("B4", 164, 324, 22),
    tower("C1", 268, 12, 24),
    tower("C4", 268, 324, 56),
    tower("D1", 372, 12, 52),
    tower("D2", 372, 116, 30),
    tower("D3", 372, 220, 18),
    tower("D4", 372, 324, 40),
];
/// The arrival tower's place in [`TOWERS`].
pub const ARRIVAL: usize = 1;
/// The Core: one building over the four middle blocks, twelve storeys.
pub const CORE: [i32; 4] = [164, 116, 347, 299];
pub const CORE_STOREYS: i32 = 12;
/// The Core's four corner towers, set back eight blocks from its fronts.
pub static CORE_TOWERS: [Tower; 4] = [
    Tower {
        name: "B2",
        b: [172, 124, 235, 187],
        storeys: 34,
    },
    Tower {
        name: "C2",
        b: [276, 124, 339, 187],
        storeys: 48,
    },
    Tower {
        name: "B3",
        b: [172, 228, 235, 291],
        storeys: 26,
    },
    Tower {
        name: "C3",
        b: [276, 228, 339, 291],
        storeys: 40,
    },
];

const fn within(b: [i32; 4], u: i32, v: i32) -> bool {
    u >= b[0] && u <= b[2] && v >= b[1] && v <= b[3]
}

/// A number from three, the same on every machine.
const fn mix(a: i32, b: i32, c: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1)
        ^ (b as u32).wrapping_mul(0x85EB_CA6B)
        ^ (c as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// The storey a height lies in and the height above that storey's floor block (0..4).
const fn storey(y: i32) -> (i32, i32) {
    (
        (y - STREET_Y).div_euclid(STOREY),
        (y - STREET_Y).rem_euclid(STOREY),
    )
}

// ------------------------------------------------------------------ fronts

/// The four sides of a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    West,
    East,
    North,
    South,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::West, Self::East, Self::North, Self::South];

    /// The way a front of this side looks.
    #[must_use]
    pub const fn face(self) -> Face {
        match self {
            Self::West => Face::West,
            Self::East => Face::East,
            Self::North => Face::North,
            Self::South => Face::South,
        }
    }

    const fn index(self) -> i32 {
        match self {
            Self::West => 0,
            Self::East => 1,
            Self::North => 2,
            Self::South => 3,
        }
    }
}

/// A building's mass: a footprint that is solid from the ground to its roof, with a front of
/// windows one block thick on each side.
struct Mass {
    id: i32,
    b: [i32; 4],
    storeys: i32,
    /// Stretches of a front's ground storey without a doorway niche: (side, from, to) along it.
    skip: &'static [(Side, i32, i32)],
}

/// The arrival tower's fronts without a street door: its own way out to the street, and
/// the place of the south front behind which the south-east stairwell leaves no room for a room.
const A2_SKIP: [(Side, i32, i32); 2] = [(Side::East, 33, 46), (Side::South, 65, 66)];
const CORE_SKIP: [(Side, i32, i32); 1] = [(Side::West, 85, 98)];

fn tower_mass(i: usize) -> Mass {
    Mass {
        id: i as i32,
        b: TOWERS[i].b,
        storeys: TOWERS[i].storeys,
        skip: if i == ARRIVAL { &A2_SKIP } else { &[] },
    }
}

const CORE_MASS: Mass = Mass {
    id: 12,
    b: CORE,
    storeys: CORE_STOREYS,
    skip: &CORE_SKIP,
};

fn core_tower_mass(i: usize) -> Mass {
    Mass {
        id: 13 + i as i32,
        b: CORE_TOWERS[i].b,
        storeys: CORE_TOWERS[i].storeys,
        skip: &[],
    }
}

/// From storey 9 up one window in five is a picture of a lit window, the same for everyone.
const fn picture(mass: i32, side: Side, window: i32, k: i32) -> bool {
    k >= 9 && mix(mass * 4 + side.index(), window, k) % 5 == 0
}

/// A window block of a front: shut, or a picture.
const fn window(mass: i32, side: Side, t: i32, k: i32) -> u8 {
    if picture(mass, side, t.div_euclid(4), k) {
        WINDOW_LIT
    } else {
        WINDOW_SHUT
    }
}

/// Where along a front a doorway niche stands (two wide, every twelve blocks).
fn niche(m: &Mass, side: Side, t: i32, len: i32) -> bool {
    matches!(t.rem_euclid(12), 5 | 6)
        && t >= 4
        && t <= len - 6
        && !m
            .skip
            .iter()
            .any(|&(s, a, b)| s == side && t >= a && t <= b)
}

/// Where a shop's shutter is down in a front's ground storey: three wide, half-way between two
/// doorway niches, in about one bay of three (the same for everyone).
fn shutter(m: &Mass, side: Side, t: i32, len: i32) -> bool {
    matches!(t.rem_euclid(12), 10 | 11 | 0)
        && t >= 10
        && t <= len - 6
        && mix(m.id * 4 + side.index(), (t + 2).div_euclid(12), 7).is_multiple_of(3)
        && !m
            .skip
            .iter()
            .any(|&(s, a, b)| s == side && t >= a && t <= b)
}

/// Where a shop stands in a front's ground storey (the street is lit by its shops, no lamp stands
/// in it): five wide in each bay between two doors (9 to 1 of the twelve) and three wide by each
/// corner, its front set one block back from the front's plane, three high, the plinth over it. A
/// player who stands in it is under cover, as he was under the doors' hoods. Never on a corner's
/// own two blocks, where the front's ends turn.
fn shop(t: i32, len: i32) -> bool {
    // A shop three wide at each end of a front, by its corner, so that the light does not stop
    // short of the corner.
    // A pier of plinth at least one block wide keeps it off a door.
    let corner = ((2..=4).contains(&t) || (len - 5..=len - 3).contains(&t))
        && !matches!(t.rem_euclid(12), 4..=7);
    corner || matches!(t.rem_euclid(12), 9 | 10 | 11 | 0 | 1) && (2..=len - 3).contains(&t)
}

/// A shop's front, one block back: two lit windows two wide with a pier between them; or, in about
/// one bay of three, its shutter down (10, 11, 0) with a lit window on each side of it.
fn shop_front(m: &Mass, side: Side, t: i32, len: i32) -> u8 {
    if shutter(m, side, t, len) {
        SHUTTER
    } else if t.rem_euclid(12) == 11 {
        PLINTH
    } else {
        WINDOW_LIT
    }
}

/// A place `t` along a front as a column, up to a shift: a west or an east front runs along Z, a
/// north or a south front along X.
const fn along(side: Side, t: i32) -> (i32, i32) {
    match side {
        Side::West | Side::East => (0, t),
        Side::North | Side::South => (t, 0),
    }
}

/// The side a cell of a footprint's two outer rings belongs to, its depth (0 the front, 1 behind
/// it) and its place along the front; `None` deeper inside and in the corners.
fn ring(b: [i32; 4], u: i32, v: i32) -> Option<(Side, i32, i32, i32)> {
    let near = [
        (Side::West, u - b[0], v - b[1], b[3] - b[1] + 1),
        (Side::East, b[2] - u, v - b[1], b[3] - b[1] + 1),
        (Side::North, v - b[1], u - b[0], b[2] - b[0] + 1),
        (Side::South, b[3] - v, u - b[0], b[2] - b[0] + 1),
    ];
    let mut found = None;
    for (side, depth, t, len) in near {
        if depth <= 1 {
            if found.is_some() {
                return None;
            }
            found = Some((side, depth, t, len));
        }
    }
    found
}

// ------------------------------------------------------------------ the rooms behind the doors

/// How deep the room behind a street door is. It is six wide; one block of passage leads to it
/// through the front.
pub const STREET_ROOM_DEPTH: i32 = 4;

/// An open cell of a room behind a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Open {
    /// The survey's case stands in this cell.
    case: bool,
}

/// Whether the room behind a door holds a case of the survey with a juice in it, by the door's
/// place, the same for everyone: one room in six (rooms hold the drink that gives back
/// the mind).
const fn room_has_case(a: i32, b: i32, c: i32) -> bool {
    mix(a, b, c + 53) % 6 == 0
}

/// The rooms on a party's way that hold a case whatever the chance says: behind the arrival
/// tower's street door next to its way out, and behind the Core's street door next to its west
/// gate (mass, side, the door's first block along the front).
const WAY_CASES: [(i32, Side, i32); 2] = [(ARRIVAL as i32, Side::East, 29), (12, Side::West, 77)];

/// And behind one door of the arrival tower's corridors on each storey of the way down: (storey,
/// wall, the door's first block along it), on storey 7 the east corridor's, on storey 3 the south
/// one's.
const WAY_CASES_A2: [(i32, i32, i32); 2] = [(7, 1, 164), (3, 3, 108)];

/// Whether the room behind a street door holds a case.
fn street_case(m: &Mass, side: Side, first: i32) -> bool {
    room_has_case(m.id * 4 + side.index(), first, 0)
        || WAY_CASES
            .iter()
            .any(|&(id, s, t)| id == m.id && s == side && t == first)
}

/// What a room's open cell holds at height `r` over its floor block: the city's white inside
/// under its hard light, and the case where one stands.
fn room_block(open: Open, u: i32, v: i32, r: i32) -> u8 {
    if r == 1 && open.case {
        LODESTONE
    } else {
        room(u, v, r)
    }
}

/// The ground storey's cell of a mass that the room behind one of its street doors opens (a
/// door of the city is walked through into a room). Behind every street door: one block of
/// passage through the front, then an empty white room six wide and [`STREET_ROOM_DEPTH`] deep. The
/// two first doors of a mass's north-west corner open one room, seven by seven. A room that holds a
/// case has it at its back wall.
fn street_room(m: &Mass, u: i32, v: i32) -> Option<Open> {
    let b = m.b;
    let (du, dv) = (u - b[0], v - b[1]);
    let (wide, long) = (b[2] - b[0] + 1, b[3] - b[1] + 1);
    let depth = du.min(dv).min(wide - 1 - du).min(long - 1 - dv);
    if !(1..=8).contains(&depth) {
        return None;
    }
    if (2..=8).contains(&du)
        && (2..=8).contains(&dv)
        && niche(m, Side::West, 5, long)
        && niche(m, Side::North, 5, wide)
    {
        let case = street_case(m, Side::West, 5);
        return Some(Open {
            case: case && du == 1 + STREET_ROOM_DEPTH && dv == 8,
        });
    }
    for (side, d, t, len) in [
        (Side::West, du, dv, long),
        (Side::East, wide - 1 - du, dv, long),
        (Side::North, dv, du, wide),
        (Side::South, long - 1 - dv, du, wide),
    ] {
        if d == 1 {
            if niche(m, side, t, len) {
                return Some(Open { case: false });
            }
            continue;
        }
        let q = (t - 3).rem_euclid(12);
        if d > 1 + STREET_ROOM_DEPTH || q > 5 {
            continue;
        }
        let first = t - q + 2;
        if niche(m, side, first, len) {
            let case = street_case(m, side, first);
            return Some(Open {
                case: case && d == 1 + STREET_ROOM_DEPTH && q == 5,
            });
        }
    }
    None
}

/// Whether a cell stands beside a street room's open cell: its wall.
fn beside_street_room(m: &Mass, u: i32, v: i32) -> bool {
    (-1..=1).any(|a| {
        (-1..=1).any(|c| (a != 0 || c != 0) && street_room(m, u + a, v + c).is_some())
    })
}

/// A block of a building's mass at or above the street's height.
fn shell(m: &Mass, u: i32, v: i32, y: i32) -> u8 {
    let top = floor_y(m.storeys);
    if y > top {
        return AIR;
    }
    // The rooms behind the street doors: white inside, the mass's concrete lined with
    // the city's indoor wall round them.
    let r = y - STREET_Y;
    if (0..=4).contains(&r)
        && let Some(open) = street_room(m, u, v)
    {
        return room_block(open, u, v, r);
    }
    if y == STREET_Y
        && let Some((side, 0, t, len)) = ring(m.b, u, v)
        && niche(m, side, t, len)
    {
        // The threshold of a street door: the floor of its room, seen now that the doorway is
        // open.
        return CITY_FLOOR;
    }
    if y <= STREET_Y || y == top {
        return TOWER_CONCRETE;
    }
    let b = front(m, u, v, y);
    // The front's own plane stays as the street sees it: the lintel over a door is concrete,
    // the white wall begins behind it.
    let front_plane = ring(m.b, u, v).is_some_and(|(_, depth, ..)| depth == 0);
    if b == TOWER_CONCRETE && !front_plane && (1..=3).contains(&r) && beside_street_room(m, u, v) {
        CITY_WALL
    } else {
        b
    }
}

/// A block of a mass's two outer rings above the street: its front and what stands right behind
/// it; concrete deeper inside.
fn front(m: &Mass, u: i32, v: i32, y: i32) -> u8 {
    let Some((side, depth, t, len)) = ring(m.b, u, v) else {
        return TOWER_CONCRETE;
    };
    let (k, r) = storey(y);
    if depth == 0 {
        if k == 0 {
            if niche(m, side, t, len) {
                // A double door in the front's own plane, walked through from the street into the
                // room behind it (each party sees it shut until one of its members opens
                // it; the world has the open doorway, [`door_leaf`]): its leaves flush with the
                // street's side of the wall (no air above it). Over it exactly one row of
                // concrete, two blocks, the lintel; over that the front's own plinth; nothing
                // stands out over the pavement.
                return match r {
                    1 | 2 => {
                        let (lower, upper) = palette::double_door(
                            side.face().opposite(),
                            along(side, t),
                            along(side, if t.rem_euclid(12) == 5 { t + 1 } else { t - 1 }),
                        );
                        if r == 1 { lower } else { upper }
                    }
                    3 => TOWER_CONCRETE,
                    _ => PLINTH,
                };
            }
            // The ground storey's plinth of dark stone; in each bay a shop's front set one block
            // back, three high, the plinth over it: the shop's front is in the ring's next block
            // ([`shop_front`]).
            return if r <= 3 && shop(t, len) { AIR } else { PLINTH };
        }
        if matches!(r, 2 | 3) && matches!(t.rem_euclid(4), 2 | 3) {
            return window(m.id, side, t, k);
        }
        return TOWER_CONCRETE;
    }
    if k == 0 && (1..=3).contains(&r) && shop(t, len) {
        return shop_front(m, side, t, len);
    }
    TOWER_CONCRETE
}

// ------------------------------------------------------------------ the painted sky

/// The hall of Level 4 looks through the west wall here: `v` range and heights of the opening.
const HALL_WINDOW_V: [i32; 2] = [164, 251];
const HALL_WINDOW_Y: [i32; 2] = [73, 75];

fn sky_wall(u: i32, v: i32, y: i32) -> u8 {
    if y < GROUND_Y {
        return AIR;
    }
    if u == 0
        && v >= HALL_WINDOW_V[0]
        && v <= HALL_WINDOW_V[1]
        && y >= HALL_WINDOW_Y[0]
        && y <= HALL_WINDOW_Y[1]
    {
        return AIR;
    }
    if y >= 40 && mix(u * 1000 + v, y, 7) % 67 == 0 {
        SKY_STAR
    } else {
        SKY
    }
}

// ------------------------------------------------------------------ skywalks

/// An enclosed glass corridor at a storey: five wide outside, three inside, along X or along Z.
pub struct Skywalk {
    pub along_x: bool,
    /// From and to along its axis, both inside.
    pub from: i32,
    pub to: i32,
    /// Its middle line across.
    pub mid: i32,
    pub storey: i32,
    /// Only the one from Level 4 can be entered.
    pub enter: bool,
}

/// The seven skywalks. The first comes out of Level 4 through the painted sky; the sixth runs into
/// it and ends there.
pub static SKYWALKS: [Skywalk; 7] = [
    Skywalk {
        along_x: true,
        from: 0,
        to: 59,
        mid: 156,
        storey: 10,
        enter: true,
    },
    Skywalk {
        along_x: true,
        from: 140,
        to: 163,
        mid: 178,
        storey: 1,
        enter: false,
    },
    Skywalk {
        along_x: true,
        from: 140,
        to: 163,
        mid: 52,
        storey: 14,
        enter: false,
    },
    Skywalk {
        along_x: true,
        from: 244,
        to: 267,
        mid: 42,
        storey: 22,
        enter: false,
    },
    Skywalk {
        along_x: true,
        from: 348,
        to: 371,
        mid: 362,
        storey: 30,
        enter: false,
    },
    Skywalk {
        along_x: true,
        from: 452,
        to: 462,
        mid: 52,
        storey: 20,
        enter: false,
    },
    Skywalk {
        along_x: false,
        from: 196,
        to: 219,
        mid: 412,
        storey: 12,
        enter: false,
    },
];

/// The skywalk over a column, if one runs there.
fn skywalk_over(u: i32, v: i32) -> Option<&'static Skywalk> {
    SKYWALKS.iter().find(|s| {
        let (along, across) = if s.along_x { (u, v) } else { (v, u) };
        along >= s.from && along <= s.to && (across - s.mid).abs() <= 2
    })
}

fn skywalk(u: i32, v: i32, y: i32) -> Option<u8> {
    let s = skywalk_over(u, v)?;
    let f = floor_y(s.storey);
    if y < f || y > f + 4 {
        return None;
    }
    let (along, across) = if s.along_x { (u, v) } else { (v, u) };
    let d = (across - s.mid).abs();
    // A concrete rib every eight blocks; the first block out of Level 4 is glass like its frame.
    let rib = along.rem_euclid(8) == 2;
    Some(if y == f {
        if s.enter { CITY_FLOOR } else { TOWER_CONCRETE }
    } else if y == f + 4 || d == 2 {
        if rib { TOWER_CONCRETE } else { GLASS }
    } else {
        AIR
    })
}

// ------------------------------------------------------------------ streets

/// The middles of the eight street crossings that have a canopy.
const CANOPIES: [(i32, i32); 8] = [
    (152, 104),
    (256, 104),
    (360, 104),
    (152, 208),
    (360, 208),
    (152, 312),
    (256, 312),
    (360, 312),
];

/// The canopy over a column: its box `[u1, v1, u2, v2]`.
fn canopy(u: i32, v: i32) -> Option<[i32; 4]> {
    CANOPIES
        .iter()
        .map(|&(cu, cv)| [cu - 8, cv - 8, cu + 7, cv + 7])
        .find(|&b| within(b, u, v))
}

/// The buildings that stand on the street, each with the Y of its roof: the Core, then the towers.
fn masses() -> impl Iterator<Item = ([i32; 4], i32)> {
    std::iter::once((CORE, floor_y(CORE_STOREYS)))
        .chain(TOWERS.iter().map(|t| (t.b, floor_y(t.storeys))))
}

/// How far a column is from a box, counted the way a ring around it grows (a corner counts as one
/// step on both axes): 0 inside it, 1 for the ring of columns touching it.
const fn reach(b: [i32; 4], u: i32, v: i32) -> i32 {
    let du = if u < b[0] {
        b[0] - u
    } else if u > b[2] {
        u - b[2]
    } else {
        0
    };
    let dv = if v < b[1] {
        b[1] - v
    } else if v > b[3] {
        v - b[3]
    } else {
        0
    };
    if du > dv { du } else { dv }
}

/// A street column's distance to the nearest building, and that building's roof.
fn nearest_mass(u: i32, v: i32) -> (i32, i32) {
    masses()
        .map(|(b, top)| (reach(b, u, v), top))
        .min_by_key(|&(d, _)| d)
        .unwrap_or((i32::MAX, 0))
}

/// The street's width rule: along every front and along the painted sky a
/// pavement three wide, then a kerb, then the road.
pub const PAVEMENT_WIDTH: i32 = 3;

/// A street's surface at a column whose distance to the nearest building or wall is `d`.
fn street_ground(u: i32, v: i32, d: i32) -> u8 {
    if d <= PAVEMENT_WIDTH {
        PAVEMENT
    } else if d == PAVEMENT_WIDTH + 1 {
        KERB
    } else if mix(u, v, 188).is_multiple_of(6) {
        ROAD_WORN
    } else {
        ROAD
    }
}

/// The street lamps (even light along the streets, no dark gaps): a post on the pavement's outer
/// edge, beside the kerb, every six blocks along each front, the two sides of a street staggered by
/// three (east and south fronts at 0, west and north fronts at 3); and a row down the middle of the
/// boulevard. A post stands three from the front, so the pavement before every door and shop stays
/// free two blocks out. A post is iron bars four high with a lantern on top ([`LAMP_HEAD`]). Where
/// a canopy or the low skywalk is over the place, the lantern hangs from it instead
/// ([`hanging_lamp`]), and four more hang under each canopy, so the light does not stop under them.
pub const LAMP_SPACING: i32 = 6;
/// The boulevard's middle row of lamps.
pub const BOULEVARD_LAMPS_U: i32 = 30;

/// A place of the street lamps' grid, whatever is over it.
fn lamp_place(u: i32, v: i32) -> bool {
    let half = LAMP_SPACING / 2;
    // The boulevard's row keeps off the city's end walls and their pavement.
    if u == BOULEVARD_LAMPS_U && v.rem_euclid(LAMP_SPACING) == half && (6..LENGTH - 6).contains(&v)
    {
        return true;
    }
    let d = PAVEMENT_WIDTH;
    masses().any(|(b, _)| {
        let along_v = v >= b[1] && v <= b[3];
        let along_u = u >= b[0] && u <= b[2];
        (along_v && u == b[2] + d && v.rem_euclid(LAMP_SPACING) == 0)
            || (along_v && u == b[0] - d && v.rem_euclid(LAMP_SPACING) == half)
            || (along_u && v == b[3] + d && u.rem_euclid(LAMP_SPACING) == 0)
            || (along_u && v == b[1] - d && u.rem_euclid(LAMP_SPACING) == half)
    })
}

/// A roof low over the street: a canopy, or a skywalk of the first storey (its floor where a
/// lamp's head would be).
fn low_roof(u: i32, v: i32) -> bool {
    canopy(u, v).is_some()
        || skywalk_over(u, v).is_some_and(|s| floor_y(s.storey) <= STREET_Y + LAMP_CLEAR)
}

/// How much open air a post's lantern has over it at least: a skywalk higher than this may cross
/// over a post.
pub const LAMP_CLEAR: i32 = 9;

fn lamp(u: i32, v: i32) -> bool {
    lamp_place(u, v) && !low_roof(u, v)
}

/// A lantern hanging from a canopy or from the low skywalk, one block under it: at a place of the
/// lamps' grid, and at four places under each canopy, three from its middle each way; a canopy's
/// corner post keeps its place.
fn hanging_lamp(u: i32, v: i32) -> bool {
    let under_canopy = canopy(u, v).map(|b| {
        let (cu, cv) = (b[0] + 8, b[1] + 8);
        let post = (u == b[0] || u == b[2]) && (v == b[1] || v == b[3]);
        (post, (u - cu).abs() == 3 && (v - cv).abs() == 3)
    });
    if under_canopy.is_some_and(|(post, _)| post) {
        return false;
    }
    under_canopy.is_some_and(|(_, inner)| inner) || (lamp_place(u, v) && low_roof(u, v))
}

/// The head of every lamp post, in the streets and in both courtyards: a lantern (the game's own
/// small lantern on top of the post, light 15). The first build's posts carried a whole block of
/// shroomlight; the lamps once set in the Central Courtyard's walls are invisible light since
/// a later change ([`before_wall_lamp`]).
pub const LAMP_HEAD: u8 = LANTERN;

/// The ledge of plain moulding that runs round every building at the floor of its second storey,
/// one block out over the pavement (above any head: cover is not changed by it).
pub const LEDGE_Y: i32 = STREET_Y + 2 * STOREY;

fn street(u: i32, v: i32, y: i32) -> u8 {
    if y == GROUND_Y {
        return ANDESITE;
    }
    let (d, top) = nearest_mass(u, v);
    if y == STREET_Y {
        let edge = u.min(v).min(WIDTH - 1 - u).min(LENGTH - 1 - v);
        return street_ground(u, v, d.min(edge));
    }
    if y > STREET_Y + 5 {
        // The ledge and the cornice: one block out from the front, at the second storey's floor
        // and at the roof.
        return if d == 1 && (y == LEDGE_Y || y == top) {
            COLUMN_CAP
        } else {
            AIR
        };
    }
    if y == STREET_Y + 4 && hanging_lamp(u, v) {
        return LANTERN_HANGING;
    }
    if lamp(u, v) {
        return if y == STREET_Y + 5 {
            LAMP_HEAD
        } else {
            IRON_BARS
        };
    }
    if let Some(b) = canopy(u, v) {
        let post = (u == b[0] || u == b[2]) && (v == b[1] || v == b[3]);
        if y == STREET_Y + 5 {
            return TOWER_CONCRETE;
        }
        if post {
            // A column with its base and head, carrying the canopy's roof.
            return column_block(y - STREET_Y - 1, 4);
        }
    }
    AIR
}

/// The block of a free-standing column at height `h` (0 the lowest) of `n`: a moulded base, a
/// fluted shaft, a moulded head; what it carries is the block above its head.
const fn column_block(h: i32, n: i32) -> u8 {
    if h == 0 || h == n - 1 {
        COLUMN_CAP
    } else {
        COLUMN
    }
}

// ------------------------------------------------------------------ stairwells

/// A stairwell: a well six by six inside, flights along Z, a door two wide on one side.
pub struct Well {
    /// The inside's north-west corner.
    pub u0: i32,
    pub v0: i32,
    /// The door is on the north side (else on the south side).
    pub door_north: bool,
    /// The storeys it joins, lowest and highest.
    pub lo: i32,
    pub hi: i32,
    /// The storeys with a door.
    pub doors: &'static [i32],
}

impl Well {
    /// The door's two columns `(u, v)`.
    #[must_use]
    pub const fn door(&self) -> [(i32, i32); 2] {
        let v = if self.door_north {
            self.v0 - 1
        } else {
            self.v0 + 6
        };
        [(self.u0 + 2, v), (self.u0 + 3, v)]
    }
}

/// The arrival tower's two (the north-west one in two parts) and the Core's four.
pub static WELLS: [Well; 7] = [
    Well {
        u0: 74,
        v0: 122,
        door_north: false,
        lo: 7,
        hi: 10,
        doors: &[7, 10],
    },
    Well {
        u0: 74,
        v0: 122,
        door_north: false,
        lo: 0,
        hi: 3,
        doors: &[0, 3],
    },
    Well {
        u0: 120,
        v0: 184,
        door_north: true,
        lo: 3,
        hi: 7,
        doors: &[3, 7],
    },
    Well {
        u0: 225,
        v0: 177,
        door_north: true,
        lo: 0,
        hi: 2,
        doors: &[0, 1, 2],
    },
    Well {
        u0: 281,
        v0: 177,
        door_north: true,
        lo: 2,
        hi: 3,
        doors: &[2, 3],
    },
    Well {
        u0: 281,
        v0: 233,
        door_north: false,
        lo: 3,
        hi: 5,
        doors: &[3, 4, 5],
    },
    Well {
        u0: 225,
        v0: 233,
        door_north: false,
        lo: 0,
        hi: 1,
        doors: &[0, 1],
    },
];

fn well(w: &Well, u: i32, v: i32, y: i32) -> Option<u8> {
    let (xl, vl) = (u - w.u0, v - w.v0);
    if !(-1..=6).contains(&xl) || !(-1..=6).contains(&vl) {
        return None;
    }
    let (bottom, top) = (floor_y(w.lo), floor_y(w.hi) + 4);
    if y < bottom || y > top {
        return None;
    }
    let (k, r) = storey(y);
    // Along the flights: 0 at the far wall, 5 at the door's side, 6 the door's wall.
    let zl = if w.door_north { 5 - vl } else { vl };
    if xl < 0 || xl > 5 || zl < 0 || zl > 5 {
        let door = zl == 6 && (xl == 2 || xl == 3) && w.doors.contains(&k);
        return Some(if door && r == 0 {
            CITY_FLOOR
        } else if door && r <= 3 {
            AIR
        } else if zl == -1 && xl == 2 && r == 3 && y < top {
            // A light in the far wall of every storey.
            PEARLESCENT_FROGLIGHT
        } else {
            CITY_WALL
        });
    }
    if y == bottom {
        return Some(CITY_FLOOR);
    }
    if y == top {
        return Some(if xl == 2 && zl == 2 {
            PEARLESCENT_FROGLIGHT
        } else {
            CITY_CEILING
        });
    }
    // Lane A (xl 0..2) climbs away from the door, lane B (xl 3..5) climbs back to it.
    let (away, back) = if w.door_north {
        (ANDESITE_STAIRS_S, ANDESITE_STAIRS_N)
    } else {
        (ANDESITE_STAIRS_N, ANDESITE_STAIRS_S)
    };
    let lane_a = xl <= 2;
    let up = k < w.hi;
    Some(match r {
        0 if zl >= 4 || (!lane_a && zl == 3) => CITY_FLOOR,
        0 if !lane_a && zl == 2 => back,
        1 if up && lane_a && zl == 3 => away,
        // The top storey looks down the well over a rail.
        1 if !up && lane_a && zl == 3 => IRON_BARS,
        2 if up && lane_a && zl == 2 => away,
        3 if up && lane_a && zl == 1 => away,
        3 if up && zl == 0 => CITY_FLOOR,
        4 if up && !lane_a && zl == 1 => back,
        _ => AIR,
    })
}

/// What an inside is made of at height `r` above its floor block: floor, three of air, a ceiling
/// with a light every four blocks.
fn room(u: i32, v: i32, r: i32) -> u8 {
    match r {
        0 => CITY_FLOOR,
        4 => {
            if u.rem_euclid(4) == 2 && v.rem_euclid(4) == 2 {
                PEARLESCENT_FROGLIGHT
            } else {
                CITY_CEILING
            }
        }
        _ => AIR,
    }
}

// ------------------------------------------------------------------ the ground of the courtyards

/// A stone flag of a courtyard's paths, one in seven worn.
fn paving(u: i32, v: i32) -> u8 {
    if mix(u, v, 31).is_multiple_of(7) {
        PAVING_WORN
    } else {
        PAVING
    }
}

/// A courtyard's lawn, mown and even: its two pictures picked by position, one block in four the
/// second, so a lawn of them shows no grid; nothing is trodden.
fn lawn(u: i32, v: i32) -> u8 {
    if mix(u, v, 37).is_multiple_of(4) {
        LAWN_THIN
    } else {
        LAWN
    }
}

/// Whether a tuft of grass stands on a lawn's block (it gives the lawn depth): about one
/// block in three, the same for everyone.
const fn tuft(u: i32, v: i32) -> bool {
    mix(u, v, 41) % 3 == 0
}

// ------------------------------------------------------------------ the arrival tower

/// The arrival tower's courtyard, open to the sky.
pub const A2_COURT: [i32; 4] = [77, 133, 122, 178];
/// The corridor ring around it (three wide, between this box and the courtyard's wall).
const A2_LOOP: [i32; 4] = [73, 129, 126, 182];
/// The arrival tower's door to the street, in its east front: a passage four wide.
pub const A2_DOOR: [i32; 4] = [127, 154, 139, 157];
/// Four street lamps in the arrival courtyard.
const A2_LAMPS: [(i32, i32); 4] = [(97, 153), (102, 153), (97, 158), (102, 158)];

/// A light set flush in the ceiling of the arrival courtyard's arcade and of the passage from it to
/// the street (no lantern hangs there): down the middle of the arcade's walk, every six blocks, and
/// of the passage every four.
const fn a2_lit(u: i32, v: i32) -> bool {
    let arcade = a2_loop(u, v)
        && if u == A2_LOOP[0] + 1 || u == A2_LOOP[2] - 1 {
            v.rem_euclid(6) == 0
        } else {
            (v == A2_LOOP[1] + 1 || v == A2_LOOP[3] - 1) && u.rem_euclid(6) == 0
        };
    arcade || within(A2_DOOR, u, v) && v == A2_DOOR[1] + 1 && u.rem_euclid(4) == 0
}

const fn a2_loop(u: i32, v: i32) -> bool {
    within(A2_LOOP, u, v) && !within([76, 132, 123, 179], u, v)
}

/// The cells of the arrival tower's storey `k` that are open: corridors, rooms and their doorways.
fn a2_open(k: i32, u: i32, v: i32) -> bool {
    let l = a2_loop(u, v);
    match k {
        10 => (l && (u <= 75 || (v <= 131 && u <= 79))) || (within([60, 155, 72, 157], u, v)),
        7 => {
            (l && (v <= 131 || u >= 124 || (v >= 180 && u >= 118) || (u <= 75 && v <= 172)))
                || within([96, 123, 101, 127], u, v)
                || within([98, 128, 99, 128], u, v)
                || within([128, 150, 132, 155], u, v)
                || within([127, 152, 127, 153], u, v)
        }
        3 => {
            (l && (v >= 180 || u <= 75 || (v <= 131 && u <= 79) || (u >= 124 && v >= 140)))
                || within([67, 150, 71, 155], u, v)
                || within([72, 152, 72, 153], u, v)
                || within([96, 184, 101, 188], u, v)
                || within([98, 183, 99, 183], u, v)
        }
        _ => false,
    }
}

/// The things that stand in the arrival tower's insides, by storey: (u, height over the floor
/// block, v, block).
fn a2_thing(k: i32, u: i32, r: i32, v: i32) -> Option<u8> {
    let at = |list: &[(i32, i32, i32, u8)]| {
        list.iter()
            .find(|&&(a, b, c, _)| a == u && b == r && c == v)
            .map(|t| t.3)
    };
    match k {
        10 => at(&[
            (73, 1, 180, LODESTONE),
            (73, 1, 181, LODESTONE),
            (73, 1, 182, LODESTONE),
            (75, 1, 182, DARK_OAK_FENCE),
            (75, 2, 182, OBSERVER),
        ]),
        7 => at(&[(98, 1, 123, DESK_N), (99, 1, 123, DESK_N)]),
        3 => at(&[(67, 1, 152, DESK_N), (67, 1, 153, DESK_N)]),
        _ => None,
    }
}

/// The room behind the door whose first leaf is at `first` along one of the four walls of the
/// arrival tower's corridors that carry doors (0: the west corridor's wall at `u` 72, its rooms
/// west of it; 1: the east one's at `u` 127; 2: the north one's at `v` 128; 3: the south one's at
/// `v` 183): six wide, four deep.
const fn a2_room_box(wall: i32, first: i32) -> [i32; 4] {
    match wall {
        0 => [68, first - 2, 71, first + 3],
        1 => [128, first - 2, 131, first + 3],
        2 => [first - 2, 124, first + 3, 127],
        _ => [first - 2, 184, first + 3, 187],
    }
}

/// Whether a door stands at `first` and the next block of `wall` on storey `k` (a door
/// stands only where a room is behind it). A corridor runs before both leaves, and the room with
/// its walls stays inside the tower and meets nothing that is there already: no corridor, no
/// room, no stairwell. Nothing stands before it (the survey's cases on the arrival storey do).
fn a2_door(k: i32, wall: i32, first: i32) -> bool {
    if first.rem_euclid(8) != 4 {
        return false;
    }
    // Free to walk: the corridor's block before the leaf holds none of the storey's things.
    let before = |c: i32| {
        let (u, v) = match wall {
            0 => (73, c),
            1 => (126, c),
            2 => (c, 129),
            _ => (c, 182),
        };
        a2_open(k, u, v) && a2_thing(k, u, 1, v).is_none()
    };
    if !before(first) || !before(first + 1) {
        return false;
    }
    let r = a2_room_box(wall, first);
    let g = [r[0] - 1, r[1] - 1, r[2] + 1, r[3] + 1];
    let m = TOWERS[ARRIVAL].b;
    if g[0] < m[0] + 2 || g[1] < m[1] + 2 || g[2] > m[2] - 2 || g[3] > m[3] - 2 {
        return false;
    }
    let well = WELLS[..3].iter().any(|w| {
        k >= w.lo
            && k <= w.hi
            && g[0] <= w.u0 + 6
            && g[2] >= w.u0 - 1
            && g[1] <= w.v0 + 6
            && g[3] >= w.v0 - 1
    });
    !well && (g[0]..=g[2]).all(|u| (g[1]..=g[3]).all(|v| !a2_open(k, u, v)))
}

/// The open cell of a room behind a door of the arrival tower's corridors, on storeys 3, 7 and 10.
fn a2_room(k: i32, u: i32, v: i32) -> Option<Open> {
    if !matches!(k, 3 | 7 | 10) {
        return None;
    }
    (0..4).find_map(|wall| {
        let (inside, c, back) = match wall {
            0 => ((68..=71).contains(&u), v, u == 68),
            1 => ((128..=131).contains(&u), v, u == 131),
            2 => ((124..=127).contains(&v), u, v == 124),
            _ => ((184..=187).contains(&v), u, v == 187),
        };
        let q = (c - 2).rem_euclid(8);
        if !inside || q > 5 {
            return None;
        }
        let first = c - q + 2;
        a2_door(k, wall, first).then(|| Open {
            case: back
                && q == 5
                && (room_has_case(100 + wall, first, k)
                    || WAY_CASES_A2.contains(&(k, wall, first))),
        })
    })
}

/// A door in a corridor's wall: on the wall's line where `c`, the place along it, says so,
/// two wide every eight blocks.
const fn locked(c: i32, phase: i32) -> bool {
    let m = (c - phase).rem_euclid(8);
    m == 0 || m == 1
}

/// The step along the wall from a locked door's column to the other leaf of its pair.
const fn pair(c: i32, phase: i32) -> i32 {
    if (c - phase).rem_euclid(8) == 0 {
        1
    } else {
        -1
    }
}

fn a2(u: i32, v: i32, y: i32) -> u8 {
    let m = tower_mass(ARRIVAL);
    let top = floor_y(m.storeys);
    if within(A2_COURT, u, v) {
        return match y {
            GROUND_Y => ANDESITE,
            STREET_Y => {
                if (98..=101).contains(&u) || (154..=157).contains(&v) {
                    paving(u, v)
                } else {
                    lawn(u, v)
                }
            }
            // Four lamps at the corners of the paved cross.
            23..=27 if A2_LAMPS.contains(&(u, v)) => {
                if y == STREET_Y + 5 {
                    LAMP_HEAD
                } else {
                    IRON_BARS
                }
            }
            23 if v == 159 && (u == 103 || u == 104) => DESK_N,
            // A tuft of grass on the lawn.
            23 if !(98..=101).contains(&u) && !(154..=157).contains(&v) && tuft(u, v) => GRASS_TUFT,
            _ => AIR,
        };
    }
    if y > top {
        return AIR;
    }
    if y <= GROUND_Y {
        return TOWER_CONCRETE;
    }
    for w in &WELLS[..3] {
        if let Some(b) = well(w, u, v, y) {
            return b;
        }
    }
    let (k, r) = storey(y);
    // The courtyard's own fronts, one block thick around it.
    if within([76, 132, 123, 179], u, v) {
        let corner = (u == 76 || u == 123) && (v == 132 || v == 179);
        let (t, side) = if u == 76 {
            (v - 133, Side::East)
        } else if u == 123 {
            (v - 133, Side::West)
        } else if v == 132 {
            (u - 77, Side::South)
        } else {
            (u - 77, Side::North)
        };
        if k == 0 {
            // The arcade: a column every four blocks, open between them, carrying the storey over
            // it.
            return if y == STREET_Y {
                paving(u, v)
            } else if corner || t.rem_euclid(4) == 0 {
                if r == 4 {
                    TOWER_CONCRETE
                } else {
                    column_block(r - 1, 3)
                }
            } else {
                AIR
            };
        }
        if !corner && y < top && matches!(t.rem_euclid(4), 2 | 3) {
            // The arrival storey looks down into the courtyard: its windows are glass from the
            // floor to the ceiling.
            if k == 10 && u == 76 {
                if matches!(r, 1..=3) {
                    return GLASS;
                }
            } else if matches!(r, 2 | 3) {
                return window(100, side, t, k);
            }
        }
        return TOWER_CONCRETE;
    }
    if k == 1 && r == 0 && a2_lit(u, v) {
        return PEARLESCENT_FROGLIGHT;
    }
    if k == 0 {
        if a2_loop(u, v) || within(A2_DOOR, u, v) {
            return match r {
                0 => paving(u, v),
                1 if v == 154 && (u == 128 || u == 129) => LODESTONE,
                _ => AIR,
            };
        }
    } else if matches!(k, 3 | 7 | 10) && y < top {
        if a2_open(k, u, v) {
            if let Some(b) = a2_thing(k, u, r, v) {
                return b;
            }
            if k == 10 && r == 4 && v == 156 && u.rem_euclid(4) == 2 {
                return PEARLESCENT_FROGLIGHT;
            }
            return room(u, v, r);
        }
        // The rooms behind the corridors' doors.
        if let Some(open) = a2_room(k, u, v) {
            return room_block(open, u, v, r);
        }
        let lining = u > m.b[0]
            && u < m.b[2]
            && v > m.b[1]
            && v < m.b[3]
            && (-1..=1).any(|du| {
                (-1..=1).any(|dv| {
                    a2_open(k, u + du, v + dv) || a2_room(k, u + du, v + dv).is_some()
                })
            });
        if lining {
            // Doors along the corridors' room side, where a corridor runs before them and a room
            // is behind ([`a2_door`]; each party sees them shut until it opens them).
            // Each is walked through from its corridor (`through`), and is one leaf of a double
            // door: the other leaf is the next column of its pair.
            let first = |c: i32| c - (c - 4).rem_euclid(8);
            let door = if (u == 72 || u == 127) && locked(v, 4) {
                a2_door(k, i32::from(u == 127), first(v)).then_some((
                    if u == 72 { Face::West } else { Face::East },
                    (u, v + pair(v, 4)),
                ))
            } else if (v == 128 || v == 183) && locked(u, 4) {
                a2_door(k, 2 + i32::from(v == 183), first(u)).then_some((
                    if v == 128 { Face::North } else { Face::South },
                    (u + pair(u, 4), v),
                ))
            } else {
                None
            };
            if let Some((through, other)) = door
                && (r == 1 || r == 2)
            {
                let (lower, upper) = palette::double_door(through, (u, v), other);
                return if r == 1 { lower } else { upper };
            }
            // A door's threshold is floor, as the corridor's and the room's.
            return if door.is_some() && r == 0 {
                CITY_FLOOR
            } else {
                CITY_WALL
            };
        }
    }
    // The skywalk's door in the west front has a plain frame, no half window beside it.
    if u == m.b[0] && (154..=159).contains(&v) && (71..=77).contains(&y) {
        return TOWER_CONCRETE;
    }
    shell(&m, u, v, y)
}

// ------------------------------------------------------------------ the Core

/// The Central Courtyard's box; two corners of twelve by twelve are cut away ([`in_court`]).
pub const COURT: [i32; 4] = [232, 184, 279, 231];
/// The Central Courtyard's ceiling block; its floor is the street's height, thirty of air between.
pub const COURT_CEILING_Y: i32 = 53;
/// The middle of the circle, a column.
pub const CIRCLE: (i32, i32) = (256, 208);
/// The west hall: from the Core's west gate to the inner ring, with its two walls.
pub const WEST_HALL: [i32; 4] = [164, 205, 219, 210];
/// The inner ring's outer wall and its room side's wall: the corridor lies between the two boxes.
const RING_OUT: [i32; 4] = [220, 172, 291, 243];
const RING_IN: [i32; 4] = [224, 176, 287, 239];

/// A column of the Central Courtyard's floor (city coordinates).
#[must_use]
pub const fn in_court(u: i32, v: i32) -> bool {
    within(COURT, u, v) && !(u >= 268 && v <= 195) && !(u <= 243 && v >= 220)
}

/// A column of the walls around the Central Courtyard.
fn court_wall(u: i32, v: i32) -> bool {
    !in_court(u, v) && (-1..=1).any(|du| (-1..=1).any(|dv| in_court(u + du, v + dv)))
}

/// A column of the circle (city coordinates): seven across.
#[must_use]
pub const fn in_circle(u: i32, v: i32) -> bool {
    let (du, dv) = (u - CIRCLE.0, v - CIRCLE.1);
    4 * (du * du + dv * dv) <= 49
}

/// A column of the ring around the circle: the shaft's wall below, a paved rim above.
const fn circle_rim(u: i32, v: i32) -> bool {
    let (du, dv) = (u - CIRCLE.0, v - CIRCLE.1);
    !in_circle(u, v) && du * du + dv * dv <= 21
}

/// The five corners of the paved path, about the circle's middle.
const PENTAGON: [(f64, f64); 5] = [
    (0.0, -14.0),
    (13.31, -4.33),
    (8.23, 11.33),
    (-8.23, 11.33),
    (-13.31, -4.33),
];

/// Whether a column is on the five-sided path (within a block of its line) or inside it.
fn pentagon(u: i32, v: i32) -> (bool, bool) {
    let (px, py) = (f64::from(u - CIRCLE.0), f64::from(v - CIRCLE.1));
    let (mut on, mut inside) = (false, true);
    for i in 0..5 {
        let (a, b) = (PENTAGON[i], PENTAGON[(i + 1) % 5]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let (wx, wy) = (px - a.0, py - a.1);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        let (dx, dy) = (wx - t * ex, wy - t * ey);
        on |= dx * dx + dy * dy <= 1.21;
        inside &= ex * wy - ey * wx >= 0.0;
    }
    (on, inside)
}

/// The Central Courtyard's ten lamp posts (no light is set in its floor), on the
/// lawn: five between the path and the circle, one before each corner of the five-sided path, and
/// five outside it, one before the middle of each side. Iron bars four high, the lamp on top. With
/// the lamps in the walls ([`court_wall_lamp`]) they light the whole floor; the ceiling's lights
/// are thirty blocks up.
pub const COURT_LAMPS: [(i32, i32); 10] = [
    (256, 199),
    (264, 205),
    (261, 215),
    (251, 215),
    (248, 205),
    (248, 197),
    (265, 197),
    (270, 212),
    (260, 222),
    (242, 212),
];

/// Whether a column of the Central Courtyard's walls holds a lamp at [`COURT_WALL_LAMP_Y`]: every
/// eight blocks along each wall that faces the courtyard, never over a gate (so a pair of them
/// flanks each gate).
fn court_wall_lamp(u: i32, v: i32) -> bool {
    let along = if in_court(u - 1, v) || in_court(u + 1, v) {
        v
    } else if in_court(u, v - 1) || in_court(u, v + 1) {
        u
    } else {
        return false;
    };
    along.rem_euclid(8) == 4
        && !FRONTS.iter().any(|f| {
            within(
                [f.gate[0] - 1, f.gate[1] - 1, f.gate[2] + 1, f.gate[3] + 1],
                u,
                v,
            )
        })
}

/// Whether a column of the Central Courtyard lies just before a wall lamp's place: the lamp is
/// invisible light there, and the wall behind it is plain wall. A lamp's place at a
/// corner of the courtyard has two before it: the light takes the first.
fn before_wall_lamp(u: i32, v: i32) -> bool {
    const AROUND: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    AROUND.iter().any(|&(du, dv)| {
        let (lu, lv) = (u + du, v + dv);
        court_wall(lu, lv)
            && court_wall_lamp(lu, lv)
            && AROUND
                .iter()
                .map(|&(eu, ev)| (lu + eu, lv + ev))
                .find(|&(a, b)| in_court(a, b))
                == Some((u, v))
    })
}

/// The height of the lamps in the Central Courtyard's walls: the top of the ground storey, under
/// the first row of windows.
pub const COURT_WALL_LAMP_Y: i32 = STREET_Y + 4;

/// The rows of lamps in the Central Courtyard's walls (the courtyard lit evenly from its walls, no
/// dark band between the ground's lamps and the ceiling's lights): under the first row of windows,
/// and ten and twenty blocks above it, each between two rows of windows.
pub const COURT_WALL_LAMP_ROWS: [i32; 3] = [
    COURT_WALL_LAMP_Y,
    COURT_WALL_LAMP_Y + 10,
    COURT_WALL_LAMP_Y + 20,
];

/// Whether a column of the Central Courtyard is paved: the circle's rim, the five-sided path and
/// the roads from the four gates to it.
fn court_paved(u: i32, v: i32) -> bool {
    let (on, inside) = pentagon(u, v);
    let road = !inside && ((206..=209).contains(&v) || (254..=257).contains(&u));
    circle_rim(u, v) || on || road
}

/// One of the Central Courtyard's four fronts: its wall, its room with the cord, its gate.
pub struct Front {
    pub side: Side,
    /// The wall's line: `u` for a west or east front, `v` for a north or south one.
    pub line: i32,
    /// From and to along the wall, both inside.
    pub from: i32,
    pub to: i32,
    /// The storey of its room with the cord.
    pub storey: i32,
    /// The room's inside `[u1, v1, u2, v2]`.
    pub room: [i32; 4],
    /// The room's doorway in the ring's wall (two columns).
    pub door: [(i32, i32); 2],
    /// The cord's column; it hangs at two and three above the room's floor block.
    pub cord: (i32, i32),
    /// The gate on the ground storey `[u1, v1, u2, v2]`, from the ring to the courtyard.
    pub gate: [i32; 4],
}

/// West, south, east, north: the storeys 2, 1, 3, 5 of the design.
pub static FRONTS: [Front; 4] = [
    Front {
        side: Side::West,
        line: 231,
        from: 184,
        to: 219,
        storey: 2,
        room: [225, 197, 230, 204],
        door: [(224, 200), (224, 201)],
        cord: (230, 201),
        gate: [224, 206, 231, 209],
    },
    Front {
        side: Side::South,
        line: 232,
        from: 244,
        to: 279,
        storey: 1,
        room: [250, 233, 257, 238],
        door: [(253, 239), (254, 239)],
        cord: (253, 233),
        gate: [254, 232, 257, 239],
    },
    Front {
        side: Side::East,
        line: 280,
        from: 196,
        to: 231,
        storey: 3,
        room: [281, 202, 286, 209],
        door: [(287, 205), (287, 206)],
        cord: (281, 205),
        gate: [280, 206, 287, 209],
    },
    Front {
        side: Side::North,
        line: 183,
        from: 232,
        to: 267,
        storey: 5,
        room: [246, 177, 253, 182],
        door: [(249, 176), (250, 176)],
        cord: (249, 182),
        gate: [254, 176, 257, 183],
    },
];

/// The front a wall column belongs to and its place along it.
fn front_at(u: i32, v: i32) -> Option<(&'static Front, i32)> {
    FRONTS.iter().find_map(|f| {
        let (line, along) = match f.side {
            Side::West | Side::East => (u, v),
            Side::North | Side::South => (v, u),
        };
        (line == f.line && along >= f.from && along <= f.to).then_some((f, along - f.from))
    })
}

/// A window's place along a front of the Central Courtyard: eight of two, three in from each end.
const fn court_window(t: i32) -> bool {
    t >= 3 && t <= 32 && matches!((t - 3).rem_euclid(4), 0 | 1)
}

fn court(u: i32, v: i32, y: i32) -> u8 {
    match y {
        STREET_Y => {
            if in_circle(u, v) {
                return AIR;
            }
            if court_paved(u, v) {
                return paving(u, v);
            }
            // The lawn; a planting bed along the walls' feet.
            let foot = !in_court(u - 1, v)
                || !in_court(u + 1, v)
                || !in_court(u, v - 1)
                || !in_court(u, v + 1);
            if foot || COURT_LAMPS.contains(&(u, v)) {
                EARTH
            } else {
                lawn(u, v)
            }
        }
        COURT_CEILING_Y => {
            if u.rem_euclid(4) == 0 && v.rem_euclid(4) == 0 {
                PEARLESCENT_FROGLIGHT
            } else {
                CITY_CEILING
            }
        }
        _ => {
            if COURT_LAMPS.contains(&(u, v)) && y <= STREET_Y + 5 {
                return if y == STREET_Y + 5 {
                    LAMP_HEAD
                } else {
                    IRON_BARS
                };
            }
            // The raised walkway along the north front, a glass rail, a step up at each part.
            let walkway = (184..=186).contains(&v) && !(252..=259).contains(&u);
            let step = matches!(u, 240 | 241 | 263 | 264);
            if walkway && y == 23 {
                return PAVING;
            }
            if walkway && y == 24 && v == 186 && !step {
                return GLASS;
            }
            if y == 23 && v == 187 && step {
                return ANDESITE_STAIRS_N;
            }
            if y == 23 && v == 205 && (u == 261 || u == 262) {
                return DESK_N;
            }
            if y == STREET_Y + 1 && court_lawn(u, v) && tuft(u, v) {
                return GRASS_TUFT;
            }
            if court_light(u, v, y) {
                return LIGHT_11;
            }
            if COURT_WALL_LAMP_ROWS.contains(&y) && before_wall_lamp(u, v) {
                return LIGHT_15;
            }
            AIR
        }
    }
}

/// Whether a column of the Central Courtyard's ground is lawn: not the circle, not paved, not the
/// planting bed along the walls' feet or round a lamp.
fn court_lawn(u: i32, v: i32) -> bool {
    let foot =
        !in_court(u - 1, v) || !in_court(u + 1, v) || !in_court(u, v - 1) || !in_court(u, v + 1);
    in_court(u, v)
        && !in_circle(u, v)
        && !court_paved(u, v)
        && !foot
        && !COURT_LAMPS.contains(&(u, v))
}

/// Whether invisible light hangs here: in the Central Courtyard's air one
/// block out from a front, in front of the first pane of each pair of windows, at the windows'
/// upper row, storeys 1 to 5. It lights the walls as the lit windows did, now that the windows
/// are dark glass.
fn court_light(u: i32, v: i32, y: i32) -> bool {
    let (k, r) = storey(y);
    if !(1..=5).contains(&k) || r != 3 {
        return false;
    }
    FRONTS.iter().any(|f| {
        let (out, along) = match f.side {
            Side::West => (u == f.line + 1, v),
            Side::East => (u == f.line - 1, v),
            Side::North => (v == f.line + 1, u),
            Side::South => (v == f.line - 1, u),
        };
        let t = along - f.from;
        out && court_window(t) && (t - 3).rem_euclid(4) == 0
    })
}

/// Whether a block is one of the Central Courtyard's windows (storeys 1 to 5, the windows of its
/// four fronts, the rooms' glass with the cords among them): what the party's view turns into
/// [`palette::COURT_WINDOW`] while the front sees.
#[must_use]
pub fn court_window_at(x: i32, y: i32, z: i32) -> bool {
    let (u, v) = (x - X0, z - Z0);
    let (k, r) = storey(y);
    (1..=5).contains(&k)
        && matches!(r, 2 | 3)
        && court_wall(u, v)
        && front_at(u, v).is_some_and(|(_, t)| court_window(t))
}

/// Whether a block (world coordinates) is inside a room behind the Central Courtyard's windows: the
/// ring's doors on those storeys lead into these rooms (a party that opens one walks in).
#[must_use]
pub fn behind_court_window(x: i32, y: i32, z: i32) -> bool {
    let (k, r) = storey(y);
    window_room(x - X0, z - Z0, k, r).is_some_and(|b| b != CITY_WALL) && (1..=3).contains(&r)
}

/// The rooms behind the Central Courtyard's windows (the windows look as if rooms were
/// behind them): on storeys 1 to 5 of each front, between the front and the ring's room side (six
/// deep, as the rooms with the cords), a room behind each two pairs of windows, seven wide, a wall
/// between two rooms; none where a room with a cord stands. Two rooms in three are lit by their
/// ceiling's panels and hold a desk under the windows and a chair at it; the third is dark and
/// empty. Nobody gets in: they are seen through the windows' dark glass while a front sees.
fn window_room(u: i32, v: i32, k: i32, r: i32) -> Option<u8> {
    if !(1..=5).contains(&k) {
        return None;
    }
    FRONTS.iter().find_map(|f| {
        // The depth from the front's line (1 the row behind the window) and the place along it.
        let (depth, along) = match f.side {
            Side::West => (f.line - u, v),
            Side::East => (u - f.line, v),
            Side::North => (f.line - v, u),
            Side::South => (v - f.line, u),
        };
        if !(1..=6).contains(&depth) {
            return None;
        }
        let t = along - f.from;
        if !(1..=33).contains(&t) {
            return None;
        }
        let first = (t - 2).div_euclid(8) * 8 + 2;
        if k == f.storey {
            // The room with the cord, its walls round it, and the rooms beside it that it takes.
            let (lo, hi) = match f.side {
                Side::West | Side::East => (f.room[1] - f.from, f.room[3] - f.from),
                Side::North | Side::South => (f.room[0] - f.from, f.room[2] - f.from),
            };
            if first <= hi + 1 && first + 6 >= lo - 1 {
                return None;
            }
        }
        if (t - 1).rem_euclid(8) == 0 {
            return Some(CITY_WALL);
        }
        let lit = mix(f.line * 8 + k, first, 43) % 3 != 0;
        Some(match r {
            0 => CITY_FLOOR,
            4 if lit => room(u, v, r),
            4 => CITY_CEILING,
            1 if lit && depth == 2 && (t - first == 3 || t - first == 4) => DESK_N,
            1 if lit && depth == 3 && t - first == 3 => {
                CHAIR_N
                    + palette::facing_offset(match f.side {
                        Side::West => Face::West,
                        Side::East => Face::East,
                        Side::North => Face::North,
                        Side::South => Face::South,
                    })
            }
            _ => AIR,
        })
    })
}

/// The ring's corridor: three wide between its two walls.
const fn ring_corridor(u: i32, v: i32) -> bool {
    within([221, 173, 290, 242], u, v) && !within(RING_IN, u, v)
}

const fn on_border(b: [i32; 4], u: i32, v: i32) -> bool {
    within(b, u, v) && (u == b[0] || u == b[2] || v == b[1] || v == b[3])
}

/// Whether something open (a room, a gate, a stairwell) lies at this column of the ring's room
/// side on storey `k`.
fn behind_ring(k: i32, u: i32, v: i32) -> bool {
    FRONTS
        .iter()
        .any(|f| (f.storey == k && within(f.room, u, v)) || (k == 0 && within(f.gate, u, v)))
        || WELLS[3..]
            .iter()
            .any(|w| within([w.u0 - 1, w.v0 - 1, w.u0 + 6, w.v0 + 6], u, v))
}

/// The Core's insides between the street's height and the courtyard's ceiling; `None` where the
/// Core is solid.
fn core_inside(u: i32, v: i32, y: i32) -> Option<u8> {
    for w in &WELLS[3..] {
        if let Some(b) = well(w, u, v, y) {
            return Some(b);
        }
    }
    let (k, r) = storey(y);
    if in_court(u, v) {
        return Some(court(u, v, y));
    }
    if court_wall(u, v) {
        let Some((f, t)) = front_at(u, v) else {
            return Some(CITY_WALL);
        };
        if k == 0 && within(f.gate, u, v) {
            return Some(match r {
                0 => PAVING,
                1..=3 => AIR,
                _ => CITY_WALL,
            });
        }
        if (1..=5).contains(&k) && matches!(r, 2 | 3) && court_window(t) {
            // The room with the cord looks through glass; every other window is shut.
            let glazed = k == f.storey
                && match f.side {
                    Side::West | Side::East => v >= f.room[1] && v <= f.room[3],
                    Side::North | Side::South => u >= f.room[0] && u <= f.room[2],
                };
            return Some(if glazed { GLASS } else { WINDOW_SHUT });
        }
        return Some(CITY_WALL);
    }
    if k > 5 {
        return None;
    }
    for f in &FRONTS {
        if k == f.storey {
            if within(f.room, u, v) {
                if f.cord == (u, v) && matches!(r, 2 | 3) {
                    return Some(CHAIN);
                }
                return Some(room(u, v, r));
            }
            if f.door.contains(&(u, v)) {
                return Some(match r {
                    0 => CITY_FLOOR,
                    1..=3 => AIR,
                    _ => CITY_WALL,
                });
            }
            if on_border(
                [f.room[0] - 1, f.room[1] - 1, f.room[2] + 1, f.room[3] + 1],
                u,
                v,
            ) {
                return Some(CITY_WALL);
            }
        }
        if k == 0 {
            if within(f.gate, u, v) {
                return Some(match r {
                    0 => CITY_FLOOR,
                    1..=3 => AIR,
                    _ => CITY_CEILING,
                });
            }
            if on_border(
                [f.gate[0] - 1, f.gate[1] - 1, f.gate[2] + 1, f.gate[3] + 1],
                u,
                v,
            ) && !ring_corridor(u, v)
            {
                return Some(CITY_WALL);
            }
        }
    }
    if let Some(b) = window_room(u, v, k, r) {
        return Some(b);
    }
    if ring_corridor(u, v) {
        if k == 2 && r == 1 && v == 173 && (u == 256 || u == 257) {
            return Some(DESK_N);
        }
        return Some(room(u, v, r));
    }
    if on_border(RING_OUT, u, v) {
        if k == 0 && u == 220 && (206..=209).contains(&v) {
            return Some(match r {
                0 => CITY_FLOOR,
                1..=3 => AIR,
                _ => CITY_WALL,
            });
        }
        return Some(CITY_WALL);
    }
    if on_border(RING_IN, u, v) {
        // Doors along the room side (each party sees them shut until it opens them).
        // `face` is the way the wall looks at the corridor: a door is walked through the other
        // way, and the other leaf of its pair is the next column along the wall.
        let along_v = u == RING_IN[0] || u == RING_IN[2];
        let spot = if u == RING_IN[0] || u == RING_IN[2] {
            let back = if u == RING_IN[0] { 1 } else { -1 };
            (locked(v, 2) && v > RING_IN[1] + 8 && v < RING_IN[3] - 8).then_some((
                u + back,
                v,
                if u == RING_IN[0] {
                    Face::West
                } else {
                    Face::East
                },
            ))
        } else {
            let back = if v == RING_IN[1] { 1 } else { -1 };
            (locked(u, 2) && u > RING_IN[0] + 8 && u < RING_IN[2] - 8).then_some((
                u,
                v + back,
                if v == RING_IN[1] {
                    Face::North
                } else {
                    Face::South
                },
            ))
        };
        // A door stands only where a room is behind both its leaves, the rooms behind
        // the courtyard's windows on storeys 1 to 5; the ground storey's wall has none.
        let other_back = |bu: i32, bv: i32| {
            if along_v {
                (bu, bv + pair(v, 2))
            } else {
                (bu + pair(u, 2), bv)
            }
        };
        // Both leaves stand or neither: the same rule for each one's block behind the wall.
        let free = |bu: i32, bv: i32| {
            matches!(window_room(bu, bv, k, 1), Some(AIR))
                && !behind_ring(k, bu, bv)
                && !behind_ring(k, bu - 1, bv)
                && !behind_ring(k, bu + 1, bv)
                && !behind_ring(k, bu, bv - 1)
                && !behind_ring(k, bu, bv + 1)
        };
        if let Some((bu, bv, face)) = spot
            && free(bu, bv)
            && {
                let (ou, ov) = other_back(bu, bv);
                free(ou, ov)
            }
        {
            if r == 0 {
                // The threshold: floor, as the corridor's and the room's.
                return Some(CITY_FLOOR);
            }
            if r == 1 || r == 2 {
                let other = if along_v {
                    (u, v + pair(v, 2))
                } else {
                    (u + pair(u, 2), v)
                };
                let (lower, upper) = palette::double_door(face.opposite(), (u, v), other);
                return Some(if r == 1 { lower } else { upper });
            }
        }
        return Some(CITY_WALL);
    }
    if k == 0 && within(WEST_HALL, u, v) {
        if v == WEST_HALL[1] || v == WEST_HALL[3] {
            return (u > WEST_HALL[0]).then_some(CITY_WALL);
        }
        if r == 1 && v == 206 && (u == 217 || u == 218) {
            return Some(LODESTONE);
        }
        if r == 1 && v == 209 && (u == 190 || u == 191) {
            return Some(DESK_N);
        }
        return Some(room(u, v, r));
    }
    None
}

fn core(u: i32, v: i32, y: i32) -> u8 {
    if y <= GROUND_Y {
        if in_court(u, v) {
            return if in_circle(u, v) { AIR } else { ANDESITE };
        }
        return TOWER_CONCRETE;
    }
    if y <= COURT_CEILING_Y
        && let Some(b) = core_inside(u, v, y)
    {
        return b;
    }
    if y <= floor_y(CORE_STOREYS) {
        return shell(&CORE_MASS, u, v, y);
    }
    for i in 0..CORE_TOWERS.len() {
        if within(CORE_TOWERS[i].b, u, v) {
            return shell(&core_tower_mass(i), u, v, y);
        }
    }
    AIR
}

// ------------------------------------------------------------------ the whole

/// The shaft under the circle: black, closed at the bottom.
fn shaft(u: i32, v: i32, y: i32) -> u8 {
    if y < SHAFT_FLOOR_Y {
        return AIR;
    }
    if in_circle(u, v) {
        return if y == SHAFT_FLOOR_Y { BLACK_WOOL } else { AIR };
    }
    if circle_rim(u, v) { BLACK_WOOL } else { AIR }
}

/// The block of the world at city coordinates. Its doorways are open: a door is not a block of
/// the world but what a party sees there until it opens it ([`door_leaf`]).
fn at(u: i32, v: i32, y: i32) -> u8 {
    let b = shut(u, v, y);
    if palette::iron_door_through(b).is_some() {
        AIR
    } else {
        b
    }
}

/// The city with every door shut, at city coordinates: the city, and the four ducts through the
/// Core's fronts (`build::vents`), which change a few blocks at the street's height.
fn shut(u: i32, v: i32, y: i32) -> u8 {
    if (STREET_Y..=STREET_Y + 2).contains(&y)
        && within(RING_OUT, u, v)
        && let Some(b) = super::vents::city(u + X0, y, v + Z0)
    {
        return b;
    }
    plain(u, v, y)
}

/// The city without its ducts, at a world block: what `build::vents` lays them into.
pub(super) fn without_vents(x: i32, y: i32, z: i32) -> u8 {
    if contains(x, z) {
        plain(x - X0, z - Z0, y)
    } else {
        AIR
    }
}

/// The block at city coordinates, the ducts left out.
fn plain(u: i32, v: i32, y: i32) -> u8 {
    if y > TOP_Y || y < SHAFT_FLOOR_Y {
        return AIR;
    }
    if let Some(b) = skywalk(u, v, y) {
        return b;
    }
    if u == 0 || v == 0 || u == WIDTH - 1 || v == LENGTH - 1 {
        return sky_wall(u, v, y);
    }
    if y < GROUND_Y {
        return shaft(u, v, y);
    }
    if within(TOWERS[ARRIVAL].b, u, v) {
        return a2(u, v, y);
    }
    if within(CORE, u, v) {
        return core(u, v, y);
    }
    for i in 0..TOWERS.len() {
        if within(TOWERS[i].b, u, v) {
            return shell(&tower_mass(i), u, v, y);
        }
    }
    street(u, v, y)
}

/// The palette index at a world block; air outside the city.
#[must_use]
pub fn block(x: i32, y: i32, z: i32) -> u8 {
    if contains(x, z) {
        at(x - X0, z - Z0, y)
    } else {
        AIR
    }
}

/// The highest block a column can hold.
fn column_top(u: i32, v: i32) -> i32 {
    if u == 0 || v == 0 || u == WIDTH - 1 || v == LENGTH - 1 {
        return TOP_Y;
    }
    let walk = skywalk_over(u, v).map_or(0, |s| floor_y(s.storey) + 4);
    let mass = if within(CORE, u, v) {
        CORE_TOWERS
            .iter()
            .find(|t| within(t.b, u, v))
            .map_or(floor_y(CORE_STOREYS), |t| floor_y(t.storeys))
    } else {
        TOWERS.iter().find(|t| within(t.b, u, v)).map_or_else(
            || {
                // A street: its lamps; beside a front its ledge and cornice.
                let (d, top) = nearest_mass(u, v);
                if d == 1 { top } else { STREET_Y + 5 }
            },
            |t| floor_y(t.storeys),
        )
    };
    walk.max(mass)
}

/// The runs `(y1, y2, block)` of a world column, bottom first, air left out.
#[must_use]
pub fn column(x: i32, z: i32) -> Vec<(i32, i32, u8)> {
    if !contains(x, z) {
        return Vec::new();
    }
    let (u, v) = (x - X0, z - Z0);
    let bottom = if in_circle(u, v) || circle_rim(u, v) {
        SHAFT_FLOOR_Y
    } else {
        GROUND_Y
    };
    let top = column_top(u, v);
    /// Adds the run `y1..=y2` of `b`, joined to the run under it when that is the same block.
    fn push(runs: &mut Vec<(i32, i32, u8)>, y1: i32, y2: i32, b: u8) {
        match runs.last_mut() {
            Some(last) if last.2 == b && last.1 == y1 - 1 => last.1 = y2,
            _ => runs.push((y1, y2, b)),
        }
    }
    let mut runs: Vec<(i32, i32, u8)> = Vec::new();
    // A closed tower behind its fronts is concrete: one run, but where the rooms behind its
    // street doors are, within nine blocks of a front on its ground storey.
    if let Some((i, t)) = TOWERS
        .iter()
        .enumerate()
        .find(|(_, t)| within([t.b[0] + 2, t.b[1] + 2, t.b[2] - 2, t.b[3] - 2], u, v))
        && i != ARRIVAL
    {
        let roof = floor_y(t.storeys);
        if within([t.b[0] + 10, t.b[1] + 10, t.b[2] - 10, t.b[3] - 10], u, v) {
            return vec![(GROUND_Y, roof, TOWER_CONCRETE)];
        }
        push(&mut runs, GROUND_Y, STREET_Y - 1, TOWER_CONCRETE);
        for y in STREET_Y..=STREET_Y + 4 {
            let b = at(u, v, y);
            if b != AIR {
                push(&mut runs, y, y, b);
            }
        }
        push(&mut runs, STREET_Y + 5, roof, TOWER_CONCRETE);
        return runs;
    }
    for y in bottom..=top {
        let b = at(u, v, y);
        if b != AIR {
            push(&mut runs, y, y, b);
        }
    }
    runs
}

// ------------------------------------------------------------------ the doors

/// The half of a shut door a party sees at a world block until one of its members opens that
/// door: its palette index. The world itself has the open doorway there.
#[must_use]
pub fn door_leaf(x: i32, y: i32, z: i32) -> Option<u8> {
    if !contains(x, z) {
        return None;
    }
    let b = shut(x - X0, z - Z0, y);
    palette::iron_door_through(b).map(|_| b)
}

/// A door of the city: two leaves side by side, each two blocks high, and a room behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    /// The world blocks of its two leaves' lower halves: the one with the smaller X or Z first.
    pub leaves: [(i32, i32, i32); 2],
    /// The way it is walked through, from the street or the corridor into its room.
    pub through: Face,
    /// The survey's case in the room behind it, if that room holds one: its world
    /// block.
    pub case: Option<(i32, i32, i32)>,
}

impl Door {
    /// Its four blocks as a party sees them shut: world block and palette index.
    #[must_use]
    pub fn blocks(&self) -> [((i32, i32, i32), u8); 4] {
        let half = |(x, y, z): (i32, i32, i32)| ((x, y, z), door_leaf(x, y, z).unwrap_or(AIR));
        let [a, b] = self.leaves;
        [
            half(a),
            half((a.0, a.1 + 1, a.2)),
            half(b),
            half((b.0, b.1 + 1, b.2)),
        ]
    }
}

/// Every door of the city, in a fixed order (by height, then Z, then X): the street doors of the
/// twelve towers and the Core, the doors of the arrival tower's corridors, the ring's doors into
/// the rooms behind the Central Courtyard's windows. Found once, on the lines where a door can
/// stand.
#[must_use]
pub fn doors() -> &'static [Door] {
    static DOORS: std::sync::OnceLock<Vec<Door>> = std::sync::OnceLock::new();
    DOORS.get_or_init(|| {
        let mut lines: Vec<(i32, i32, i32)> = Vec::new();
        let mut border = |b: [i32; 4], y: i32| {
            for u in b[0]..=b[2] {
                lines.push((u, y, b[1]));
                lines.push((u, y, b[3]));
            }
            for v in b[1]..=b[3] {
                lines.push((b[0], y, v));
                lines.push((b[2], y, v));
            }
        };
        for t in &TOWERS {
            border(t.b, STREET_Y + 1);
        }
        border(CORE, STREET_Y + 1);
        for k in [3, 7, 10] {
            border([72, 128, 127, 183], floor_y(k) + 1);
        }
        for k in 1..=5 {
            border(RING_IN, floor_y(k) + 1);
        }
        let mut lower: Vec<(i32, i32, i32)> = lines
            .into_iter()
            .map(|(u, y, v)| world(u, y, v))
            .filter(|&(x, y, z)| door_leaf(x, y, z).is_some())
            .map(|(x, y, z)| (y, z, x))
            .collect();
        lower.sort_unstable();
        lower.dedup();
        let mut out: Vec<Door> = Vec::new();
        let mut used = std::collections::HashSet::new();
        for &(y, z, x) in &lower {
            if used.contains(&(x, y, z)) {
                continue;
            }
            let other = [(x + 1, y, z), (x, y, z + 1)]
                .into_iter()
                .find(|o| lower.binary_search(&(o.1, o.2, o.0)).is_ok() && !used.contains(o));
            let Some(other) = other else {
                continue;
            };
            used.insert((x, y, z));
            used.insert(other);
            let Some(through) = door_leaf(x, y, z).and_then(palette::iron_door_through) else {
                continue;
            };
            // A room's case stands at its back wall, three blocks along from the first leaf: five
            // behind a street door's front, four behind a corridor's wall.
            let (ax, az) = (other.0 - x, other.2 - z);
            let case = [1 + STREET_ROOM_DEPTH, 4]
                .into_iter()
                .map(|d| (x + 3 * ax + d * through.dx(), y, z + 3 * az + d * through.dz()))
                .find(|&(cx, cy, cz)| block(cx, cy, cz) == LODESTONE);
            out.push(Door {
                leaves: [(x, y, z), other],
                through,
                case,
            });
        }
        out
    })
}

/// The door one of whose four blocks is this world block: its number in [`doors`].
#[must_use]
pub fn door_at(x: i32, y: i32, z: i32) -> Option<usize> {
    static AT: std::sync::OnceLock<std::collections::HashMap<(i32, i32, i32), u16>> =
        std::sync::OnceLock::new();
    AT.get_or_init(|| {
        doors()
            .iter()
            .enumerate()
            .flat_map(|(i, d)| {
                let i = u16::try_from(i).unwrap_or(u16::MAX);
                d.leaves
                    .into_iter()
                    .flat_map(move |(x, y, z)| [((x, y, z), i), ((x, y + 1, z), i)])
            })
            .collect()
    })
    .get(&(x, y, z))
    .map(|&i| usize::from(i))
}

/// The door behind which this world block is the survey's case: its number in
/// [`doors`].
#[must_use]
pub fn case_at(x: i32, y: i32, z: i32) -> Option<usize> {
    doors().iter().position(|d| d.case == Some((x, y, z)))
}

// ------------------------------------------------------------------ what the game's code reads

/// A world block from city coordinates.
#[must_use]
pub const fn world(u: i32, y: i32, v: i32) -> (i32, i32, i32) {
    (u + X0, y, v + Z0)
}

/// The border between Level 4 and the city: the first X of the city. West of it a player is in
/// Level 4's skywalk lobby, from it on he is in the city.
pub const BORDER_X: i32 = X0;
/// The skywalk's middle line (world Z) and the Y of its floor block.
pub const SKYWALK_Z: i32 = 60;
pub const SKYWALK_FLOOR_Y: i32 = 72;
/// The last X of the skywalk; the arrival tower begins at the next.
pub const SKYWALK_END_X: i32 = X0 + 59;

/// Whether a player whose feet are in this world block is seen while windows are lit: he is in the
/// city and nothing solid is over his head within six blocks. Glass hides nothing.
#[must_use]
pub fn seen_here(x: i32, y: i32, z: i32) -> bool {
    contains(x, z) && y > STREET_Y && (2..=7).all(|dy| matches!(block(x, y + dy, z), AIR | GLASS))
}

/// Whether a world block is a window that sees: a shut window of storeys 1 to 4 on a front along a
/// street, of storeys 1 to 4 around the arrival courtyard, or of the Central Courtyard.
#[must_use]
pub fn sees(x: i32, y: i32, z: i32) -> bool {
    window_zone(x, y, z).is_some()
}

/// Where the windows of a zone are and where its music stands.
#[derive(Debug, Clone)]
pub struct Zone {
    pub name: String,
    /// The world blocks of its windows (each window is two by two of them).
    pub windows: Vec<(i32, i32, i32)>,
    /// The gramophone's place: the feet's block of a spot before the front's middle.
    pub music: (i32, i32, i32),
}

/// A stretch of a front whose windows light together: (name, side, the wall's line, from, to along
/// it, lowest and highest storey). In the order of [`zones`].
fn stretches() -> Vec<(String, Side, i32, i32, i32, i32, i32)> {
    let mut out = Vec::new();
    let mut fronts = |name: &str, b: [i32; 4]| {
        for side in Side::ALL {
            let (line, from, to) = match side {
                Side::West => (b[0], b[1], b[3]),
                Side::East => (b[2], b[1], b[3]),
                Side::North => (b[1], b[0], b[2]),
                Side::South => (b[3], b[0], b[2]),
            };
            if to - from < 96 {
                out.push((format!("{name} {side:?}"), side, line, from, to, 1, 4));
            } else {
                let mid = from + (to - from + 1) / 2;
                out.push((
                    format!("{name} {side:?} 1"),
                    side,
                    line,
                    from,
                    mid - 1,
                    1,
                    4,
                ));
                out.push((format!("{name} {side:?} 2"), side, line, mid, to, 1, 4));
            }
        }
    };
    for t in &TOWERS {
        fronts(t.name, t.b);
    }
    fronts("Core", CORE);
    // The arrival courtyard's fronts look inwards: the wall west of the courtyard is its west front.
    for (side, line) in [
        (Side::West, 76),
        (Side::East, 123),
        (Side::North, 132),
        (Side::South, 179),
    ] {
        let (from, to) = match side {
            Side::West | Side::East => (133, 178),
            Side::North | Side::South => (77, 122),
        };
        out.push((
            format!("arrival courtyard {side:?}"),
            side,
            line,
            from,
            to,
            1,
            4,
        ));
    }
    for f in &FRONTS {
        out.push((
            format!("Central Courtyard {:?}", f.side),
            f.side,
            f.line,
            f.from,
            f.to,
            1,
            5,
        ));
    }
    out
}

/// How many zones the city has; the last four are the Central Courtyard's fronts in the order of
/// [`FRONTS`], the four before them the arrival courtyard's.
pub const ZONES: usize = 12 * 4 + 8 + 4 + 4;
/// The first of the Central Courtyard's four zones.
pub const CENTRAL_ZONES: usize = ZONES - 4;
/// The first of the arrival courtyard's four zones.
pub const ARRIVAL_ZONES: usize = ZONES - 8;

/// Every zone of windows that see, with its windows.
#[must_use]
pub fn zones() -> Vec<Zone> {
    stretches()
        .into_iter()
        .enumerate()
        .map(|(i, (name, side, line, from, to, k1, k2))| {
            let mut windows = Vec::new();
            for along in from..=to {
                let (u, v) = match side {
                    Side::West | Side::East => (line, along),
                    Side::North | Side::South => (along, line),
                };
                for y in floor_y(k1)..floor_y(k2 + 1) {
                    if at(u, v, y) == WINDOW_SHUT {
                        windows.push(world(u, y, v));
                    }
                }
            }
            // Outer fronts look away from their building; a courtyard's look into it.
            let inward = i >= ARRIVAL_ZONES;
            let out = match (side, inward) {
                (Side::West, false) | (Side::East, true) => (-4, 0),
                (Side::East, false) | (Side::West, true) => (4, 0),
                (Side::North, false) | (Side::South, true) => (0, -4),
                (Side::South, false) | (Side::North, true) => (0, 4),
            };
            let mid = (from + to) / 2;
            let (u, v) = match side {
                Side::West | Side::East => (line + out.0, mid),
                Side::North | Side::South => (mid, line + out.1),
            };
            Zone {
                name,
                windows,
                music: world(u, STREET_Y + 1, v),
            }
        })
        .collect()
}

/// The zone of a window that sees (its place in [`zones`]); `None` for every other block.
#[must_use]
pub fn window_zone(x: i32, y: i32, z: i32) -> Option<usize> {
    if !contains(x, z) || block(x, y, z) != WINDOW_SHUT {
        return None;
    }
    let (u, v) = (x - X0, z - Z0);
    let (k, _) = storey(y);
    stretches()
        .iter()
        .position(|&(_, side, line, from, to, k1, k2)| {
            let (l, along) = match side {
                Side::West | Side::East => (u, v),
                Side::North | Side::South => (v, u),
            };
            l == line && along >= from && along <= to && k >= k1 && k <= k2
        })
}

/// The glass of a front's room with the cord: the room's own two windows (world blocks).
#[must_use]
pub fn front_glass(f: &Front) -> Vec<(i32, i32, i32)> {
    let mut out = Vec::new();
    for along in f.from..=f.to {
        let (u, v) = match f.side {
            Side::West | Side::East => (f.line, along),
            Side::North | Side::South => (along, f.line),
        };
        for y in floor_y(f.storey)..floor_y(f.storey + 1) {
            if at(u, v, y) == GLASS {
                out.push(world(u, y, v));
            }
        }
    }
    out
}

/// The two blocks of a front's cord (world blocks).
#[must_use]
pub const fn front_cord(f: &Front) -> [(i32, i32, i32); 2] {
    let y = floor_y(f.storey);
    [
        world(f.cord.0, y + 2, f.cord.1),
        world(f.cord.0, y + 3, f.cord.1),
    ]
}

/// The six tables: the world block of each table's first half (a desk; its twin is the next block
/// east, or south where the table runs along Z). The things stand on top of them.
pub const TABLES: [(i32, i32, i32); 6] = [
    world(98, floor_y(7) + 1, 123),
    world(67, floor_y(3) + 1, 152),
    world(103, STREET_Y + 1, 159),
    world(190, STREET_Y + 1, 209),
    world(256, floor_y(2) + 1, 173),
    world(261, STREET_Y + 1, 205),
];

/// Where a figure stands: the feet's world block, at the far end of a corridor. Two in the arrival
/// tower (storeys 7 and 3) and three on the ring (storeys 4, 2, 5).
pub const FIGURES: [(i32, i32, i32); 5] = [
    world(74, floor_y(7) + 1, 172),
    world(125, floor_y(3) + 1, 140),
    world(289, floor_y(4) + 1, 241),
    world(222, floor_y(2) + 1, 241),
    world(289, floor_y(5) + 1, 174),
];

/// The three juice stations, all the survey's cases: on the arrival storey, at the arrival tower's
/// ground door, at the end of the west hall (the world block of one case each).
pub const JUICE: [(i32, i32, i32); 3] = [
    world(73, floor_y(10) + 1, 181),
    world(128, STREET_Y + 1, 154),
    world(217, STREET_Y + 1, 206),
];

/// The survey's notice hangs on this wall block of the arrival storey (the camera stands beside the
/// cases).
pub const NOTICE: (i32, i32, i32) = world(72, floor_y(10) + 2, 178);

/// The checkpoints, the feet's world block: the end of the skywalk, the arrival tower's ground
/// door, the end of the west hall, and the four rooms with a cord in the order of [`FRONTS`].
pub const CHECKPOINTS: [(i32, i32, i32); 7] = [
    world(62, floor_y(10) + 1, 156),
    world(133, STREET_Y + 1, 156),
    world(215, STREET_Y + 1, 208),
    world(227, floor_y(2) + 1, 200),
    world(253, floor_y(1) + 1, 236),
    world(284, floor_y(3) + 1, 205),
    world(249, floor_y(5) + 1, 179),
];

/// The music is heard and its windows light for players within this many blocks of a zone's
/// gramophone.
pub const MUSIC_REACH: i32 = 48;

/// Whether a world column is the circle's: in the world a hole, wood for a party until its four
/// fronts are shut (the block at `STREET_Y`, `palette::STRIPPED_BIRCH_WOOD`).
#[must_use]
pub const fn circle(x: i32, z: i32) -> bool {
    contains(x, z) && in_circle(x - X0, z - Z0)
}

// ---------------------------------------------------------------------------------------------
// The things on the tables and the figure, the white screen at the end of the fall:
// `design/level-188.md`, "The things and the figure" and "The end of the fall".

/// The table of [`TABLES`] with the alarm clock, whose ticking the code plays.
pub const CLOCK_TABLE: usize = 0;
/// The table of [`TABLES`] with the gramophone: the one beside the circle, where the code plays
/// the Central Courtyard's music.
pub const GRAMOPHONE_TABLE: usize = 5;

/// Which way each table's front looks, `(dx, dz)`: where a player stands to see its things. The
/// back is a wall (storeys 7, 3 and 2, the west hall) or, in the open, the side away from where the
/// party comes. A table whose front looks along Z runs east; along X, south.
pub const TABLE_FRONTS: [(i32, i32); 6] = [(0, 1), (1, 0), (0, -1), (0, -1), (0, 1), (0, 1)];

/// The first id of the things' displays; each display takes the next.
pub const THING_ID: u32 = 0x4200_0000;

/// The base item of every thing's display; its `item_model` is the thing's model ([`THING_MODELS`]).
pub const THING_BASE: &str = "minecraft:paper";

/// The old photographs in their frames: four of [`THING_MODELS`], each with its own sepia print
/// (`pack/level188-things.cjs`): an empty corridor, an empty room, a stair, a courtyard. Invented
/// places, nobody in them.
pub const PHOTOS: [&str; 4] = [
    "backrooms_demo:photo_corridor",
    "backrooms_demo:photo_room",
    "backrooms_demo:photo_stair",
    "backrooms_demo:photo_courtyard",
];

/// The figure's skin: the pack's dark faceless figure (`pack/watcher-texture.cjs`), the lobby's
/// watcher; a mannequin's profile texture (`profile: {texture: ...}`), wide arms.
pub const FIGURE_SKIN: &str = "backrooms_demo:entity/watcher";

/// Where each figure of [`FIGURES`] looks, a yaw as the game writes it (0 to +Z, 90 to -X): down
/// its corridor towards a player who comes along it; at a corner of the ring, between its two
/// corridors. It stands straight, arms down, its head turned as its body.
pub const FIGURE_YAW: [f32; 5] = [180.0, 0.0, 135.0, -135.0, 45.0];

/// The white screen at the end of the fall: the camera overlay (`equippable.camera_overlay`) of
/// an item worn on the head, the pack's opaque white 64 x 64 picture
/// `assets/backrooms_demo/textures/entity/white_screen.png` (Java only).
pub const WHITE_SCREEN: &str = "backrooms_demo:entity/white_screen";

/// One display of a thing on a table (Level 4's books are such displays too:
/// `build::level4::table_things`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableThing {
    /// Its table, an index of [`TABLES`] (of Level 4's tables for Level 4's).
    pub table: usize,
    /// Its thing, counted over all tables (one display each).
    pub thing: usize,
    /// The display: an item display of [`THING_BASE`].
    pub piece: Piece,
    /// The pack's look of its stack (`item_model`): its thing's model, one of [`THING_MODELS`].
    pub item_model: Option<&'static str>,
}

/// A thing's 3D model of the pack: its item, and the box of what it draws in its own
/// frame (x to its right, y up from its foot, z to its front) in the model's units, a 64th of a
/// metre at its own size. `pack/level188-props.cjs` builds the models and prints these boxes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThingModel {
    pub model: &'static str,
    pub lo: V3,
    pub hi: V3,
}

/// A thing's model is drawn at a quarter of its size: 16 of its units are a quarter of a metre.
pub const THING_SCALE: f64 = 0.25;

const fn thing(model: &'static str, lo: V3, hi: V3) -> ThingModel {
    ThingModel { model, lo, hi }
}

/// Every thing's model: the alarm clock, two books, a notebook, a stack of three books, the four
/// photographs on their stands, a vase, a dead plant in its pot, the gramophone.
pub const THING_MODELS: [ThingModel; 12] = [
    thing(
        "backrooms_demo:alarm_clock",
        (-4.5, 0.004, -3.4),
        (4.5, 12.4, 2.06),
    ),
    thing(
        "backrooms_demo:book_oxblood",
        (-6.5, 0.0, -8.5),
        (6.5, 2.4, 8.5),
    ),
    thing(
        "backrooms_demo:book_teal",
        (-6.2, 0.0, -8.1),
        (6.2, 2.2, 8.1),
    ),
    thing(
        "backrooms_demo:notebook",
        (-6.0, 0.0, -8.3),
        (6.0, 1.2, 8.3),
    ),
    thing(
        "backrooms_demo:book_stack",
        (-7.5, 0.0, -9.75),
        (7.88, 7.6, 9.75),
    ),
    thing(PHOTOS[0], (-6.5, 0.0, -9.315), (6.5, 12.928, 0.761)),
    thing(PHOTOS[1], (-6.5, 0.0, -9.315), (6.5, 12.928, 0.761)),
    thing(PHOTOS[2], (-6.5, 0.0, -9.315), (6.5, 12.928, 0.761)),
    thing(PHOTOS[3], (-6.5, 0.0, -9.315), (6.5, 12.928, 0.761)),
    thing("backrooms_demo:vase", (-4.8, 0.0, -4.8), (4.8, 19.06, 4.8)),
    thing(
        "backrooms_demo:dead_plant",
        (-8.485, 0.0, -8.485),
        (8.485, 32.0, 8.485),
    ),
    thing(
        "backrooms_demo:gramophone",
        (-9.6, 0.0, -9.6),
        (13.0, 30.2, 9.6),
    ),
];

/// The alarm clock's model ([`CLOCK_TABLE`]) and the gramophone's ([`GRAMOPHONE_TABLE`]).
pub const CLOCK_MODEL: &str = "backrooms_demo:alarm_clock";
pub const GRAMOPHONE_MODEL: &str = "backrooms_demo:gramophone";

/// What a thing is: its model (an index of [`THING_MODELS`]) and how large it is drawn against its
/// own size (a photograph or a vase a little smaller or larger than its model).
#[derive(Clone, Copy)]
struct Kind(usize, f64);

const CLOCK: Kind = Kind(0, 1.0);
const BOOK: Kind = Kind(1, 1.0);
const BOOK_TEAL: Kind = Kind(2, 1.0);
const NOTEBOOK: Kind = Kind(3, 1.0);
const STACK: Kind = Kind(4, 1.0);
const GRAMOPHONE: Kind = Kind(11, 1.0);

/// A photograph of [`PHOTOS`], its frame this tall (the model's frame is 13 units, 20 cm).
const fn photo(n: usize, h: f64) -> Kind {
    Kind(5 + n, h / (13.0 / 64.0))
}
/// A vase this tall (the model's is 19 units, 30 cm).
const fn vase(h: f64) -> Kind {
    Kind(9, h / (19.0 / 64.0))
}
/// A dead plant in its pot, its twigs' top this high (the model's 32 units, 50 cm).
const fn dead_plant(h: f64) -> Kind {
    Kind(10, h / 0.5)
}

/// A thing on a table: where on the desk's top, metres along the table (from its first block) and
/// in from its back edge, and how far it is turned from facing the front (degrees, to the left).
struct Placed(usize, f64, f64, f64, Kind);

const PLACED: [Placed; 18] = [
    // Storey 7 of the arrival tower, against the north wall: the clock the code hears.
    Placed(0, 0.42, 0.24, 6.0, photo(0, 0.22)),
    Placed(0, 0.98, 0.55, 12.0, BOOK),
    Placed(0, 1.55, 0.45, -18.0, CLOCK),
    // Storey 3, against the west wall.
    Placed(1, 0.40, 0.24, 9.0, photo(1, 0.21)),
    Placed(1, 0.88, 0.25, -5.0, photo(2, 0.17)),
    Placed(1, 1.55, 0.50, 0.0, vase(0.30)),
    // The arrival courtyard, in the open.
    Placed(2, 0.40, 0.50, 30.0, vase(0.32)),
    Placed(2, 1.00, 0.45, 15.0, dead_plant(0.5)),
    Placed(2, 1.58, 0.55, -24.0, BOOK_TEAL),
    // The west hall, against its south wall.
    Placed(3, 0.45, 0.45, 5.0, STACK),
    Placed(3, 1.02, 0.60, 18.0, NOTEBOOK),
    Placed(3, 1.56, 0.24, -7.0, photo(3, 0.20)),
    // The ring, storey 2, against the north wall.
    Placed(4, 0.45, 0.24, 4.0, photo(2, 0.20)),
    Placed(4, 1.02, 0.40, 40.0, dead_plant(0.45)),
    Placed(4, 1.60, 0.50, 0.0, vase(0.26)),
    // Beside the circle: the gramophone that plays the Central Courtyard's music.
    Placed(5, 0.40, 0.25, 12.0, photo(3, 0.20)),
    Placed(5, 0.82, 0.62, -15.0, BOOK),
    Placed(5, 1.45, 0.50, 20.0, GRAMOPHONE),
];

/// The things on the tables, one display each, in the order of the tables; ids from [`THING_ID`].
/// Each display's origin is its thing's foot on the desk's top (a display's light is the light of
/// the air over the desk); its translation lifts its model's middle (8 units up) over the foot.
#[must_use]
pub fn table_things() -> Vec<TableThing> {
    let mut out = Vec::new();
    for (thing, Placed(table, along, depth, turn, Kind(model, k))) in PLACED.iter().enumerate() {
        let (x, y, z) = TABLES[*table];
        let (fx, fz) = TABLE_FRONTS[*table];
        let (x, y, z) = (f64::from(x), f64::from(y + 1), f64::from(z));
        let foot = match (fx, fz) {
            (0, 1) => (x + along, y, z + depth),
            (0, _) => (x + along, y, z + 1.0 - depth),
            (1, _) => (x + depth, y, z + along),
            _ => (x + 1.0 - depth, y, z + along),
        };
        let facing = f64::from(fx).atan2(f64::from(fz)).to_degrees();
        let q = axis_angle((0.0, 1.0, 0.0), facing + turn);
        let scale = THING_SCALE * k;
        let f = |v: f64| v as f32;
        out.push(TableThing {
            table: *table,
            thing,
            piece: Piece {
                look: Look::Item(THING_BASE),
                origin: foot,
                translation: [0.0, f(scale / 2.0), 0.0],
                scale: [f(scale); 3],
                rotation: q.map(f),
                id: THING_ID + u32::try_from(out.len()).unwrap_or(0),
            },
            item_model: Some(THING_MODELS[*model].model),
        });
    }
    out
}

/// The model of a thing's display, if it is one of [`THING_MODELS`].
#[must_use]
pub fn thing_model(t: &TableThing) -> Option<&'static ThingModel> {
    THING_MODELS.iter().find(|m| Some(m.model) == t.item_model)
}

/// What a display's model draws, as a box in the display's own units before its transformation.
/// A thing's model is centred on the display (its middle, 8 units up, at the display's point) and
/// turned half round about Y as an item display draws it, so its frame's front is the display's
/// +Z: a frame point (x, y, z) is (x, y - 8, z) / 16. Any other item is a block's cube about the
/// display's point, a block from the cube's corner.
#[must_use]
pub fn thing_model_box(t: &TableThing) -> (V3, V3) {
    if let Some(m) = thing_model(t) {
        let d = |v: V3| (v.0 / 16.0, (v.1 - 8.0) / 16.0, v.2 / 16.0);
        return (d(m.lo), d(m.hi));
    }
    match t.piece.look {
        Look::Block(_) => ((0.0, 0.0, 0.0), (1.0, 1.0, 1.0)),
        Look::Item(_) => ((-0.5, -0.5, -0.5), (0.5, 0.5, 0.5)),
    }
}

/// The eight corners of what a display draws, in the world: its origin, its translation, then its
/// rotation of its scaled model (`translation + rotation * (scale * v)`, as the client draws it).
#[must_use]
pub fn thing_corners(t: &TableThing) -> [V3; 8] {
    let (lo, hi) = thing_model_box(t);
    let p = &t.piece;
    let q = p.rotation.map(f64::from);
    let mut out = [(0.0, 0.0, 0.0); 8];
    for (i, c) in out.iter_mut().enumerate() {
        let v = (
            if i & 1 == 0 { lo.0 } else { hi.0 } * f64::from(p.scale[0]),
            if i & 2 == 0 { lo.1 } else { hi.1 } * f64::from(p.scale[1]),
            if i & 4 == 0 { lo.2 } else { hi.2 } * f64::from(p.scale[2]),
        );
        let r = rotate(q, v);
        *c = (
            p.origin.0 + f64::from(p.translation[0]) + r.0,
            p.origin.1 + f64::from(p.translation[1]) + r.1,
            p.origin.2 + f64::from(p.translation[2]) + r.2,
        );
    }
    out
}

//! Level 0's props (new for Backrooms Demo): an office's things the Backrooms swallowed, singly or
//! in one of three arrangements:
//!
//! - **Singles**: one object sunk partly into a wall or into the floor and slightly tilted, as if it
//!   slipped half out of reality: a crafting table half inside a wall, a chair sinking into the
//!   carpet, an anvil stretched oddly, a door stuck in a wall, a sofa, a TV.
//! - **Rows**, from the film: one object and two or three more copies of it on the floor
//!   along a wall, all of one size and one turn, square to the wall.
//!   The first stands clear of the wall; each next one, a step to the right or the left, is deeper
//!   in it, the last [`ROW_SINK`] in. About one lot in six has a row instead of a single, of many
//!   kinds; a hall with a row (the landmark row: four armchairs) has it along its north wall.
//! - **Giants**: one object, or two chairs and a table, at 3 to 4 times their size, in a hall's
//!   middle, with invisible collision (barriers, `places::Room::footprint`).
//! - **Piles**: a heap of 8 to 15 mixed objects (the landmark pile 18, with a barrel on its
//!   edge), in a hall's middle, with collision.
//!
//! **The way** (way (a) of the brief): vanilla displays only. A block display draws a block's own
//! model; an item display draws what a block display does not (a sign, a chest). An object made of
//! a few displays (a sofa, a TV, a desk, a lamp) is a fixed recipe ([`Kind::parts`]). The display's
//! transformation turns, scales and places each part, so nothing needs a new model or a texture.
//!
//! **The rules** (each one tested):
//! - turned to its surface: on a wall its front comes out of that wall, whichever way the wall
//!   faces; on the floor it stands upright, tilted a little;
//! - buried: on a wall part of its depth is inside the wall and never through it; on the floor its
//!   lowest point is inside the floor block; a row's first copy stands clear of its wall and each
//!   next one is deeper in it, never through it;
//! - every point of a single object's box is in the room's air or inside the wall or the floor it
//!   sinks into;
//! - never on the walking path: singles keep to walls and corners away from the story's places
//!   and the rooms; rows run along a hall's wall; giants and piles stand inside their collision;
//! - the same for everyone and after every restart: a pure function of the level's blocks and
//!   one fixed seed;
//! - lit by the level: a display without a brightness of its own takes the light of the block its
//!   entity stands in, the room's air (or a hall's barrier, which lets light through), so lights
//!   out darkens it too;
//! - nothing ticks: each display is made once with its chunk and never touched again.

use crate::build::{Template, outskirts};
use crate::geom::{self, CEILING_Y, FLOOR_Y, Face, Level};
use crate::palette;
use crate::places::{self, Centre, Kind as RoomKind};

/// A single prop at most per lot of this many blocks square.
pub const LOT: i32 = 24;
/// Nothing within this many blocks of a lot's edge, so two props are never close.
const MARGIN: i32 = 3;
/// The share of lots (per cent) that look for a place.
const FILL: u64 = 85;
/// The share of props (per cent) on a wall; the others are on the floor.
const WALL_SHARE: u64 = 62;
/// The share of wall props (per cent) low on the wall, touching the floor.
const LOW_SHARE: u64 = 45;
/// Places tried in a lot before it stays empty.
const TRIES: u64 = 120;
/// The fixed seed of the props.
const SEED: u64 = 0x7a3c_51e9_04b2_d86f;
/// How far a low wall prop goes into the floor: it touches it, with no gap.
const LOW_SINK: f64 = 0.03;
/// The landmark row's copies.
pub const LANDMARK_ROW: usize = 4;
/// A row's copies, from and to: a few, not many.
pub const ROW_COPIES: (usize, usize) = (3, 4);
/// The share of the lots (per cent) that look for a place for a row instead of a single.
pub const ROW_SHARE: u64 = 30;
/// How deep a row's last copy is in its wall: most of a block, never through it.
pub const ROW_SINK: f64 = 0.8;
/// How far a row's first copy stands clear of its wall, so its back is not in the wall's plane.
pub const ROW_CLEAR: f64 = 0.02;
/// The gap between two copies of a row, along the wall.
pub const ROW_GAP: f64 = 1.0 / 6.0;
/// A row's object is at least this deep, so its steps into the wall show.
const ROW_DEPTH: f64 = 0.4;
/// A giant's size, from and to (times its own).
pub const GIANT_SCALE: (f64, f64) = (3.0, 4.0);
/// A decorations' pile's objects, from and to; the landmark pile's.
pub const PILE_OBJECTS: (usize, usize) = (8, 15);
pub const LANDMARK_PILE_OBJECTS: usize = 18;

/// A point or a direction in the world.
pub type V3 = (f64, f64, f64);
/// A unit quaternion (x, y, z, w), as the display's rotations are written.
pub type Quat = [f64; 4];

const X: V3 = (1.0, 0.0, 0.0);
const Y: V3 = (0.0, 1.0, 0.0);
const Z: V3 = (0.0, 0.0, 1.0);
const ONE: V3 = (1.0, 1.0, 1.0);

/// The rotation by `degrees` about a unit axis (right-handed, as the client turns a display).
#[must_use]
pub fn axis_angle(axis: V3, degrees: f64) -> Quat {
    let half = degrees.to_radians() / 2.0;
    let s = half.sin();
    [axis.0 * s, axis.1 * s, axis.2 * s, half.cos()]
}

/// `a` after `b` (the Hamilton product): turning by the result turns by `b`, then by `a`.
#[must_use]
pub fn mul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

const fn cross(a: V3, b: V3) -> V3 {
    (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    )
}

/// A vector turned by a unit quaternion.
#[must_use]
pub fn rotate(q: Quat, v: V3) -> V3 {
    let u = (q[0], q[1], q[2]);
    let c = cross(u, v);
    let t = (2.0 * c.0, 2.0 * c.1, 2.0 * c.2);
    let d = cross(u, t);
    (
        v.0 + q[3] * t.0 + d.0,
        v.1 + q[3] * t.1 + d.1,
        v.2 + q[3] * t.2 + d.2,
    )
}

const fn plus(a: V3, b: V3) -> V3 {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

const fn minus(a: V3, b: V3) -> V3 {
    (a.0 - b.0, a.1 - b.1, a.2 - b.2)
}

const fn scaled(a: V3, k: f64) -> V3 {
    (a.0 * k, a.1 * k, a.2 * k)
}

/// The half sizes along X, Y and Z of a box of `size` turned by `q` about its centre.
#[must_use]
pub fn half_extents(q: Quat, size: V3) -> V3 {
    let (a, b, c) = (
        scaled(rotate(q, X), size.0),
        scaled(rotate(q, Y), size.1),
        scaled(rotate(q, Z), size.2),
    );
    (
        0.5 * (a.0.abs() + b.0.abs() + c.0.abs()),
        0.5 * (a.1.abs() + b.1.abs() + c.1.abs()),
        0.5 * (a.2.abs() + b.2.abs() + c.2.abs()),
    )
}

/// What one display shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A block display of this palette entry: its model fills the unit cube.
    Block(u8),
    /// An item display of this item: its model is centred on the display.
    Item(&'static str),
}

/// One display of an object: its look and its box in the object's own space (its corner and its
/// size; the object's box starts at 0 and its front is its north, -Z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub look: Look,
    pub at: V3,
    pub size: V3,
}

const fn block(b: u8, at: V3, size: V3) -> Part {
    Part {
        look: Look::Block(b),
        at,
        size,
    }
}

const fn item(key: &'static str, at: V3, size: V3) -> Part {
    Part {
        look: Look::Item(key),
        at,
        size,
    }
}

/// Where an object may go as a single prop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fits {
    Both,
    Wall,
    Floor,
}

/// What a prop shows: an office's things, as vanilla blocks and items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Bookshelf,
    /// A chiseled bookshelf with every slot empty: a bare shelf.
    EmptyShelf,
    CraftingTable,
    /// A barrel: a filing box, its lid to the front.
    Barrel,
    Furnace,
    Lectern,
    CartographyTable,
    /// A chair made of a stair, its seat to the front and its back behind.
    Chair,
    /// An oak stair chair.
    WoodChair,
    /// An anvil stretched long, a chipped one tall and thin, a damaged one squashed.
    LongAnvil,
    TallAnvil,
    FlatAnvil,
    Cauldron,
    Composter,
    /// A potted dead bush.
    Pot,
    Lantern,
    /// A sign with no words (an item: a block display draws no sign).
    Sign,
    /// A chest (an item).
    Chest,
    /// Stairs made of wool: two steps of cyan wool.
    WoolStairs,
    /// An oak door, both halves, closed.
    Door,
    Armchair,
    Sofa,
    /// An old wooden TV with a dark screen.
    Tv,
    /// A desk: a top on a barrel of drawers and a leg.
    Desk,
    /// A table: a top on four legs.
    Table,
    /// A dining chair: a seat on four legs, a tall back.
    DiningChair,
    /// A floor lamp: a lantern on a chain.
    FloorLamp,
}

impl Kind {
    /// The singles' kinds, each with its weight out of the total and where it fits.
    const SINGLES: [(Self, u64, Fits); 26] = [
        (Self::Bookshelf, 8, Fits::Both),
        (Self::EmptyShelf, 4, Fits::Both),
        (Self::CraftingTable, 5, Fits::Both),
        (Self::Barrel, 5, Fits::Both),
        (Self::Furnace, 4, Fits::Both),
        (Self::Lectern, 4, Fits::Both),
        (Self::CartographyTable, 3, Fits::Both),
        (Self::Chair, 7, Fits::Both),
        (Self::WoodChair, 4, Fits::Both),
        (Self::LongAnvil, 3, Fits::Both),
        (Self::TallAnvil, 3, Fits::Both),
        (Self::FlatAnvil, 3, Fits::Both),
        (Self::Cauldron, 3, Fits::Both),
        (Self::Composter, 3, Fits::Both),
        (Self::Pot, 3, Fits::Floor),
        (Self::Lantern, 3, Fits::Both),
        (Self::Sign, 4, Fits::Floor),
        (Self::Chest, 4, Fits::Floor),
        (Self::WoolStairs, 4, Fits::Both),
        (Self::Door, 9, Fits::Wall),
        (Self::Armchair, 5, Fits::Both),
        (Self::Sofa, 3, Fits::Wall),
        (Self::Tv, 4, Fits::Both),
        (Self::Desk, 2, Fits::Wall),
        (Self::Table, 4, Fits::Floor),
        (Self::FloorLamp, 7, Fits::Floor),
    ];

    /// Every kind, singles first.
    pub const ALL: [Self; 27] = [
        Self::Bookshelf,
        Self::EmptyShelf,
        Self::CraftingTable,
        Self::Barrel,
        Self::Furnace,
        Self::Lectern,
        Self::CartographyTable,
        Self::Chair,
        Self::WoodChair,
        Self::LongAnvil,
        Self::TallAnvil,
        Self::FlatAnvil,
        Self::Cauldron,
        Self::Composter,
        Self::Pot,
        Self::Lantern,
        Self::Sign,
        Self::Chest,
        Self::WoolStairs,
        Self::Door,
        Self::Armchair,
        Self::Sofa,
        Self::Tv,
        Self::Desk,
        Self::Table,
        Self::FloorLamp,
        Self::DiningChair,
    ];

    /// The object's parts, in its own space (its front to the north, -Z).
    #[must_use]
    pub fn parts(self) -> Vec<Part> {
        use palette::*;
        let unit = |b: u8| vec![block(b, (0.0, 0.0, 0.0), ONE)];
        match self {
            Self::Bookshelf => unit(BOOKSHELF),
            Self::EmptyShelf => unit(CHISELED_BOOKSHELF),
            Self::CraftingTable => unit(CRAFTING_TABLE),
            Self::Barrel => unit(BARREL),
            Self::Furnace => unit(FURNACE),
            Self::Lectern => unit(LECTERN),
            Self::CartographyTable => unit(CARTOGRAPHY_TABLE),
            // A stair's front is its low side, so the chair is a stair facing south.
            Self::Chair => unit(CHAIR_N + facing_offset(Face::South)),
            Self::WoodChair => unit(OAK_STAIRS_S),
            Self::LongAnvil => vec![block(ANVIL, (0.0, 0.0, 0.0), (1.0, 1.0, 1.7))],
            Self::TallAnvil => vec![block(CHIPPED_ANVIL, (0.0, 0.0, 0.0), (0.65, 1.6, 1.0))],
            Self::FlatAnvil => vec![block(DAMAGED_ANVIL, (0.0, 0.0, 0.0), (1.5, 0.55, 1.3))],
            Self::Cauldron => unit(CAULDRON),
            Self::Composter => unit(COMPOSTER),
            Self::Pot => unit(POTTED_DEAD_BUSH),
            Self::Lantern => unit(LANTERN),
            Self::Sign => vec![item(
                "minecraft:oak_sign",
                (0.0, 0.0, 0.0),
                (0.9, 0.9, 0.08),
            )],
            Self::Chest => vec![item("minecraft:chest", (0.0, 0.0, 0.0), ONE)],
            Self::WoolStairs => vec![
                block(CYAN_WOOL, (0.0, 0.0, 0.0), (1.0, 0.5, 1.0)),
                block(CYAN_WOOL, (0.0, 0.5, 0.5), (1.0, 0.5, 0.5)),
            ],
            Self::Door => vec![
                block(OAK_DOOR_LOWER, (0.0, 0.0, 0.0), ONE),
                block(OAK_DOOR_UPPER, (0.0, 1.0, 0.0), ONE),
            ],
            Self::Armchair => vec![
                block(BROWN_WOOL, (0.2, 0.0, 0.0), (0.8, 0.45, 1.0)),
                block(BROWN_WOOL, (0.2, 0.45, 0.72), (0.8, 0.55, 0.28)),
                block(BROWN_WOOL, (0.0, 0.0, 0.0), (0.2, 0.7, 1.0)),
                block(BROWN_WOOL, (1.0, 0.0, 0.0), (0.2, 0.7, 1.0)),
            ],
            Self::Sofa => vec![
                block(LIGHT_GRAY_WOOL, (0.25, 0.0, 0.0), (1.9, 0.45, 1.0)),
                block(LIGHT_GRAY_WOOL, (0.25, 0.45, 0.7), (1.9, 0.55, 0.3)),
                block(LIGHT_GRAY_WOOL, (0.0, 0.0, 0.0), (0.25, 0.7, 1.0)),
                block(LIGHT_GRAY_WOOL, (2.15, 0.0, 0.0), (0.25, 0.7, 1.0)),
            ],
            Self::Tv => vec![
                block(DARK_OAK_PLANKS, (0.0, 0.0, 0.05), (1.0, 0.8, 0.65)),
                block(TINTED_GLASS, (0.12, 0.15, 0.0), (0.76, 0.52, 0.06)),
            ],
            Self::Desk => vec![
                // A slab draws the lower half of its box: 0.2 high draws a top 0.1 thick.
                block(SPRUCE_SLAB, (0.0, 0.75, 0.0), (1.8, 0.2, 0.9)),
                block(BARREL, (0.05, 0.0, 0.05), (0.6, 0.75, 0.8)),
                block(SPRUCE_FENCE, (1.2, 0.0, 0.05), (0.6, 0.75, 0.8)),
            ],
            Self::Table => vec![
                block(SPRUCE_SLAB, (0.0, 0.7, 0.0), (1.6, 0.2, 1.0)),
                block(SPRUCE_FENCE, (0.0, 0.0, 0.0), (0.4, 0.7, 0.4)),
                block(SPRUCE_FENCE, (1.2, 0.0, 0.0), (0.4, 0.7, 0.4)),
                block(SPRUCE_FENCE, (0.0, 0.0, 0.6), (0.4, 0.7, 0.4)),
                block(SPRUCE_FENCE, (1.2, 0.0, 0.6), (0.4, 0.7, 0.4)),
            ],
            Self::DiningChair => vec![
                block(DARK_OAK_SLAB, (0.0, 0.45, 0.0), (0.8, 0.2, 0.8)),
                block(DARK_OAK_FENCE, (0.0, 0.0, 0.0), (0.3, 0.45, 0.3)),
                block(DARK_OAK_FENCE, (0.5, 0.0, 0.0), (0.3, 0.45, 0.3)),
                block(DARK_OAK_FENCE, (0.0, 0.0, 0.5), (0.3, 0.45, 0.3)),
                block(DARK_OAK_FENCE, (0.5, 0.0, 0.5), (0.3, 0.45, 0.3)),
                block(DARK_OAK_PLANKS, (0.05, 0.55, 0.68), (0.7, 1.05, 0.1)),
            ],
            Self::FloorLamp => vec![
                block(CHAIN, (0.0, 0.0, 0.0), (0.6, 1.4, 0.6)),
                block(LANTERN, (0.0, 1.3, 0.0), (0.6, 0.6, 0.6)),
            ],
        }
    }

    /// The object's box: the corner of every part's box furthest from 0.
    #[must_use]
    pub fn size(self) -> V3 {
        self.parts().iter().fold((0.0, 0.0, 0.0), |s, p| {
            let end = plus(p.at, p.size);
            (s.0.max(end.0), s.1.max(end.1), s.2.max(end.2))
        })
    }

    fn pick(roll: u64, on_wall: bool) -> Self {
        let fits = |f: Fits| f == Fits::Both || (f == Fits::Wall) == on_wall;
        let total: u64 = Self::SINGLES
            .iter()
            .filter(|s| fits(s.2))
            .map(|s| s.1)
            .sum();
        let mut left = roll % total;
        for (kind, weight, f) in Self::SINGLES {
            if !fits(f) {
                continue;
            }
            if left < weight {
                return kind;
            }
            left -= weight;
        }
        Self::Bookshelf
    }
}

/// Where a prop sinks in, or how it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Into a wall; `out` is the side it comes out of (the room's side), `low` that it rests on the
    /// floor (else it hangs higher in the wall).
    Wall {
        out: Face,
        low: bool,
    },
    Floor,
    /// One copy of a row coming out of a wall towards `out`; `index` 0 stands clear of the wall,
    /// each next one deeper in it.
    Row {
        index: u8,
        out: Face,
        landmark: bool,
    },
    /// A giant in a hall's middle.
    Giant,
    /// One object of a pile; `landmark` for the landmark pile.
    Pile {
        landmark: bool,
    },
}

/// One prop: an object, where it stands and how it is turned and sized.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prop {
    pub kind: Kind,
    pub surface: Surface,
    /// Where its displays stand: the middle of the air block of the room the prop comes out into
    /// (a hall's barrier block for a giant or a pile), whose light they take.
    pub origin: V3,
    /// The middle of the object's box in the world.
    pub centre: V3,
    /// The object's turn about its centre.
    pub rotation: Quat,
    /// Its size, times its own.
    pub scale: f64,
}

/// One display of a prop, as the game makes it: its look, where its entity stands and its
/// transformation (translation, scale, left rotation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub look: Look,
    pub origin: V3,
    pub translation: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 4],
    /// A number of its own, the same every time: a reload finds an older copy by it.
    pub id: u32,
}

#[allow(clippy::cast_possible_truncation)]
const fn f(v: f64) -> f32 {
    v as f32
}

impl Prop {
    /// The object's box size in the world (before its turn).
    #[must_use]
    pub fn size(&self) -> V3 {
        scaled(self.kind.size(), self.scale)
    }

    /// A point of the object's box (0 to 1 on each axis) in the world.
    #[must_use]
    pub fn point(&self, (u, v, w): V3) -> V3 {
        let s = self.size();
        let r = rotate(
            self.rotation,
            ((u - 0.5) * s.0, (v - 0.5) * s.1, (w - 0.5) * s.2),
        );
        plus(self.centre, r)
    }

    /// The box's eight corners in the world.
    #[must_use]
    pub fn corners(&self) -> [V3; 8] {
        let c = |i: u8| f64::from(i);
        std::array::from_fn(|i| {
            let i = u8::try_from(i).unwrap_or(0);
            self.point((c(i & 1), c((i >> 1) & 1), c((i >> 2) & 1)))
        })
    }

    /// The lowest and the highest Y of the box.
    #[must_use]
    pub fn y_range(&self) -> (f64, f64) {
        let e = half_extents(self.rotation, self.size());
        (self.centre.1 - e.1, self.centre.1 + e.1)
    }

    /// The direction the object's front (its north) looks.
    #[must_use]
    pub fn front(&self) -> V3 {
        rotate(self.rotation, (0.0, 0.0, -1.0))
    }

    /// The direction the object's top looks.
    #[must_use]
    pub fn up(&self) -> V3 {
        rotate(self.rotation, Y)
    }

    /// The point of the object's own space `r` (its box from 0 to its size) in the world.
    fn world(&self, r: V3) -> V3 {
        let half = scaled(self.kind.size(), 0.5);
        plus(
            self.centre,
            rotate(self.rotation, scaled(minus(r, half), self.scale)),
        )
    }

    /// The displays of the prop, `index` its place in [`all`]. A block display's model fills the
    /// unit cube from its corner, an item display's is centred: the client draws the model's point
    /// `v` at `origin + translation + rotation(scale * v)`.
    #[must_use]
    pub fn pieces(&self, index: usize) -> Vec<Piece> {
        let q = self.rotation;
        self.kind
            .parts()
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let corner = match part.look {
                    Look::Block(_) => part.at,
                    Look::Item(_) => plus(part.at, scaled(part.size, 0.5)),
                };
                let t = minus(self.world(corner), self.origin);
                let s = scaled(part.size, self.scale);
                Piece {
                    look: part.look,
                    origin: self.origin,
                    translation: [f(t.0), f(t.1), f(t.2)],
                    scale: [f(s.0), f(s.1), f(s.2)],
                    rotation: [f(q[0]), f(q[1]), f(q[2]), f(q[3])],
                    id: u32::try_from((index * 8 + i) & 0x7fff_ffff).unwrap_or(0),
                }
            })
            .collect()
    }
}

/// `SplitMix64`'s finaliser.
const fn mix(mut v: u64) -> u64 {
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^ (v >> 31)
}

/// The numbers of one lot and one try, drawn in turn.
struct Draw(u64);

impl Draw {
    #[allow(clippy::cast_sign_loss)]
    const fn new(lot_x: i32, lot_z: i32, attempt: u64) -> Self {
        Self(mix(SEED
            ^ ((lot_x as u32 as u64) << 32)
            ^ (lot_z as u32 as u64)
            ^ attempt.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
    }

    const fn next(&mut self) -> u64 {
        self.0 = mix(self.0.wrapping_add(0x9e37_79b9_7f4a_7c15));
        self.0
    }

    /// A number from `lo` to `hi`.
    #[allow(clippy::cast_precision_loss)]
    fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next() % 10_001) as f64 / 10_000.0 * (hi - lo)
    }

    /// Plus or minus one.
    const fn sign(&mut self) -> f64 {
        if self.next() & 1 == 0 { 1.0 } else { -1.0 }
    }
}

/// The block of Level 0 at a world position: the core's built grid, else the outskirts'.
#[must_use]
pub fn level0_block(t: &Template, x: i32, y: i32, z: i32) -> u8 {
    let g = t.level(Level::L0);
    if outskirts::in_core(x, z) {
        g.get(x - g.origin_x, y, z - g.origin_z)
    } else {
        outskirts::block(x, y, z)
    }
}

/// A column that is wall from the floor to the ceiling.
fn wall_column(t: &Template, x: i32, z: i32) -> bool {
    (FLOOR_Y + 1..CEILING_Y).all(|y| level0_block(t, x, y, z) == outskirts::WALL)
}

/// A column of a room: the level's floor, and air up to the ceiling.
fn room_column(t: &Template, x: i32, z: i32) -> bool {
    level0_block(t, x, FLOOR_Y, z) == outskirts::FLOOR
        && (FLOOR_Y + 1..CEILING_Y).all(|y| level0_block(t, x, y, z) == palette::AIR)
}

/// Whether a column keeps its distance from the story's places: the events, the spawn's chamber,
/// the hole and its use area, the core's doorways into the outskirts and every room of
/// `places` (singles never stand in a hall, the dead man's room or a red zone).
#[must_use]
pub fn clear_of_the_story(x: i32, z: i32) -> bool {
    let near_box = |x1: i32, z1: i32, x2: i32, z2: i32, r: i32| {
        x >= x1 - r && x <= x2 + r && z >= z1 - r && z <= z2 + r
    };
    if places::Event::ALL.iter().any(|e| {
        let (ex, _, ez) = e.spot();
        near_box(ex, ez, ex, ez, 8)
    }) {
        return false;
    }
    let (x1, z1, x2, z2) = geom::level0_spawn_chamber();
    if near_box(x1, z1, x2, z2, 4) {
        return false;
    }
    let [mx1, mz1, mx2, mz2] = places::Hole::MASS;
    if near_box(mx1 - 9, mz1 - 1, mx2, mz2 + 2, 2) {
        return false;
    }
    // Nothing stands in the Blackout Zone's water.
    let [bx1, bz1, bx2, bz2] = crate::blackout::ZONE;
    if near_box(bx1, bz1, bx2, bz2, 2) {
        return false;
    }
    if places::rooms().any(|r| {
        let b = r.bounds;
        near_box(b[0], b[1], b[2], b[3], 2)
    }) {
        return false;
    }
    // Nothing stands at a vent, by its thick wall or in the room with no door.
    let vents = crate::build::vents::L0_PIER;
    let block = crate::build::vents::L0_BLOCK;
    if near_box(vents[0], vents[1], vents[2], vents[3], 2)
        || near_box(block[0], block[1], block[2], block[3], 2)
    {
        return false;
    }
    !outskirts::CORE_DOORS
        .iter()
        .any(|&(along_z, line, from, to)| {
            if along_z {
                near_box(line, from, line, to, 4)
            } else {
                near_box(from, line, to, line, 4)
            }
        })
}

/// The turn that takes the object's north to `out`.
fn facing(out: Face) -> f64 {
    let (nx, nz) = (f64::from(out.dx()), f64::from(out.dz()));
    // Turning by `yaw` about Y takes the model's north (0, 0, -1) to (-sin, 0, -cos).
    (-nx).atan2(-nz).to_degrees()
}

/// The turn of a wall prop coming out of a wall towards `out`: the model's north face to `out`,
/// then a small yaw, a tilt towards or away from the wall and a tilt along it.
fn wall_turn(out: Face, d: &mut Draw) -> Quat {
    let yaw = facing(out) + d.sign() * d.between(4.0, 12.0);
    let pitch = d.sign() * d.between(3.0, 10.0);
    let roll = d.sign() * d.between(5.0, 16.0);
    mul(
        axis_angle(Y, yaw),
        mul(axis_angle(X, pitch), axis_angle(Z, roll)),
    )
}

/// The turn of a floor prop: any yaw, tilted a little both ways.
fn floor_turn(d: &mut Draw) -> Quat {
    let yaw = d.between(0.0, 360.0);
    let pitch = d.sign() * d.between(5.0, 14.0);
    let roll = d.sign() * d.between(3.0, 12.0);
    mul(
        axis_angle(Y, yaw),
        mul(axis_angle(X, pitch), axis_angle(Z, roll)),
    )
}

/// A prop coming out of the wall behind the room column `(x, z)` towards `out`, if it fits there.
fn wall_prop(
    t: &Template,
    kind: Kind,
    (x, z): (i32, i32),
    out: Face,
    d: &mut Draw,
) -> Option<Prop> {
    let (nx, nz) = (out.dx(), out.dz());
    if !room_column(t, x, z) || !wall_column(t, x - nx, z - nz) {
        return None;
    }
    let size = kind.size();
    let low = d.next() % 100 < LOW_SHARE || size.1 > 1.25;
    let rotation = wall_turn(out, d);
    let e = half_extents(rotation, size);
    let along_x = nx != 0;
    let (e_n, sign) = (if along_x { e.0 } else { e.2 }, f64::from(nx + nz));
    let (a_n, a_lat) = if along_x { (x, z) } else { (z, x) };
    // The wall's face: the room column's side towards the wall.
    let face = f64::from(a_n) + if sign > 0.0 { 0.0 } else { 1.0 };
    // How deep it goes: a share of its own depth, at most most of the wall's one block.
    let depth = (2.0 * e_n * d.between(0.30, 0.55)).clamp(0.3, 0.8);
    let c_n = face + sign * (e_n - depth);
    let c_lat = f64::from(a_lat) + 0.5 + d.sign() * d.between(0.0, 0.15);
    let top = f64::from(FLOOR_Y + 1);
    let c_y = if low {
        top - LOW_SINK + e.1
    } else {
        d.between(top + 1.2 + e.1, f64::from(CEILING_Y) - 0.45 - e.1)
    };
    let centre = if along_x {
        (c_n, c_y, c_lat)
    } else {
        (c_lat, c_y, c_n)
    };
    let level = c_y
        .floor()
        .clamp(f64::from(FLOOR_Y + 1), f64::from(CEILING_Y - 1));
    let prop = Prop {
        kind,
        surface: Surface::Wall { out, low },
        origin: (f64::from(x) + 0.5, level + 0.5, f64::from(z) + 0.5),
        centre,
        rotation,
        scale: 1.0,
    };
    wall_fits(t, &prop).then_some(prop)
}

#[allow(clippy::cast_possible_truncation)]
const fn block_floor(v: f64) -> i32 {
    v.floor() as i32
}

fn min_max(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

/// A wall prop's rules: part of its depth inside the wall and none through it, low ones touching
/// the floor and high ones well above it, below the ceiling, in the middle of a stretch of wall
/// from the floor to the ceiling that goes on one column past each side of it, with a room three
/// columns deep in front of it, away from the story's places.
fn wall_fits(t: &Template, p: &Prop) -> bool {
    let Surface::Wall { out, low } = p.surface else {
        return false;
    };
    let (nx, nz) = (out.dx(), out.dz());
    let along_x = nx != 0;
    let step = nx + nz;
    let (ox, oz) = (block_floor(p.origin.0), block_floor(p.origin.2));
    let a_n = if along_x { ox } else { oz };
    let face = f64::from(a_n) + if step > 0 { 0.0 } else { 1.0 };
    let corners = p.corners();
    let (s_min, s_max) = min_max(
        corners
            .iter()
            .map(|c| (if along_x { c.0 } else { c.2 } - face) * f64::from(step)),
    );
    if !(0.25..=0.85).contains(&-s_min) || !(0.25..=2.6).contains(&s_max) {
        return false;
    }
    let (y0, y1) = p.y_range();
    let top = f64::from(FLOOR_Y + 1);
    let height_ok = if low {
        (top - 0.05..=top).contains(&y0)
    } else {
        y0 >= top + 1.2
    };
    if !height_ok || y1 > f64::from(CEILING_Y) - 0.4 {
        return false;
    }
    let (l0, l1) = min_max(corners.iter().map(|c| if along_x { c.2 } else { c.0 }));
    let col = |n: i32, l: i32| if along_x { (n, l) } else { (l, n) };
    let deep = 2 + block_floor(s_max.ceil());
    (block_floor(l0) - 1..=block_floor(l1) + 1).all(|l| {
        let (wx, wz) = col(a_n - step, l);
        wall_column(t, wx, wz)
            && (0..=deep).all(|k| {
                let (rx, rz) = col(a_n + k * step, l);
                room_column(t, rx, rz) && clear_of_the_story(rx, rz)
            })
    })
}

/// A prop sinking into the floor in a room's corner at `(x, z)`, if one of its corners fits.
fn floor_prop(t: &Template, kind: Kind, (x, z): (i32, i32), d: &mut Draw) -> Option<Prop> {
    const CORNERS: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    let first = usize::try_from(d.next() % 4).unwrap_or(0);
    let size = kind.size();
    for k in 0..4 {
        let (sx, sz) = CORNERS[(first + k) % 4];
        let corner = wall_column(t, x + sx, z)
            && wall_column(t, x, z + sz)
            && wall_column(t, x + sx, z + sz);
        // The room goes on at least five columns each way from the corner.
        let room = (0..5).all(|i| {
            (0..5).all(|j| {
                let (rx, rz) = (x - sx * i, z - sz * j);
                room_column(t, rx, rz) && clear_of_the_story(rx, rz)
            })
        });
        if !corner || !room {
            continue;
        }
        let rotation = floor_turn(d);
        let e = half_extents(rotation, size);
        let face_x = f64::from(x) + if sx > 0 { 1.0 } else { 0.0 };
        let face_z = f64::from(z) + if sz > 0 { 1.0 } else { 0.0 };
        let cx = face_x - f64::from(sx) * (d.between(0.05, 0.25) + e.0);
        let cz = face_z - f64::from(sz) * (d.between(0.05, 0.25) + e.2);
        let sink = d.between(0.18, 0.42).min(0.8 * e.1);
        let cy = f64::from(FLOOR_Y + 1) - sink + e.1;
        let prop = Prop {
            kind,
            surface: Surface::Floor,
            origin: (
                cx.floor() + 0.5,
                f64::from(FLOOR_Y + 1) + 0.5,
                cz.floor() + 0.5,
            ),
            centre: (cx, cy, cz),
            rotation,
            scale: 1.0,
        };
        if floor_fits(t, &prop) {
            return Some(prop);
        }
    }
    None
}

/// A floor prop's rules: its lowest point inside the floor block (sunk, never floating, never
/// under the floor), and every column under it a room's, away from the story's places.
fn floor_fits(t: &Template, p: &Prop) -> bool {
    let (y0, y1) = p.y_range();
    let top = f64::from(FLOOR_Y + 1);
    if !(top - 0.5..=top - 0.05).contains(&y0) || y1 > top + 2.6 {
        return false;
    }
    let e = half_extents(p.rotation, p.size());
    let (x0, x1) = (block_floor(p.centre.0 - e.0), block_floor(p.centre.0 + e.0));
    let (z0, z1) = (block_floor(p.centre.2 - e.2), block_floor(p.centre.2 + e.2));
    (x0..=x1).all(|x| (z0..=z1).all(|z| room_column(t, x, z) && clear_of_the_story(x, z)))
}

/// The single props of Level 0, lot by lot (X, then Z).
fn singles(t: &Template) -> Vec<Prop> {
    const SPAN: u64 = (LOT - 2 * MARGIN) as u64;
    const FACES: [Face; 4] = [Face::North, Face::South, Face::East, Face::West];
    let [x1, z1, x2, z2] = Level::L0.area();
    let at = |lot: i32, roll: u64| lot * LOT + MARGIN + i32::try_from(roll % SPAN).unwrap_or(0);
    let mut out = Vec::new();
    for lot_x in x1.div_euclid(LOT)..=x2.div_euclid(LOT) {
        for lot_z in z1.div_euclid(LOT)..=z2.div_euclid(LOT) {
            let mut d = Draw::new(lot_x, lot_z, 0);
            if d.next() % 100 >= FILL {
                continue;
            }
            if let Some(r) = lot_row(t, lot_x, lot_z) {
                out.extend(r);
                continue;
            }
            let on_wall = d.next() % 100 < WALL_SHARE;
            let kind = Kind::pick(d.next(), on_wall);
            for attempt in 1..=TRIES {
                let mut d = Draw::new(lot_x, lot_z, attempt);
                let (x, z) = (at(lot_x, d.next()), at(lot_z, d.next()));
                if !Level::L0.contains(x, z) {
                    continue;
                }
                let found = if on_wall {
                    let first = usize::try_from(d.next() % 4).unwrap_or(0);
                    (0..4).find_map(|k| wall_prop(t, kind, (x, z), FACES[(first + k) % 4], &mut d))
                } else {
                    floor_prop(t, kind, (x, z), &mut d)
                };
                if let Some(p) = found {
                    out.push(p);
                    break;
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- rows

/// The draws of a lot's row: apart from the single's, so a lot without a row keeps its single.
const ROW_DRAW: u64 = 0x5000;

/// The lot's row, if it has one: [`ROW_SHARE`] of the lots look for a place along one of their
/// walls (any of the four, either way along it), every copy inside the lot; one that finds none
/// keeps its single.
fn lot_row(t: &Template, lot_x: i32, lot_z: i32) -> Option<Vec<Prop>> {
    const SPAN: u64 = (LOT - 2 * MARGIN) as u64;
    const FACES: [Face; 4] = [Face::North, Face::South, Face::East, Face::West];
    let mut d = Draw::new(lot_x, lot_z, ROW_DRAW);
    if d.next() % 100 >= ROW_SHARE {
        return None;
    }
    let kind = row_kind(d.next());
    let (lo, hi) = ROW_COPIES;
    let copies = lo + usize::try_from(d.next() % u64::try_from(hi - lo + 1).unwrap_or(1)).unwrap_or(0);
    let along = if d.next() & 1 == 0 { 1 } else { -1 };
    let at = |lot: i32, roll: u64| lot * LOT + MARGIN + i32::try_from(roll % SPAN).unwrap_or(0);
    let inside = |p: &Prop| {
        p.corners().iter().all(|c| {
            (f64::from(lot_x * LOT + 1)..=f64::from(lot_x * LOT + LOT - 1)).contains(&c.0)
                && (f64::from(lot_z * LOT + 1)..=f64::from(lot_z * LOT + LOT - 1)).contains(&c.2)
        })
    };
    for attempt in 1..=TRIES {
        let mut d = Draw::new(lot_x, lot_z, ROW_DRAW + attempt);
        let (x, z) = (at(lot_x, d.next()), at(lot_z, d.next()));
        if !Level::L0.contains(x, z) {
            continue;
        }
        let first = usize::try_from(d.next() % 4).unwrap_or(0);
        let found = (0..4).find_map(|k| {
            row(t, kind, (x, z), FACES[(first + k) % 4], along, (copies, false, false))
                .filter(|r| r.iter().all(inside))
        });
        if found.is_some() {
            return found;
        }
    }
    None
}

/// A hall's row along its north wall, coming out of it to the south: the first place from its
/// west end where it fits, either way along the wall.
fn hall_row(t: &Template, room: &places::Room, kind: Kind, copies: usize, landmark: bool) -> Vec<Prop> {
    let b = room.bounds;
    (b[0] + 3..=b[2] - 3)
        .flat_map(|x| [1, -1].map(|along| (x, along)))
        .find_map(|(x, along)| {
            row(t, kind, (x, b[1] + 1), Face::South, along, (copies, landmark, true))
        })
        .unwrap_or_default()
}

/// A row coming out of the wall behind the room column `(x, z)` towards `out`: `copies` of
/// `kind`, one size and one turn (square to the wall, upright, on the floor), side by side along
/// the wall from `(x, z)` in the direction `along` (1 or -1 on the wall's other axis), the first
/// [`ROW_CLEAR`] clear of the wall and each next one a fixed step deeper in it, the last
/// [`ROW_SINK`] in (less for a thin object); a thing deeper than wide is turned to lie along the
/// wall. `None` when it does not fit there. A lot's row keeps
/// away from the story's places; a hall's (`in_hall`) stands in its hall.
fn row(
    t: &Template,
    kind: Kind,
    (x, z): (i32, i32),
    out: Face,
    along: i32,
    (copies, landmark, in_hall): (usize, bool, bool),
) -> Option<Vec<Prop>> {
    let (nx, nz) = (out.dx(), out.dz());
    if copies < 2 || !room_column(t, x, z) || !wall_column(t, x - nx, z - nz) {
        return None;
    }
    let along_x = nx != 0;
    let sign = f64::from(nx + nz);
    let (a_n, a_lat) = if along_x { (x, z) } else { (z, x) };
    let face = f64::from(a_n) + if sign > 0.0 { 0.0 } else { 1.0 };
    // The shorter of its sides goes into the wall, so most of the last copy sinks: a long anvil
    // lies along the wall. Every copy is turned the same way.
    let size = kind.size();
    let turn = if size.2 > size.0 + 0.05 { 90.0 } else { 0.0 };
    let rotation = axis_angle(Y, facing(out) + turn);
    let e = half_extents(rotation, size);
    let (e_n, e_lat) = if along_x { (e.0, e.2) } else { (e.2, e.0) };
    if 2.0 * e_n < ROW_DEPTH {
        return None;
    }
    let sink = ROW_SINK.min(0.85 * 2.0 * e_n);
    let last = f64::from(u8::try_from(copies - 1).unwrap_or(1));
    let pitch = 2.0 * e_lat + ROW_GAP;
    let top = f64::from(FLOOR_Y + 1);
    let c_y = top - LOW_SINK + e.1;
    let mut out_props = Vec::with_capacity(copies);
    for k in 0..u8::try_from(copies).unwrap_or(0) {
        let depth = if k == 0 {
            -ROW_CLEAR
        } else {
            sink * f64::from(k) / last
        };
        let c_n = face + sign * (e_n - depth);
        let c_lat = f64::from(a_lat) + 0.5 + f64::from(along) * pitch * f64::from(k);
        let centre = if along_x {
            (c_n, c_y, c_lat)
        } else {
            (c_lat, c_y, c_n)
        };
        let lat = c_lat.floor() + 0.5;
        let (ox, oz) = if along_x {
            (f64::from(a_n) + 0.5, lat)
        } else {
            (lat, f64::from(a_n) + 0.5)
        };
        out_props.push(Prop {
            kind,
            surface: Surface::Row {
                index: k,
                out,
                landmark,
            },
            origin: (ox, top + 0.5, oz),
            centre,
            rotation,
            scale: 1.0,
        });
    }
    row_fits(t, &out_props, !in_hall).then_some(out_props)
}

/// A row's rules: each copy on the floor and below the ceiling, the first clear of the wall and
/// each next one deeper in it, none through it; along a stretch of wall from the floor to the
/// ceiling that goes on one column past each end, with a room three columns deep in front of it
/// all along, away from the story's places (`story`; a hall's row stands in its hall).
fn row_fits(t: &Template, row: &[Prop], story: bool) -> bool {
    let Some(Surface::Row { out, .. }) = row.first().map(|p| p.surface) else {
        return false;
    };
    let (nx, nz) = (out.dx(), out.dz());
    let along_x = nx != 0;
    let step = nx + nz;
    let a_n = if along_x {
        block_floor(row[0].origin.0)
    } else {
        block_floor(row[0].origin.2)
    };
    let face = f64::from(a_n) + if step > 0 { 0.0 } else { 1.0 };
    let top = f64::from(FLOOR_Y + 1);
    let (mut l_lo, mut l_hi, mut deep_most, mut before) = (f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0);
    for (k, p) in row.iter().enumerate() {
        let corners = p.corners();
        let (s_min, s_max) = min_max(
            corners
                .iter()
                .map(|c| (if along_x { c.0 } else { c.2 } - face) * f64::from(step)),
        );
        let inside = -s_min;
        let ok = if k == 0 {
            (-0.05..0.0).contains(&inside)
        } else {
            inside > before + 0.1 && inside <= 0.85
        };
        if !ok {
            return false;
        }
        before = inside;
        deep_most = f64::max(deep_most, s_max);
        let (y0, y1) = p.y_range();
        if !(top - 0.05..=top).contains(&y0) || y1 > f64::from(CEILING_Y) - 0.4 {
            return false;
        }
        let (l0, l1) = min_max(corners.iter().map(|c| if along_x { c.2 } else { c.0 }));
        l_lo = l_lo.min(l0);
        l_hi = l_hi.max(l1);
    }
    let col = |n: i32, l: i32| if along_x { (n, l) } else { (l, n) };
    let deep = 2 + block_floor(deep_most.ceil());
    (block_floor(l_lo) - 1..=block_floor(l_hi) + 1).all(|l| {
        let (wx, wz) = col(a_n - step, l);
        wall_column(t, wx, wz)
            && (0..=deep).all(|k| {
                let (rx, rz) = col(a_n + k * step, l);
                room_column(t, rx, rz) && (!story || clear_of_the_story(rx, rz))
            })
    })
}

/// The kinds a row is made of: the singles that stand on a floor against a wall, deep enough to
/// step into it (anvils and other things too), each with its single's weight.
fn row_kind(roll: u64) -> Kind {
    let fits = |k: Kind, f: Fits| {
        f != Fits::Floor && k.size().2 >= ROW_DEPTH && k != Kind::Lantern
    };
    let total: u64 = Kind::SINGLES
        .iter()
        .filter(|s| fits(s.0, s.2))
        .map(|s| s.1)
        .sum();
    let mut left = roll % total.max(1);
    for (kind, weight, f) in Kind::SINGLES {
        if !fits(kind, f) {
            continue;
        }
        if left < weight {
            return kind;
        }
        left -= weight;
    }
    Kind::Armchair
}

// ---------------------------------------------------------------- giants and piles

/// A hall's giants: one object, or two chairs and a table, axis-aligned in its footprint.
fn giants(room: &places::Room, centre: Centre, d: &mut Draw) -> Vec<Prop> {
    let Some(f) = room.footprint() else {
        return Vec::new();
    };
    let (cx, cz) = (
        f64::from(f[0] + f[2] + 1) / 2.0,
        f64::from(f[1] + f[3] + 1) / 2.0,
    );
    let floor = f64::from(FLOOR_Y + 1);
    let origin = (cx.floor() + 0.5, floor + 0.5, cz.floor() + 0.5);
    let stand = |kind: Kind, scale: f64, x: f64, z: f64, yaw: f64| Prop {
        kind,
        surface: Surface::Giant,
        origin,
        centre: (x, floor - 0.02 + kind.size().1 * scale / 2.0, z),
        rotation: axis_angle(Y, yaw),
        scale,
    };
    match centre {
        Centre::GiantSet => {
            let scale = GIANT_SCALE.0;
            let table = Kind::Table.size();
            let chair = Kind::DiningChair.size();
            let gap = (table.2 * scale + chair.2 * scale) / 2.0 + 0.1;
            vec![
                stand(Kind::Table, scale, cx, cz, 0.0),
                // The chairs face the table: one to the north of it, one to the south.
                stand(Kind::DiningChair, scale, cx, cz - gap, facing(Face::South)),
                stand(Kind::DiningChair, scale, cx, cz + gap, facing(Face::North)),
            ]
        }
        Centre::Giant => {
            let kinds = [Kind::Armchair, Kind::Tv, Kind::Lectern, Kind::WoolStairs];
            let kind = kinds[usize::try_from(d.next() % 4).unwrap_or(0)];
            let span = f64::from(f[2] - f[0] + 1);
            let own = kind.size();
            let fit = (span - 0.3) / own.0.max(own.2);
            let scale = d.between(GIANT_SCALE.0, GIANT_SCALE.1).min(fit);
            let yaw = [0.0, 90.0, 180.0, 270.0][usize::try_from(d.next() % 4).unwrap_or(0)];
            vec![stand(kind, scale, cx, cz, yaw)]
        }
        _ => Vec::new(),
    }
}

/// A hall's pile: `objects` mixed objects heaped in its footprint, the first layer on the floor,
/// the others resting on the ones below, tilted every way. The landmark pile holds a barrel at its
/// corner ([`places::LANDMARK_BARREL`]), its top a block above the floor, never covered.
fn pile(room: &places::Room, landmark: bool, d: &mut Draw) -> Vec<Prop> {
    const KINDS: [Kind; 14] = [
        Kind::Armchair,
        Kind::Sofa,
        Kind::Tv,
        Kind::WoodChair,
        Kind::Chair,
        Kind::Barrel,
        Kind::Chest,
        Kind::DiningChair,
        Kind::Table,
        Kind::Desk,
        Kind::Bookshelf,
        Kind::Composter,
        Kind::Sign,
        Kind::FloorLamp,
    ];
    let Some(f) = room.footprint() else {
        return Vec::new();
    };
    let objects = if landmark {
        LANDMARK_PILE_OBJECTS
    } else {
        let (lo, hi) = PILE_OBJECTS;
        lo + usize::try_from(d.next() % u64::try_from(hi - lo + 1).unwrap_or(1)).unwrap_or(0)
    };
    let floor = f64::from(FLOOR_Y + 1);
    let (x0, z0, x1, z1) = (
        f64::from(f[0]) + 0.6,
        f64::from(f[1]) + 0.6,
        f64::from(f[2] + 1) - 0.6,
        f64::from(f[3] + 1) - 0.6,
    );
    let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let origin = (cx.floor() + 0.5, floor + 0.5, cz.floor() + 0.5);
    let mut out: Vec<Prop> = Vec::new();
    if landmark {
        let (kx, _, kz) = places::LANDMARK_BARREL;
        let b = Kind::Barrel.size();
        out.push(Prop {
            kind: Kind::Barrel,
            surface: Surface::Pile { landmark },
            origin,
            centre: (f64::from(kx) + 0.4, floor + b.1 / 2.0, f64::from(kz) + 0.45),
            rotation: axis_angle(Y, 4.0),
            scale: 1.0,
        });
    }
    let key = (
        f64::from(places::LANDMARK_BARREL.0) + 0.5,
        f64::from(places::LANDMARK_BARREL.2) + 0.5,
    );
    let mut tries = 0;
    while out.len() < objects && tries < 400 {
        tries += 1;
        let kind = KINDS[usize::try_from(d.next() % 14).unwrap_or(0)];
        let rotation = mul(
            axis_angle(Y, d.between(0.0, 360.0)),
            mul(
                axis_angle(X, d.sign() * d.between(0.0, 35.0)),
                axis_angle(Z, d.sign() * d.between(0.0, 35.0)),
            ),
        );
        let scale = d.between(0.85, 1.1);
        let e = half_extents(rotation, scaled(kind.size(), scale));
        let (px, pz) = (d.between(x0 + e.0, x1 - e.0), d.between(z0 + e.2, z1 - e.2));
        if px - e.0 < x0 || px + e.0 > x1 || pz - e.2 < z0 || pz + e.2 > z1 {
            continue;
        }
        // Nothing covers the landmark barrel's top.
        if landmark && (px - key.0).abs() < e.0 + 0.6 && (pz - key.1).abs() < e.2 + 0.6 {
            continue;
        }
        // It rests on the highest object under its middle, or on the floor.
        let under = out
            .iter()
            .filter(|o| {
                let oe = half_extents(o.rotation, o.size());
                (o.centre.0 - px).abs() < oe.0 * 0.8 && (o.centre.2 - pz).abs() < oe.2 * 0.8
            })
            .map(|o| o.y_range().1)
            .fold(floor, f64::max);
        let y = under - 0.15 * f64::from(u8::from(under > floor)) + e.1 - 0.02;
        if y + e.1 > f64::from(CEILING_Y) - 1.0 {
            continue;
        }
        out.push(Prop {
            kind,
            surface: Surface::Pile { landmark },
            origin,
            centre: (px, y, pz),
            rotation,
            scale,
        });
    }
    out
}

/// The halls' rows, giants and piles, room by room.
fn halls(t: &Template) -> Vec<Prop> {
    let mut out = Vec::new();
    for (n, room) in places::rooms().enumerate() {
        let RoomKind::Hall(hall) = room.kind else {
            continue;
        };
        let mut d = Draw::new(i32::try_from(n).unwrap_or(0), 0x4a11, 7);
        match hall.centre {
            Centre::LandmarkPile => out.extend(pile(room, true, &mut d)),
            Centre::Pile => out.extend(pile(room, false, &mut d)),
            Centre::GiantSet | Centre::Giant => out.extend(giants(room, hall.centre, &mut d)),
            Centre::None => {}
        }
        if hall.landmark_row {
            out.extend(hall_row(t, room, Kind::Armchair, LANDMARK_ROW, true));
        }
        if hall.row {
            let kind = row_kind(d.next());
            let (lo, hi) = ROW_COPIES;
            let copies = lo
                + usize::try_from(d.next() % u64::try_from(hi - lo + 1).unwrap_or(1)).unwrap_or(0);
            out.extend(hall_row(t, room, kind, copies, false));
        }
    }
    out
}

/// Every prop of Level 0: the singles lot by lot (X, then Z), then the halls' room by room.
#[must_use]
pub fn all(t: &Template) -> Vec<Prop> {
    let mut out = singles(t);
    out.extend(halls(t));
    out
}

/// Every display of Level 0's props, prop by prop.
#[must_use]
pub fn pieces(t: &Template) -> Vec<Piece> {
    all(t)
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.pieces(i))
        .collect()
}

#[cfg(test)]
mod tests;

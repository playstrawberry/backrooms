//! Level 0's fixed places (pure): the rooms the outskirts give way to, the hole in
//! the wall that leads on, and the events of the way to the wind charge.
//!
//! - **Rooms** stand in the outskirts on the cell grid ([`ROOMS`]): each owns its whole box, its
//!   wall on the box's edge (with fixed doorways) and what stands inside. The outskirts' plan
//!   (`build::outskirts`) asks [`room_at`] first, so a room is a pure function of the position like
//!   every other block of the outskirts.
//!   - **Halls** are big open rooms: the landmark pile, the landmark row (the shrinking one) and
//!     the decorations' giants, piles and rows (`props`). A giant or a pile has invisible
//!     collision: barriers from the floor to the ceiling over its [`Hall::footprint`], the same for
//!     everyone.
//!   - **The dead man's room**: a small room behind a locked door in plain sight, the only way in
//!     (no camera needed to find it).
//!   - **The Manila Room** (`manila`): the room with the dead man's key.
//! - **The hole** ([`HOLE`]): a 2 x 2 hole high in a thick wall in the core's east, where the old
//!   gate stood, with a short tunnel behind it. Only the wind charge reaches it.
//! - **The Blackout Zone** (`blackout`) is no room: an area of the outskirts' own walls, unlit
//!   and flooded, with nothing to do in it.
//! - **The events** ([`Event`]): the Manila key, the lock, the dead man.

use crate::geom::{CEILING_Y, FLOOR_Y};

/// How a room's wall is cut: a doorway on one side, `from..=to` along that side, the full height
/// of the wall unless the room says otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    pub side: Side,
    pub from: i32,
    pub to: i32,
}

/// A side of a room's box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The side at the box's smallest Z.
    North,
    South,
    /// The side at the box's smallest X.
    West,
    East,
}

/// What a hall holds in its middle, with its collision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Centre {
    /// Nothing with collision (a hall for a row only).
    None,
    /// The landmark pile.
    LandmarkPile,
    /// A decorations' pile.
    Pile,
    /// Two giant chairs and a giant table.
    GiantSet,
    /// One giant object.
    Giant,
}

/// A big open room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hall {
    pub centre: Centre,
    /// The landmark row (the shrinking one) runs along this hall's north wall into its west wall.
    pub landmark_row: bool,
    /// A decorations' row along one of its walls.
    pub row: bool,
}

/// What a room is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hall(Hall),
    DeadRoom,
    /// The Manila Room's box (`manila`).
    Manila,
}

/// One room: its box `[x1, z1, x2, z2]` (the wall on its edge), its doorways, what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub name: &'static str,
    pub bounds: [i32; 4],
    pub doors: &'static [Door],
    pub kind: Kind,
}

const fn hall(centre: Centre, landmark_row: bool, row: bool) -> Kind {
    Kind::Hall(Hall {
        centre,
        landmark_row,
        row,
    })
}

/// A doorway three wide in the middle of each side of a 28-block room (local 13 to 15).
const fn middle_doors(b: [i32; 4]) -> [Door; 4] {
    [
        Door {
            side: Side::West,
            from: b[1] + 13,
            to: b[1] + 15,
        },
        Door {
            side: Side::East,
            from: b[1] + 13,
            to: b[1] + 15,
        },
        Door {
            side: Side::North,
            from: b[0] + 13,
            to: b[0] + 15,
        },
        Door {
            side: Side::South,
            from: b[0] + 13,
            to: b[0] + 15,
        },
    ]
}

const PILE_HALL: [i32; 4] = [-126, 140, -98, 168];
const ROW_HALL: [i32; 4] = [105, 217, 133, 245];
/// The dead man's room: 13 x 6 inside, its one door in the south wall.
pub const DEAD_ROOM: [i32; 4] = [-182, -84, -168, -77];
/// The dead man's door: one block wide, two high, in the south wall, off the outskirts' grid lines
/// (a grid line's column outside it may be wall).
pub const DEAD_DOOR: (i32, i32) = (-178, -77);

const PILE_DOORS: [Door; 4] = middle_doors(PILE_HALL);
/// The row hall's doors keep away from the row (north wall, west end).
const ROW_DOORS: [Door; 3] = [
    Door {
        side: Side::North,
        from: ROW_HALL[0] + 20,
        to: ROW_HALL[0] + 22,
    },
    Door {
        side: Side::West,
        from: ROW_HALL[1] + 19,
        to: ROW_HALL[1] + 21,
    },
    Door {
        side: Side::East,
        from: ROW_HALL[1] + 13,
        to: ROW_HALL[1] + 15,
    },
];
const DEAD_DOORS: [Door; 1] = [Door {
    side: Side::South,
    from: DEAD_DOOR.0,
    to: DEAD_DOOR.0,
}];

const H3: [i32; 4] = [-196, 0, -168, 28];
const H4: [i32; 4] = [-63, -105, -35, -77];
const H5: [i32; 4] = [21, 238, 49, 266];
const H6: [i32; 4] = [-133, 210, -105, 238];
const H7: [i32; 4] = [126, -84, 154, -56];
const H3_DOORS: [Door; 4] = middle_doors(H3);
const H4_DOORS: [Door; 4] = middle_doors(H4);
const H5_DOORS: [Door; 4] = middle_doors(H5);
const H6_DOORS: [Door; 4] = middle_doors(H6);
const H7_DOORS: [Door; 4] = middle_doors(H7);

/// The Manila Room's box: a doorway three wide in the middle of each side (local 9 to 11).
const MANILA_DOORS: [Door; 4] = {
    let b = crate::manila::BOX;
    [
        Door {
            side: Side::West,
            from: b[1] + 9,
            to: b[1] + 11,
        },
        Door {
            side: Side::East,
            from: b[1] + 9,
            to: b[1] + 11,
        },
        Door {
            side: Side::North,
            from: b[0] + 9,
            to: b[0] + 11,
        },
        Door {
            side: Side::South,
            from: b[0] + 9,
            to: b[0] + 11,
        },
    ]
};

/// Every room of Level 0's outskirts.
pub const ROOMS: [Room; 9] = [
    Room {
        name: "pile_hall",
        bounds: PILE_HALL,
        doors: &PILE_DOORS,
        kind: hall(Centre::LandmarkPile, false, false),
    },
    Room {
        name: "row_hall",
        bounds: ROW_HALL,
        doors: &ROW_DOORS,
        kind: hall(Centre::None, true, false),
    },
    Room {
        name: "dead_room",
        bounds: DEAD_ROOM,
        doors: &DEAD_DOORS,
        kind: Kind::DeadRoom,
    },
    Room {
        name: "hall_west",
        bounds: H3,
        doors: &H3_DOORS,
        kind: hall(Centre::GiantSet, false, true),
    },
    Room {
        name: "hall_north",
        bounds: H4,
        doors: &H4_DOORS,
        kind: hall(Centre::Pile, false, true),
    },
    Room {
        name: "hall_south",
        bounds: H5,
        doors: &H5_DOORS,
        kind: hall(Centre::Giant, false, true),
    },
    Room {
        name: "hall_southwest",
        bounds: H6,
        doors: &H6_DOORS,
        kind: hall(Centre::Pile, false, false),
    },
    Room {
        name: "hall_northeast",
        bounds: H7,
        doors: &H7_DOORS,
        kind: hall(Centre::Giant, false, true),
    },
    Room {
        name: "manila_room",
        bounds: crate::manila::BOX,
        doors: &MANILA_DOORS,
        kind: Kind::Manila,
    },
];

const fn inside(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// The room whose box holds the column, if any.
#[must_use]
pub const fn room_at(x: i32, z: i32) -> Option<&'static Room> {
    let mut i = 0;
    while i < ROOMS.len() {
        if inside(ROOMS[i].bounds, x, z) {
            return Some(&ROOMS[i]);
        }
        i += 1;
    }
    None
}

/// The rooms.
pub fn rooms() -> impl Iterator<Item = &'static Room> {
    ROOMS.iter()
}

impl Room {
    /// Whether the column is on the room's wall line (its box's edge).
    #[must_use]
    pub const fn on_edge(&self, x: i32, z: i32) -> bool {
        let b = self.bounds;
        inside(b, x, z) && (x == b[0] || x == b[2] || z == b[1] || z == b[3])
    }

    /// Whether the column of the room's edge is a doorway.
    #[must_use]
    pub const fn door(&self, x: i32, z: i32) -> bool {
        let b = self.bounds;
        let mut i = 0;
        while i < self.doors.len() {
            let d = self.doors[i];
            let (on, at) = match d.side {
                Side::North => (z == b[1], x),
                Side::South => (z == b[3], x),
                Side::West => (x == b[0], z),
                Side::East => (x == b[2], z),
            };
            if on && at >= d.from && at <= d.to {
                return true;
            }
            i += 1;
        }
        false
    }

    /// The column's place in the room: (x, z) from the box's corner.
    #[must_use]
    pub const fn local(&self, x: i32, z: i32) -> (i32, i32) {
        (x - self.bounds[0], z - self.bounds[1])
    }

    /// The middle of the room's floor, world (x, z).
    #[must_use]
    pub fn middle(&self) -> (f64, f64) {
        let b = self.bounds;
        (
            f64::from(b[0] + b[2]) / 2.0 + 0.5,
            f64::from(b[1] + b[3]) / 2.0 + 0.5,
        )
    }

    /// A hall's collision box `[x1, z1, x2, z2]` (barriers from the floor to the ceiling), if its
    /// centre has collision: square round the middle, a size for each kind of centre.
    #[must_use]
    pub const fn footprint(&self) -> Option<[i32; 4]> {
        let Kind::Hall(h) = self.kind else {
            return None;
        };
        let half = match h.centre {
            Centre::None => return None,
            Centre::Giant => 2,
            Centre::Pile => 3,
            Centre::LandmarkPile | Centre::GiantSet => 4,
        };
        let (cx, cz) = (
            (self.bounds[0] + self.bounds[2]) / 2,
            (self.bounds[1] + self.bounds[3]) / 2,
        );
        Some([cx - half, cz - half, cx + half, cz + half])
    }
}

/// Whether the column holds a wall of a room (`Some(true)`), is a room's open floor
/// (`Some(false)`), or is outside every room (`None`). A doorway is open; the dead man's door
/// column is open at the bottom (`dead_door_lintel` adds its lintel).
#[must_use]
pub const fn room_wall(x: i32, z: i32) -> Option<bool> {
    let Some(room) = room_at(x, z) else {
        return None;
    };
    if room.on_edge(x, z) {
        return Some(!room.door(x, z));
    }
    Some(match room.kind {
        Kind::Manila => crate::manila::blocked(x, z),
        Kind::Hall(_) | Kind::DeadRoom => false,
    })
}

/// Whether a block of a room's doorway column is the wall above a low door: the dead man's door
/// is two blocks high, wall above it.
#[must_use]
pub const fn dead_door_lintel(x: i32, y: i32, z: i32) -> bool {
    x == DEAD_DOOR.0 && z == DEAD_DOOR.1 && y >= FLOOR_Y + 3 && y < CEILING_Y
}

/// Whether the column is under a hall's collision (barriers floor to ceiling).
#[must_use]
pub const fn barrier_column(x: i32, z: i32) -> bool {
    match room_at(x, z) {
        Some(room) => match room.footprint() {
            Some(f) => inside(f, x, z),
            None => false,
        },
        None => false,
    }
}

// ---------------------------------------------------------------- the hole

/// The hole in the wall (core, world coordinates; Level 0's corner is the origin): a wall mass
/// `x 168..174, z 20..28` from the floor to the ceiling, the hole in its west face at `x 168`,
/// `z 24..25`, `y 68..69`, the tunnel through it to `x 173`.
pub struct Hole;

impl Hole {
    /// The wall mass, `[x1, z1, x2, z2]`.
    pub const MASS: [i32; 4] = [168, 20, 174, 28];
    /// The hole's and the tunnel's columns along Z.
    pub const Z: (i32, i32) = (24, 25);
    /// The hole's and the tunnel's two block rows.
    pub const Y: (i32, i32) = (FLOOR_Y + 4, FLOOR_Y + 5);
    /// The tunnel's last block of air along X (the mass's back stays wall).
    pub const TUNNEL_END_X: i32 = 173;
    /// The hole's mouth: the west face of the mass.
    pub const FACE_X: i32 = 168;

    /// Whether a block of the mass is air: the hole and its tunnel.
    #[must_use]
    pub const fn air(x: i32, y: i32, z: i32) -> bool {
        x >= Self::FACE_X
            && x <= Self::TUNNEL_END_X
            && z >= Self::Z.0
            && z <= Self::Z.1
            && y >= Self::Y.0
            && y <= Self::Y.1
    }

    /// Whether the column is the wall mass.
    #[must_use]
    pub const fn mass(x: i32, z: i32) -> bool {
        inside(Self::MASS, x, z)
    }

    /// The use area under the hole, where the charge works: `x 160..167, z 19..30`.
    #[must_use]
    pub const fn use_area(x: i32, z: i32) -> bool {
        x >= 160 && x < Self::FACE_X && z >= 19 && z <= 30
    }

    /// The way on: a player whose feet are in the hole's rows, in the hole's columns, from two
    /// blocks before its mouth to the tunnel's end, is taken to the next part (nothing but the
    /// charge lifts anyone there).
    #[must_use]
    pub const fn entry(x: i32, y: i32, z: i32) -> bool {
        x >= Self::FACE_X - 2
            && x <= Self::TUNNEL_END_X
            && z >= Self::Z.0
            && z <= Self::Z.1
            && y >= Self::Y.0
            && y <= Self::Y.1
    }

    /// The hole's whole region for the server's check: one block round the entry each way and a
    /// block lower. Anyone here whose party has not found the dead man is put back on the floor.
    #[must_use]
    pub const fn region(x: i32, y: i32, z: i32) -> bool {
        x >= Self::FACE_X - 3
            && x <= Self::TUNNEL_END_X
            && z >= Self::Z.0 - 1
            && z <= Self::Z.1 + 1
            && y >= Self::Y.0 - 1
            && y < CEILING_Y
    }

    /// Where a player with no passage is put back: on the floor below the hole, facing it.
    #[must_use]
    pub fn floor_below() -> (f64, f64, f64) {
        (
            f64::from(Self::FACE_X) - 1.5,
            f64::from(FLOOR_Y + 1),
            f64::from(Self::Z.1),
        )
    }

    /// Where the launch aims: just in front of the mouth, in the middle of its columns.
    #[must_use]
    pub fn aim() -> (f64, f64) {
        (f64::from(Self::FACE_X) - 0.6, f64::from(Self::Z.1))
    }

    /// The charge's lift, up: the feet rise about 4 blocks (to Y 69 at the top, 9 to 10 ticks
    /// after the launch) and stay at the hole's rows from the 5th tick to the 14th.
    pub const LIFT: f64 = 0.80;
    /// The ticks the launch takes to carry a player to the aim: the middle of that window.
    const ARRIVE_TICKS: i32 = 8;
    /// The fastest push along the ground, blocks per tick.
    const MAX_PUSH: f64 = 1.45;

    /// The launch from `at` (the player's feet): up by [`Self::LIFT`], and along the ground straight
    /// at [`Self::aim`], as fast as carries him there in [`Self::ARRIVE_TICKS`] ticks with the air's
    /// drag (0.91 a tick). Whatever way he looks, the charge throws him at the hole.
    #[must_use]
    pub fn launch(at: (f64, f64, f64)) -> (f64, f64, f64) {
        let (ax, az) = Self::aim();
        let (dx, dz) = (ax - at.0, az - at.2);
        let length = dx.hypot(dz);
        if length < 0.05 {
            return (0.05, Self::LIFT, 0.0);
        }
        // The way covered in n ticks from a push v: v (1 - 0.91^n) / 0.09.
        let reach = (1.0 - 0.91_f64.powi(Self::ARRIVE_TICKS)) / 0.09;
        let push = (length / reach).min(Self::MAX_PUSH);
        (dx / length * push, Self::LIFT, dz / length * push)
    }

    /// The blood text's place: flush in the mass's west face, under the hole, in the middle of the
    /// hole's columns; the text faces west (yaw 90).
    #[must_use]
    pub fn text_at() -> (f64, f64, f64) {
        (
            f64::from(Self::FACE_X) - 0.01,
            f64::from(FLOOR_Y + 2) + 0.55,
            f64::from(Self::Z.1),
        )
    }
}

// ---------------------------------------------------------------- the events

/// The events of Level 0's way to the wind charge (from Backrooms Level 0's own lore; the
/// second task and the door hidden behind it left): the Manila Room's key; the lock of the dead
/// man's door, in plain sight (it needs the key); the dead man behind it. The bar counts the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The key, under the paper on the Manila Room's table.
    ManilaKey,
    /// The lock: the dead man's door, reached with the key.
    Door,
    /// The dead man: his body gives the wind charge.
    Body,
}

impl Event {
    /// In the way's order.
    pub const ALL: [Self; 3] = [Self::ManilaKey, Self::Door, Self::Body];

    /// The event's node id (`Level::nodes`).
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::ManilaKey => "manila_key",
            Self::Door => "door",
            Self::Body => "body",
        }
    }

    /// The event of a node id.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.id() == id)
    }

    /// The event's bit in a found mask: its node's place in `Level::L0.nodes()`. The masks are
    /// run-time only (never saved), so the bits once changed without a migration.
    #[must_use]
    pub const fn bit(self) -> u8 {
        match self {
            Self::ManilaKey => 1,
            Self::Door => 2,
            Self::Body => 4,
        }
    }

    /// Whether the event counts on the bar ("Events found x/3"): all of them.
    #[must_use]
    pub const fn on_the_bar(self) -> bool {
        true
    }

    /// The bits of a found mask that count on the bar.
    #[must_use]
    pub const fn bar_bits(found: u8) -> u8 {
        found & (Self::ManilaKey.bit() | Self::Door.bit() | Self::Body.bit())
    }

    /// The bits a party must have found before this event opens.
    #[must_use]
    pub const fn needs(self) -> u8 {
        match self {
            Self::ManilaKey => 0,
            Self::Door => Self::ManilaKey.bit(),
            Self::Body => Self::Door.bit(),
        }
    }

    /// Where the event is, world (x, y, z): the key's table, the door's lower block, or the
    /// dead man's floor marker.
    #[must_use]
    pub const fn spot(self) -> (i32, i32, i32) {
        match self {
            Self::ManilaKey => crate::manila::KEY_BLOCK,
            Self::Door => (DEAD_DOOR.0, FLOOR_Y + 1, DEAD_DOOR.1),
            Self::Body => BODY_FLOOR,
        }
    }
}

/// The landmark pile's barrel (a decoration, the pile's first object): where it lies, on the
/// pile's south-east edge, in the pile hall's footprint.
pub const LANDMARK_BARREL: (i32, i32, i32) = (-108, FLOOR_Y + 2, 157);
/// The dead man's map marker in the carpet of his room.
pub const BODY_FLOOR: (i32, i32, i32) = (-175, FLOOR_Y, -81);
/// The dead man's feet (the NPC's place) and the NPC's yaw.
pub const BODY_AT: (f64, f64, f64) = (-176.2, (FLOOR_Y + 1) as f64, -80.5);
pub const BODY_YAW: f32 = -90.0;

/// The event a right click on this block finds, if any: the key on any block of the Manila
/// Room's table (under the paper), and the door on its two blocks.
#[must_use]
pub fn event_at(x: i32, y: i32, z: i32) -> Option<Event> {
    if crate::manila::note_at(x, y, z) {
        return Some(Event::ManilaKey);
    }
    if (x, z) == (DEAD_DOOR.0, DEAD_DOOR.1) && (y == FLOOR_Y + 1 || y == FLOOR_Y + 2) {
        return Some(Event::Door);
    }
    None
}

/// The place in front of the dead man's door (outside) where reaching it counts: two blocks deep,
/// three wide.
#[must_use]
pub const fn at_the_door(x: i32, y: i32, z: i32) -> bool {
    y > FLOOR_Y
        && y <= FLOOR_Y + 2
        && x >= DEAD_DOOR.0 - 1
        && x <= DEAD_DOOR.0 + 1
        && z > DEAD_DOOR.1
        && z <= DEAD_DOOR.1 + 2
}

/// Whether a column is behind the dead man's door: the door's own column or the room inside.
#[must_use]
pub const fn behind_the_door(x: i32, z: i32) -> bool {
    let b = DEAD_ROOM;
    (x == DEAD_DOOR.0 && z == DEAD_DOOR.1) || (x > b[0] && x < b[2] && z > b[1] && z < b[3])
}

/// Where a player in the dead man's room without the passage is put: in front of the door.
#[must_use]
pub fn before_the_door() -> (f64, f64, f64) {
    (
        f64::from(DEAD_DOOR.0) + 0.5,
        f64::from(FLOOR_Y + 1),
        f64::from(DEAD_DOOR.1) + 2.5,
    )
}

/// The radio behind the door: where its crackle comes from, and how near a player hears it.
#[must_use]
pub fn radio_at() -> (f64, f64, f64) {
    (
        f64::from(DEAD_DOOR.0) + 0.5,
        f64::from(FLOOR_Y + 1) + 0.5,
        f64::from(DEAD_DOOR.1) - 1.5,
    )
}
/// A player within this many blocks of the radio hears it.
pub const RADIO_REACH: f64 = 12.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::outskirts;

    #[test]
    fn every_room_is_in_the_outskirts_on_the_grid_and_apart() {
        let rooms: Vec<&Room> = rooms().collect();
        for r in &rooms {
            let b = r.bounds;
            for (x, z) in [(b[0], b[1]), (b[2], b[3]), (b[0], b[3]), (b[2], b[1])] {
                assert!(outskirts::contains(x, z), "{} corner {x} {z}", r.name);
            }
            assert!(
                b.iter().all(|v| v.rem_euclid(outskirts::CELL) == 0),
                "{}",
                r.name
            );
            let [bx1, bz1, bx2, bz2] = outskirts::BOX;
            assert!(
                b[0] > bx1 && b[1] > bz1 && b[2] < bx2 && b[3] < bz2,
                "{}",
                r.name
            );
            assert!(!r.doors.is_empty(), "{}", r.name);
        }
        for (i, a) in rooms.iter().enumerate() {
            for b in &rooms[i + 1..] {
                let apart = a.bounds[2] < b.bounds[0]
                    || b.bounds[2] < a.bounds[0]
                    || a.bounds[3] < b.bounds[1]
                    || b.bounds[3] < a.bounds[1];
                assert!(apart, "{} and {} overlap", a.name, b.name);
            }
        }
    }

    #[test]
    fn the_events_open_in_their_order() {
        assert_eq!(Event::ManilaKey.needs(), 0, "the key first");
        assert_eq!(
            Event::Door.needs(),
            Event::ManilaKey.bit(),
            "the key and nothing else"
        );
        assert_eq!(Event::Body.needs(), Event::Door.bit());
        let mut bits = 0;
        for e in Event::ALL {
            assert_eq!(Event::of(e.id()), Some(e));
            assert_eq!(bits & e.bit(), 0, "one bit each");
            bits |= e.bit();
            let (x, y, z) = e.spot();
            let block = (e != Event::Body).then_some(e);
            assert_eq!(event_at(x, y, z), block, "{e:?}");
            assert!(e.on_the_bar());
        }
        assert_eq!(Event::bar_bits(bits).count_ones(), 3, "Events found x/3");
        assert_eq!(Event::of("door_seen"), None, "no hidden door");
        // The order of the nodes is the order of the bits.
        for (i, id) in crate::geom::Level::L0.nodes().iter().enumerate() {
            assert_eq!(Event::of(id).map(Event::bit), Some(1 << i), "{id}");
        }
        assert!(
            barrier_column(LANDMARK_BARREL.0, LANDMARK_BARREL.2),
            "the landmark pile's barrel lies on its collision"
        );
        assert!(behind_the_door(DEAD_DOOR.0, DEAD_DOOR.1));
        assert!(!behind_the_door(DEAD_DOOR.0, DEAD_DOOR.1 + 1));
        assert!(at_the_door(DEAD_DOOR.0, FLOOR_Y + 1, DEAD_DOOR.1 + 1));
        assert!(!at_the_door(DEAD_DOOR.0, FLOOR_Y + 1, DEAD_DOOR.1));
        // The key is found on every block of the table (under the paper), and
        // nowhere beside or over it.
        let (kx, ky, kz) = crate::manila::KEY_BLOCK;
        for (x, z) in [(kx, kz), (kx + 1, kz), (kx, kz - 1), (kx + 1, kz - 1)] {
            assert!(crate::manila::note_at(x, ky, z));
            assert_eq!(event_at(x, ky, z), Some(Event::ManilaKey));
        }
        assert_eq!(event_at(kx - 1, ky, kz), None);
        assert_eq!(event_at(kx, ky + 1, kz), None);
    }

    /// The places of the two tasks are apart: the Manila Room far from the spawn, the dead man's
    /// room and the Blackout Zone; the zone far from the room and the door; none in another room.
    #[test]
    fn the_manila_room_and_the_blackout_zone_are_far_apart() {
        let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        let manila = crate::manila::MIDDLE;
        let zone = (
            f64::from(crate::blackout::MIDDLE.0) + 0.5,
            f64::from(crate::blackout::MIDDLE.1) + 0.5,
        );
        let door = (f64::from(DEAD_DOOR.0) + 0.5, f64::from(DEAD_DOOR.1) + 0.5);
        let s = crate::geom::level_spawn(crate::geom::Level::L0);
        let spawn = (s.x, s.z);
        assert!(far(manila, spawn) >= 150.0, "{}", far(manila, spawn));
        assert!(far(manila, door) >= 150.0, "{}", far(manila, door));
        assert!(far(manila, zone) >= 150.0, "{}", far(manila, zone));
        assert!(far(zone, door) >= 120.0, "{}", far(zone, door));
        assert!(far(zone, spawn) >= 120.0, "{}", far(zone, spawn));
        let [zx1, zz1, zx2, zz2] = crate::blackout::ZONE;
        for x in zx1..=zx2 {
            for z in zz1..=zz2 {
                assert!(room_at(x, z).is_none(), "the zone is no room at {x} {z}");
                assert!(crate::build::outskirts::contains(x, z));
            }
        }
        assert_eq!(
            room_at(crate::manila::KEY_BLOCK.0, crate::manila::KEY_BLOCK.2).map(|r| r.kind),
            Some(Kind::Manila)
        );
    }

    /// One flight as a client moves a launched player: gravity 0.08 and drag 0.98 up and down, drag
    /// 0.91 along the ground, the ceiling, and the mass's face stops him unless his whole body fits
    /// the hole. True when his feet reach the way on.
    fn flight(x0: f64, z0: f64) -> bool {
        let (mut vx, mut vy, mut vz) = Hole::launch((x0, 65.0, z0));
        let (mut x, mut y, mut z) = (x0, 65.0, z0);
        let face = f64::from(Hole::FACE_X) - 0.3;
        for _ in 0..60 {
            y += vy;
            vy = (vy - 0.08) * 0.98;
            if y + 1.8 >= f64::from(CEILING_Y) {
                y = f64::from(CEILING_Y) - 1.8;
                vy = 0.0;
            }
            let fits = y >= f64::from(Hole::Y.0)
                && y + 1.8 <= f64::from(Hole::Y.1 + 1)
                && z - 0.3 >= f64::from(Hole::Z.0)
                && z + 0.3 <= f64::from(Hole::Z.1 + 1);
            x += vx;
            if x > face && !fits {
                x = face;
                vx = 0.0;
            }
            z += vz;
            vx *= 0.91;
            vz *= 0.91;
            #[allow(clippy::cast_possible_truncation)]
            let (bx, by, bz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
            if Hole::entry(bx, by, bz) {
                return true;
            }
            if y <= 65.0 {
                return false;
            }
        }
        false
    }

    /// A launch from anywhere in the use area reaches the way on, whatever way he looked; a plain
    /// jump (and the launch's own lift alone, far from the wall) never reaches the hole's region.
    #[test]
    fn a_launch_from_the_use_area_reaches_the_hole() {
        for x10 in (1600..=1677).step_by(7) {
            for z10 in (190..=309).step_by(7) {
                let (x0, z0) = (f64::from(x10) / 10.0, f64::from(z10) / 10.0);
                #[allow(clippy::cast_possible_truncation)]
                let (bx, bz) = (x0.floor() as i32, z0.floor() as i32);
                if Hole::use_area(bx, bz) {
                    assert!(flight(x0, z0), "from {x0}, {z0}");
                }
            }
        }
        // A jump: 0.42 up lifts the feet 1.25 blocks.
        let (mut y, mut vy) = (65.0_f64, 0.42_f64);
        let mut top = y;
        for _ in 0..20 {
            y += vy;
            vy = (vy - 0.08) * 0.98;
            top = top.max(y);
        }
        #[allow(clippy::cast_possible_truncation)]
        let feet = (top + 0.5).floor() as i32;
        assert!(
            !Hole::region(Hole::FACE_X - 1, feet, Hole::Z.0),
            "a jump from a slab: {top}"
        );
    }

    #[test]
    fn the_hole_is_high_and_its_regions_nest() {
        assert!(Hole::Y.0 - (FLOOR_Y + 1) >= 3, "no jump reaches it");
        for x in Hole::FACE_X - 3..=Hole::TUNNEL_END_X {
            for y in FLOOR_Y + 1..CEILING_Y {
                for z in Hole::Z.0 - 1..=Hole::Z.1 + 1 {
                    if Hole::entry(x, y, z) {
                        assert!(Hole::region(x, y, z));
                    }
                    if Hole::air(x, y, z) {
                        assert!(Hole::entry(x, y, z));
                    }
                }
            }
        }
        assert!(
            !Hole::region(Hole::FACE_X - 1, FLOOR_Y + 1, Hole::Z.0),
            "the floor is free"
        );
        assert!(
            !Hole::region(Hole::FACE_X - 1, FLOOR_Y + 2, Hole::Z.0),
            "a jump is free"
        );
        assert!(Hole::use_area(164, 24) && !Hole::use_area(168, 24));
    }
}

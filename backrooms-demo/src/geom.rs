//! Levels, coordinates and the region tests the game runs at play time. Pure: no host calls.
//!
//! Coordinates called "local" are relative to the level's corner (`min_x`, `min_z`); "world" ones
//! are absolute.

use std::sync::OnceLock;

/// The floor layer of every level.
pub const FLOOR_Y: i32 = 64;
/// The ceiling layer of the low rooms (`CEILING_Y`).
pub const CEILING_Y: i32 = 72;
/// The ceiling of the high Level 37 rooms (`L37_HIGH_CEILING_Y`).
pub const L37_HIGH_CEILING_Y: i32 = CEILING_Y + 4;
/// The lowest and highest layer the levels' grids have (Level 37's goes higher: `L37_TOP_Y`).
pub const BUILD_MIN_Y: i32 = 52;
pub const BUILD_MAX_Y: i32 = 84;
/// Fall rescue below this Y (`FALL_RESCUE_Y`).
pub const FALL_RESCUE_Y: f64 = 40.0;

/// The four levels, side by side in one world (Level 188, the city, is the last stop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    L0,
    L37,
    L4,
    L188,
}

impl Level {
    pub const ALL: [Self; 4] = [Self::L0, Self::L37, Self::L4, Self::L188];
    /// The levels with a built grid (`build::Template`). The city has none: every block of it is
    /// `build::level188::block`, asked by the chunk generator.
    pub const BUILT: [Self; 3] = [Self::L0, Self::L37, Self::L4];

    /// Whether the level has a built grid (see [`Self::BUILT`]).
    #[must_use]
    pub const fn built(self) -> bool {
        !matches!(self, Self::L188)
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::L0 => "level0",
            Self::L37 => "level37",
            Self::L4 => "level4",
            Self::L188 => "level188",
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::L0 => 0,
            Self::L37 => 1,
            Self::L4 => 2,
            Self::L188 => 3,
        }
    }

    #[must_use]
    pub const fn min_x(self) -> i32 {
        match self {
            Self::L0 => 0,
            Self::L37 => 256,
            Self::L4 => 512,
            Self::L188 => crate::build::level188::X0,
        }
    }

    #[must_use]
    pub const fn min_z(self) -> i32 {
        match self {
            Self::L188 => crate::build::level188::Z0,
            _ => 0,
        }
    }

    /// Along X. Level 37 is 40 wider than in the original game: its new part (local X 202..247).
    #[must_use]
    pub const fn width(self) -> i32 {
        match self {
            Self::L0 => 176,
            Self::L37 => L37_WIDTH,
            Self::L4 => 208,
            Self::L188 => crate::build::level188::WIDTH,
        }
    }

    /// Along Z.
    #[must_use]
    pub const fn length(self) -> i32 {
        match self {
            Self::L0 => 176,
            Self::L37 | Self::L4 => 208,
            Self::L188 => crate::build::level188::LENGTH,
        }
    }

    #[must_use]
    pub const fn max_x(self) -> i32 {
        self.min_x() + self.width() - 1
    }

    #[must_use]
    pub const fn max_z(self) -> i32 {
        self.min_z() + self.length() - 1
    }

    /// The level's whole area, world `[x1, z1, x2, z2]`: Level 0 is its core (the box above, the
    /// original level, which its builder and its local coordinates use) and the outskirts around
    /// it (`build::outskirts`); the other levels are their box.
    #[must_use]
    pub const fn area(self) -> [i32; 4] {
        match self {
            Self::L0 => crate::build::outskirts::BOX,
            Self::L37 | Self::L4 | Self::L188 => {
                [self.min_x(), self.min_z(), self.max_x(), self.max_z()]
            }
        }
    }

    /// The block column is inside the level's area (any Y).
    #[must_use]
    pub const fn contains(self, block_x: i32, block_z: i32) -> bool {
        let [x1, z1, x2, z2] = self.area();
        block_x >= x1 && block_x <= x2 && block_z >= z1 && block_z <= z2
    }

    /// The command token.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::L0 => "0",
            Self::L37 => "37",
            Self::L4 => "4",
            Self::L188 => "188",
        }
    }

    /// The operator reset aliases.
    #[must_use]
    pub fn from_reset_token(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "0" | "l0" | "level0" | "level_0" => Some(Self::L0),
            "37" | "l37" | "level37" | "level_37" => Some(Self::L37),
            "4" | "l4" | "level4" | "level_4" => Some(Self::L4),
            "188" | "l188" | "level188" | "level_188" => Some(Self::L188),
            _ => None,
        }
    }

    /// The language key of the level's title.
    #[must_use]
    pub const fn title_key(self) -> &'static str {
        match self {
            Self::L0 => "menu.backrooms.level0_name",
            Self::L37 => "menu.backrooms.level37_name",
            Self::L4 => "menu.backrooms.level4_name",
            Self::L188 => "menu.backrooms.level188_name",
        }
    }

    /// The level after this one.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::L0 => Some(Self::L37),
            Self::L37 => Some(Self::L4),
            Self::L4 => Some(Self::L188),
            Self::L188 => None,
        }
    }

    /// The puzzle nodes of the level, in route order.
    #[must_use]
    pub const fn nodes(self) -> &'static [&'static str] {
        match self {
            // The events of the way to the wind charge (`places::Event`; one task, the
            // key, and the door in plain sight).
            Self::L0 => &["manila_key", "door", "body"],
            Self::L37 => &["valve_1", "valve_2", "valve_3", "valve_4", "valve_5"],
            // Level 4's tasks are its exit and its window: no node.
            Self::L4 => &[],
            // The city's tasks come later (the cords, the circle).
            Self::L188 => &[],
        }
    }

    /// Objective targets (Level 37 has its new part's two).
    #[must_use]
    pub const fn objective_target(self) -> usize {
        match self {
            Self::L0 => 3,
            Self::L37 => 5,
            Self::L4 => 0,
            Self::L188 => 0,
        }
    }

    /// Level 37 needs its nodes in order. Level 0's events have their own rule: the lock
    /// with the key, the dead man behind the lock (`places::Event::needs`,
    /// `story::Story::activate`).
    #[must_use]
    pub const fn ordered_nodes(self) -> bool {
        matches!(self, Self::L37)
    }
}

/// The level whose band holds the block column.
#[must_use]
pub fn level_at(block_x: i32, block_z: i32) -> Option<Level> {
    Level::ALL
        .into_iter()
        .find(|level| level.contains(block_x, block_z))
}

/// The sections of the main path between and after the levels. They have no saved
/// flags and are not in the travel menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Section {
    /// After Level 0: the Dark, a maze walked by ear (the only section left).
    EchoMaze,
}

impl Section {
    pub const ALL: [Self; 1] = [Self::EchoMaze];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::EchoMaze => 0,
        }
    }

    /// The section's box, world `[x1, z1, x2, z2]`, walls on its edges.
    #[must_use]
    pub const fn bounds(self) -> [i32; 4] {
        match self {
            Self::EchoMaze => crate::echo_maze::BOX,
        }
    }

    /// Where a member arrives.
    #[must_use]
    pub fn entry(self) -> Spot {
        let (x, y, z) = match self {
            Self::EchoMaze => crate::echo_maze::ENTRY,
        };
        Spot::at(x, y, z)
    }

    #[must_use]
    pub const fn contains(self, block_x: i32, block_z: i32) -> bool {
        let [x1, z1, x2, z2] = self.bounds();
        block_x >= x1 && block_x <= x2 && block_z >= z1 && block_z <= z2
    }
}

/// The section whose box holds the block column.
#[must_use]
pub fn section_at(block_x: i32, block_z: i32) -> Option<Section> {
    Section::ALL
        .into_iter()
        .find(|s| s.contains(block_x, block_z))
}

/// The level a fall rescue puts him in: the level whose X band holds `(int) x`, nearest corner
/// first; Z is not looked at.
#[must_use]
pub fn level_for_fall_rescue(x: f64) -> Option<Level> {
    #[allow(clippy::cast_possible_truncation)]
    let block_x = x as i32;
    let mut best = None;
    let mut best_dist = i32::MAX;
    for level in Level::ALL {
        let dx = block_x - level.min_x();
        if dx >= 0 && dx < level.width() && dx < best_dist {
            best_dist = dx;
            best = Some(level);
        }
    }
    best
}

/// The height under which a fall at `x` is caught: the levels' [`FALL_RESCUE_Y`]; in the city,
/// whose streets lie lower (Y 22), where the shaft under the circle ends
/// (`level188::FALL_END_Y`).
#[must_use]
pub fn fall_rescue_y(x: f64) -> f64 {
    if level_for_fall_rescue(x) == Some(Level::L188) {
        f64::from(crate::build::level188::FALL_END_Y)
    } else {
        FALL_RESCUE_Y
    }
}

/// Block X/Z/Y floor of a position, as `Location.getBlockX` does.
#[must_use]
pub fn block_of(x: f64, y: f64, z: f64) -> (i32, i32, i32) {
    #[allow(clippy::cast_possible_truncation)]
    (x.floor() as i32, y.floor() as i32, z.floor() as i32)
}

/// How far from an entity's block the server may look for the biome it stands in (the blend of the
/// biome cells around the block), in blocks.
const SPAWN_LOOK: f64 = 6.0;

/// The chunks that must be loaded before an entity is made at this spot. Making one asks for its
/// biome; in a chunk that is not loaded that question comes back to this plugin's generator while
/// the plugin is waiting for the answer, and the whole game waits with it.
#[must_use]
pub fn spawn_chunks(x: f64, z: f64) -> [(i32, i32); 4] {
    let chunk = |v: f64| block_of(v, 0.0, 0.0).0 >> 4;
    let (west, east) = (chunk(x - SPAWN_LOOK), chunk(x + SPAWN_LOOK));
    let (north, south) = (chunk(z - SPAWN_LOOK), chunk(z + SPAWN_LOOK));
    [(west, north), (west, south), (east, north), (east, south)]
}

/// A position with an optional rotation (`Location`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

impl Spot {
    #[must_use]
    pub const fn at(x: f64, y: f64, z: f64) -> Self {
        Self {
            x,
            y,
            z,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

/// The level spawns. Level 0's spawn is the middle of its cleared 24x18 chamber, Level 37's is on
/// the first room's west deck, looking east over the round pool (until a party falls in through the
/// hole), Level 4's is in the open lift, looking out of it into the lift lobby (east, yaw
/// -90).
#[must_use]
pub fn level_spawn(level: Level) -> Spot {
    match level {
        Level::L0 => {
            let (x1, z1, _, _) = level0_spawn_chamber();
            Spot::at(
                f64::from(level.min_x() + x1) + 12.0,
                f64::from(FLOOR_Y + 1),
                f64::from(level.min_z() + z1) + 9.0,
            )
        }
        Level::L37 => Spot {
            x: f64::from(level.min_x() + L37_SPAWN.0) + 0.5,
            y: f64::from(FLOOR_Y + 1),
            z: f64::from(level.min_z() + L37_SPAWN.1) + 0.5,
            yaw: -90.0,
            pitch: 0.0,
        },
        Level::L4 => Spot {
            x: f64::from(level.min_x() + L4_LIFT[0]) + 1.5,
            y: f64::from(FLOOR_Y + 1),
            z: f64::from(level.min_z() + L4_LIFT[1]) + 1.0,
            yaw: -90.0,
            pitch: 0.0,
        },
        // The skywalk's last two blocks in the city, before the arrival tower, looking east.
        Level::L188 => {
            use crate::build::level188::{SKYWALK_END_X, SKYWALK_FLOOR_Y, SKYWALK_Z};
            Spot {
                x: f64::from(SKYWALK_END_X - 2) + 0.5,
                y: f64::from(SKYWALK_FLOOR_Y + 1),
                z: f64::from(SKYWALK_Z) + 0.5,
                yaw: -90.0,
                pitch: 0.0,
            }
        }
    }
}

/// The local corners of Level 0's spawn chamber (24 by 18 from (68, 10)).
#[must_use]
pub const fn level0_spawn_chamber() -> (i32, i32, i32, i32) {
    let spawn_w = 24;
    let spawn_l = 18;
    let x1 = (Level::L0.width() - spawn_w) / 2 - 8;
    let z1 = 10;
    (x1, z1, x1 + spawn_w - 1, z1 + spawn_l - 1)
}

/// Where the original game puts Level 0's four markers: its build of Level 0 has its lodestones
/// there (`build::Look::JAVA`, the tests' reference); the demo has no markers.
pub const L0_JAVA_MARKERS: [(i32, i32); 4] = [(88, 17), (124, 42), (44, 92), (136, 130)];

/// The world block of a puzzle node, as (x, y, z). Level 0's are its events' places
/// (`places::Event::spot`).
#[must_use]
pub fn node_location(level: Level, id: &str) -> Option<(i32, i32, i32)> {
    if level == Level::L0 {
        return crate::places::Event::of(id).map(crate::places::Event::spot);
    }
    let (x, z) = (level.min_x(), level.min_z());
    let (lx, y, lz) = match (level, id) {
        (Level::L37, "valve_1" | "valve_2" | "valve_3" | "valve_4" | "valve_5") => {
            let (lever_x, lever_z, _, _) = valve_anchor(id)?;
            (lever_x, FLOOR_Y + 2, lever_z)
        }
        _ => return None,
    };
    Some((x + lx, y, z + lz))
}

/// A horizontal block face, as Bukkit's `BlockFace` (north is -Z).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    North,
    South,
    East,
    West,
}

impl Face {
    #[must_use]
    pub const fn dx(self) -> i32 {
        match self {
            Self::East => 1,
            Self::West => -1,
            Self::North | Self::South => 0,
        }
    }

    #[must_use]
    pub const fn dz(self) -> i32 {
        match self {
            Self::South => 1,
            Self::North => -1,
            Self::East | Self::West => 0,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::South => "south",
            Self::East => "east",
            Self::West => "west",
        }
    }

    /// The face that looks the other way.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::West => Self::East,
        }
    }

    /// The step `(dx, dz)` to the right of somebody who looks this way: east of north, south
    /// of east, west of south, north of west.
    #[must_use]
    pub const fn right(self) -> (i32, i32) {
        (-self.dz(), self.dx())
    }
}

/// The way a valve's lever looks, away from the wall it hangs on.
#[must_use]
pub fn valve_facing(id: &str) -> Face {
    match id {
        "valve_3" => Face::East,
        "valve_5" => Face::South,
        _ => Face::North,
    }
}

/// `level37ValveAnchorLocal`: the lever's local (x, z) and its support block's. Valve 1 hangs in
/// the middle of the second room's south wall, over its south deck; valve 2 on the Great Basin's
/// south wall, in the middle of the deck east of the channel; valve 3 on the Long Hall's west wall
/// at the causeway's end; valve 4 on the Lane Hall's island pillar; valve 5 on the north siphon's
/// north wall.
#[must_use]
pub fn valve_anchor(id: &str) -> Option<(i32, i32, i32, i32)> {
    let (x, z) = match id {
        "valve_1" => (62, 57),
        "valve_2" => (135, 81),
        "valve_3" => (171, 152),
        "valve_4" => (229, 174),
        "valve_5" => (236, 57),
        _ => return None,
    };
    let facing = valve_facing(id);
    Some((x, z, x - facing.dx(), z - facing.dz()))
}

/// The node at a clicked block (same X and Z, the node's Y or one above). Level 0's events are
/// found as `places::event_at` says.
#[must_use]
pub fn node_at(x: i32, y: i32, z: i32) -> Option<(Level, &'static str)> {
    let level = level_at(x, z)?;
    if level == Level::L0 {
        return crate::places::event_at(x, y, z).map(|e| (Level::L0, e.id()));
    }
    level.nodes().iter().copied().find_map(|id| {
        let (nx, ny, nz) = node_location(level, id)?;
        (nx == x && nz == z && (y == ny || y == ny + 1)).then_some((level, id))
    })
}

// ---------------------------------------------------------------- Level 37

//
// The pools (`design/level-37.md`). Every table is local: (x, z) or a box `[x1, z1, x2, z2]`, both
// ends inside. A room has four walls on its box's sides; a horizontal corridor has walls on its Z
// edges, a vertical one on its X edges.
//
// The first version of the level was the better one, so it was mended, not made again:
// the first room, the second room, the Twin Pools, the marble room, the channels and the east part
// are the first version's again, mended (the whole round pool, the boats' moorings, no ledge one
// block wide beside water, no column that stands on the water). The Great Basin and the Long Hall
// of the later rework stay huge, and five places beside the path lead nowhere.

/// R1 the first room, R2 the second room, R3 the Great Basin, R4 the Twin Pools, R5 the Long Hall,
/// R6 the marble room.
pub const L37_ROOMS: [[i32; 4]; 6] = [
    [10, 10, 44, 44],
    [48, 14, 76, 58],
    [104, 8, 182, 82],
    [96, 108, 154, 148],
    [170, 110, 202, 178],
    [180, 190, 202, 202],
];
/// C1 the canal out of the round pool, C2 and C4 murky channels.
pub const L37_CORRIDORS_H: [[i32; 4]; 3] =
    [[43, 23, 49, 31], [75, 39, 105, 51], [153, 123, 171, 137]];
/// C3 a murky channel, C5 the canal to the marble room.
pub const L37_CORRIDORS_V: [[i32; 4]; 2] = [[118, 81, 130, 109], [188, 177, 202, 191]];
/// The jetty: three wide, from the first room's north deck into the round pool, ending before the
/// hole.
pub const L37_JETTY: [i32; 4] = [26, 15, 28, 21];
/// The moorings: eight slots beside the jetty, four on each side, two blocks apart.
/// Each is water with water on its four sides and air above, and lies north of the way out (the
/// canal's Z 24..30).
pub const L37_MOORINGS: [(i32, i32); 8] = [
    (24, 16),
    (30, 16),
    (24, 18),
    (30, 18),
    (24, 20),
    (30, 20),
    (24, 22),
    (30, 22),
];
/// The Great Basin's six giant pillars: their middle columns. Each is a disc 9 across
/// ([`L37_GIANT_PILLAR_R2`]) from the bed to the ceiling.
pub const L37_GIANT_PILLARS: [(i32, i32); 6] = [
    (119, 33),
    (143, 33),
    (167, 33),
    (119, 57),
    (143, 57),
    (167, 57),
];
pub const L37_GIANT_PILLAR_R2: i32 = 20;
/// The pillar the spiral stair winds round, and the square of the stair's outer radius: the
/// treads are the ring of columns between the pillar and that radius, three wide.
pub const L37_STAIR_PILLAR: (i32, i32) = (143, 57);
pub const L37_STAIR_R2: i32 = 56;
/// The stair's treads: 32 of half a block each, two turns, from the pier's deck up to
/// [`L37_BALCONY_Y`] + 1.
pub const L37_STAIR_TREADS: i32 = 32;
/// The pier out of the Great Basin's south deck to the stair's foot: dry, three wide.
pub const L37_PIER: [i32; 4] = [142, 62, 144, 77];
/// The bridge from the stair's top back to the balcony (its floor; the rails stand on its two
/// outer rows) and the balcony on the south wall. Their floor's layer.
pub const L37_BRIDGE: [i32; 4] = [141, 65, 145, 77];
pub const L37_BALCONY: [i32; 4] = [133, 78, 153, 81];
pub const L37_BALCONY_Y: i32 = FLOOR_Y + 16;
/// The Great Basin's ceiling: 25 blocks over the deck.
pub const L37_GREAT_CEILING_Y: i32 = FLOOR_Y + 26;
/// The dark arch: the tunnel out of the Great Basin's east wall, on the channel's axis. A
/// horizontal corridor of murky water with no light; its last column is the grate's.
pub const L37_TUNNEL: [i32; 4] = [182, 40, 199, 50];
/// The arch's height over the water by the distance from its axis (Z 45).
pub const L37_ARCH: [i32; 5] = [5, 5, 4, 3, 2];
/// The Long Hall's flat ceiling (24 blocks over the deck) and its sawtooth roof: teeth of
/// [`L37_TOOTH`] blocks along Z over `L37_TEETH_Z`, each six glass steps rising southwards and
/// two blocks of flat tile.
pub const L37_LONG_CEILING_Y: i32 = FLOOR_Y + 25;
pub const L37_TEETH_Z: (i32, i32) = (112, 151);
pub const L37_TOOTH: i32 = 8;
/// The Long Hall's balcony over its north deck: its floor's box and layer. Its rail stands on its
/// south row; two ladders on the north wall lead up to it.
pub const L37_LONG_BALCONY: [i32; 4] = [171, 111, 201, 116];
pub const L37_LONG_BALCONY_Y: i32 = FLOOR_Y + 8;
pub const L37_LONG_LADDERS: [(i32, i32); 2] = [(176, 111), (196, 111)];
/// The ladders from the Long Hall's causeway into its clean pool (the column in the water).
pub const L37_WET_LADDERS: [(i32, i32); 2] = [(178, 154), (194, 154)];
/// The portholes' layer and their places along the Long Hall's two long walls (Z).
pub const L37_PORTHOLE_Y: i32 = FLOOR_Y + 2;
pub const L37_PORTHOLES_Z: [i32; 12] = [121, 124, 129, 132, 137, 140, 145, 148, 161, 164, 169, 172];
/// The places that lead nowhere, as rooms with four walls: the Showers, the Shallows, the Drained
/// Pool, the Well. The fifth, the Round Room, is a disc ([`L37_ROUND_ROOM`]).
pub const L37_SIDE_ROOMS: [[i32; 4]; 4] = [
    [20, 50, 48, 60],
    [62, 100, 96, 124],
    [100, 151, 132, 179],
    [181, 94, 191, 104],
];
/// Their ceilings.
pub const L37_SIDE_CEILINGS: [i32; 4] = [FLOOR_Y + 6, FLOOR_Y + 4, CEILING_Y, FLOOR_Y + 32];
/// The Round Room: its middle column, the square of its radius, the square of its pool's radius.
pub const L37_ROUND_ROOM: (i32, i32, i32, i32) = (156, 96, 90, 30);
/// The doorways and passages into the places that lead nowhere, as corridors (horizontal: the
/// Showers' door in the second room's west wall, the Shallows' in the Twin Pools' west wall;
/// vertical: to the Round Room, to the Drained Pool, to the Well). Three high.
pub const L37_PASSAGES_H: [[i32; 4]; 2] = [[48, 53, 48, 57], [96, 108, 96, 112]];
pub const L37_PASSAGES_V: [[i32; 4]; 3] = [
    [154, 82, 158, 87],
    [113, 148, 118, 151],
    [184, 104, 188, 110],
];
pub const L37_PASSAGE_CEILING_Y: i32 = FLOOR_Y + 4;
/// The Drained Pool's bed: dry, three under the deck, with steps of half a block across its
/// whole north end ([`l37_drained_y`]).
pub const L37_DRAINED: [i32; 4] = [105, 156, 127, 174];
/// The place of Level 37's vent: three blocks of the Showers' west end wall at the
/// floor, X, Z from, Z to; the dry floor in front of them is X + 1. The mouth is the middle one
/// (`build::vents`).
pub const L37_VENT_PLACE: (i32, i32, i32) = (20, 54, 56);
/// The level's top layer: the top of the Long Hall's shaft. Level 37's grid has its own height;
/// the other levels end at `BUILD_MAX_Y`.
pub const L37_TOP_Y: i32 = L37_LONG_CEILING_Y + 8;
/// The round pool in the first room's exact middle: its middle column and the square of its
/// radius. 25 across, 2 deep as it was; the deck round it is 4 wide at its narrowest. Every column
/// of the disc is water but the jetty (the first version laid a dry platform, the box X 13..22, Z
/// 17..30, over the pool's west part: a dry corner).
pub const L37_ROUND_POOL: (i32, i32, i32) = (27, 27, 164);
/// The water of R1 to R5 and their channels: `[x1, z1, x2, z2, depth]`. Depth 1 wades and 2 swims
/// (clean), 3 is murky. They are the first version's pools, each widened to the wall wherever it
/// left a ledge one block wide (a channel that needs a boat could be walked round); R3, R5 and the
/// Shallows are the rework's. What a box leaves dry is deck.
const L37_POOLS: [[i32; 5]; 13] = [
    // C1, cut through R1's east deck from the round pool.
    [40, 24, 48, 30, 2],
    // R2: the pool wall to wall east and west, a deck eight deep in the north and four in the south.
    [49, 23, 75, 53, 2],
    // C2.
    [76, 40, 104, 50, 3],
    // R3, a deck four deep at each end.
    [105, 13, 181, 77, 3],
    // The dark arch's tunnel.
    [182, 41, 199, 49, 3],
    // The Shallows: ankle-deep, wall to wall.
    [63, 101, 95, 123, 1],
    // C3, through R3's south deck and R4's north deck.
    [119, 78, 129, 113, 3],
    // R4: the clean pool and the murky pool, side by side as they were; a deck five deep in the
    // north and three in the south.
    [97, 114, 128, 144, 2],
    [129, 114, 153, 144, 3],
    // C4.
    [154, 124, 170, 136, 3],
    // R5: murky, the causeway Z 150..153, clean.
    [171, 115, 201, 149, 3],
    [171, 154, 201, 174, 2],
    // C5, through R5's south deck to the marble room's door.
    [189, 175, 201, 190, 2],
];
/// The columns of the first room, the second room and the Twin Pools, where they stood in the first
/// version: four along each side wall of R1, two on R2's north deck, five along each end of R4's
/// pools. Each is tile from the bed to the ceiling (they stood on the water's surface then).
#[must_use]
pub const fn l37_column(x: i32, z: i32) -> bool {
    ((x == 12 || x == 42) && (z == 15 || z == 23 || z == 31 || z == 39))
        || ((x == 51 || x == 73) && z == 17)
        || (x >= 102 && x <= 146 && (x - 102) % 11 == 0 && (z == 114 || z == 144))
}
/// Whether a column is one of the Great Basin's giant pillars.
#[must_use]
pub const fn l37_giant_pillar(x: i32, z: i32) -> bool {
    let mut i = 0;
    while i < L37_GIANT_PILLARS.len() {
        let (dx, dz) = (x - L37_GIANT_PILLARS[i].0, z - L37_GIANT_PILLARS[i].1);
        if dx * dx + dz * dz <= L37_GIANT_PILLAR_R2 {
            return true;
        }
        i += 1;
    }
    false
}
/// The Long Hall's buttresses: the top layer of the buttress in a column, if one stands there.
/// Each is two blocks wide along Z and four out from its long wall at the bed, one block shorter
/// every two blocks up; one every 8 blocks along both walls, none where C4 comes in or on the
/// causeway.
#[must_use]
pub const fn l37_buttress(x: i32, z: i32) -> Option<i32> {
    let bay = (z - 118).rem_euclid(8);
    if z < 118 || z > 167 || bay > 1 || (z >= 150 && z <= 157) {
        return None;
    }
    let out = if x >= 171 && x <= 174 && (z < 122 || z > 138) {
        x - 170
    } else if x >= 198 && x <= 201 {
        202 - x
    } else {
        return None;
    };
    Some(FLOOR_Y + 10 - 2 * out)
}
/// The Showers' partition walls: two blocks out from each long wall, every 4 blocks.
#[must_use]
pub const fn l37_stall_wall(x: i32, z: i32) -> bool {
    x >= 24 && x <= 44 && x % 4 == 0 && (z == 51 || z == 52 || z == 58 || z == 59)
}
/// A column inside a hall that is solid from the bed up: a column, a giant pillar, a buttress, a
/// partition.
#[must_use]
pub const fn l37_solid(x: i32, z: i32) -> bool {
    l37_column(x, z)
        || l37_giant_pillar(x, z)
        || l37_buttress(x, z).is_some()
        || l37_stall_wall(x, z)
}
/// The layer of the Drained Pool's bed at row `z`: half a block lower every row from its north
/// end (a full block and, on every second row, a slab on it: [`l37_drained_slab`]), then flat.
#[must_use]
pub const fn l37_drained_y(z: i32) -> i32 {
    let step = z - L37_DRAINED[1];
    if step >= 4 {
        FLOOR_Y - 3
    } else {
        FLOOR_Y - 1 - step / 2
    }
}
/// Whether the Drained Pool's row `z` has a slab on its bed: the half steps.
#[must_use]
pub const fn l37_drained_slab(z: i32) -> bool {
    let step = z - L37_DRAINED[1];
    step >= 0 && step <= 4 && step % 2 == 0
}
/// The three holes in the ceiling: the open air of each, the sky straight over it. R1's is over the
/// round pool's middle (in the first version it was not), R4's over its clean pool where it was,
/// R5's over its clean pool. Each is a hole in a ceiling one block thick with a rim of lanterns
/// round it in that ceiling.
pub const L37_SHAFTS: [[i32; 4]; 3] =
    [[23, 23, 31, 31], [113, 119, 125, 129], [180, 159, 192, 169]];
/// The ceiling each hole is in: R1's, the Twin Pools', the Long Hall's.
pub const L37_SHAFT_BASES: [i32; 3] = [L37_HIGH_CEILING_Y, L37_HIGH_CEILING_Y, L37_LONG_CEILING_Y];
/// The layer of the hole a party falls in through (R1's): the first room's ceiling.
pub const L37_SHAFT_TOP_Y: i32 = L37_SHAFT_BASES[0];
/// The column a party falls in through: the middle of R1's hole, over the round pool's
/// middle.
pub const L37_FALL_IN: (i32, i32) = (27, 27);
/// Where a party stands when it comes in today (`level_spawn`): R1's west deck.
pub const L37_SPAWN: (i32, i32) = (12, 27);
/// The level's checkpoints, all on dry floor: the first room's deck, then the block
/// in front of each valve, in order.
pub const L37_CHECKPOINTS: [(i32, i32); 6] = [
    L37_SPAWN,
    (62, 56),
    (135, 80),
    (172, 152),
    (229, 173),
    (236, 58),
];

/// What the water of a column is. The game's water has one look; the two here differ by the biome
/// the generator sets over them (`water_biome_at`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Water {
    /// Turquoise, lit from below, its white bottom seen: a warm sea's water.
    Clean,
    /// Grey-green and unlit, nothing seen under its surface: a swamp's water.
    Murky,
}

// The east part: C6 onwards. Same box rules as the arrays above.

/// The Lane Hall (R7), the Siphon Room's south and north halves (R8a, R8b), the Last Bath (R9).
pub const L37_EAST_ROOMS: [[i32; 4]; 4] = [
    [212, 146, 246, 204],
    [208, 82, 246, 104],
    [208, 56, 246, 76],
    [212, 6, 244, 40],
];
/// C6 from the marble room, then the serpentine's two westward stretches (S2, S4).
pub const L37_EAST_CORRIDORS_H: [[i32; 4]; 3] = [
    [202, 193, 214, 199],
    [220, 120, 230, 124],
    [212, 140, 222, 144],
];
/// The serpentine's S1, S3, S5; the dry way through the dam; C8 to the Last Bath.
pub const L37_EAST_CORRIDORS_V: [[i32; 4]; 5] = [
    [227, 124, 231, 146],
    [219, 124, 223, 140],
    [211, 104, 215, 140],
    [209, 76, 213, 82],
    [225, 40, 231, 56],
];
/// The culvert under the dam: a vertical corridor of deep water, solid above Y 62.
pub const L37_SUBMERGED: [i32; 4] = [225, 76, 231, 82];
/// Clean pools of the new part: [x1, z1, x2, z2, depth]; depth 2 wades, depth 4 swims.
const L37_EAST_POOLS: [[i32; 5]; 6] = [
    [216, 151, 242, 199, 2],
    [222, 83, 234, 96, 4],
    [226, 76, 230, 82, 4],
    [222, 66, 234, 75, 4],
    [226, 42, 230, 54, 2],
    [225, 19, 231, 25, 2],
];
/// The Lane Hall's dry island, where valve 4 stands.
const L37_EAST_DRY: [[i32; 4]; 1] = [[226, 171, 232, 177]];
/// The new part's three grated doorways, local: X from, X to, Z, and the valves that open it
/// (D4 at gate G4, D5 at G5, D6 at G6). The world has air there under a lintel; each party's
/// clients see bars until the party has the valves.
pub const L37_GRATES: [(i32, i32, i32, i32); 3] =
    [(228, 230, 146, 4), (210, 212, 82, 5), (226, 230, 56, 5)];
/// The lowest and highest layer of a grate: the doorway is three blocks high.
pub const L37_GRATE_Y: (i32, i32) = (FLOOR_Y + 1, FLOOR_Y + 3);
/// The Last Bath's basin, local: stepping into it leaves Level 37.
pub const L37_BASIN: [i32; 4] = [225, 19, 231, 25];
/// The Siphon Room's south half, walkable cells: where the culvert hint is read.
const L37_SIPHON_SOUTH: [i32; 4] = [209, 83, 245, 103];

/// A gate: a logical movement plane. The world stays open; the plugin refuses moves. The original
/// game's three gates test only a forward crossing (the old part always runs towards +X or +Z); the
/// new part runs north, so its gates test both directions.
#[derive(Debug, Clone, Copy)]
struct Gate {
    required: i32,
    along_x: bool,
    coordinate: f64,
    secondary_min: f64,
    secondary_max: f64,
    both_ways: bool,
}

const GATES: [Gate; 6] = [
    Gate {
        required: 1,
        along_x: true,
        coordinate: 78.0,
        secondary_min: 39.0,
        secondary_max: 51.0,
        both_ways: false,
    },
    Gate {
        required: 2,
        along_x: false,
        coordinate: 86.0,
        secondary_min: 118.0,
        secondary_max: 130.0,
        both_ways: false,
    },
    Gate {
        required: 3,
        along_x: false,
        coordinate: 180.0,
        secondary_min: 188.0,
        secondary_max: 202.0,
        both_ways: false,
    },
    // G4: the Lane Hall's north doorway (grate D4).
    Gate {
        required: 4,
        along_x: false,
        coordinate: 147.0,
        secondary_min: 227.0,
        secondary_max: 231.0,
        both_ways: true,
    },
    // G5: the dry way's south end (grate D5).
    Gate {
        required: 5,
        along_x: false,
        coordinate: 83.0,
        secondary_min: 209.0,
        secondary_max: 213.0,
        both_ways: true,
    },
    // G6: the Siphon Room's north doorway (grate D6).
    Gate {
        required: 5,
        along_x: false,
        coordinate: 57.0,
        secondary_min: 225.0,
        secondary_max: 231.0,
        both_ways: true,
    },
];

/// Level 37's size in the maps: along X and along Z.
const L37_WIDTH: i32 = 248;
const L37_W: usize = 248;
const L37_L: usize = 208;
/// The biome cells of the maps: 4 x 4 columns each, as the game stores biomes.
const L37_CELLS_W: usize = L37_W / 4;
const L37_CELLS_L: usize = L37_L / 4;

/// The precomputed Level 37 maps: walkable cells, water depth, valves each cell needs, and the
/// biome cells of the murky water.
pub struct L37Maps {
    reachable: Vec<bool>,
    depth: Vec<u8>,
    required: Vec<i8>,
    murky_cells: Vec<bool>,
}

impl L37Maps {
    fn idx(x: i32, z: i32) -> Option<usize> {
        let (ux, uz) = (usize::try_from(x).ok()?, usize::try_from(z).ok()?);
        (ux < L37_W && uz < L37_L).then_some(ux * L37_L + uz)
    }

    /// A column a player can be in: inside a room or a corridor, not in a pillar.
    #[must_use]
    pub fn reachable(&self, x: i32, z: i32) -> bool {
        Self::idx(x, z).is_some_and(|i| self.reachable[i])
    }

    /// `level37WaterDepthLocal`: 0 dry, 1 wading, 2 clean, 3 murky, 4 deep and clean.
    #[must_use]
    pub fn depth(&self, x: i32, z: i32) -> i32 {
        Self::idx(x, z).map_or(0, |i| i32::from(self.depth[i]))
    }

    /// The layer of the block under a column's water: `FLOOR_Y - depth`. `FLOOR_Y` for a dry
    /// column, but in the Drained Pool, whose dry bed lies lower.
    #[must_use]
    pub fn bed_y(&self, x: i32, z: i32) -> i32 {
        let within = |b: [i32; 4]| x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3];
        if within(L37_DRAINED) {
            l37_drained_y(z)
        } else {
            FLOOR_Y - self.depth(x, z)
        }
    }

    /// What the water of a column is: murky where it throws a walker back (depth 3), and in the
    /// Last Bath's basin, the one murky water that takes him; clean everywhere else.
    #[must_use]
    pub fn water(&self, x: i32, z: i32) -> Option<Water> {
        let [bx1, bz1, bx2, bz2] = L37_BASIN;
        match self.depth(x, z) {
            0 => None,
            3 => Some(Water::Murky),
            _ if x >= bx1 && x <= bx2 && z >= bz1 && z <= bz2 => Some(Water::Murky),
            _ => Some(Water::Clean),
        }
    }

    /// Whether the 4 × 4 biome cell is murky. Clean water takes precedence in a mixed cell.
    /// Dry cells extend the murky colour within two blocks where no clean water is nearby.
    #[must_use]
    pub fn murky_cell(&self, x: i32, z: i32) -> bool {
        let (Ok(cx), Ok(cz)) = (usize::try_from(x >> 2), usize::try_from(z >> 2)) else {
            return false;
        };
        cx < L37_CELLS_W && cz < L37_CELLS_L && self.murky_cells[cx * L37_CELLS_L + cz]
    }

    /// `level37RequiredValvesAtLocal`.
    #[must_use]
    pub fn required_valves(&self, x: i32, z: i32) -> i32 {
        Self::idx(x, z).map_or(0, |i| i32::from(self.required[i]).max(0))
    }

    /// Reachable cells the valve BFS never reached (`level37UnassignedProgressCellCount`).
    #[must_use]
    pub fn unassigned_cells(&self) -> usize {
        (0..L37_W * L37_L)
            .filter(|&i| self.reachable[i] && self.required[i] < 0)
            .count()
    }

    /// The maps of the whole level.
    #[must_use]
    pub fn build() -> Self {
        let mut reachable = vec![false; L37_W * L37_L];
        let mut mark = |x1: i32, z1: i32, x2: i32, z2: i32| {
            for x in x1.max(0)..=x2.min(L37_WIDTH - 1) {
                for z in z1.max(0)..=z2.min(207) {
                    if let Some(i) = Self::idx(x, z) {
                        reachable[i] = !l37_solid(x, z);
                    }
                }
            }
        };
        for r in L37_ROOMS
            .iter()
            .chain(&L37_EAST_ROOMS)
            .chain(&L37_SIDE_ROOMS)
        {
            mark(r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1);
        }
        for c in L37_CORRIDORS_H
            .iter()
            .chain(&L37_EAST_CORRIDORS_H)
            .chain(&L37_PASSAGES_H)
            .chain([&L37_TUNNEL])
        {
            mark(c[0], c[1] + 1, c[2], c[3] - 1);
        }
        for c in L37_CORRIDORS_V
            .iter()
            .chain(&L37_EAST_CORRIDORS_V)
            .chain([&L37_SUBMERGED])
            .chain(&L37_PASSAGES_V)
        {
            mark(c[0] + 1, c[1], c[2] - 1, c[3]);
        }
        // The Round Room is a disc.
        let (mx, mz, r2, _) = L37_ROUND_ROOM;
        for x in mx - 10..=mx + 10 {
            for z in mz - 10..=mz + 10 {
                let (dx, dz) = (x - mx, z - mz);
                if dx * dx + dz * dz <= r2 {
                    mark(x, z, x, z);
                }
            }
        }
        let mut maps = Self {
            reachable,
            depth: vec![0; L37_W * L37_L],
            required: vec![-1; L37_W * L37_L],
            murky_cells: vec![false; L37_CELLS_W * L37_CELLS_L],
        };
        for pool in L37_POOLS.iter().chain(&L37_EAST_POOLS) {
            for x in pool[0].max(0)..=pool[2].min(L37_WIDTH - 1) {
                for z in pool[1].max(0)..=pool[3].min(207) {
                    if maps.reachable(x, z) {
                        maps.set_depth(x, z, pool[4]);
                    }
                }
            }
        }
        for (mx, mz, r2, depth) in [
            (L37_ROUND_POOL.0, L37_ROUND_POOL.1, L37_ROUND_POOL.2, 2),
            (L37_ROUND_ROOM.0, L37_ROUND_ROOM.1, L37_ROUND_ROOM.3, 2),
        ] {
            for x in mx - 13..=mx + 13 {
                for z in mz - 13..=mz + 13 {
                    let (dx, dz) = (x - mx, z - mz);
                    if dx * dx + dz * dz <= r2 && maps.reachable(x, z) {
                        maps.set_depth(x, z, depth);
                    }
                }
            }
        }
        for p in L37_EAST_DRY.iter().chain([&L37_JETTY, &L37_PIER]) {
            for x in p[0]..=p[2] {
                for z in p[1]..=p[3] {
                    maps.set_depth(x, z, 0);
                }
            }
        }
        maps.fill_murky_cells();
        maps.fill_required();
        maps
    }

    fn set_depth(&mut self, x: i32, z: i32, depth: i32) {
        if let (Some(i), Ok(d)) = (Self::idx(x, z), u8::try_from(depth)) {
            self.depth[i] = d;
        }
    }

    /// See [`Self::murky_cell`].
    fn fill_murky_cells(&mut self) {
        // Whether a box of columns holds water of a kind.
        let holds = |maps: &Self, x1: i32, z1: i32, x2: i32, z2: i32, kind: Water| {
            (x1..=x2).any(|x| (z1..=z2).any(|z| maps.water(x, z) == Some(kind)))
        };
        let mut cells = vec![false; L37_CELLS_W * L37_CELLS_L];
        for (i, cell) in cells.iter_mut().enumerate() {
            let (cx, cz) = (i / L37_CELLS_L, i % L37_CELLS_L);
            let (Ok(x), Ok(z)) = (i32::try_from(cx * 4), i32::try_from(cz * 4)) else {
                continue;
            };
            let inside = |kind| holds(self, x, z, x + 3, z + 3, kind);
            let near = |kind| holds(self, x - 2, z - 2, x + 5, z + 5, kind);
            *cell = !inside(Water::Clean)
                && (inside(Water::Murky) || (near(Water::Murky) && !near(Water::Clean)));
        }
        self.murky_cells = cells;
    }

    /// One BFS from the spawn cell per valve count.
    fn fill_required(&mut self) {
        let most = i8::try_from(Level::L37.objective_target()).unwrap_or(i8::MAX);
        for completed in 0..=most {
            let mut visited = vec![false; L37_W * L37_L];
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(L37_SPAWN);
            if let Some(i) = Self::idx(L37_SPAWN.0, L37_SPAWN.1) {
                visited[i] = true;
            }
            while let Some((x, z)) = queue.pop_front() {
                if let Some(i) = Self::idx(x, z)
                    && self.required[i] < 0
                {
                    self.required[i] = completed;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    let Some(ni) = Self::idx(nx, nz) else {
                        continue;
                    };
                    if !self.reachable[ni] || visited[ni] {
                        continue;
                    }
                    let gate = gate_requirement_between(
                        f64::from(x) + 0.5,
                        f64::from(z) + 0.5,
                        f64::from(nx) + 0.5,
                        f64::from(nz) + 0.5,
                    );
                    if gate > i32::from(completed) {
                        continue;
                    }
                    visited[ni] = true;
                    queue.push_back((nx, nz));
                }
            }
        }
    }
}

/// The Level 37 maps, built once.
pub fn l37() -> &'static L37Maps {
    static MAPS: OnceLock<L37Maps> = OnceLock::new();
    MAPS.get_or_init(L37Maps::build)
}

/// `level37GateRequirementBetween` (both directions, used by the BFS).
fn gate_requirement_between(from_x: f64, from_z: f64, to_x: f64, to_z: f64) -> i32 {
    for gate in GATES {
        let (fp, tp) = if gate.along_x {
            (from_x, to_x)
        } else {
            (from_z, to_z)
        };
        let crosses = (fp < gate.coordinate && tp >= gate.coordinate)
            || (fp >= gate.coordinate && tp < gate.coordinate);
        if !crosses {
            continue;
        }
        let delta = tp - fp;
        if delta.abs() < 1.0e-9 {
            continue;
        }
        let fraction = (gate.coordinate - fp) / delta;
        let (fs, ts) = if gate.along_x {
            (from_z, to_z)
        } else {
            (from_x, to_x)
        };
        let crossing = fs + (ts - fs) * fraction;
        if crossing >= gate.secondary_min - 0.01 && crossing <= gate.secondary_max + 0.01 {
            return gate.required;
        }
    }
    0
}

/// The valves a move needs that the party does not have (0 = free). A crossing of a closed gate
/// line (within its span +- 0.9) blocks: forward only for the original game's gates, either way for
/// the new part's. So does a destination cell that needs more valves.
#[must_use]
pub fn blocked_gate_local(from_x: f64, from_z: f64, to_x: f64, to_z: f64, completed: i32) -> i32 {
    for gate in GATES {
        if completed >= gate.required {
            continue;
        }
        let (fp, tp) = if gate.along_x {
            (from_x, to_x)
        } else {
            (from_z, to_z)
        };
        let forward = fp < gate.coordinate && tp >= gate.coordinate;
        let backward = fp >= gate.coordinate && tp < gate.coordinate;
        if !(forward || (gate.both_ways && backward)) {
            continue;
        }
        let delta = tp - fp;
        if delta.abs() < 1.0e-9 {
            continue;
        }
        let fraction = (gate.coordinate - fp) / delta;
        let (fs, ts) = if gate.along_x {
            (from_z, to_z)
        } else {
            (from_x, to_x)
        };
        let crossing = fs + (ts - fs) * fraction;
        if crossing >= gate.secondary_min - 0.9 && crossing <= gate.secondary_max + 0.9 {
            return gate.required;
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    let destination = l37().required_valves(to_x.floor() as i32, to_z.floor() as i32);
    if destination > completed {
        destination
    } else {
        0
    }
}

/// [`blocked_gate_local`] in world coordinates; 0 when the destination is not in Level 37.
#[must_use]
pub fn blocked_gate(from: (f64, f64), to: (f64, f64), completed: i32) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    if level_at(to.0.floor() as i32, to.1.floor() as i32) != Some(Level::L37) {
        return 0;
    }
    let (mx, mz) = (f64::from(Level::L37.min_x()), f64::from(Level::L37.min_z()));
    blocked_gate_local(from.0 - mx, from.1 - mz, to.0 - mx, to.1 - mz, completed)
}

/// `level37CeilingYLocal`: the layer of a column's ceiling block. The first room, the Twin Pools,
/// the Lane Hall and both halves of the Siphon Room have the high ceiling, Y 76, as they had; the
/// Great Basin's and the Long Hall's are their own (the Long Hall's teeth rise by one a block);
/// the Round Room's is a low dome; each place that leads nowhere has its own; the arch's tunnel a
/// vault; the passages are three high; the rest is low.
#[must_use]
pub fn l37_ceiling_y(x: i32, z: i32) -> i32 {
    let inside = |r: [i32; 4]| x > r[0] && x < r[2] && z > r[1] && z < r[3];
    let d2 = |mx: i32, mz: i32| (x - mx) * (x - mx) + (z - mz) * (z - mz);
    let round = d2(L37_ROUND_ROOM.0, L37_ROUND_ROOM.1);
    if round <= L37_ROUND_ROOM.2 {
        return FLOOR_Y
            + match round {
                ..=9 => 11,
                ..=25 => 10,
                ..=49 => 9,
                ..=72 => 8,
                _ => 7,
            };
    }
    if inside(L37_ROOMS[2]) {
        return L37_GREAT_CEILING_Y;
    }
    if inside(L37_ROOMS[4]) {
        let tooth = (z - L37_TEETH_Z.0).rem_euclid(L37_TOOTH);
        return if z >= L37_TEETH_Z.0 && z <= L37_TEETH_Z.1 && tooth <= 5 {
            L37_LONG_CEILING_Y + tooth
        } else {
            L37_LONG_CEILING_Y
        };
    }
    let high = [
        L37_ROOMS[0],
        L37_ROOMS[3],
        L37_EAST_ROOMS[0],
        L37_EAST_ROOMS[1],
        L37_EAST_ROOMS[2],
    ];
    if high.into_iter().any(inside) {
        return L37_HIGH_CEILING_Y;
    }
    for (room, ceiling) in L37_SIDE_ROOMS.into_iter().zip(L37_SIDE_CEILINGS) {
        if inside(room) {
            return ceiling;
        }
    }
    let [x1, z1, x2, z2] = L37_TUNNEL;
    if x >= x1 && x <= x2 && z > z1 && z < z2 {
        let from_axis = usize::try_from((z - (z1 + z2) / 2).abs()).unwrap_or(0);
        return FLOOR_Y + 1 + L37_ARCH[from_axis.min(L37_ARCH.len() - 1)];
    }
    let passage = L37_PASSAGES_H
        .iter()
        .any(|c| x >= c[0] && x <= c[2] && z > c[1] && z < c[3])
        || L37_PASSAGES_V
            .iter()
            .any(|c| x > c[0] && x < c[2] && z >= c[1] && z <= c[3]);
    if passage {
        return L37_PASSAGE_CEILING_Y;
    }
    CEILING_Y
}

/// Recovery and pressure use the same cell as the biome generator. The Last Bath's
/// shallow murky basin is the exit, so only the depth-three water can trigger recovery.
#[must_use]
pub fn is_l37_dangerous_water(block_x: i32, block_y: i32, block_z: i32) -> bool {
    if level_at(block_x, block_z) != Some(Level::L37) {
        return false;
    }
    let (lx, lz) = (block_x - Level::L37.min_x(), block_z - Level::L37.min_z());
    let maps = l37();
    maps.depth(lx, lz) == 3
        && maps.murky_cell(lx, lz)
        && block_y > maps.bed_y(lx, lz)
        && block_y <= FLOOR_Y
}

/// The biome the generator sets over a world column for its water's colour (`design/level-37.md`):
/// `Murky` over Level 37's murky water (a swamp), `Clean` over the rest of Level 37 (a warm sea),
/// `None` outside Level 37. A biome is stored for 4 × 4 columns. The generator and
/// `is_l37_dangerous_water` use the same cell, including at the mixed pool edges.
#[must_use]
pub fn water_biome_at(world_x: i32, world_z: i32) -> Option<Water> {
    let (x, z) = (world_x - Level::L37.min_x(), world_z - Level::L37.min_z());
    (x >= 0 && x < L37_WIDTH && z >= 0 && z < Level::L37.length()).then(|| {
        if l37().murky_cell(x, z) {
            Water::Murky
        } else {
            Water::Clean
        }
    })
}

/// The cell has designed water (any Y).
#[must_use]
pub fn is_l37_designed_water(block_x: i32, block_z: i32) -> bool {
    level_at(block_x, block_z) == Some(Level::L37)
        && l37().depth(block_x - Level::L37.min_x(), block_z - Level::L37.min_z()) > 0
}

/// The local X/Z of a world position in Level 37, if it is in Level 37.
fn local37(x: f64, z: f64) -> Option<(f64, f64)> {
    #[allow(clippy::cast_possible_truncation)]
    let inside = level_at(x.floor() as i32, z.floor() as i32) == Some(Level::L37);
    inside.then(|| {
        (
            x - f64::from(Level::L37.min_x()),
            z - f64::from(Level::L37.min_z()),
        )
    })
}

/// The exit of Level 37 (moved from where the original game had it): the Last Bath's basin, local X
/// 225.0..232.0, Z 19.0..26.0.
#[must_use]
pub fn is_l37_final_room(x: f64, z: f64) -> bool {
    let [x1, z1, x2, z2] = L37_BASIN;
    local37(x, z).is_some_and(|(lx, lz)| {
        lx >= f64::from(x1)
            && lx < f64::from(x2 + 1)
            && lz >= f64::from(z1)
            && lz < f64::from(z2 + 1)
    })
}

/// The Siphon Room's south half, where the dam stands and the culvert begins.
#[must_use]
pub fn is_l37_siphon_south(x: f64, z: f64) -> bool {
    let [x1, z1, x2, z2] = L37_SIPHON_SOUTH;
    local37(x, z).is_some_and(|(lx, lz)| {
        lx >= f64::from(x1)
            && lx < f64::from(x2 + 1)
            && lz >= f64::from(z1)
            && lz < f64::from(z2 + 1)
    })
}

/// A local position in the new part (local X 202 and east: C6 onwards).
#[must_use]
pub fn is_l37_new_part(x: f64, z: f64) -> bool {
    local37(x, z).is_some_and(|(lx, _)| lx >= 202.0)
}

/// `level37CheckpointValveId`: the remembered valve if its number equals the party's progress,
/// else the valve of that progress. Both name the same valve, so the progress decides.
#[must_use]
pub fn checkpoint_valve(progress: i32) -> Option<&'static str> {
    match progress.clamp(0, 5) {
        5 => Some("valve_5"),
        4 => Some("valve_4"),
        3 => Some("valve_3"),
        2 => Some("valve_2"),
        1 => Some("valve_1"),
        _ => None,
    }
}

// ---------------------------------------------------------------- Level 4
//
// The office (`design/level-4.md`): two storeys of an office building. Every table here is
// local (x, z) or a local box `[x1, z1, x2, z2]`, both ends inside; `l4_world` gives the world's.

/// The lower floor's ceiling layer: its carpet is `FLOOR_Y`, four blocks of air, then this.
pub const L4_CEILING_Y: i32 = FLOOR_Y + 5;
/// The upper floor's carpet and ceiling layers, four blocks of air between them.
pub const L4_UPPER_FLOOR_Y: i32 = FLOOR_Y + 8;
pub const L4_UPPER_CEILING_Y: i32 = FLOOR_Y + 13;

/// The lower floor: one plate with its outer wall on the box's sides. The wall of its east side
/// (local X 207, world X 719) is the level's east face, a flat wall up to `L4_UPPER_CEILING_Y`.
pub const L4_PLATE: [i32; 4] = [16, 8, 207, 199];
/// The core in the plate's middle: a solid mass with the lift lobby, the lifts and the copy room in it.
pub const L4_CORE: [i32; 4] = [96, 88, 127, 119];
/// The ring: the corridor, 4 wide, around the core. Its outer wall stands one block outside this box.
pub const L4_RING: [i32; 4] = [92, 84, 131, 123];
/// The lift lobby's floor, open to the ring at its south end. A checkpoint.
pub const L4_LIFT_LOBBY: [i32; 4] = [106, 105, 117, 119];
/// The floor of the one lift that stands open, in the lobby's west wall: the way in (`level_spawn`).
pub const L4_LIFT: [i32; 4] = [102, 108, 104, 109];
/// The lift's own light, in its low ceiling: local (x, y, z).
pub const L4_LIFT_LIGHT: (i32, i32, i32) = (103, FLOOR_Y + 4, 108);
/// The three lifts that are shut and dead: the two columns of each one's doors, 3 high from the floor.
pub const L4_DEAD_LIFTS: [[(i32, i32); 2]; 3] = [
    [(105, 114), (105, 115)],
    [(118, 108), (118, 109)],
    [(118, 114), (118, 115)],
];
/// The thick part of the wall north of the camp's room, with the camp's vent in it (see
/// `build::vents`): the camp's own north wall is Z 30. No ceiling light stands over it.
pub const L4_CAMP_BUTTRESS: [i32; 4] = [151, 26, 157, 29];
/// The copy room's floor, in the core's north part; its doorway is in the ring's north side.
pub const L4_COPY_ROOM: [i32; 4] = [100, 90, 123, 99];
/// The core's two locked stair doors (nothing is behind them): the door's two columns, and the way
/// one would walk through it.
pub const L4_LOCKED_DOORS: [([(i32, i32); 2], Face); 2] = [
    ([(96, 112), (96, 113)], Face::East),
    ([(127, 94), (127, 95)], Face::West),
];

/// One of Level 4's four exits: an arm of the cross, the door at its outer end, the sign over the
/// door and the dark lobby behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct L4Exit {
    /// The way the arm runs, from the ring to its door.
    pub face: Face,
    /// The arm's floor from the ring's outer wall (whose opening is its first row) to the door.
    pub arm: [i32; 4],
    /// The door's two columns. The door is the two blocks over the floor; the sign is the block
    /// over each of them, at `L4_SIGN_Y`.
    pub door: [(i32, i32); 2],
    /// The dark lobby's floor behind the door, 3 deep.
    pub lobby: [i32; 4],
}

impl L4Exit {
    /// The four floor blocks of the ring from which one looks down this arm: the ring's row that
    /// faces the arm's mouth.
    #[must_use]
    pub const fn ring_end(&self) -> [(i32, i32); 4] {
        let [x1, z1, x2, z2] = L4_RING;
        let [ax1, az1, _, _] = self.arm;
        match self.face {
            Face::West => [(x1, az1), (x1, az1 + 1), (x1, az1 + 2), (x1, az1 + 3)],
            Face::East => [(x2, az1), (x2, az1 + 1), (x2, az1 + 2), (x2, az1 + 3)],
            Face::North => [(ax1, z1), (ax1 + 1, z1), (ax1 + 2, z1), (ax1 + 3, z1)],
            Face::South => [(ax1, z2), (ax1 + 1, z2), (ax1 + 2, z2), (ax1 + 3, z2)],
        }
    }
}

/// The layer of the exit signs: the block over each door block.
pub const L4_SIGN_Y: i32 = FLOOR_Y + 3;

/// The four exits: west, east, north, south. The east one ends inside the plate (its door stands in
/// a wall of its own at local X 203 and its lobby is the three blocks before the outer wall), so
/// that nothing of Level 4 stands east of local X 207; the other three lobbies stand outside the
/// plate's wall, inside the level's box.
pub const L4_EXITS: [L4Exit; 4] = [
    L4Exit {
        face: Face::West,
        arm: [17, 102, 91, 105],
        door: [(16, 103), (16, 104)],
        lobby: [13, 102, 15, 105],
    },
    L4Exit {
        face: Face::East,
        arm: [132, 102, 202, 105],
        door: [(203, 103), (203, 104)],
        lobby: [204, 102, 206, 105],
    },
    L4Exit {
        face: Face::North,
        arm: [110, 9, 113, 83],
        door: [(111, 8), (112, 8)],
        lobby: [110, 5, 113, 7],
    },
    L4Exit {
        face: Face::South,
        arm: [110, 124, 113, 198],
        door: [(111, 199), (112, 199)],
        lobby: [110, 200, 113, 202],
    },
];

/// The survey's camp in the north-east field: a meeting room of glass, its walls on this box's sides
/// and its north wall solid. Its doorway is in the south wall.
pub const L4_CAMP: [i32; 4] = [150, 30, 161, 38];
/// The camp's three notes: the block of the north wall each one hangs on, local (x, y, z). A reader
/// stands south of it.
pub const L4_NOTES: [(i32, i32, i32); 3] = [
    (154, FLOOR_Y + 2, 30),
    (156, FLOOR_Y + 2, 30),
    (158, FLOOR_Y + 2, 30),
];
/// The camp's three cases (lodestones on the floor), which hold the camp's juice.
pub const L4_CASES: [(i32, i32); 3] = [(160, 33), (160, 34), (160, 36)];

/// The nine photocopiers along the south-west field's south wall, and the one that still hums.
pub const L4_COPIERS: [(i32, i32); 9] = [
    (28, 198),
    (36, 198),
    (44, 198),
    (52, 198),
    (60, 198),
    (68, 198),
    (76, 198),
    (84, 198),
    (92, 198),
];
pub const L4_HUMMING_COPIER: (i32, i32) = L4_COPIERS[4];

/// What a juice station of Level 4 looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum L4Station {
    /// A water cooler: a cauldron on the floor with its jug, a block of light blue glass, on it.
    Cooler,
    /// A vending machine, two blocks high; the station is its lower block.
    Machine,
}

/// The ten juice stations, each on the floor (the block at `FLOOR_Y + 1`): six water coolers (the
/// lift lobby's, the copy room's, one in each field) and the canteen's four vending machines.
pub const L4_STATIONS: [(i32, i32, L4Station); 10] = [
    (117, 105, L4Station::Cooler),
    (101, 90, L4Station::Cooler),
    (57, 56, L4Station::Cooler),
    (169, 72, L4Station::Cooler),
    (57, 152, L4Station::Cooler),
    (153, 152, L4Station::Cooler),
    (188, 163, L4Station::Machine),
    (189, 163, L4Station::Machine),
    (190, 163, L4Station::Machine),
    (191, 163, L4Station::Machine),
];

/// The stair's box, both storeys, its walls on the box's sides. Sealed from the lower floor: a
/// player comes to its foot from an exit's dark lobby.
pub const L4_STAIR: [i32; 4] = [184, 164, 199, 179];
/// The stair's foot: a dark lobby on the lower floor. A checkpoint.
pub const L4_STAIR_FOOT: [i32; 4] = [185, 165, 198, 168];
/// The stair's top landing (carpet at `L4_UPPER_FLOOR_Y`); its door leads north to the hall.
pub const L4_STAIR_TOP: [i32; 4] = [185, 165, 198, 167];
/// The short corridor from the stair's top to the hall's south door (upper floor).
pub const L4_STAIR_CORRIDOR: [i32; 4] = [190, 160, 193, 163];

/// The conference hall (upper floor), its west, north and south walls on the box's sides and the
/// level's east face as its east wall.
pub const L4_HALL: [i32; 4] = [186, 64, 206, 159];
/// The hall's floor: where a player in the hall stands (carpet at `L4_UPPER_FLOOR_Y`).
pub const L4_HALL_FLOOR: [i32; 4] = [187, 65, 206, 158];
/// The hall's two doorways, 3 high: from the stair (south) and into the skywalk lobby (north).
pub const L4_HALL_SOUTH_DOOR: [i32; 4] = [190, 159, 193, 159];
pub const L4_HALL_NORTH_DOOR: [i32; 4] = [201, 64, 202, 64];
/// The hall's table, 80 blocks long, with a chair every 2 blocks on both sides.
pub const L4_TABLE: [i32; 4] = [196, 72, 197, 151];
/// The window nobody painted: glass in the level's east face, local X, Z from..to, Y from..to.
/// The blinds are these blocks shown as `palette::BLINDS` to a party.
pub const L4_WINDOW_X: i32 = 207;
pub const L4_WINDOW_Z: [i32; 2] = [68, 155];
pub const L4_WINDOW_Y: [i32; 2] = [L4_UPPER_FLOOR_Y + 1, L4_UPPER_FLOOR_Y + 3];
/// The blinds' two cords: chains hanging from the hall's ceiling, by the south door and at the north
/// end; local (x, z), links from `L4_CORD_Y[0]` to `L4_CORD_Y[1]`.
pub const L4_CORDS: [(i32, i32); 2] = [(194, 158), (200, 65)];
pub const L4_CORD_Y: [i32; 2] = [L4_UPPER_FLOOR_Y + 2, L4_UPPER_FLOOR_Y + 4];

/// The skywalk lobby (upper floor), north of the hall. A checkpoint.
pub const L4_SKYWALK_LOBBY: [i32; 4] = [196, 56, 206, 63];
pub const L4_SKYWALK_LOBBY_FLOOR: [i32; 4] = [197, 57, 206, 63];
/// The skywalk's mouth in the level's east face: an opening 3 wide (Z from..to) and 3 high over the
/// carpet, in a glass frame one block thick around it, no door. The skywalk's middle line is
/// `L4_MOUTH_MID_Z`; its carpet is `L4_UPPER_FLOOR_Y`. Level 188 begins at the next block east.
pub const L4_MOUTH_X: i32 = 207;
pub const L4_MOUTH_Z: [i32; 2] = [59, 61];
pub const L4_MOUTH_Y: [i32; 2] = [L4_UPPER_FLOOR_Y + 1, L4_UPPER_FLOOR_Y + 3];
pub const L4_MOUTH_MID_Z: i32 = 60;

/// The lights of the upper floor, in its ceiling (`L4_UPPER_CEILING_Y`): one over the stair, two in
/// the skywalk lobby. The hall has none.
pub const L4_UPPER_LIGHTS: [(i32, i32); 3] = [(191, 175), (199, 60), (204, 60)];

/// The hall's dark fittings, local (x, z), in its ceiling at `L4_UPPER_CEILING_Y`: two
/// rows along the table, 5 blocks in from the west wall and from the window, one every 8 blocks.
/// They are `palette::HALL_LIGHT_OFF` and give no light, so with the blinds up the hall is lit red
/// by the city alone. While a party's blinds are down, the code shows that party's players
/// `L4_HALL_LIGHT_LIT` at every one of them by packets, and the dark block again when the blinds
/// rise; the client relights for the change, and the hall turns white.
pub const L4_HALL_LIGHTS: [(i32, i32); 24] = {
    let mut out = [(0, 0); 24];
    let (mut i, mut z) = (0, 69);
    while i < 24 {
        out[i] = (191, z);
        out[i + 1] = (202, z);
        i += 2;
        z += 8;
    }
    out
};
/// What the code shows at each of `L4_HALL_LIGHTS` while the blinds are down: the level's own
/// ceiling light, `minecraft:pearlescent_froglight` (light 15; the pack draws its end as the white
/// panel, `broomsl4_light`).
pub const L4_HALL_LIGHT_LIT: u8 = crate::palette::PEARLESCENT_FROGLIGHT;

/// The three checkpoints, where a player stands (local block x, feet y, block z): the lift lobby,
/// the stair's foot, the skywalk lobby.
pub const L4_CHECKPOINTS: [(i32, i32, i32); 3] = [
    (112, FLOOR_Y + 1, 112),
    (191, FLOOR_Y + 1, 166),
    (201, L4_UPPER_FLOOR_Y + 1, 60),
];

/// A local block of Level 4 in the world.
#[must_use]
pub const fn l4_world((x, y, z): (i32, i32, i32)) -> (i32, i32, i32) {
    (Level::L4.min_x() + x, y, Level::L4.min_z() + z)
}

const fn in_box(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// Whether a local column is open floor of one of the four fields: inside the plate's wall and
/// outside the ring with its wall, the arms with their walls and the stair.
#[must_use]
pub const fn l4_field(x: i32, z: i32) -> bool {
    let [x1, z1, x2, z2] = L4_PLATE;
    let [rx1, rz1, rx2, rz2] = L4_RING;
    let inside = x > x1 && x < x2 && z > z1 && z < z2;
    let ring = x >= rx1 - 1 && x <= rx2 + 1 && z >= rz1 - 1 && z <= rz2 + 1;
    let band_x = z >= L4_EXITS[0].arm[1] - 1 && z <= L4_EXITS[0].arm[3] + 1;
    let band_z = x >= L4_EXITS[2].arm[0] - 1 && x <= L4_EXITS[2].arm[2] + 1;
    inside && !ring && !band_x && !band_z && !in_box(L4_STAIR, x, z)
}

/// The columns of the open floor: one at every crossing of the plate's grid of 8, out in the fields
/// (none inside the camp's room).
#[must_use]
pub const fn l4_column(x: i32, z: i32) -> bool {
    l4_field(x, z)
        && (x - L4_PLATE[0]) % 8 == 0
        && (z - L4_PLATE[1]) % 8 == 0
        && !in_box(L4_CAMP, x, z)
}

/// The painted windows of the lower floor: in the plate's outer wall, 2 wide every 4 blocks and 2
/// high (`FLOOR_Y + 2` and `+ 3`), none beside an exit's door.
#[must_use]
pub const fn l4_window(x: i32, z: i32) -> bool {
    let [x1, z1, x2, z2] = L4_PLATE;
    let along_z =
        (x == x1 || x == x2) && z >= z1 + 2 && z <= z2 - 2 && z % 4 >= 2 && !(z >= 100 && z <= 107);
    let along_x =
        (z == z1 || z == z2) && x >= x1 + 2 && x <= x2 - 2 && x % 4 >= 2 && !(x >= 108 && x <= 115);
    along_z || along_x
}

/// A number from a column, the same in every build: which lights are dead, which partitions are gone.
#[must_use]
pub const fn l4_hash(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = x.unsigned_abs().wrapping_mul(0x9E37_79B1)
        ^ z.unsigned_abs().wrapping_mul(0x85EB_CA77)
        ^ salt.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h
}

/// The ceiling lights of the lower floor (in `L4_CEILING_Y`): `Some(true)` is a light, `Some(false)`
/// a dead one (a plain ceiling tile in the world), `None` no light's place. The fields have one
/// on a grid of 4 by 8 and one in six of those is dead; the lift lobby (nine, the ones that flicker
/// on arrival), the copy room, the ring and the arms have their own, none dead. An arm has one every
/// 16 blocks, the nearest 4 blocks before its door, so that its sign is seen lit or dark.
#[must_use]
pub const fn l4_light(x: i32, z: i32) -> Option<bool> {
    if l4_lobby_light(x, z) {
        return Some(true);
    }
    let copy_room = z == 94 && (x == 106 || x == 118);
    let [rx1, rz1, rx2, rz2] = L4_RING;
    let ring_x = (x == rx1 + 1 || x == rx2 - 1)
        && (z == rz1 + 1 || z == rz2 - 1 || (z > rz1 + 3 && z < rz2 - 3 && z % 8 == 2));
    let ring_z = (z == rz1 + 1 || z == rz2 - 1) && x > rx1 + 3 && x < rx2 - 3 && x % 8 == 2;
    let west_east =
        l4_arm_light(16, x) && x > 16 && x < 91 || l4_arm_light(203, x) && x > 132 && x < 203;
    let north_south =
        l4_arm_light(8, z) && z > 8 && z < 83 || l4_arm_light(199, z) && z > 124 && z < 199;
    let arm = (z == 103 && west_east) || (x == 111 && north_south);
    if copy_room || ring_x || ring_z || arm {
        return Some(true);
    }
    // A field's grid; none over the glass walls of the camp's room or over its buttress.
    let c = L4_CAMP;
    let camp_wall = in_box(c, x, z) && (x == c[0] || x == c[2] || z == c[1] || z == c[3])
        || in_box(L4_CAMP_BUTTRESS, x, z);
    if l4_field(x, z) && !camp_wall && x % 4 == 2 && z % 8 == 4 {
        return Some(l4_hash(x, z, 1) % 6 != 0);
    }
    None
}

/// An arm's lights: 4, 20, 36, 52 and 68 blocks before its door (at `door` along the arm), on its
/// second row.
const fn l4_arm_light(door: i32, at: i32) -> bool {
    let d = (at - door).abs();
    d >= 4 && d <= 68 && (d - 4) % 16 == 0
}

/// The lift lobby's nine lights (three by three), the ones a party sees flicker on when it arrives.
#[must_use]
pub const fn l4_lobby_light(x: i32, z: i32) -> bool {
    matches!(x, 107 | 111 | 115) && matches!(z, 107 | 112 | 117)
}

/// The lift lobby's nine lights as world blocks, for the flicker on arrival.
#[must_use]
pub fn l4_lobby_lights() -> Vec<(i32, i32, i32)> {
    let mut out = Vec::new();
    for x in [107, 111, 115] {
        for z in [107, 112, 117] {
            out.push(l4_world((x, L4_CEILING_Y, z)));
        }
    }
    out
}

fn local4(x: f64, z: f64) -> Option<(f64, f64)> {
    #[allow(clippy::cast_possible_truncation)]
    (level_at(x.floor() as i32, z.floor() as i32) == Some(Level::L4)).then(|| {
        (
            x - f64::from(Level::L4.min_x()),
            z - f64::from(Level::L4.min_z()),
        )
    })
}

/// Where Level 4 ends for a party whose exit is open: the skywalk lobby's floor, upstairs (on foot
/// into the city).
#[must_use]
pub fn is_l4_completion_room(x: f64, y: f64, z: f64) -> bool {
    let b = L4_SKYWALK_LOBBY_FLOOR;
    local4(x, z).is_some_and(|(lx, lz)| {
        y >= f64::from(L4_UPPER_FLOOR_Y + 1)
            && y < f64::from(L4_UPPER_CEILING_Y)
            && (f64::from(b[0])..f64::from(b[2] + 1)).contains(&lx)
            && (f64::from(b[1])..f64::from(b[3] + 1)).contains(&lz)
    })
}

// ---------------------------------------------------------------- Reality: the office

/// "Reality" (new for Backrooms Demo: it stands for the original game's world) is one room, the
/// office, with void around it: where `/backrooms exit` goes, and where the story's last door leads.
/// A wall in the middle of its south wall (Z -321), Y 65..67, is "wrong" and leads back into the
/// Backrooms. It stands far north of every place of the Backrooms.
pub const OFFICE_MIN_X: i32 = 73;
pub const OFFICE_MAX_X: i32 = 87;
pub const OFFICE_MIN_Z: i32 = -331;
pub const OFFICE_MAX_Z: i32 = -321;
pub const OFFICE_FLOOR_Y: i32 = 64;
pub const OFFICE_CEILING_Y: i32 = 69;
pub const OFFICE_GLITCH_MIN_X: i32 = 79;
pub const OFFICE_GLITCH_MAX_X: i32 = 81;

/// Where the office's players stand: the middle, facing the south wall (yaw 0 faces +Z).
#[must_use]
pub fn office_spawn() -> Spot {
    Spot::at(80.5, f64::from(OFFICE_FLOOR_Y + 1), -326.5)
}

/// The world spawn block: Level 0's spawn (`setworldspawn` takes block coordinates). A new client
/// loads the yellow rooms first, and the game puts every new player into the Backrooms at once
/// (`start`), so nobody begins in a small room not knowing what to do.
pub const WORLD_SPAWN: (i32, i32, i32) = (80, FLOOR_Y + 1, 19);

/// The console command that makes Level 0's spawn the world spawn.
#[must_use]
pub fn setworldspawn_command() -> String {
    let (x, y, z) = WORLD_SPAWN;
    format!("setworldspawn {x} {y} {z}")
}

/// Whether the world spawn still has to be set. The server saves it with the world, so it is set
/// only on a new world: a later boot or reload has nothing to write and nothing to say.
#[must_use]
pub fn needs_world_spawn(current: (i32, i32, i32)) -> bool {
    current != WORLD_SPAWN
}

/// Level 37's currents: the places where water runs and is heard running; everywhere
/// else the level's water lies still. One: the culvert under the dam between the two siphons,
/// where the south pool's water goes under to the north one, at the water's surface.
#[must_use]
pub fn l37_currents() -> [(f64, f64, f64); 1] {
    [(
        f64::from(Level::L37.min_x() + 228) + 0.5,
        f64::from(FLOOR_Y),
        f64::from(Level::L37.min_z() + 79) + 0.5,
    )]
}

/// Where Level 37's serpentine doubles back (S3 and S5), the water behind the corridor's east wall
/// is heard before it is seen: the spot inside that wall, level with a player at `(x, z)`. `None`
/// anywhere else.
#[must_use]
pub fn hidden_water(x: f64, z: f64) -> Option<(f64, f64, f64)> {
    let local = x - f64::from(Level::L37.min_x());
    [L37_EAST_CORRIDORS_V[1], L37_EAST_CORRIDORS_V[2]]
        .into_iter()
        .find(|c| {
            local >= f64::from(c[0] + 1)
                && local < f64::from(c[2])
                && z >= f64::from(c[1])
                && z < f64::from(c[3] + 1)
        })
        .map(|c| {
            (
                f64::from(Level::L37.min_x() + c[2]) + 0.5,
                f64::from(FLOOR_Y + 2) + 0.5,
                z,
            )
        })
}

/// Feet in reality's room, the office: inside its walls (the walls included, so pushing into the
/// wrong wall still counts), from the floor's top to below the ceiling.
#[must_use]
pub const fn in_office_room(block_x: i32, block_y: i32, block_z: i32) -> bool {
    block_x >= OFFICE_MIN_X
        && block_x <= OFFICE_MAX_X
        && block_z >= OFFICE_MIN_Z
        && block_z <= OFFICE_MAX_Z
        && block_y > OFFICE_FLOOR_Y
        && block_y < OFFICE_CEILING_Y
}

/// The player pushes against the office's wrong wall: centre within 0.35 of
/// its face (a player is 0.6 wide, so 0.3 means touching), X over the wall, feet at the floor.
#[must_use]
pub fn is_office_noclip(x: f64, y: f64, z: f64) -> bool {
    let face = f64::from(OFFICE_MAX_Z);
    let over = |min: i32, max: i32| x >= f64::from(min) && x < f64::from(max + 1);
    z >= face - 0.35
        && z < face + 1.0
        && over(OFFICE_GLITCH_MIN_X, OFFICE_GLITCH_MAX_X)
        && y >= f64::from(OFFICE_FLOOR_Y + 1)
        && y < f64::from(OFFICE_FLOOR_Y + 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S3 and S5 are the two stretches that double back, and the sound comes from inside the east
    /// wall of the one he is in, level with him. S1, S2, S4 and the rooms are quiet.
    #[test]
    fn the_hidden_water_is_heard_where_the_serpentine_doubles_back() {
        let m = f64::from(Level::L37.min_x());
        let (x, y, z) = hidden_water(m + 221.5, 130.5).expect("S3");
        assert_eq!((x, z), (m + 223.5, 130.5), "S3's east wall");
        assert_eq!(y, f64::from(FLOOR_Y + 2) + 0.5);
        let (x, _, z) = hidden_water(m + 213.5, 110.5).expect("S5");
        assert_eq!((x, z), (m + 215.5, 110.5), "S5's east wall");
        for (lx, lz, what) in [
            (229.5, 130.5, "S1"),
            (225.5, 122.5, "S2"),
            (217.5, 142.5, "S4"),
            (220.5, 100.5, "the Siphon Room"),
        ] {
            assert_eq!(hidden_water(m + lx, lz), None, "{what}");
        }
        assert_eq!(hidden_water(221.5, 130.5), None, "another level's X");
    }

    /// The world spawn is Level 0's spawn, so a new client loads the yellow rooms first and never the
    /// office; it is set once, only while it is not there yet (an older world had it in the office).
    #[test]
    fn the_world_spawn_is_level_0s_spawn_and_set_only_when_it_is_not() {
        assert_eq!(WORLD_SPAWN, (80, 65, 19));
        assert_eq!(setworldspawn_command(), "setworldspawn 80 65 19");
        assert!(needs_world_spawn((0, 64, 0)), "a new world");
        assert!(
            needs_world_spawn((80, 65, -37)),
            "a world whose spawn was the office"
        );
        assert!(!needs_world_spawn((80, 65, 19)), "already Level 0");
        let (x, _, z) = WORLD_SPAWN;
        assert_eq!(level_at(x, z), Some(Level::L0));
        let (x1, z1, x2, z2) = level0_spawn_chamber();
        assert!(
            (x1..=x2).contains(&x) && (z1..=z2).contains(&z),
            "in the spawn chamber"
        );
        let spawn = level_spawn(Level::L0);
        #[allow(clippy::cast_possible_truncation)]
        let block = (
            spawn.x.floor() as i32,
            spawn.y.floor() as i32,
            spawn.z.floor() as i32,
        );
        assert_eq!(block, WORLD_SPAWN, "Level 0's spawn stands on that block");
    }

    /// Reality is one room, the office, with its wrong wall, and nothing beside it. Every place a
    /// player can stand in the Backrooms is further from it than his client's view.
    #[test]
    fn reality_is_the_office_alone_out_of_sight_of_the_backrooms() {
        let office = office_spawn();
        #[allow(clippy::cast_possible_truncation)]
        let (ox, oy, oz) = (
            office.x.floor() as i32,
            office.y.floor() as i32,
            office.z.floor() as i32,
        );
        assert!(in_office_room(ox, oy, oz));
        assert!(
            !in_office_room(OFFICE_MAX_X + 4, oy, oz),
            "nothing east of it"
        );
        assert!(is_office_noclip(80.5, 65.0, f64::from(OFFICE_MAX_Z) - 0.2));
        let view = (crate::game::VIEW_DISTANCE + 1) * 16;
        let gap = |[x1, z1, x2, z2]: [i32; 4]| {
            let dx = (OFFICE_MIN_X - x2).max(x1 - OFFICE_MAX_X).max(0);
            let dz = (OFFICE_MIN_Z - z2).max(z1 - OFFICE_MAX_Z).max(0);
            dx.max(dz)
        };
        for level in Level::ALL {
            let area = level.area();
            assert!(gap(area) > view, "{level:?} is {} blocks away", gap(area));
        }
        for section in Section::ALL {
            assert!(gap(section.bounds()) > view, "{section:?}");
        }
    }

    /// Level 0 is its core (the original level) and the outskirts around it: one level for the
    /// game (its protection, its lights out, its stalker, its loop).
    #[test]
    fn the_outskirts_are_level_0() {
        assert_eq!(level_at(-100, 50), Some(Level::L0), "west");
        assert_eq!(level_at(60, -100), Some(Level::L0), "north");
        assert_eq!(level_at(60, 260), Some(Level::L0), "south");
        assert_eq!(level_at(-211, 50), None, "beyond its outer wall");
        assert_eq!(
            level_at(180, 50),
            None,
            "east of the core: the gap before the Echo Maze"
        );
        assert_eq!(Level::L0.area(), crate::build::outskirts::BOX);
        assert_eq!(Level::L37.area(), [256, 0, 503, 207]);
    }

    #[test]
    fn levels_sit_where_the_java_puts_them() {
        assert_eq!(
            (Level::L0.min_x(), Level::L0.max_x(), Level::L0.max_z()),
            (0, 175, 175)
        );
        assert_eq!(
            (Level::L37.min_x(), Level::L37.max_x(), Level::L37.max_z()),
            (256, 503, 207),
            "Level 37 is 248 wide with its new part and stays 208 long"
        );
        assert_eq!(
            (Level::L4.min_x(), Level::L4.max_x(), Level::L4.max_z()),
            (512, 719, 207)
        );
        assert_eq!(level_at(175, 175), Some(Level::L0));
        assert_eq!(level_at(176, 10), None);
        assert_eq!(level_at(256, 0), Some(Level::L37));
        assert_eq!(level_at(503, 207), Some(Level::L37));
        assert_eq!(level_at(504, 0), None, "the 8-block gap before Level 4");
        assert_eq!(level_at(511, 0), None);
        assert_eq!(level_at(503, 208), None);
        assert_eq!(level_at(719, 207), Some(Level::L4));
        assert_eq!(level_at(10, -1), Some(Level::L0), "the outskirts");
        assert_eq!(level_at(10, -113), None, "north of the outskirts");
        assert_eq!(Level::from_reset_token(" Level_37 "), Some(Level::L37));
        assert_eq!(Level::from_reset_token("l4"), Some(Level::L4));
        assert_eq!(Level::from_reset_token("5"), None);
    }

    /// Level 188's way in is the skywalk's tower end, standing on its floor in its air,
    /// inside the level and facing the tower (east).
    #[test]
    fn level_188s_spawn_stands_on_the_skywalk() {
        use crate::build::level188;
        let s = level_spawn(Level::L188);
        assert_eq!((s.x, s.y, s.z, s.yaw), (777.5, 73.0, 60.5, -90.0));
        let (x, y, z) = (s.x.floor() as i32, s.y as i32, s.z.floor() as i32);
        assert_ne!(level188::block(x, y - 1, z), crate::palette::AIR, "a floor");
        assert_eq!(level188::block(x, y, z), crate::palette::AIR, "feet");
        assert_eq!(level188::block(x, y + 1, z), crate::palette::AIR, "head");
        assert_eq!(level_at(x, z), Some(Level::L188));
    }

    #[test]
    fn spawns_match_the_java_numbers() {
        assert_eq!(level_spawn(Level::L0), Spot::at(80.0, 65.0, 19.0));
        // Level 37: on the first room's west deck, facing its round pool.
        let l37 = level_spawn(Level::L37);
        assert_eq!((l37.x, l37.y, l37.z, l37.yaw), (268.5, 65.0, 27.5, -90.0));
        let l4 = level_spawn(Level::L4);
        // Level 4 is its own design: in the open lift, facing its lobby.
        assert_eq!((l4.x, l4.y, l4.z, l4.yaw), (615.5, 65.0, 109.0, -90.0));
        assert_eq!(level0_spawn_chamber(), (68, 10, 91, 27));
    }

    #[test]
    fn nodes_are_found_at_their_block_and_one_above() {
        assert_eq!(
            node_location(Level::L0, "manila_key"),
            Some(crate::manila::KEY_BLOCK)
        );
        assert_eq!(
            node_location(Level::L0, "marker_1"),
            None,
            "no markers any more"
        );
        assert_eq!(node_location(Level::L37, "valve_1"), Some((318, 66, 57)));
        assert_eq!(node_location(Level::L37, "valve_3"), Some((427, 66, 152)));
        assert!(Level::L4.nodes().is_empty(), "Level 4 has no node");
        for id in Level::L0.nodes() {
            let (x, y, z) = node_location(Level::L0, id).unwrap();
            let block = (*id != crate::places::Event::Body.id()).then_some((Level::L0, *id));
            assert_eq!(node_at(x, y, z), block, "{id}");
        }
        assert_eq!(node_at(88, 65, 17), None, "the original game's marker_1");
        assert_eq!(node_at(391, 66, 81), Some((Level::L37, "valve_2")));
        assert_eq!(valve_anchor("valve_1"), Some((62, 57, 62, 58)));
        assert_eq!(valve_anchor("valve_2"), Some((135, 81, 135, 82)));
        assert_eq!(valve_anchor("valve_3"), Some((171, 152, 170, 152)));
        assert_eq!(valve_anchor("valve_4"), Some((229, 174, 229, 175)));
        assert_eq!(valve_anchor("valve_5"), Some((236, 57, 236, 56)));
        assert_eq!(node_at(256 + 236, 66, 57), Some((Level::L37, "valve_5")));
        assert_eq!(Level::L37.nodes().len(), Level::L37.objective_target());
        assert_eq!(
            Level::L0
                .nodes()
                .iter()
                .filter(
                    |id| crate::places::Event::of(id).is_some_and(crate::places::Event::on_the_bar)
                )
                .count(),
            Level::L0.objective_target(),
            "the bar counts every event"
        );
    }

    /// Level 0's events are spread over the level: far from the spawn, far from each
    /// other and from the hole, each in Level 0's box, in two quarters of it (none in the spawn's
    /// own quarter). The lock and the dead man are one place (his room is behind the
    /// door). The walks are in `build::tests::every_event_is_reached_on_foot`.
    #[test]
    fn level0_events_are_far_from_the_spawn_and_from_each_other() {
        let spot = |id: &str| {
            let (x, _, z) = node_location(Level::L0, id).unwrap();
            (f64::from(x), f64::from(z))
        };
        let far = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        let s = level_spawn(Level::L0);
        let spawn = (s.x, s.z);
        let hole = crate::places::Hole::aim();
        let events: Vec<(f64, f64)> = Level::L0.nodes().iter().map(|id| spot(id)).collect();
        assert_eq!(events.len(), 3);
        for (i, m) in events.iter().enumerate() {
            assert!(
                far(spawn, *m) >= 150.0,
                "event {} is {:.0} from the spawn",
                i + 1,
                far(spawn, *m)
            );
            assert!(
                far(hole, *m) >= 150.0,
                "event {} is {:.0} from the hole",
                i + 1,
                far(hole, *m)
            );
            for (j, n) in events.iter().enumerate().skip(i + 1) {
                // The lock and the dead man are one place: his room is behind it.
                if i >= 1 && j >= 1 {
                    assert!(far(*m, *n) < 10.0);
                    continue;
                }
                assert!(
                    far(*m, *n) >= 120.0,
                    "events {} and {} are {:.0} apart",
                    i + 1,
                    j + 1,
                    far(*m, *n)
                );
            }
            #[allow(clippy::cast_possible_truncation)]
            let (bx, bz) = (m.0 as i32, m.1 as i32);
            assert_eq!(level_at(bx, bz), Some(Level::L0), "event {}", i + 1);
        }
        let [x1, z1, x2, z2] = Level::L0.area();
        let (mx, mz) = (f64::from(x1 + x2) / 2.0, f64::from(z1 + z2) / 2.0);
        let quarter = |p: (f64, f64)| (p.0 < mx, p.1 < mz);
        let quarters: std::collections::BTreeSet<_> = events.iter().map(|m| quarter(*m)).collect();
        assert!(
            !quarters.contains(&quarter(spawn)),
            "none in the spawn's quarter"
        );
        assert_eq!(
            quarters.len(),
            2,
            "the key and the dead man's door lie in two other quarters"
        );
    }

    #[test]
    fn level37_water_and_gates() {
        let maps = l37();
        assert!(maps.reachable(12, 27));
        assert_eq!(maps.depth(27, 28), 2, "round pool");
        assert_eq!(
            maps.depth(18, 22),
            2,
            "the round pool where the dry corner was"
        );
        assert_eq!(maps.depth(12, 27), 0, "the deck");
        assert_eq!(maps.depth(90, 45), 3, "dirty corridor");
        assert_eq!(maps.depth(60, 40), 2, "the second room's pool");
        assert_eq!(
            maps.depth(49, 40),
            2,
            "its pool meets the west wall: no ledge"
        );
        assert!(!maps.reachable(51, 17), "a column");
        assert_eq!(
            maps.unassigned_cells(),
            0,
            "every walkable cell is on the route"
        );
        assert_eq!(maps.required_valves(12, 27), 0);
        assert_eq!(maps.required_valves(90, 45), 1);
        assert_eq!(maps.required_valves(124, 100), 2);
        assert_eq!(maps.required_valves(195, 196), 3);
        // Gate 1 is the plane X = 78 over Z 39..51: crossing it with no valve is blocked.
        assert_eq!(blocked_gate_local(77.5, 45.0, 78.2, 45.0, 0), 1);
        assert_eq!(blocked_gate_local(77.5, 45.0, 78.2, 45.0, 1), 0);
        // Backwards over the plane is free (only the forward crossing is tested), and the
        // destination cell before the gate needs no valve.
        assert_eq!(blocked_gate_local(78.2, 45.0, 77.5, 45.0, 0), 0);
        // A destination behind the gate is refused even without a forward crossing.
        assert_eq!(blocked_gate_local(78.4, 45.0, 79.0, 45.0, 0), 1);
        assert!(is_l37_dangerous_water(256 + 90, 64, 45));
        assert!(is_l37_dangerous_water(256 + 90, 62, 45));
        assert!(!is_l37_dangerous_water(256 + 90, 65, 45));
        assert!(!is_l37_dangerous_water(256 + 60, 64, 40), "clean water");
        assert!(
            !is_l37_final_room(256.0 + 190.0, 195.0),
            "the marble room is no exit any more"
        );
        assert_eq!(
            l37_ceiling_y(27, 27),
            76,
            "the first room's ceiling, as it was"
        );
        assert_eq!(l37_ceiling_y(20, 20), 76);
        assert_eq!(l37_ceiling_y(120, 120), 76);
        assert_eq!(l37_ceiling_y(10, 20), 72);
        assert_eq!(l37_ceiling_y(60, 20), 72);
    }

    #[test]
    fn checkpoint_valves() {
        assert_eq!(checkpoint_valve(0), None);
        assert_eq!(checkpoint_valve(2), Some("valve_2"));
        assert_eq!(checkpoint_valve(4), Some("valve_4"));
        assert_eq!(checkpoint_valve(9), Some("valve_5"));
    }

    /// Every valve is pulled from dry floor in front of its lever, reachable with the valves before
    /// it.
    #[test]
    fn every_valve_is_pulled_from_dry_floor() {
        let maps = l37();
        for (n, id) in Level::L37.nodes().iter().enumerate() {
            let (lx, lz, _, _) = valve_anchor(id).unwrap();
            let face = valve_facing(id);
            let (x, z) = (lx + face.dx(), lz + face.dz());
            assert!(maps.reachable(x, z), "{id}: {x} {z}");
            assert_eq!(maps.depth(x, z), 0, "{id}: dry at {x} {z}");
            assert_eq!(
                maps.required_valves(x, z),
                i32::try_from(n).unwrap(),
                "{id}"
            );
        }
    }

    /// Design 4.2: every cell north of G4 needs 4 valves; the Siphon Room's north half and the dry
    /// way are reached through the culvert with 4; the wading corridor and the Last Bath need 5.
    #[test]
    fn the_new_part_needs_its_valves() {
        let maps = l37();
        assert_eq!(maps.unassigned_cells(), 0, "every cell is reachable with 5");
        for (x, z, want, what) in [
            (205, 196, 3, "C6"),
            (214, 196, 3, "the Lane Hall's west walkway"),
            (229, 174, 3, "the island"),
            (229, 149, 3, "before D4"),
            (229, 146, 4, "D4's doorway"),
            (229, 135, 4, "S1"),
            (225, 122, 4, "S2"),
            (221, 130, 4, "S3"),
            (217, 142, 4, "S4"),
            (213, 120, 4, "S5"),
            (230, 90, 4, "the Siphon Room's south pool"),
            (228, 79, 4, "the culvert"),
            (230, 70, 4, "the Siphon Room's north pool"),
            (236, 60, 4, "by valve 5"),
            (211, 79, 4, "the dry way"),
            (211, 82, 4, "D5's doorway, from the north"),
            (228, 56, 5, "D6's doorway"),
            (228, 48, 5, "C8"),
            (228, 22, 5, "the basin"),
            (215, 10, 5, "the Last Bath's corner"),
        ] {
            assert!(maps.reachable(x, z), "{what} at {x} {z} is walkable");
            assert_eq!(maps.required_valves(x, z), want, "{what} at {x} {z}");
        }
        for (x, z, depth) in [
            (220, 160, 2),
            (229, 174, 0),
            (214, 196, 0),
            (228, 90, 4),
            (228, 79, 4),
            (228, 70, 4),
            (228, 48, 2),
            (228, 22, 2),
            (220, 22, 0),
        ] {
            assert_eq!(maps.depth(x, z), depth, "depth at {x} {z}");
        }
        assert!(
            !maps.reachable(247, 100) && !maps.reachable(246, 100),
            "the east wall"
        );
        assert!(!maps.reachable(220, 79), "the dam");
    }

    #[test]
    fn the_new_gates_refuse_both_ways_and_the_old_ones_forward_only() {
        // G4, Z = 147 over X 227..231.
        assert_eq!(blocked_gate_local(229.5, 147.5, 229.5, 146.8, 3), 4);
        assert_eq!(blocked_gate_local(229.5, 146.8, 229.5, 147.5, 3), 4);
        assert_eq!(blocked_gate_local(229.5, 147.5, 229.5, 146.8, 4), 0);
        assert_eq!(blocked_gate_local(229.5, 146.8, 229.5, 147.5, 4), 0);
        // G5, Z = 83 over X 209..213: the dry way's south end.
        assert_eq!(blocked_gate_local(211.5, 83.4, 211.5, 82.8, 4), 5);
        assert_eq!(blocked_gate_local(211.5, 82.8, 211.5, 83.4, 4), 5);
        assert_eq!(blocked_gate_local(211.5, 82.8, 211.5, 83.4, 5), 0);
        // G6, Z = 57 over X 225..231.
        assert_eq!(blocked_gate_local(228.5, 57.4, 228.5, 56.8, 4), 5);
        assert_eq!(blocked_gate_local(228.5, 56.8, 228.5, 57.4, 4), 5);
        assert_eq!(blocked_gate_local(228.5, 57.4, 228.5, 56.8, 5), 0);
        // The culvert has no gate: 4 valves swim it either way.
        assert_eq!(blocked_gate_local(228.5, 83.2, 228.5, 82.6, 4), 0);
        assert_eq!(blocked_gate_local(228.5, 76.4, 228.5, 75.6, 4), 0);
        // The original game's gate 3 (Z = 180 over X 188..202) still refuses only forward.
        assert_eq!(blocked_gate_local(195.5, 179.6, 195.5, 180.2, 2), 3);
        assert_eq!(blocked_gate_local(195.5, 180.2, 195.5, 179.6, 2), 0);
        // World coordinates in the new part.
        assert_eq!(
            blocked_gate((256.0 + 229.5, 147.5), (256.0 + 229.5, 146.8), 3),
            4
        );
    }

    #[test]
    fn the_exit_is_only_the_basin() {
        let w = |x: f64| 256.0 + x;
        assert!(is_l37_final_room(w(225.0), 19.0));
        assert!(is_l37_final_room(w(231.99), 25.99));
        assert!(!is_l37_final_room(w(224.99), 22.0));
        assert!(!is_l37_final_room(w(232.0), 22.0));
        assert!(!is_l37_final_room(w(228.0), 26.0));
        assert!(!is_l37_final_room(w(190.0), 196.0), "the marble room");
        assert!(!is_l37_final_room(228.0, 22.0), "outside Level 37");
        assert!(is_l37_siphon_south(w(228.0), 90.0));
        assert!(!is_l37_siphon_south(w(228.0), 79.0), "the culvert");
        assert!(is_l37_new_part(w(202.0), 196.0) && !is_l37_new_part(w(201.9), 196.0));
    }

    #[test]
    fn level4_regions() {
        // The level's end: the skywalk lobby.
        assert!(is_l4_completion_room(512.0 + 201.5, 73.0, 60.5));
        assert!(
            !is_l4_completion_room(512.0 + 201.5, 65.0, 60.5),
            "upstairs only"
        );
        assert!(
            !is_l4_completion_room(512.0 + 201.5, 73.0, 64.5),
            "the hall is not it"
        );
        assert!(!is_l4_completion_room(512.0 + 196.5, 73.0, 60.5));
        assert_eq!(node_at(512 + 154, 66, 30), None, "a note is no node");
        assert_eq!(l4_lobby_lights().len(), 9);
        assert!(l4_lobby_lights().contains(&(512 + 111, 69, 112)));
    }

    #[test]
    fn level4_plan() {
        let size = |b: [i32; 4]| (b[2] - b[0] + 1, b[3] - b[1] + 1);
        assert_eq!(size(L4_LIFT_LOBBY), (12, 15));
        assert_eq!(size(L4_LIFT), (3, 2));
        assert_eq!(
            L4_PLATE[2],
            Level::L4.width() - 1,
            "the east face is the box's side"
        );
        for e in L4_EXITS {
            let (w, l) = size(e.arm);
            let (wide, long) = if matches!(e.face, Face::West | Face::East) {
                (l, w)
            } else {
                (w, l)
            };
            assert_eq!(wide, 4, "{:?}", e.face);
            assert!(long >= 71, "{:?} is {long} long", e.face);
            let lobby = size(e.lobby);
            assert_eq!(lobby.0.min(lobby.1), 3, "{:?}: a lobby 3 deep", e.face);
            for (x, z) in e.door {
                assert!(e.lobby[0] <= 206 && x <= 207 && z <= 207, "inside the box");
            }
        }
        assert_eq!(L4_WINDOW_Z[1] - L4_WINDOW_Z[0] + 1, 88);
        assert_eq!(size(L4_TABLE), (2, 80));
        assert_eq!(L4_MOUTH_Z[1] - L4_MOUTH_Z[0] + 1, 3);
        assert_eq!((L4_MOUTH_Z[0] + L4_MOUTH_Z[1]) / 2, L4_MOUTH_MID_Z);
        assert_eq!(L4_MOUTH_Y, [73, 75]);
        assert_eq!(
            (L4_CEILING_Y, L4_UPPER_FLOOR_Y, L4_UPPER_CEILING_Y),
            (69, 72, 77)
        );
        assert!(L4_UPPER_CEILING_Y <= BUILD_MAX_Y, "inside the grid");
        // The lights: the lobby's nine, the fields' grid, none in a wall.
        assert_eq!(l4_light(107, 107), Some(true));
        assert_eq!(l4_light(16, 100), None);
        assert!(l4_light(22, 12).is_some() && l4_light(23, 12).is_none());
        assert_eq!(
            l4_light(20, 103),
            Some(true),
            "4 blocks before the west door"
        );
        assert_eq!(
            l4_light(111, 195),
            Some(true),
            "4 blocks before the south door"
        );
        // The columns and the painted windows.
        assert!(l4_column(24, 16) && !l4_column(25, 16) && !l4_column(152, 32));
        assert!(l4_window(16, 10) && l4_window(16, 11) && !l4_window(16, 12));
        assert!(!l4_window(16, 103) && !l4_window(111, 8) && !l4_window(16, 198));
        assert_eq!(l4_hash(22, 12, 1), l4_hash(22, 12, 1));
        assert_eq!(L4_HUMMING_COPIER, (60, 198));
    }

    /// The city's streets lie at Y 22, under the levels' rescue height: there a fall is
    /// caught only where the shaft under the circle ends (`level188::FALL_END_Y`).
    #[test]
    fn a_fall_is_caught_under_the_city_streets() {
        use crate::build::level188::{FALL_END_Y, STREET_Y};
        let street = f64::from(STREET_Y + 1);
        assert!(street >= fall_rescue_y(800.5), "the street is no fall");
        assert!(f64::from(FALL_END_Y) - 1.0 < fall_rescue_y(800.5));
        assert_eq!(fall_rescue_y(719.5), FALL_RESCUE_Y, "Level 4 as before");
        assert_eq!(fall_rescue_y(80.5), FALL_RESCUE_Y);
    }

    #[test]
    fn fall_rescue_picks_the_x_band() {
        assert_eq!(level_for_fall_rescue(80.0), Some(Level::L0));
        assert_eq!(level_for_fall_rescue(300.9), Some(Level::L37));
        assert_eq!(level_for_fall_rescue(200.0), None);
        // East of X 719 is the city.
        assert_eq!(level_for_fall_rescue(719.9), Some(Level::L4));
        assert_eq!(level_for_fall_rescue(720.0), Some(Level::L188));
        assert_eq!(level_for_fall_rescue(1183.5), Some(Level::L188));
        assert_eq!(
            level_for_fall_rescue(-0.5),
            Some(Level::L0),
            "(int) -0.5 is 0"
        );
    }

    #[test]
    fn the_office_is_outside_every_level() {
        for x in OFFICE_MIN_X..=OFFICE_MAX_X {
            for z in OFFICE_MIN_Z..=OFFICE_MAX_Z {
                assert_eq!(level_at(x, z), None);
                assert_eq!(section_at(x, z), None);
            }
        }
        assert!(is_office_noclip(80.5, 65.0, -321.3));
        assert!(!is_office_noclip(80.5, 65.0, -321.5));
        assert!(!is_office_noclip(78.9, 65.0, -321.3));
        assert!(
            !is_office_noclip(98.5, 65.0, -321.3),
            "east of the office: no wall"
        );
    }

    /// What a player reaches in Level 37 from its spawn: over any cell the layout lets him walk or
    /// swim, with or without the dirty water. Gates are left out: this is the water's doing alone.
    fn l37_reach(boat: bool) -> std::collections::HashSet<(i32, i32)> {
        let maps = L37Maps::build();
        let spawn = level_spawn(Level::L37);
        #[allow(clippy::cast_possible_truncation)]
        let start = (spawn.x.floor() as i32 - 256, spawn.z.floor() as i32);
        let mut seen = std::collections::HashSet::from([start]);
        let mut queue = std::collections::VecDeque::from([start]);
        while let Some((x, z)) = queue.pop_front() {
            for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                let open = maps.reachable(nx, nz) && (boat || maps.depth(nx, nz) != 3);
                if open && seen.insert((nx, nz)) {
                    queue.push_back((nx, nz));
                }
            }
        }
        seen
    }

    /// On foot a player reaches only the first valve. The boat crosses the dirty water: with it every
    /// valve and the basin are in reach.
    #[test]
    fn a_spawn_asks_for_the_chunks_its_biome_can_come_from() {
        // In the middle of a chunk only that chunk counts.
        assert_eq!(spawn_chunks(8.5, 8.5), [(0, 0); 4]);
        // Near its west edge the chunk beside it counts too.
        assert_eq!(spawn_chunks(1.5, 8.5), [(-1, 0), (-1, 0), (0, 0), (0, 0)]);
        // Near a corner, on the negative side: all four.
        assert_eq!(spawn_chunks(-1.5, 30.5), [(-1, 1), (-1, 2), (0, 1), (0, 2)]);
        // Whichever of the two biome cells the blend picks (the cell of the block two to the west
        // and the next one), its chunk is among the ones asked for.
        for block in -80_i32..80 {
            let (low, high) = {
                let [(low, _), _, (high, _), _] = spawn_chunks(f64::from(block) + 0.5, 0.5);
                (low, high)
            };
            let cell = (block - 2) >> 2;
            for picked in [cell, cell + 1] {
                let chunk = picked >> 2;
                assert!(
                    low <= chunk && chunk <= high,
                    "block {block}, cell {picked}"
                );
            }
        }
    }

    #[test]
    fn the_boat_reaches_every_valve_and_the_basin() {
        let reached = |seen: &std::collections::HashSet<(i32, i32)>| -> Vec<&str> {
            Level::L37
                .nodes()
                .iter()
                .copied()
                .filter(|id| {
                    let (x, _, z) = node_location(Level::L37, id).unwrap();
                    near(seen, x - 256, z)
                })
                .collect()
        };
        fn near(seen: &std::collections::HashSet<(i32, i32)>, x: i32, z: i32) -> bool {
            (-2..=2).any(|dx| (-2..=2).any(|dz| seen.contains(&(x + dx, z + dz))))
        }
        let (on_foot, by_boat) = (l37_reach(false), l37_reach(true));
        assert_eq!(reached(&on_foot), ["valve_1"]);
        assert!(!near(&on_foot, 228, 22), "the basin");
        assert_eq!(reached(&by_boat), Level::L37.nodes().to_vec());
        assert!(near(&by_boat, 228, 22), "the basin");
    }
}

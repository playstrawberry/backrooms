//! Level 4, the office (`design/level-4.md`): two storeys of an office building and
//! nothing outside it. The lower floor is one plate: the core with the lifts in its middle, a ring
//! corridor around it, four arms to four exits, and four open fields between the arms. The upper
//! floor is a strip on the east side, reached by one stair: the conference hall with the one window
//! nobody painted, and the skywalk lobby whose mouth opens east.
//!
//! The plan's numbers are `geom`'s (`L4_*`), which the game reads too. Every block is a function of
//! its place: nothing here reads the world, and what looks random (a dead light, a partition that is
//! gone) comes from `geom::l4_hash`.

use super::Grid;
use crate::geom::{
    self, FLOOR_Y, Face, L4_CAMP, L4_CEILING_Y, L4_COPY_ROOM, L4_CORE, L4_EXITS, L4_HALL, L4_LIFT,
    L4_LIFT_LOBBY, L4_PLATE, L4_RING, L4_SIGN_Y, L4_SKYWALK_LOBBY, L4_STAIR, L4_UPPER_CEILING_Y,
    L4_UPPER_FLOOR_Y, L4Station,
};
use crate::palette::{
    AIR, ANDESITE_STAIRS_N, ANDESITE_STAIRS_S, BLACK_TERRACOTTA, CAULDRON, CHAIN, CHAIR_N,
    COMPUTER_N, DARK_OAK_FENCE, EXIT_SIGN_DARK, GLASS, GRAY_CONCRETE, GRAY_TERRACOTTA,
    HALL_LIGHT_OFF, IRON_BARS, IRON_BLOCK, LADDER, LIGHT_BLUE_STAINED_GLASS, LIGHT_GRAY_TERRACOTTA,
    LODESTONE, NOTE_WALL, OBSERVER, PANE_EAST, PANE_NORTH, PANE_SOUTH, PANE_WEST, PARTITION,
    PARTITION_TOP, PEARLESCENT_FROGLIGHT, PEDESTAL, QUARTZ_SLAB_BOTTOM, SMOOTH_STONE, SPRUCE_SLAB,
    TABLE_TOP, TABLE_TOP_NS, TASK_CHAIR_N, VENDING_BOTTOM, VENDING_TOP, WORKTOP, double_door,
    facing_offset, kind,
};

const CARPET: u8 = GRAY_CONCRETE;
const WALL: u8 = LIGHT_GRAY_TERRACOTTA;
/// The wall's lowest row, with the black skirting board.
const TRIM: u8 = GRAY_TERRACOTTA;
const TILE: u8 = SMOOTH_STONE;
const LIGHT: u8 = PEARLESCENT_FROGLIGHT;

/// The lower floor's layers: the first and the last of its air.
const LOW: i32 = FLOOR_Y + 1;
const LOW_TOP: i32 = L4_CEILING_Y - 1;
/// The upper floor's.
const HIGH: i32 = L4_UPPER_FLOOR_Y + 1;
const HIGH_TOP: i32 = L4_UPPER_CEILING_Y - 1;

/// The cubicle rows of the north-west field: the Z of each row's spine, and the spine's X from..to.
/// A row's five rows of blocks (its spine, its desks, its chairs) lie half way between two lines of
/// the field's columns (`geom::l4_column`, every 8 blocks), a row of open carpet on each side, so
/// that no column ever stands in a cubicle (a wall inside a cubicle looks wrong; the rows
/// were at Z 30, 50 and 70).
pub(super) const CUBICLE_ROWS: [i32; 3] = [28, 44, 60];
pub(super) const CUBICLE_X: [i32; 2] = [28, 84];
/// The canteen's tables (south-east field): each one's north-west corner; a table is 4 by 2.
pub(super) const CANTEEN_TABLES: [(i32, i32); 8] = [
    (138, 139),
    (146, 139),
    (154, 139),
    (162, 139),
    (138, 147),
    (146, 147),
    (154, 147),
    (162, 147),
];
/// The copy room's four photocopiers, along its south wall.
pub(super) const COPY_ROOM_COPIERS: [(i32, i32); 4] = [(104, 99), (108, 99), (116, 99), (120, 99)];

fn fill(g: &mut Grid, b: [i32; 4], y1: i32, y2: i32, block: u8) {
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            for y in y1..=y2 {
                g.set(x, y, z, block);
            }
        }
    }
}

/// The cells on the sides of a box.
fn sides(b: [i32; 4]) -> impl Iterator<Item = (i32, i32)> {
    (b[0]..=b[2])
        .flat_map(move |x| (b[1]..=b[3]).map(move |z| (x, z)))
        .filter(move |&(x, z)| x == b[0] || x == b[2] || z == b[1] || z == b[3])
}

/// A box grown by one block on every side.
const fn grown(b: [i32; 4]) -> [i32; 4] {
    [b[0] - 1, b[1] - 1, b[2] + 1, b[3] + 1]
}

/// A wall column of a storey whose first air layer is `from`: the skirting row, then wall.
fn wall(g: &mut Grid, x: i32, z: i32, from: i32, to: i32) {
    g.set(x, from, z, TRIM);
    for y in from + 1..=to {
        g.set(x, y, z, WALL);
    }
}

/// A half-glazed wall column of the lower floor: the skirting row, one row of wall, glass above.
fn glazed(g: &mut Grid, x: i32, z: i32) {
    g.set(x, LOW, z, TRIM);
    g.set(x, LOW + 1, z, WALL);
    for y in LOW + 2..=LOW_TOP {
        g.set(x, y, z, GLASS);
    }
}

/// A doorway in a wall column of the lower floor: 3 high, the wall's top row stays over it.
fn doorway(g: &mut Grid, x: i32, z: i32) {
    for y in LOW..LOW_TOP {
        g.set(x, y, z, AIR);
    }
    g.set(x, LOW_TOP, z, WALL);
}

pub fn build(g: &mut Grid) {
    plate(g);
    arms(g);
    ring(g);
    core(g);
    exits(g);
    east_face(g);
    stair(g);
    upper_floor(g);
    camp(g);
    cubicles(g);
    furniture(g);
    lights(g);
}

/// The plate: carpet, ceiling, the outer wall with its painted windows, and the fields' columns.
fn plate(g: &mut Grid) {
    fill(g, L4_PLATE, FLOOR_Y, FLOOR_Y, CARPET);
    fill(g, L4_PLATE, L4_CEILING_Y, L4_CEILING_Y, TILE);
    for (x, z) in sides(L4_PLATE) {
        wall(g, x, z, LOW, LOW_TOP);
        if geom::l4_window(x, z) {
            g.set(x, LOW + 1, z, BLACK_TERRACOTTA);
            g.set(x, LOW + 2, z, BLACK_TERRACOTTA);
        }
    }
    for x in L4_PLATE[0]..=L4_PLATE[2] {
        for z in L4_PLATE[1]..=L4_PLATE[3] {
            if geom::l4_column(x, z) {
                wall(g, x, z, LOW, LOW_TOP);
            }
        }
    }
}

/// The level's east face over the lower floor's wall: one flat wall up to the upper ceiling, from
/// the plate's north side to its south side. The window and the skywalk's mouth are cut into it.
fn east_face(g: &mut Grid) {
    for z in L4_PLATE[1]..=L4_PLATE[3] {
        for y in L4_CEILING_Y..=L4_UPPER_CEILING_Y {
            g.set(L4_PLATE[2], y, z, WALL);
        }
    }
}

/// How far an arm's walls are glazed, counted from its door: the last blocks before an exit are
/// solid, so that no sign is seen through a wall from another arm.
const SOLID_END: i32 = 24;

/// The four arms' walls: half-glazed, a doorway 2 wide into the fields every 16 blocks, the two
/// walls' doorways 8 blocks apart from each other.
fn arms(g: &mut Grid) {
    for e in L4_EXITS {
        let [x1, z1, x2, z2] = e.arm;
        let along_x = matches!(e.face, Face::West | Face::East);
        // The arm's rows from the ring outwards: `t` counts from the first row past the ring's wall.
        let length = if along_x { x2 - x1 } else { z2 - z1 };
        for t in 0..length {
            let at = match e.face {
                Face::West => x2 - 1 - t,
                Face::East => x1 + 1 + t,
                Face::North => z2 - 1 - t,
                Face::South => z1 + 1 + t,
            };
            for (first, side) in [(true, -1), (false, 4)] {
                let (x, z) = if along_x {
                    (at, z1 + side)
                } else {
                    (x1 + side, at)
                };
                let door = if first {
                    matches!(t, 8 | 9 | 24 | 25 | 40 | 41)
                } else {
                    matches!(t, 16 | 17 | 32 | 33)
                };
                if length - t > SOLID_END {
                    glazed(g, x, z);
                } else {
                    wall(g, x, z, LOW, LOW_TOP);
                }
                if door {
                    doorway(g, x, z);
                }
            }
        }
    }
}

/// The ring's outer wall: half-glazed, open where the four arms leave, and two doorways into the
/// fields on each side.
fn ring(g: &mut Grid) {
    let b = grown(L4_RING);
    for (x, z) in sides(b) {
        let corner = (x == b[0] || x == b[2]) && (z == b[1] || z == b[3]);
        if corner {
            wall(g, x, z, LOW, LOW_TOP);
            continue;
        }
        glazed(g, x, z);
        // Along the wall: the coordinate that runs.
        let (at, low, mouth) = if x == b[0] || x == b[2] {
            (z, b[1], L4_EXITS[0].arm[1])
        } else {
            (x, b[0], L4_EXITS[2].arm[0])
        };
        if (mouth..mouth + 4).contains(&at) {
            fill(g, [x, z, x, z], LOW, LOW_TOP, AIR);
        } else if matches!(at - low, 8 | 9 | 32 | 33) {
            doorway(g, x, z);
        }
    }
}

/// The core: a solid mass, and in it the lift lobby (open to the south), the open lift, the three
/// dead lifts' doors, the copy room and the two locked stair doors.
fn core(g: &mut Grid) {
    fill(g, L4_CORE, LOW, LOW, TRIM);
    fill(g, L4_CORE, LOW + 1, LOW_TOP, WALL);
    fill(g, L4_LIFT_LOBBY, LOW, LOW_TOP, AIR);
    // The open lift: a car 3 high, its doorway in the lobby's west wall.
    let [x1, z1, x2, z2] = L4_LIFT;
    fill(g, [x1, z1, x2 + 1, z2], LOW, LOW_TOP - 1, AIR);
    fill(g, L4_LIFT, LOW_TOP, LOW_TOP, TILE);
    for doors in geom::L4_DEAD_LIFTS {
        for (x, z) in doors {
            fill(g, [x, z, x, z], LOW, LOW_TOP - 1, IRON_BLOCK);
        }
    }
    fill(g, L4_COPY_ROOM, LOW, LOW_TOP, AIR);
    for x in 111..=112 {
        for z in L4_CORE[1]..L4_COPY_ROOM[1] {
            doorway(g, x, z);
        }
    }
    // A double door: `face` is the way one would walk through it (`palette::iron_door`).
    for (columns, face) in geom::L4_LOCKED_DOORS {
        for (i, (x, z)) in columns.into_iter().enumerate() {
            let (lower, upper) = double_door(face, (x, z), columns[1 - i]);
            g.set(x, LOW, z, lower);
            g.set(x, LOW + 1, z, upper);
        }
    }
}

/// The four exits: the door at each arm's end with its dark sign over it, and the dark lobby
/// behind it, closed on every side.
fn exits(g: &mut Grid) {
    for e in L4_EXITS {
        let shell = grown(e.lobby);
        fill(g, shell, FLOOR_Y, FLOOR_Y, CARPET);
        fill(g, shell, L4_CEILING_Y, L4_CEILING_Y, TILE);
        for (x, z) in sides(shell) {
            // The plate's outer wall is the lobby's wall where they share it; its windows stay.
            if g.get(x, LOW, z) != TRIM || g.get(x, LOW_TOP, z) == GLASS {
                wall(g, x, z, LOW, LOW_TOP);
            }
        }
        fill(g, e.lobby, LOW, LOW_TOP, AIR);
        for (i, (x, z)) in e.door.into_iter().enumerate() {
            // A double door, its leaves on the arm's side: the arm runs the way `e.face`.
            let (lower, upper) = double_door(e.face, (x, z), e.door[1 - i]);
            // The east exit's door stands in a wall of its own, across the arm.
            wall(g, x, z, LOW, LOW_TOP);
            g.set(x, LOW, z, lower);
            g.set(x, LOW + 1, z, upper);
            g.set(x, L4_SIGN_Y, z, EXIT_SIGN_DARK);
        }
        // The wall beside the door, across the arm's whole width.
        let [x1, z1, x2, z2] = e.arm;
        let (dx, dz) = e.door[0];
        for side in [-1, 2] {
            let (x, z) = match e.face {
                Face::West | Face::East => (dx, dz + side),
                Face::North | Face::South => (dx + side, dz),
            };
            if x >= x1.min(dx) && x <= x2.max(dx) && z >= z1.min(dz) && z <= z2.max(dz) {
                wall(g, x, z, LOW, LOW_TOP);
            }
        }
    }
}

/// The stair, both storeys: a dark lobby at its foot, a flight up to the south, a landing across
/// the well, a flight back up to the north, and the top landing over the lobby.
fn stair(g: &mut Grid) {
    let [x1, z1, x2, z2] = L4_STAIR;
    let inside = [x1 + 1, z1 + 1, x2 - 1, z2 - 1];
    fill(g, L4_STAIR, L4_UPPER_CEILING_Y, L4_UPPER_CEILING_Y, TILE);
    for (x, z) in sides(L4_STAIR) {
        wall(g, x, z, LOW, HIGH_TOP);
    }
    fill(g, inside, LOW, HIGH_TOP, AIR);
    // The top landing over the foot's lobby.
    let foot = geom::L4_STAIR_FOOT;
    fill(g, foot, L4_CEILING_Y, L4_CEILING_Y, TILE);
    fill(g, foot, L4_CEILING_Y + 1, L4_UPPER_FLOOR_Y - 1, WALL);
    fill(g, foot, L4_UPPER_FLOOR_Y, L4_UPPER_FLOOR_Y, CARPET);
    // The two flights, 6 wide each, and the wall between them.
    let (west, mid, east) = ([x1 + 1, x1 + 6], [x1 + 7, x1 + 8], [x1 + 9, x2 - 1]);
    let first = foot[3] + 1;
    for i in 0..4 {
        fill(
            g,
            [west[0], first + i, west[1], first + i],
            LOW,
            LOW + i,
            WALL,
        );
        fill(
            g,
            [west[0], first + i, west[1], first + i],
            LOW + i,
            LOW + i,
            ANDESITE_STAIRS_S,
        );
        let z = first + 3 - i;
        fill(g, [east[0], z, east[1], z], LOW, LOW + 4 + i, WALL);
        fill(
            g,
            [east[0], z, east[1], z],
            LOW + 4 + i,
            LOW + 4 + i,
            ANDESITE_STAIRS_N,
        );
    }
    fill(g, [mid[0], first, mid[1], first + 3], LOW, HIGH_TOP, WALL);
    // The landing between the flights.
    let landing = [x1 + 1, first + 4, x2 - 1, z2 - 1];
    fill(g, landing, LOW, LOW + 2, WALL);
    fill(g, landing, LOW + 3, LOW + 3, CARPET);
    // The top landing's edge over the first flight: half wall, half glass.
    for x in west[0]..=mid[1] {
        g.set(x, HIGH, foot[3], TRIM);
        for y in HIGH + 1..=HIGH_TOP {
            g.set(x, y, foot[3], GLASS);
        }
    }
    // The way out, upstairs: a doorway in the north wall and a short corridor to the hall.
    let c = geom::L4_STAIR_CORRIDOR;
    let shell = [c[0] - 1, c[1], c[2] + 1, c[3]];
    fill(g, shell, L4_UPPER_FLOOR_Y, L4_UPPER_FLOOR_Y, CARPET);
    fill(g, shell, L4_UPPER_CEILING_Y, L4_UPPER_CEILING_Y, TILE);
    for z in c[1]..=c[3] {
        wall(g, shell[0], z, HIGH, HIGH_TOP);
        wall(g, shell[2], z, HIGH, HIGH_TOP);
    }
    fill(g, [c[0], z1, c[2], z1], HIGH, HIGH_TOP - 1, AIR);
}

/// The upper floor: the conference hall with its table, its window and its two cords, and the
/// skywalk lobby with the skywalk's mouth.
fn upper_floor(g: &mut Grid) {
    for b in [L4_HALL, L4_SKYWALK_LOBBY] {
        fill(g, b, L4_UPPER_FLOOR_Y, L4_UPPER_FLOOR_Y, CARPET);
        fill(g, b, L4_UPPER_CEILING_Y, L4_UPPER_CEILING_Y, TILE);
    }
    let [x1, z1, x2, z2] = L4_HALL;
    for z in z1..=z2 {
        wall(g, x1, z, HIGH, HIGH_TOP);
    }
    for x in x1..=x2 {
        wall(g, x, z1, HIGH, HIGH_TOP);
        wall(g, x, z2, HIGH, HIGH_TOP);
    }
    let lobby = L4_SKYWALK_LOBBY;
    for z in lobby[1]..=lobby[3] {
        wall(g, lobby[0], z, HIGH, HIGH_TOP);
    }
    for x in lobby[0]..=lobby[2] {
        wall(g, x, lobby[1], HIGH, HIGH_TOP);
    }
    // Between the hall and the lobby: glass, and a doorway.
    for x in lobby[0] + 1..=lobby[2] {
        fill(g, [x, z1, x, z1], HIGH, HIGH_TOP, GLASS);
    }
    fill(g, geom::L4_HALL_NORTH_DOOR, HIGH, HIGH_TOP - 1, AIR);
    fill(g, geom::L4_HALL_SOUTH_DOOR, HIGH, HIGH_TOP - 1, AIR);
    // The window nobody painted.
    let (wx, wz, wy) = (geom::L4_WINDOW_X, geom::L4_WINDOW_Z, geom::L4_WINDOW_Y);
    fill(g, [wx, wz[0], wx, wz[1]], wy[0], wy[1], GLASS);
    // The skywalk's mouth: open, in a frame of glass.
    let (mx, mz, my) = (geom::L4_MOUTH_X, geom::L4_MOUTH_Z, geom::L4_MOUTH_Y);
    fill(g, [mx, mz[0] - 1, mx, mz[1] + 1], my[0], my[1] + 1, GLASS);
    fill(g, [mx, mz[0], mx, mz[1]], my[0], my[1], AIR);
    fill(
        g,
        [mx, mz[0], mx, mz[1]],
        L4_UPPER_FLOOR_Y,
        L4_UPPER_FLOOR_Y,
        CARPET,
    );
    // The table, 80 long, and a chair every 2 blocks on both sides, each facing the table.
    let t = geom::L4_TABLE;
    table(g, t, HIGH, TABLE_TOP_NS);
    for z in (t[1]..=t[3]).step_by(2) {
        g.set(t[0] - 1, HIGH, z, CHAIR_N + facing_offset(Face::West));
        g.set(t[2] + 1, HIGH, z, CHAIR_N + facing_offset(Face::East));
    }
    for (x, z) in geom::L4_CORDS {
        fill(
            g,
            [x, z, x, z],
            geom::L4_CORD_Y[0],
            geom::L4_CORD_Y[1],
            CHAIN,
        );
    }
}

/// The survey's camp: a meeting room of glass with a solid north wall for the notes, two cots, three
/// cases, a camera on its stand, a ladder and two paint tubs.
fn camp(g: &mut Grid) {
    let [x1, z1, x2, z2] = L4_CAMP;
    for (x, z) in sides(L4_CAMP) {
        let corner = (x == x1 || x == x2) && (z == z1 || z == z2);
        if z == z1 || corner {
            wall(g, x, z, LOW, LOW_TOP);
        } else {
            g.set(x, LOW, z, TRIM);
            for y in LOW + 1..=LOW_TOP {
                g.set(x, y, z, GLASS);
            }
        }
    }
    for x in 155..=156 {
        fill(g, [x, z2, x, z2], LOW, LOW_TOP - 1, AIR);
    }
    for z in [32, 33, 35, 36] {
        g.set(x1 + 1, LOW, z, SPRUCE_SLAB);
    }
    for (x, z) in geom::L4_CASES {
        g.set(x, LOW, z, LODESTONE);
    }
    g.set(157, LOW, 34, DARK_OAK_FENCE);
    g.set(157, LOW + 1, 34, OBSERVER);
    for y in LOW..LOW_TOP {
        g.set(152, y, z1 + 1, LADDER);
    }
    g.set(151, LOW, z1 + 1, CAULDRON);
    g.set(153, LOW, z1 + 1, CAULDRON);
}

/// Whether a piece of the cubicles is gone (about a third of them are).
fn gone(x: i32, z: i32, salt: u32) -> bool {
    geom::l4_hash(x, z, salt) % 100 < 35
}

/// The cubicles (north-west field; `design/level-4.md`, "The cubicles"): three rows, each a spine of
/// panels with stubs to both sides every 4 blocks, never a closed cell; some panels are gone. A
/// panel is thin and a block and a half high: a pane in the lower block, drawn as fabric in its
/// frame, and a pane in the upper block whose picture ends half way up under the top rail. Every
/// bay is a workstation: a desk against the spine, two worktops and a
/// drawer pedestal at one end, its top level with theirs; on the middle worktop a computer, its
/// screen to the bay's open side; at most desks a task chair, its back to the open side. The spine
/// behind a desk always stands.
fn cubicles(g: &mut Grid) {
    // Whether the bay east of the stub at `x` has its chair (about three in four).
    let chair = |x: i32, row: i32, side: i32| geom::l4_hash(x, row + side, 4) % 100 < 75;
    let bay = |x: i32| x % 4 == 2 && x + 3 <= CUBICLE_X[1];
    let desk_behind = |x: i32| (x - 3..x).any(bay);
    let panel = |g: &mut Grid, x: i32, z: i32| {
        g.set(x, LOW, z, PARTITION);
        g.set(x, LOW + 1, z, PARTITION_TOP);
    };
    for row in CUBICLE_ROWS {
        for x in CUBICLE_X[0]..=CUBICLE_X[1] {
            // A spine's piece is 2 long, so that what is left stands as panels.
            if !gone(x / 2, row, 2) || desk_behind(x) {
                panel(g, x, row);
            }
            if !bay(x) {
                continue;
            }
            for (side, face) in [(-1, Face::North), (1, Face::South)] {
                if !gone(x, row + side, 3) {
                    panel(g, x, row + side);
                    panel(g, x, row + 2 * side);
                }
                // The pedestal at the bay's east or west end, the worktops beside it.
                let pedestal = if geom::l4_hash(x, row + side, 5) % 2 == 0 {
                    x + 3
                } else {
                    x + 1
                };
                for dx in x + 1..=x + 3 {
                    let block = if dx == pedestal { PEDESTAL } else { WORKTOP };
                    g.set(dx, LOW, row + side, block);
                }
                // The middle of the bay is always a worktop: the computer's place, and the
                // chair's in front of it.
                g.set(x + 2, LOW + 1, row + side, COMPUTER_N + facing_offset(face));
                if chair(x, row, side) {
                    g.set(
                        x + 2,
                        LOW,
                        row + 2 * side,
                        TASK_CHAIR_N + facing_offset(face),
                    );
                }
            }
        }
    }
    // The panes join each other, and nothing else; a piece left alone, which the game would draw
    // as a bare post, goes.
    for row in CUBICLE_ROWS {
        for x in CUBICLE_X[0]..=CUBICLE_X[1] {
            for z in row - 2..=row + 2 {
                if kind(g.get(x, LOW, z)) != PARTITION {
                    continue;
                }
                let pane = |dx: i32, dz: i32| kind(g.get(x + dx, LOW, z + dz)) == PARTITION;
                let mut mask = 0;
                for (bit, dx, dz) in [
                    (PANE_NORTH, 0, -1),
                    (PANE_EAST, 1, 0),
                    (PANE_SOUTH, 0, 1),
                    (PANE_WEST, -1, 0),
                ] {
                    if pane(dx, dz) {
                        mask |= bit;
                    }
                }
                if mask == 0 {
                    g.set(x, LOW, z, AIR);
                    g.set(x, LOW + 1, z, AIR);
                } else {
                    g.set(x, LOW, z, PARTITION + mask);
                    g.set(x, LOW + 1, z, PARTITION_TOP + mask);
                }
            }
        }
    }
}

/// A photocopier: a block of iron with its lid on it, a white slab. (The lid was an iron
/// trapdoor; iron trapdoors are the vents' covers now and wear a vent cover's look.)
fn copier(g: &mut Grid, x: i32, z: i32) {
    g.set(x, LOW, z, IRON_BLOCK);
    g.set(x, LOW + 1, z, QUARTZ_SLAB_BOTTOM);
}

/// A table on legs: its top lies in the block over `floor` (the trapdoor's lower
/// fifth, so the top is a block and a little above the carpet), a thin metal leg (a bare post of
/// iron bars) stands under each corner and, along a long table, under every `TABLE_SPAN`-th block
/// of both its long sides; the rest under the top is open. A player walks round it, cannot go under
/// it (a block of room) and can jump onto it.
fn table(g: &mut Grid, b: [i32; 4], floor: i32, top: u8) {
    fill(g, b, floor + 1, floor + 1, top);
    let along_x = b[2] - b[0] >= b[3] - b[1];
    let (from, to) = if along_x { (b[0], b[2]) } else { (b[1], b[3]) };
    let mut at: Vec<i32> = (from..to).step_by(TABLE_SPAN).collect();
    at.push(to);
    for a in at {
        for side in if along_x { [b[1], b[3]] } else { [b[0], b[2]] } {
            let (x, z) = if along_x { (a, side) } else { (side, a) };
            g.set(x, floor, z, IRON_BARS);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The things on the tables (books on some tables, food such as melon or egg on others,
// shown with item displays): displays the same for everyone, made once with their chunk and never
// touched again (`decor`), seventeen in all.

/// The first id of Level 4's things; each display takes the next.
pub const THING_ID: u32 = 0x4300_0000;

/// A thing on a table of Level 4.
#[derive(Clone, Copy)]
enum L4Thing {
    /// A watermelon lying on its side: a melon's block, its stripes along its length.
    Melon,
    /// A vanilla item lying flat (an egg, an apple, a slice of melon).
    Flat(&'static str),
    /// One of Level 188's things of the pack (a book, the notebook, the stack of books), standing as
    /// it stands there.
    Model(&'static str),
}

/// Each thing on a table: its table (the canteen's 0 to 7 of [`CANTEEN_TABLES`], 8 the copy room's, 9
/// the hall's), the height of the table top's block (its trapdoor's), what it is, where on the table
/// (local X and Z, a block's corner at whole numbers) and its turn about the vertical.
fn things_on_tables() -> Vec<(usize, i32, L4Thing, f64, f64, f64)> {
    use L4Thing::{Flat, Melon, Model};
    let (c, k, h) = (LOW + 1, LOW + 1, HIGH + 1);
    let canteen = |n: usize| CANTEEN_TABLES[n];
    let at = |n: usize, dx: f64, dz: f64| {
        let (x, z) = canteen(n);
        (f64::from(x) + dx, f64::from(z) + dz)
    };
    let mut out = Vec::new();
    let mut put = |table: usize, y: i32, (x, z): (f64, f64), thing: L4Thing, turn: f64| {
        out.push((table, y, thing, x, z, turn));
    };
    // The canteen: a watermelon; three eggs; a stack of books and a book; two apples and a slice of
    // melon; the notebook and two eggs. The other three tables are bare.
    put(0, c, at(0, 1.6, 0.9), Melon, 22.0);
    put(1, c, at(1, 2.2, 0.8), Flat("minecraft:egg"), 10.0);
    put(1, c, at(1, 2.45, 1.05), Flat("minecraft:egg"), 75.0);
    put(1, c, at(1, 2.05, 1.15), Flat("minecraft:egg"), -40.0);
    put(
        2,
        c,
        at(2, 1.1, 1.0),
        Model("backrooms_demo:book_stack"),
        8.0,
    );
    put(
        2,
        c,
        at(2, 2.5, 0.8),
        Model("backrooms_demo:book_oxblood"),
        -25.0,
    );
    put(5, c, at(5, 2.9, 0.7), Flat("minecraft:apple"), 30.0);
    put(5, c, at(5, 3.2, 1.0), Flat("minecraft:apple"), -60.0);
    put(5, c, at(5, 1.4, 1.1), Flat("minecraft:melon_slice"), 15.0);
    put(
        7,
        c,
        at(7, 1.0, 1.0),
        Model("backrooms_demo:notebook"),
        12.0,
    );
    put(7, c, at(7, 2.8, 0.9), Flat("minecraft:egg"), 50.0);
    put(7, c, at(7, 3.05, 1.2), Flat("minecraft:egg"), -15.0);
    // The copy room's table.
    let [cx, cz, _, _] = COPY_ROOM_TABLE;
    let (cx, cz) = (f64::from(cx), f64::from(cz));
    put(
        8,
        k,
        (cx + 1.2, cz + 1.0),
        Model("backrooms_demo:book_stack"),
        -6.0,
    );
    put(
        8,
        k,
        (cx + 3.0, cz + 0.9),
        Model("backrooms_demo:notebook"),
        20.0,
    );
    put(
        8,
        k,
        (cx + 4.6, cz + 1.1),
        Model("backrooms_demo:book_teal"),
        -30.0,
    );
    // The hall's long table, two books far apart along it.
    let [tx, tz, _, _] = geom::L4_TABLE;
    let tx = f64::from(tx);
    put(
        9,
        h,
        (tx + 1.0, f64::from(tz) + 21.4),
        Model("backrooms_demo:book_oxblood"),
        80.0,
    );
    put(
        9,
        h,
        (tx + 1.0, f64::from(tz) + 53.6),
        Model("backrooms_demo:notebook"),
        100.0,
    );
    out
}

/// Level 4's things on its tables, each a display at its foot on the table's top (three sixteenths
/// over its trapdoor's block), in world coordinates; ids from [`THING_ID`].
#[must_use]
pub fn table_things() -> Vec<crate::decor::Shows> {
    use crate::build::level188::{THING_BASE, THING_SCALE, TableThing};
    use crate::decor::Shows;
    use crate::props::{Look, Piece, axis_angle, mul, rotate};
    let l = crate::geom::Level::L4;
    let f = |v: f64| v as f32;
    let q32 = |q: [f64; 4]| q.map(|v| v as f32);
    let mut out = Vec::new();
    for (n, (table, y, thing, x, z, turn)) in things_on_tables().into_iter().enumerate() {
        let foot = (
            f64::from(l.min_x()) + x,
            f64::from(y) + 3.0 / 16.0,
            f64::from(l.min_z()) + z,
        );
        let id = THING_ID + u32::try_from(n).unwrap_or(0);
        let yaw = axis_angle((0.0, 1.0, 0.0), turn);
        out.push(match thing {
            L4Thing::Melon => {
                // The block's own up (its stripes) laid along its length: a quarter turn about Z.
                let q = mul(yaw, axis_angle((0.0, 0.0, 1.0), 90.0));
                let size = (0.30, 0.46, 0.30);
                let middle = rotate(q, (size.0 / 2.0, size.1 / 2.0, size.2 / 2.0));
                Shows::Prop(Piece {
                    look: Look::Block(crate::palette::MELON),
                    origin: foot,
                    translation: [f(-middle.0), f(0.15 - middle.1), f(-middle.2)],
                    scale: [f(size.0), f(size.1), f(size.2)],
                    rotation: q32(q),
                    id,
                })
            }
            L4Thing::Flat(item) => {
                let q = mul(yaw, axis_angle((1.0, 0.0, 0.0), -90.0));
                Shows::Prop(Piece {
                    look: Look::Item(item),
                    origin: foot,
                    translation: [0.0, 0.01, 0.0],
                    scale: [0.3; 3],
                    rotation: q32(q),
                    id,
                })
            }
            L4Thing::Model(model) => Shows::Thing(TableThing {
                table,
                thing: n,
                piece: Piece {
                    look: Look::Item(THING_BASE),
                    origin: foot,
                    translation: [0.0, f(THING_SCALE / 2.0), 0.0],
                    scale: [f(THING_SCALE); 3],
                    rotation: q32(yaw),
                    id,
                },
                item_model: Some(model),
            }),
        });
    }
    out
}

/// The most blocks between two legs along a table's long side.
pub(super) const TABLE_SPAN: usize = 8;
/// The copy room's table, 6 by 2.
pub(super) const COPY_ROOM_TABLE: [i32; 4] = [109, 94, 114, 95];

/// The stations (coolers and vending machines), the photocopiers, the copy room's table, the
/// canteen's tables and its heap of water jugs.
fn furniture(g: &mut Grid) {
    for (x, z, what) in geom::L4_STATIONS {
        let (lower, upper) = match what {
            L4Station::Cooler => (CAULDRON, LIGHT_BLUE_STAINED_GLASS),
            L4Station::Machine => (VENDING_BOTTOM, VENDING_TOP),
        };
        g.set(x, LOW, z, lower);
        g.set(x, LOW + 1, z, upper);
    }
    for (x, z) in geom::L4_COPIERS.into_iter().chain(COPY_ROOM_COPIERS) {
        copier(g, x, z);
    }
    table(g, COPY_ROOM_TABLE, LOW, TABLE_TOP);
    for (x, z) in CANTEEN_TABLES {
        table(g, [x, z, x + 3, z + 1], LOW, TABLE_TOP);
    }
    // The heap of water jugs: nine, four and one.
    let jug = LIGHT_BLUE_STAINED_GLASS;
    fill(g, [170, 188, 172, 190], LOW, LOW, jug);
    fill(g, [170, 188, 171, 189], LOW + 1, LOW + 1, jug);
    g.set(170, LOW + 2, 188, jug);
}

/// The lights: the lower floor's by `geom::l4_light` (a dead one stays a plain tile), the lift's
/// own, the upper floor's three, and the hall's dark fittings; and the camp's notes, which go on
/// its wall last.
fn lights(g: &mut Grid) {
    for x in 0..g.width {
        for z in 0..g.length {
            if geom::l4_light(x, z) == Some(true) {
                g.set(x, L4_CEILING_Y, z, LIGHT);
            }
        }
    }
    let (x, y, z) = geom::L4_LIFT_LIGHT;
    g.set(x, y, z, LIGHT);
    for (x, z) in geom::L4_UPPER_LIGHTS {
        g.set(x, L4_UPPER_CEILING_Y, z, LIGHT);
    }
    // The hall's fittings stand dark: the code lights them while the blinds are down.
    for (x, z) in geom::L4_HALL_LIGHTS {
        g.set(x, L4_UPPER_CEILING_Y, z, HALL_LIGHT_OFF);
    }
    // The camp's notes, pinned to its north wall.
    for (x, y, z) in geom::L4_NOTES {
        g.set(x, y, z, NOTE_WALL);
    }
}

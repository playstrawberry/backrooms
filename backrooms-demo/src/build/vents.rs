//! The vents (`design/vents.md`): ten ducts in the four maps, and the table of them for
//! the game's logic ([`VENTS`]).
//!
//! A vent is a mouth (a hole one block wide and one high in a wall, at the floor), its cover (an
//! iron trapdoor lying shut on the level's ordinary floor in front of the mouth, which the pack
//! draws as a vent's cover), and a duct behind the mouth: one wide, one high, level, unlit, of
//! sheet metal, to another mouth with its own cover. Everything here is in world coordinates.
//!
//! How a duct is laid ([`changes`]): its cells are air and the block under each is metal. A block
//! over or beside a cell becomes metal where there was nothing (a duct in the void gets its
//! casing) and where nobody but the duct sees it; a block that a room sees stays what it was, so
//! no metal shows in a room but through a mouth.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::{Grid, level188};
use crate::geom::{self, CEILING_Y, FLOOR_Y, Face, Level};
use crate::palette::{
    self, AIR, BLACK_WOOL, GRAY_TERRACOTTA, IRON_BARS_NS, LIGHT_GRAY_TERRACOTTA,
    PEARLESCENT_FROGLIGHT, QUARTZ_BLOCK, SMOOTH_QUARTZ, SMOOTH_STONE, VENT_COVER, VENT_DUCT,
    WHITE_CONCRETE, WHITE_GLASS, YELLOW_TERRACOTTA, passable,
};

/// A world block: x, y, z.
pub type Cell = (i32, i32, i32);

/// Where a vent is: a level's grid, or the city (Level 188), which is a function of position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Level(Level),
    City,
}

/// What lies at a duct's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leads {
    /// A place a party walks to anyway.
    Way,
    /// A place with no other way in.
    Place,
}

/// One end of a duct.
#[derive(Debug, Clone, Copy)]
pub struct End {
    /// The duct's last cell: the hole in the wall.
    pub mouth: Cell,
    /// The way the mouth opens: from the mouth to the cover.
    pub facing: Face,
    /// The cover's block: the iron trapdoor in front of the mouth, at the mouth's height, lying on
    /// the floor block under it. A player on the cover has his feet in this block.
    pub cover: Cell,
    pub leads: Leads,
}

/// A vent: two ends and the duct between them.
#[derive(Debug, Clone, Copy)]
pub struct Vent {
    pub name: &'static str,
    pub site: Site,
    pub ends: [End; 2],
    turns: [(i32, i32); 2],
    turn_count: usize,
}

const fn origin(site: Site) -> (i32, i32) {
    match site {
        Site::Level(l) => (l.min_x(), l.min_z()),
        Site::City => (level188::X0, level188::Z0),
    }
}

/// A vent from its site's own coordinates (a level's local X and Z, the city's u and v): the
/// height of its cells, each end's mouth with the way it opens and what it leads to, and the
/// duct's turns from the first end to the second.
const fn vent(
    name: &'static str,
    site: Site,
    y: i32,
    ends: [(i32, i32, Face, Leads); 2],
    corners: &[(i32, i32)],
) -> Vent {
    let (ox, oz) = origin(site);
    let mut turns = [(0, 0); 2];
    let mut i = 0;
    while i < corners.len() {
        turns[i] = (ox + corners[i].0, oz + corners[i].1);
        i += 1;
    }
    Vent {
        name,
        site,
        ends: [end_of(ox, oz, y, ends[0]), end_of(ox, oz, y, ends[1])],
        turns,
        turn_count: corners.len(),
    }
}

const fn end_of(ox: i32, oz: i32, y: i32, (x, z, facing, leads): (i32, i32, Face, Leads)) -> End {
    End {
        mouth: (ox + x, y, oz + z),
        facing,
        cover: (ox + x + facing.dx(), y, oz + z + facing.dz()),
        leads,
    }
}

const LOW: i32 = FLOOR_Y + 1;
const L4_HIGH: i32 = geom::L4_UPPER_FLOOR_Y + 1;
const STREET: i32 = level188::STREET_Y + 1;

/// Level 0's partition south of the landing room, made five thick at its east end, where the duct
/// lies in it (local). The spawn's chamber ends at X 91: the pier stands in the room next to it.
pub const L0_PIER: [i32; 4] = [92, 26, 108, 30];
/// Level 0's thick block of wall (local), against the wall at X 36, and the room in it. The
/// level's ceiling lights stand on a grid of 10: (25, 125) is over the cover outside, (35, 125) is
/// the room's one light.
pub const L0_BLOCK: [i32; 4] = [26, 123, 35, 130];
pub const L0_ROOM: [i32; 4] = [31, 125, 35, 129];
/// Level 4's dead lift: the car behind the shut doors at local (118, 108..109).
pub const L4_CAR: [i32; 4] = [119, 108, 121, 109];
/// The light in the car's ceiling (local), like the open lift's.
pub const L4_CAR_LIGHT: (i32, i32, i32) = (120, geom::L4_CEILING_Y - 1, 108);
/// The slits of the long duct: bars in the hall's west wall at the upper floor, every 8 blocks
/// (local Z from, to, step).
pub const L4_SLITS: (i32, i32, i32) = (68, 156, 8);
/// Level 37's round chamber: its middle column (local) and the square of its radius; 7 across.
pub const L37_CHAMBER: (i32, i32, i32) = (10, 55, 10);
/// Its ceiling.
pub const L37_CHAMBER_CEILING_Y: i32 = FLOOR_Y + 6;

/// The ten vents.
pub static VENTS: [Vent; 10] = {
    use Face::{East, North, South, West};
    use Leads::{Place, Way};
    use Site::{City, Level as In};
    [
        // Level 0: through the thick part of the partition south of the landing room.
        vent(
            "the partition",
            In(Level::L0),
            LOW,
            [(94, 26, North, Way), (106, 30, South, Way)],
            &[(94, 28), (106, 28)],
        ),
        vent(
            "the room with no door",
            In(Level::L0),
            LOW,
            [(26, 125, West, Way), (30, 128, East, Place)],
            &[(28, 125), (28, 128)],
        ),
        // Level 4: from the copy room's south wall into the lift car behind the shut doors.
        vent(
            "the dead lift",
            In(Level::L4),
            LOW,
            [(122, 100, North, Way), (122, 108, West, Place)],
            &[],
        ),
        // From the upper corridor south of the hall, behind the hall's west wall, to the skywalk
        // lobby.
        vent(
            "the long duct",
            In(Level::L4),
            L4_HIGH,
            [(189, 161, East, Way), (196, 60, East, Way)],
            &[(185, 161), (185, 60)],
        ),
        vent(
            "the camp",
            In(Level::L4),
            LOW,
            [(151, 28, West, Way), (155, 30, South, Way)],
            &[(155, 28)],
        ),
        // Level 37: from the Showers' west wall to the round chamber.
        vent(
            "the dry duct",
            In(Level::L37),
            LOW,
            [(20, 55, East, Way), (14, 55, West, Place)],
            &[],
        ),
        // Level 188: one through the foot of each front of the Central Courtyard.
        vent(
            "the west front",
            City,
            STREET,
            [(231, 192, East, Way), (224, 192, West, Way)],
            &[],
        ),
        vent(
            "the south front",
            City,
            STREET,
            [(264, 232, North, Way), (264, 239, South, Way)],
            &[],
        ),
        vent(
            "the east front",
            City,
            STREET,
            [(280, 223, West, Way), (287, 223, East, Way)],
            &[],
        ),
        vent(
            "the north front",
            City,
            STREET,
            [(252, 183, South, Way), (247, 176, North, Way)],
            &[(252, 181), (247, 181)],
        ),
    ]
};

impl Vent {
    /// The duct's cells from the first mouth to the second, both mouths among them.
    #[must_use]
    pub fn cells(&self) -> Vec<Cell> {
        let y = self.ends[0].mouth.1;
        let mut points = vec![(self.ends[0].mouth.0, self.ends[0].mouth.2)];
        points.extend(&self.turns[..self.turn_count]);
        points.push((self.ends[1].mouth.0, self.ends[1].mouth.2));
        let mut cells = vec![(points[0].0, y, points[0].1)];
        for pair in points.windows(2) {
            let ((mut x, mut z), (tx, tz)) = (pair[0], pair[1]);
            debug_assert!(x == tx || z == tz, "a duct turns at right angles");
            while (x, z) != (tx, tz) {
                x += (tx - x).signum();
                z += (tz - z).signum();
                cells.push((x, y, z));
            }
        }
        cells
    }
}

fn duct_cells() -> &'static HashMap<Cell, usize> {
    static CELLS: OnceLock<HashMap<Cell, usize>> = OnceLock::new();
    CELLS.get_or_init(|| {
        VENTS
            .iter()
            .enumerate()
            .flat_map(|(i, v)| v.cells().into_iter().map(move |c| (c, i)))
            .collect()
    })
}

/// The vent whose duct holds this block, mouths included.
#[must_use]
pub fn duct_at(x: i32, y: i32, z: i32) -> Option<&'static Vent> {
    duct_cells().get(&(x, y, z)).map(|&i| &VENTS[i])
}

/// The vent and its end whose cover (the trapdoor's block, where a player's feet are) is this
/// block.
#[must_use]
pub fn cover_at(x: i32, y: i32, z: i32) -> Option<(&'static Vent, &'static End)> {
    VENTS
        .iter()
        .flat_map(|v| v.ends.iter().map(move |e| (v, e)))
        .find(|(_, e)| e.cover == (x, y, z))
}

const SIDES: [(i32, i32, i32); 4] = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1)];
const AROUND: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 0, 1),
    (0, 0, -1),
    (0, 1, 0),
    (0, -1, 0),
];

/// What the vents of `site` change, given the site's blocks as they are without the ducts (the
/// walls a duct lies in already built).
#[must_use]
pub fn changes(site: Site, get: &dyn Fn(Cell) -> u8) -> Vec<(Cell, u8)> {
    let mut out = Vec::new();
    for v in VENTS.iter().filter(|v| v.site == site) {
        let cells = v.cells();
        let duct: HashSet<Cell> = cells.iter().copied().collect();
        let fronts: Vec<Cell> = v.ends.iter().map(|e| e.cover).collect();
        // The blocks over and beside the duct, the open side of each mouth left out.
        let mut shell: Vec<Cell> = Vec::new();
        for &(x, y, z) in &cells {
            for (dx, dy, dz) in SIDES.into_iter().chain([(0, 1, 0)]) {
                let n = (x + dx, y + dy, z + dz);
                if !duct.contains(&n) && !fronts.contains(&n) && !shell.contains(&n) {
                    shell.push(n);
                }
            }
        }
        let cased: HashSet<Cell> = shell
            .iter()
            .copied()
            .filter(|&n| passable(get(n)))
            .collect();
        let open = |n: Cell| !duct.contains(&n) && !cased.contains(&n) && passable(get(n));
        for &(x, y, z) in &cells {
            out.push(((x, y, z), AIR));
            out.push(((x, y - 1, z), VENT_DUCT));
        }
        for &n in &shell {
            let seen = AROUND
                .iter()
                .any(|(dx, dy, dz)| open((n.0 + dx, n.1 + dy, n.2 + dz)));
            if cased.contains(&n) || !seen {
                out.push((n, VENT_DUCT));
            }
        }
        for e in &v.ends {
            out.push((e.cover, VENT_COVER));
        }
    }
    out
}

/// A level's vents, built into its grid: the walls and rooms they need, then the ducts.
pub fn build(g: &mut Grid, level: Level) {
    match level {
        Level::L0 => level0(g),
        Level::L37 => level37(g),
        Level::L4 => level4(g),
        Level::L188 => {}
    }
    let (ox, oz) = (g.origin_x, g.origin_z);
    let laid = changes(Site::Level(level), &|(x, y, z)| g.get(x - ox, y, z - oz));
    for ((x, y, z), block) in laid {
        g.set(x - ox, y, z - oz, block);
    }
    if level == Level::L4 {
        let (from, to, step) = L4_SLITS;
        let mut z = from;
        while z <= to {
            g.set(geom::L4_HALL[0], L4_HIGH, z, IRON_BARS_NS);
            z += step;
        }
    }
}

fn fill(g: &mut Grid, b: [i32; 4], y1: i32, y2: i32, block: u8) {
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            for y in y1..=y2 {
                g.set(x, y, z, block);
            }
        }
    }
}

/// Level 0: the partition's thick part, and the thick block of wall with the room in it: 5 x 5,
/// wallpaper, carpet, one chair turned to the wall. Its one light is the level's own.
fn level0(g: &mut Grid) {
    fill(g, L0_PIER, LOW, CEILING_Y - 1, YELLOW_TERRACOTTA);
    fill(g, L0_BLOCK, LOW, CEILING_Y - 1, YELLOW_TERRACOTTA);
    fill(g, L0_ROOM, LOW, CEILING_Y - 1, AIR);
    // Its back to the room: whoever sat here looked at the north wall.
    g.set(
        (L0_ROOM[0] + L0_ROOM[2]) / 2,
        LOW,
        L0_ROOM[1],
        palette::CHAIR_N + palette::facing_offset(Face::South),
    );
}

/// Level 4: the lift car behind the shut doors (three high like the open one, a light in its
/// ceiling), and the thick part of the wall north of the camp (`geom::L4_CAMP_BUTTRESS`).
fn level4(g: &mut Grid) {
    let top = geom::L4_CEILING_Y - 1;
    fill(g, L4_CAR, LOW, top - 1, AIR);
    fill(g, L4_CAR, top, top, SMOOTH_STONE);
    let (x, y, z) = L4_CAR_LIGHT;
    g.set(x, y, z, PEARLESCENT_FROGLIGHT);
    fill(g, geom::L4_CAMP_BUTTRESS, LOW, LOW, GRAY_TERRACOTTA);
    fill(
        g,
        geom::L4_CAMP_BUTTRESS,
        LOW + 1,
        top,
        LIGHT_GRAY_TERRACOTTA,
    );
}

/// Level 37: the round chamber west of the Showers, in the void: tile, a skylight of white glass
/// in the middle of its ceiling, a drain under it: a hole of one block in the floor, one deep and
/// black. (It was an iron trapdoor; iron trapdoors are the vents' covers now.)
fn level37(g: &mut Grid) {
    let (cx, cz, r2) = L37_CHAMBER;
    let inside = |x: i32, z: i32| (x - cx) * (x - cx) + (z - cz) * (z - cz) <= r2;
    for x in cx - 4..=cx + 4 {
        for z in cz - 4..=cz + 4 {
            let wall =
                !inside(x, z) && (-1..=1).any(|dx| (-1..=1).any(|dz| inside(x + dx, z + dz)));
            if inside(x, z) {
                g.set(x, FLOOR_Y, z, QUARTZ_BLOCK);
                let glass = (x - cx).abs() <= 1 && (z - cz).abs() <= 1;
                g.set(
                    x,
                    L37_CHAMBER_CEILING_Y,
                    z,
                    if glass { WHITE_GLASS } else { WHITE_CONCRETE },
                );
            } else if wall {
                for y in FLOOR_Y..=L37_CHAMBER_CEILING_Y {
                    g.set(x, y, z, SMOOTH_QUARTZ);
                }
            }
        }
    }
    g.set(cx, FLOOR_Y, cz, AIR);
    g.set(cx, FLOOR_Y - 1, cz, BLACK_WOOL);
}

/// The city's blocks that its four ducts change. The city stays a function of position: this is
/// [`changes`] over the city without ducts, computed once.
fn city_changes() -> &'static HashMap<Cell, u8> {
    static LAID: OnceLock<HashMap<Cell, u8>> = OnceLock::new();
    LAID.get_or_init(|| {
        changes(Site::City, &|(x, y, z)| level188::without_vents(x, y, z))
            .into_iter()
            .collect()
    })
}

/// What a duct of the city makes of this world block; `None` where the city is as it was.
#[must_use]
pub fn city(x: i32, y: i32, z: i32) -> Option<u8> {
    city_changes().get(&(x, y, z)).copied()
}

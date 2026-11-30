//! Where the survey's things stand, and what of them a party sees (`design/survey.md`).
//! Pure: from the built map and the party's state to a list of [`Part`]s, each with what it shows
//! and who sees it. The game makes the entities from the list (`game::survey`); a part that is not
//! in it any more is taken away.
//!
//! The things stand on the built map and change no block of it: the world never changes. Texts hang
//! on real walls ([`wall_face`]), stands go on free floor ([`standing_spot`]), and a test holds each
//! to the map.

use crate::build::level188::{self, FRONTS, STREET_Y};
use crate::build::Template;
use crate::geom::{FLOOR_Y, Level};
use crate::palette::AIR;
use crate::survey::{self, Gauges, Locker, Office, SYMBOLS, Winches};

/// The name of one part, the same for a party as long as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// A piece of a post's furniture.
    Post(u8),
    PageSheet(u8),
    PageHit(u8),
    LampRack,
    LampHit,
    Locker(u8),
    LockerDial(u8),
    LockerHit(u8),
    Mark(u8),
    Handle(u8),
    HandleHit(u8),
    Stem(u8),
    StemHit(u8),
    Gauges,
    Wheel(u8),
    WheelName(u8),
    WheelHit(u8),
    Sign(u8),
    ClockPost(u8),
    ClockFace(u8),
    ClockHour(u8),
    ClockInk(u8),
    PanelName(u8),
    PanelDial(u8),
    PanelHit(u8),
    Lever,
    LeverHit,
    Umbrella(u8),
    UmbrellaHit,
    WinchDial(u8),
    WinchHit(u8),
    WinchMark(u8),
}

/// What a right click on a part does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The lamp from the first post's rack.
    TakeLamp,
    /// A page of the log.
    Read(u8),
    /// One of the locker's dials.
    Locker(u8),
    /// A handle lying somewhere.
    PickHandle(u8),
    /// A bare valve stem: fit a handle.
    FitHandle(u8),
    /// One of the three gauge wheels.
    Wheel(u8),
    /// One of the panel's dials.
    Panel(u8),
    /// The panel's lever.
    PullLever,
    /// The umbrella stand.
    TakeUmbrella,
    /// A winch's dial.
    Winch(u8),
}

/// What a part says: the same in every language, or a line of the language files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    Raw(String),
    Line(&'static str),
}

/// Who of the party sees a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seen {
    Party,
    /// Shown to the whole party for good once a member holding the lamp has been within this of it.
    Lamp(f64),
    /// Shown to a member holding the lamp in the winch room across the court from this front, for
    /// as long as he does.
    Across(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Text {
        words: Words,
        scale: f32,
        /// The way it faces (a fixed text only).
        yaw: f32,
        /// It turns to face each viewer.
        turning: bool,
        colour: u32,
        /// A dark plate behind it.
        plate: bool,
    },
    /// An item display of a block or an item, sized and turned (a quaternion, x y z w).
    Item {
        item: &'static str,
        size: [f32; 3],
        rotation: [f32; 4],
        turning: bool,
    },
    /// An invisible box a right click finds.
    Hit { width: f32, height: f32 },
}

impl Shape {
    /// Which kind of entity it is: a part keeps its entity while this stays the same.
    #[must_use]
    pub const fn kind(&self) -> u8 {
        match self {
            Self::Text { .. } => 0,
            Self::Item { .. } => 1,
            Self::Hit { .. } => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub key: Key,
    pub pos: (f64, f64, f64),
    pub shape: Shape,
    pub seen: Seen,
}

/// What a party has done with the survey's locks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyState {
    pub locker: Locker,
    /// The two valve handles: lying somewhere (`found` no), or fitted on their stem.
    pub handles: [Handle; 2],
    pub gauges: Gauges,
    pub office: Office,
    pub winches: Winches,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Handle {
    /// Picked up off the floor.
    pub found: bool,
    /// On its valve.
    pub fitted: bool,
}

/// The valves that lack their handle, in [`PartyState::handles`]' order.
pub const BARE_VALVES: [&str; 2] = ["valve_2", "valve_4"];
/// The valve the gauges hold.
pub const GAUGED_VALVE: &str = "valve_3";

impl PartyState {
    #[must_use]
    pub fn new(rng: &mut survey::Rng) -> Self {
        Self {
            locker: Locker::new(rng),
            handles: [Handle::default(); 2],
            gauges: Gauges::new(rng),
            office: Office::new(rng),
            winches: Winches::new(rng),
        }
    }
}

/// What a right click on `key`'s part does.
#[must_use]
pub const fn action(key: Key) -> Option<Action> {
    match key {
        Key::LampHit => Some(Action::TakeLamp),
        Key::PageHit(n) => Some(Action::Read(n)),
        Key::LockerHit(i) => Some(Action::Locker(i)),
        Key::HandleHit(i) => Some(Action::PickHandle(i)),
        Key::StemHit(i) => Some(Action::FitHandle(i)),
        Key::WheelHit(i) => Some(Action::Wheel(i)),
        Key::PanelHit(i) => Some(Action::Panel(i)),
        Key::LeverHit => Some(Action::PullLever),
        Key::UmbrellaHit => Some(Action::TakeUmbrella),
        Key::WinchHit(i) => Some(Action::Winch(i)),
        _ => None,
    }
}

// ------------------------------------------------------------------ placing

/// From the air block `from`, one step at a time along `(dx, dz)` (one of them nought), the first
/// block that is not air: where a text hangs on its face, looking back, and the way it faces. None
/// within `reach`, or when the block above the face is air (a ledge is no wall).
#[must_use]
pub fn wall_face(
    t: &Template,
    from: (i32, i32, i32),
    (dx, dz): (i32, i32),
    reach: i32,
) -> Option<((f64, f64, f64), f32)> {
    let (fx, y, fz) = from;
    for i in 1..=reach {
        let (x, z) = (fx + dx * i, fz + dz * i);
        if t.block_at(x, y, z) == AIR {
            continue;
        }
        if t.block_at(x, y + 1, z) == AIR {
            return None;
        }
        let (px, pz) = (f64::from(x), f64::from(z));
        let (face, yaw) = match (dx, dz) {
            (1, 0) => ((px - 0.02, f64::from(fz) + 0.5), 90.0),
            (-1, 0) => ((px + 1.02, f64::from(fz) + 0.5), -90.0),
            (0, 1) => ((f64::from(fx) + 0.5, pz - 0.02), 180.0),
            _ => ((f64::from(fx) + 0.5, pz + 1.02), 0.0),
        };
        return Some(((face.0, f64::from(y), face.1), yaw));
    }
    None
}

/// The nearest column to `(x, z)` (within 8) with floor under `y` and two blocks of air over it:
/// where a stand goes. `(x, z)` itself when none (a test holds that every one the game uses has
/// one).
#[must_use]
pub fn standing_spot(t: &Template, x: i32, y: i32, z: i32) -> (f64, f64, f64) {
    let free = |x: i32, z: i32| {
        t.block_at(x, y - 1, z) != AIR && t.block_at(x, y, z) == AIR && t.block_at(x, y + 1, z) == AIR
    };
    for r in 0..=8_i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) == r && free(x + dx, z + dz) {
                    return (
                        f64::from(x + dx) + 0.5,
                        f64::from(y),
                        f64::from(z + dz) + 0.5,
                    );
                }
            }
        }
    }
    (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5)
}

/// The height a player stands at on a level's ground floor.
const STAND_Y: i32 = FLOOR_Y + 1;
/// Ink on the yellow walls, on the pool's white tile.
const INK: u32 = 0x00FF_E6A3;
const INK_ON_TILE: u32 = 0x007A_5A12;
const PLAIN: u32 = 0x00FF_FFFF;
const GREEN: u32 = 0x009B_E28A;

const FLAT: [f32; 4] = [std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2];
const UPRIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

fn item(key: Key, pos: (f64, f64, f64), item: &'static str, size: [f32; 3]) -> Part {
    Part {
        key,
        pos,
        shape: Shape::Item {
            item,
            size,
            rotation: UPRIGHT,
            turning: false,
        },
        seen: Seen::Party,
    }
}

fn hit(key: Key, pos: (f64, f64, f64), width: f32, height: f32) -> Part {
    Part {
        key,
        pos,
        shape: Shape::Hit { width, height },
        seen: Seen::Party,
    }
}

/// A text that turns to its viewer, on a dark plate.
fn sign(key: Key, pos: (f64, f64, f64), words: Words, scale: f32, colour: u32) -> Part {
    Part {
        key,
        pos,
        shape: Shape::Text {
            words,
            scale,
            yaw: 0.0,
            turning: true,
            colour,
            plate: true,
        },
        seen: Seen::Party,
    }
}

/// Ink on a wall: fixed to its face, no plate.
fn ink(key: Key, face: ((f64, f64, f64), f32), words: Words, colour: u32, seen: Seen, scale: f32) -> Part {
    Part {
        key,
        pos: face.0,
        shape: Shape::Text {
            words,
            scale,
            yaw: face.1,
            turning: false,
            colour,
            plate: false,
        },
        seen,
    }
}

/// A survey post: a trestle table across `x` and `x + 1` at the ground floor's `z`, its left end
/// marked with an orange flag, a case and a lantern-cube on it; the page lies at its right end.
fn post(out: &mut Vec<Part>, (x, y, z): (f64, f64, f64), page: u8) {
    let mut n = 0;
    let mut push = |pos, what, size| {
        out.push(item(Key::Post(n), pos, what, size));
        n += 1;
    };
    push((x + 0.5, y + 0.86, z), "minecraft:spruce_planks", [1.9, 0.1, 0.9]);
    for (dx, dz) in [(-0.4, -0.35), (-0.4, 0.35), (1.4, -0.35), (1.4, 0.35)] {
        push((x + dx, y + 0.4, z + dz), "minecraft:dark_oak_planks", [0.1, 0.82, 0.1]);
    }
    push((x - 0.55, y + 1.0, z), "minecraft:dark_oak_planks", [0.08, 2.0, 0.08]);
    push((x - 0.28, y + 1.82, z), "minecraft:orange_wool", [0.5, 0.3, 0.05]);
    push((x - 0.1, y + 1.07, z + 0.15), "minecraft:barrel", [0.45, 0.3, 0.32]);
    push((x + 0.5, y + 1.03, z - 0.25), "minecraft:sea_lantern", [0.22, 0.22, 0.22]);
    // The cables the survey ran along the floor.
    push((x + 0.5, y + 0.02, z + 0.8), "minecraft:black_concrete", [0.06, 0.04, 1.2]);
    push((x - 0.2, y + 0.02, z + 1.4), "minecraft:black_concrete", [1.4, 0.04, 0.06]);
    paper(out, (x + 1.15, y + 0.93, z), page);
}

/// A page lying flat, and the box a right click finds it by.
fn paper(out: &mut Vec<Part>, pos: (f64, f64, f64), page: u8) {
    out.push(Part {
        key: Key::PageSheet(page),
        pos,
        shape: Shape::Item {
            item: "minecraft:paper",
            size: [0.45, 0.45, 0.45],
            rotation: FLAT,
            turning: false,
        },
        seen: Seen::Party,
    });
    out.push(hit(Key::PageHit(page), (pos.0, pos.1 - 0.1, pos.2), 0.55, 0.35));
}

// ------------------------------------------------------------------ Level 0

/// The first post, in the landing room: the table's column (local).
pub const L0_POST: (i32, i32) = (84, 14);
/// Where the locker's front is (local x of its face, z of its middle).
pub const L0_LOCKER: (f64, f64) = (88.0, 14.0);
/// The air block each of the locker code's three marks is searched from, and the way it looks.
pub const L0_CODE_MARKS: [((i32, i32), (i32, i32)); 3] =
    [((78, 12), (0, -1)), ((88, 20), (1, 0)), ((80, 25), (0, 1))];
/// How far a code mark is searched for.
pub const L0_MARK_REACH: i32 = 40;

fn level0(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let (px, pz) = L0_POST;
    let p = (f64::from(px) + 0.5, f64::from(STAND_Y), f64::from(pz) + 0.5);
    post(out, p, 1);
    out.push(item(
        Key::LampRack,
        (p.0 + 0.55, p.1 + 1.06, p.2 + 0.25),
        "minecraft:lantern",
        [0.5, 0.5, 0.5],
    ));
    out.push(hit(Key::LampHit, (p.0 + 0.5, p.1 + 0.9, p.2 + 0.15), 0.6, 0.45));
    locker(s, out);
    let colour = INK;
    for (i, ((mx, mz), dir)) in L0_CODE_MARKS.into_iter().enumerate() {
        let Some(face) = wall_face(t, (mx, STAND_Y + 1, mz), dir, L0_MARK_REACH) else {
            continue;
        };
        let dots = "\u{2022}".repeat(i + 1);
        let words = Words::Raw(format!("{dots} {}", s.locker.code[i]));
        let key = Key::Mark(u8::try_from(i).unwrap_or(0));
        out.push(ink(key, face, words, colour, Seen::Lamp(survey::LAMP_REACH), 2.5));
    }
}

fn locker(s: &PartyState, out: &mut Vec<Part>) {
    let (fx, z) = L0_LOCKER;
    let y = f64::from(STAND_Y);
    out.push(item(
        Key::Locker(0),
        (fx + 0.3, y + 0.95, z + 0.5),
        "minecraft:iron_block",
        [0.55, 1.9, 1.35],
    ));
    if s.locker.open {
        out.push(item(
            Key::Locker(1),
            (fx + 0.005, y + 0.95, z + 0.5),
            "minecraft:black_concrete",
            [0.05, 1.5, 1.1],
        ));
        out.push(item(
            Key::Locker(2),
            (fx - 0.05, y + 0.65, z + 0.5),
            "minecraft:clock",
            [0.5, 0.5, 0.5],
        ));
        paper(out, (fx - 0.05, y + 1.15, z + 0.5), 2);
        return;
    }
    out.push(item(
        Key::Locker(1),
        (fx + 0.005, y + 0.95, z + 0.5),
        "minecraft:light_gray_concrete",
        [0.05, 1.75, 1.2],
    ));
    for i in 0..3_u8 {
        let dz = z + 0.5 + (f64::from(i) - 1.0) * 0.38;
        out.push(Part {
            key: Key::LockerDial(i),
            pos: (fx - 0.03, y + 1.1, dz),
            shape: Shape::Text {
                words: Words::Raw(s.locker.dials[usize::from(i)].to_string()),
                scale: 1.1,
                yaw: 90.0,
                turning: false,
                colour: PLAIN,
                plate: true,
            },
            seen: Seen::Party,
        });
        out.push(hit(Key::LockerHit(i), (fx - 0.12, y + 1.05, dz), 0.3, 0.35));
    }
}

// ------------------------------------------------------------------ Level 37

/// The second post, on the first room's north deck (local).
pub const L37_POST: (i32, i32) = (35, 12);
/// Where handle A lies: the middle of the Round Room's pool (local); it lies on its bed.
pub const L37_HANDLE_A: (i32, i32) = (156, 96);
/// Where handle B lies: the middle of the Well's floor (local).
pub const L37_HANDLE_B: (i32, i32) = (186, 99);
/// The valve stems' blocks (local): valves 2 and 4's levers.
pub const L37_STEMS: [(i32, i32, i32); 2] = [(135, STAND_Y + 1, 81), (229, STAND_Y + 1, 174)];
/// The gauge board's wall, searched from this air block towards the west (local).
pub const L37_BOARD_FROM: (i32, i32) = (173, 151);
/// The three wheels along the causeway (local x), at this z.
pub const L37_WHEELS: [i32; 3] = [176, 188, 200];
pub const L37_WHEEL_Z: i32 = 151;
/// The page by the gauges (local).
pub const L37_GAUGE_PAGE: (i32, i32) = (174, 150);
/// The ink marks of the pool: the air block each is searched from, the way, the line.
pub const L37_INKS: [((i32, i32), (i32, i32), &str); 4] = [
    ((131, 80), (0, 1), "backrooms.survey.ink.l37_round"),
    ((152, 80), (0, 1), "backrooms.survey.ink.l37_dive"),
    // Valve 4 hangs on the Lane Hall's island pillar (229, 175): on its west face.
    ((227, 175), (1, 0), "backrooms.survey.ink.l37_well"),
    ((182, 112), (0, -1), "backrooms.survey.ink.l37_down"),
];

/// The lowest air-or-water cell over the bed at local `(x, z)`: where a thing lies on a pool's
/// bed.
#[must_use]
pub fn on_the_bed(t: &Template, x: i32, z: i32) -> f64 {
    let mut y = FLOOR_Y;
    while y > FLOOR_Y - 8 && matches!(t.block_at(x, y, z), AIR | crate::palette::WATER) {
        y -= 1;
    }
    f64::from(y + 1)
}

fn level37(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let x0 = Level::L37.min_x();
    let (px, pz) = L37_POST;
    let p = standing_spot(t, x0 + px, STAND_Y, pz);
    post(out, p, 3);
    // The handles where they lie, and the bare stems of their valves.
    let lies = [
        (
            f64::from(x0 + L37_HANDLE_A.0) + 0.5,
            on_the_bed(t, x0 + L37_HANDLE_A.0, L37_HANDLE_A.1) + 0.12,
            f64::from(L37_HANDLE_A.1) + 0.5,
        ),
        (
            f64::from(x0 + L37_HANDLE_B.0) + 0.5,
            f64::from(STAND_Y) + 0.12,
            f64::from(L37_HANDLE_B.1) + 0.5,
        ),
    ];
    for (i, handle) in s.handles.into_iter().enumerate() {
        let n = u8::try_from(i).unwrap_or(0);
        if !handle.found {
            let at = lies[i];
            out.push(Part {
                key: Key::Handle(n),
                pos: at,
                shape: Shape::Item {
                    item: "minecraft:iron_trapdoor",
                    size: [0.75, 0.75, 0.2],
                    rotation: FLAT,
                    turning: false,
                },
                seen: Seen::Party,
            });
            out.push(hit(Key::HandleHit(n), (at.0, at.1 - 0.12, at.2), 0.9, 0.5));
        }
        if !handle.fitted {
            let (lx, y, lz) = L37_STEMS[i];
            let (sx, sz) = (f64::from(x0 + lx) + 0.5, f64::from(lz) + 0.5);
            out.push(item(
                Key::Stem(n),
                (sx, f64::from(y) + 0.5, sz),
                "minecraft:iron_block",
                [0.14, 0.14, 0.14],
            ));
            out.push(hit(Key::StemHit(n), (sx, f64::from(y) + 0.15, sz), 0.75, 0.7));
        }
    }
    gauges(t, s, out);
    for (i, ((mx, mz), dir, line)) in L37_INKS.into_iter().enumerate() {
        let Some(face) = wall_face(t, (x0 + mx, STAND_Y + 1, mz), dir, 12) else {
            continue;
        };
        let key = Key::Mark(u8::try_from(i).unwrap_or(0));
        out.push(ink(
            key,
            face,
            Words::Line(line),
            INK_ON_TILE,
            Seen::Lamp(survey::INK_REACH),
            1.3,
        ));
    }
}

/// The gauge board's lines: three needles of five, the middle mark over them.
#[must_use]
pub fn board(gauges: &Gauges) -> String {
    let mut out = String::from("      \u{25bc}\n");
    for (i, name) in ["I  ", "II ", "III"].into_iter().enumerate() {
        out.push_str(name);
        for step in 0..survey::NEEDLE_STEPS {
            out.push(' ');
            out.push_str(if step == gauges.needles[i] {
                "\u{25cf}"
            } else {
                "\u{25cb}"
            });
        }
        if i < 2 {
            out.push('\n');
        }
    }
    out
}

fn gauges(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let x0 = Level::L37.min_x();
    let (bx, bz) = L37_BOARD_FROM;
    if let Some(face) = wall_face(t, (x0 + bx, STAND_Y + 1, bz), (-1, 0), 8) {
        out.push(Part {
            key: Key::Gauges,
            pos: face.0,
            shape: Shape::Text {
                words: Words::Raw(board(&s.gauges)),
                scale: 1.6,
                yaw: face.1,
                turning: false,
                colour: if s.gauges.level { GREEN } else { PLAIN },
                plate: true,
            },
            seen: Seen::Party,
        });
    }
    for (i, x) in L37_WHEELS.into_iter().enumerate() {
        let n = u8::try_from(i).unwrap_or(0);
        let at = (
            f64::from(x0 + x) + 0.5,
            f64::from(STAND_Y) + 0.9,
            f64::from(L37_WHEEL_Z) + 0.5,
        );
        out.push(item(
            Key::Wheel(n),
            at,
            "minecraft:iron_trapdoor",
            [0.7, 0.7, 0.15],
        ));
        out.push(sign(
            Key::WheelName(n),
            (at.0, at.1 + 0.6, at.2),
            Words::Raw(["A", "B", "C"][i].to_owned()),
            1.3,
            PLAIN,
        ));
        out.push(hit(Key::WheelHit(n), (at.0, at.1 - 0.4, at.2), 0.8, 0.8));
    }
    let page = standing_spot(t, x0 + L37_GAUGE_PAGE.0, STAND_Y, L37_GAUGE_PAGE.1);
    out.push(item(
        Key::Post(40),
        (page.0, page.1 + 0.45, page.2),
        "minecraft:dark_oak_planks",
        [0.12, 0.9, 0.12],
    ));
    paper(out, (page.0, page.1 + 0.95, page.2), 4);
}

// ------------------------------------------------------------------ Level 4

/// Each department's sign: its field's middle (local x, z), in the panel's order.
pub const L4_FIELDS: [(i32, i32); 4] = [(54, 46), (170, 62), (54, 160), (170, 160)];
/// Where each department's three clocks stand, from its field's middle.
pub const L4_CLOCK_OFFSETS: [(i32, i32); 3] = [(-22, -12), (16, 4), (-6, 22)];
/// The panel's wall, searched from these air blocks towards the north (local x, at this z).
pub const L4_PANEL: ([i32; 5], i32) = ([114, 116, 118, 120, 122], 93);
/// The umbrella stand, in the camp (local).
pub const L4_STAND: (i32, i32) = (153, 35);
/// The camp's page, by the cases (local).
pub const L4_CAMP_PAGE: (i32, i32) = (157, 34);

fn level4(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let x0 = Level::L4.min_x();
    for (d, (fx, fz)) in L4_FIELDS.into_iter().enumerate() {
        let n = u8::try_from(d).unwrap_or(0);
        out.push(sign(
            Key::Sign(n),
            (f64::from(x0 + fx) + 0.5, f64::from(FLOOR_Y + 4), f64::from(fz) + 0.5),
            Words::Line(
                [
                    "backrooms.survey.dept.0",
                    "backrooms.survey.dept.1",
                    "backrooms.survey.dept.2",
                    "backrooms.survey.dept.3",
                ][d],
            ),
            2.2,
            PLAIN,
        ));
        for (c, (dx, dz)) in L4_CLOCK_OFFSETS.into_iter().enumerate() {
            let k = u8::try_from(d * survey::CLOCKS_EACH + c).unwrap_or(0);
            let at = standing_spot(t, x0 + fx + dx, STAND_Y, fz + dz);
            out.push(item(
                Key::ClockPost(k),
                (at.0, at.1 + 0.55, at.2),
                "minecraft:dark_oak_planks",
                [0.12, 1.1, 0.12],
            ));
            out.push(Part {
                key: Key::ClockFace(k),
                pos: (at.0, at.1 + 1.45, at.2),
                shape: Shape::Item {
                    item: "minecraft:clock",
                    size: [0.7, 0.7, 0.7],
                    rotation: UPRIGHT,
                    turning: true,
                },
                seen: Seen::Party,
            });
            out.push(sign(
                Key::ClockHour(k),
                (at.0, at.1 + 0.9, at.2),
                Words::Raw(format!("{:02}:00", s.office.clocks[d][c])),
                1.2,
                PLAIN,
            ));
            if s.office.circled[d] == c {
                out.push(Part {
                    key: Key::ClockInk(k),
                    pos: (at.0, at.1 + 0.75, at.2),
                    shape: Shape::Text {
                        words: Words::Raw("\u{25cb}".to_owned()),
                        scale: 7.0,
                        yaw: 0.0,
                        turning: true,
                        colour: INK,
                        plate: false,
                    },
                    seen: Seen::Lamp(survey::INK_REACH),
                });
            }
        }
    }
    panel(t, s, out);
    // The umbrellas: a canopy on a pole in the camp.
    let stand = standing_spot(t, x0 + L4_STAND.0, STAND_Y, L4_STAND.1);
    out.push(item(
        Key::Umbrella(0),
        (stand.0, stand.1 + 0.75, stand.2),
        "minecraft:black_wool",
        [0.06, 1.5, 0.06],
    ));
    out.push(item(
        Key::Umbrella(1),
        (stand.0, stand.1 + 1.55, stand.2),
        "minecraft:black_wool",
        [0.8, 0.18, 0.8],
    ));
    out.push(item(
        Key::Umbrella(2),
        (stand.0, stand.1 + 1.68, stand.2),
        "minecraft:black_wool",
        [0.45, 0.14, 0.45],
    ));
    out.push(hit(Key::UmbrellaHit, stand, 0.9, 1.8));
    let page = standing_spot(t, x0 + L4_CAMP_PAGE.0, STAND_Y, L4_CAMP_PAGE.1);
    out.push(item(
        Key::Post(41),
        (page.0, page.1 + 0.45, page.2),
        "minecraft:dark_oak_planks",
        [0.12, 0.9, 0.12],
    ));
    paper(out, (page.0, page.1 + 0.95, page.2), 5);
}

fn panel(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let x0 = Level::L4.min_x();
    let (xs, z) = L4_PANEL;
    for (i, x) in xs.into_iter().take(4).enumerate() {
        let n = u8::try_from(i).unwrap_or(0);
        let Some(face) = wall_face(t, (x0 + x, STAND_Y + 1, z), (0, -1), 8) else {
            continue;
        };
        let (px, y, pz) = face.0;
        out.push(Part {
            key: Key::PanelName(n),
            pos: (px, y + 0.55, pz),
            shape: Shape::Text {
                words: Words::Raw(SYMBOLS[i].to_owned()),
                scale: 1.4,
                yaw: face.1,
                turning: false,
                colour: PLAIN,
                plate: true,
            },
            seen: Seen::Party,
        });
        out.push(Part {
            key: Key::PanelDial(n),
            pos: (px, y, pz),
            shape: Shape::Text {
                words: Words::Raw(s.office.dials[i].to_string()),
                scale: 1.6,
                yaw: face.1,
                turning: false,
                colour: if s.office.powered { GREEN } else { PLAIN },
                plate: true,
            },
            seen: Seen::Party,
        });
        out.push(hit(Key::PanelHit(n), (px, y - 0.1, pz + 0.15), 0.8, 0.8));
    }
    let (lever_x, z) = (xs[4], z);
    if let Some(face) = wall_face(t, (x0 + lever_x, STAND_Y + 1, z), (0, -1), 8) {
        let (px, y, pz) = face.0;
        out.push(Part {
            key: Key::Lever,
            pos: (px, y + 0.25, pz + 0.08),
            shape: Shape::Item {
                item: "minecraft:lever",
                size: [0.7, 0.7, 0.7],
                rotation: UPRIGHT,
                turning: false,
            },
            seen: Seen::Party,
        });
        out.push(hit(Key::LeverHit, (px, y - 0.1, pz + 0.18), 0.7, 0.8));
    }
}

// ------------------------------------------------------------------ Level 188

/// The page of the arrival storey (the city's own u, v), on storey 10.
pub const L188_STATION_PAGE: (i32, i32) = (72, 175);
/// The page beside the circle (u, v), on the courtyard's floor.
pub const L188_CIRCLE_PAGE: (i32, i32) = (251, 204);
/// Each winch's dial, beside its cord in its room (u, v), in the fronts' order.
pub const L188_DIALS: [(i32, i32); 4] = [(230, 203), (255, 233), (281, 207), (251, 182)];

/// The world position of the city's `(u, y, v)`.
fn city(u: f64, y: f64, v: f64) -> (f64, f64, f64) {
    (u + f64::from(level188::X0), y, v + f64::from(level188::Z0))
}

fn level188(t: &Template, s: &PartyState, out: &mut Vec<Part>) {
    let (wx, _, wz) = level188::world(L188_STATION_PAGE.0, 0, L188_STATION_PAGE.1);
    let floor = level188::floor_y(10) + 1;
    let page = standing_spot(t, wx, floor, wz);
    out.push(item(
        Key::Post(42),
        (page.0, page.1 + 0.45, page.2),
        "minecraft:dark_oak_planks",
        [0.12, 0.9, 0.12],
    ));
    paper(out, (page.0, page.1 + 0.95, page.2), 7);
    let (cx, _, cz) = level188::world(L188_CIRCLE_PAGE.0, 0, L188_CIRCLE_PAGE.1);
    let circle = standing_spot(t, cx, STREET_Y + 1, cz);
    out.push(item(
        Key::Post(43),
        (circle.0, circle.1 + 0.45, circle.2),
        "minecraft:dark_oak_planks",
        [0.12, 0.9, 0.12],
    ));
    paper(out, (circle.0, circle.1 + 0.95, circle.2), 8);
    for (f, front) in FRONTS.iter().enumerate() {
        let n = u8::try_from(f).unwrap_or(0);
        // The dial beside the cord, at the height of the player's eyes.
        let (du, dv) = L188_DIALS[f];
        let floor = f64::from(level188::floor_y(front.storey) + 1);
        let at = city(f64::from(du) + 0.5, floor, f64::from(dv) + 0.5);
        out.push(sign(
            Key::WinchDial(n),
            (at.0, at.1 + 1.4, at.2),
            Words::Raw(SYMBOLS[usize::from(s.winches.dials[f])].to_owned()),
            1.8,
            PLAIN,
        ));
        out.push(hit(Key::WinchHit(n), (at.0, at.1 + 1.2, at.2), 0.8, 0.9));
        out.push(mark(f, s.winches.marks[f]));
    }
}

/// A winch's mark on the court face of its front, level with the windows of the room across it.
#[must_use]
pub fn mark(f: usize, symbol: u8) -> Part {
    let front = &FRONTS[f];
    let across = &FRONTS[survey::opposite(f)];
    let y = f64::from(level188::floor_y(across.storey) + 3);
    let middle = f64::from(front.from + front.to + 1) / 2.0;
    let line = f64::from(front.line);
    let (pos, yaw) = match front.side {
        level188::Side::West => (city(line + 1.02, y, middle), -90.0),
        level188::Side::South => (city(middle, y, line - 0.02), 180.0),
        level188::Side::East => (city(line - 0.02, y, middle), 90.0),
        level188::Side::North => (city(middle, y, line + 1.02), 0.0),
    };
    let n = u8::try_from(f).unwrap_or(0);
    ink(
        Key::WinchMark(n),
        (pos, yaw),
        Words::Raw(SYMBOLS[usize::from(symbol) % 6].to_owned()),
        INK,
        Seen::Across(n),
        8.0,
    )
}

/// Everything of the survey a party in `level` has before it now.
#[must_use]
pub fn scene(t: &Template, level: Level, s: &PartyState) -> Vec<Part> {
    let mut out = Vec::new();
    match level {
        Level::L0 => level0(t, s, &mut out),
        Level::L37 => level37(t, s, &mut out),
        Level::L4 => level4(t, s, &mut out),
        Level::L188 => level188(t, s, &mut out),
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn state(seed: u64) -> PartyState {
        let mut x = seed;
        PartyState::new(&mut move |n| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (x >> 33) % n.max(1)
        })
    }

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    fn cell(p: (f64, f64, f64)) -> (i32, i32, i32) {
        #[allow(clippy::cast_possible_truncation)]
        let f = |v: f64| v.floor() as i32;
        (f(p.0), f(p.1), f(p.2))
    }

    #[test]
    fn every_level_has_parts_with_their_own_keys_and_the_same_state_gives_the_same_scene() {
        let t = template();
        for level in [Level::L0, Level::L37, Level::L4, Level::L188] {
            let s = state(7);
            let parts = scene(t, level, &s);
            assert!(!parts.is_empty(), "{level:?}");
            let keys: HashSet<Key> = parts.iter().map(|p| p.key).collect();
            assert_eq!(keys.len(), parts.len(), "{level:?}: a key twice");
            assert_eq!(parts, scene(t, level, &s));
            for part in &parts {
                let (x, y, z) = part.pos;
                assert!(x.is_finite() && y.is_finite() && z.is_finite());
            }
        }
    }

    #[test]
    fn every_ink_hangs_on_a_wall_of_the_map() {
        let t = template();
        for (level, marks) in [(Level::L0, 3), (Level::L37, 4)] {
            let s = state(11);
            let inks: Vec<Part> = scene(t, level, &s)
                .into_iter()
                .filter(|p| matches!(p.key, Key::Mark(_)))
                .collect();
            assert_eq!(inks.len(), marks, "{level:?}: a mark found no wall");
            for ink in inks {
                let Shape::Text { yaw, turning, .. } = ink.shape else {
                    panic!("an ink is a text");
                };
                assert!(!turning);
                let (x, y, z) = ink.pos;
                // Half a block behind its face is the wall.
                let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
                let behind = (x + sin * 0.5, y, z - cos * 0.5);
                let (bx, by, bz) = cell(behind);
                assert_ne!(t.block_at(bx, by, bz), AIR, "{level:?} {:?}", ink.pos);
                let (fx, fy, fz) = cell((x - sin * 0.4, y, z + cos * 0.4));
                assert_eq!(t.block_at(fx, fy, fz), AIR, "{level:?} {:?}: not in a room", ink.pos);
            }
        }
    }

    #[test]
    fn the_posts_and_stands_have_floor_under_them_and_air_to_stand_in() {
        let t = template();
        let free = |x: i32, y: i32, z: i32| {
            t.block_at(x, y - 1, z) != AIR && t.block_at(x, y, z) == AIR
        };
        for (x, z) in [
            (L37_POST.0 + Level::L37.min_x(), L37_POST.1),
            (L37_GAUGE_PAGE.0 + Level::L37.min_x(), L37_GAUGE_PAGE.1),
            (L4_STAND.0 + Level::L4.min_x(), L4_STAND.1),
            (L4_CAMP_PAGE.0 + Level::L4.min_x(), L4_CAMP_PAGE.1),
        ] {
            let (sx, y, sz) = cell(standing_spot(t, x, STAND_Y, z));
            assert!(free(sx, y, sz), "({x}, {z})");
            assert!((sx - x).abs() <= 8 && (sz - z).abs() <= 8, "({x}, {z}) moved far");
        }
        // The Level 0 post and its locker stand in the cleared landing room.
        let (px, pz) = L0_POST;
        for dx in -1..=2 {
            assert!(free(px + dx, STAND_Y, pz), "post column {dx}");
        }
        let (x1, z1, x2, z2) = crate::geom::level0_spawn_chamber();
        assert!(px - 1 > x1 && (L0_LOCKER.0 as i32) < x2 && pz > z1 && pz + 2 < z2);
        // Level 4's department clocks: three apart in every field.
        for (fx, fz) in L4_FIELDS {
            let mut seen = HashSet::new();
            for (dx, dz) in L4_CLOCK_OFFSETS {
                let (x, y, z) = cell(standing_spot(
                    t,
                    Level::L4.min_x() + fx + dx,
                    STAND_Y,
                    fz + dz,
                ));
                assert!(free(x, y, z), "field ({fx}, {fz}) offset ({dx}, {dz})");
                seen.insert((x, z));
            }
            assert_eq!(seen.len(), 3, "field ({fx}, {fz}): two clocks on one spot");
        }
    }

    /// The copy room's door is at 111 and 112: a dial there found no wall and the panel could
    /// never be set.
    #[test]
    fn the_panel_has_its_four_dials_and_its_lever() {
        let keys: HashSet<Key> = scene(template(), Level::L4, &state(3))
            .into_iter()
            .map(|p| p.key)
            .collect();
        for i in 0..4 {
            assert!(keys.contains(&Key::PanelDial(i)), "dial {i}");
            assert!(keys.contains(&Key::PanelHit(i)), "dial {i}'s box");
        }
        assert!(keys.contains(&Key::Lever) && keys.contains(&Key::LeverHit));
    }

    #[test]
    fn the_pools_handles_lie_where_the_design_says() {
        let t = template();
        let x0 = Level::L37.min_x();
        // Handle A is on the round pool's bed: under water.
        let y = on_the_bed(t, x0 + L37_HANDLE_A.0, L37_HANDLE_A.1);
        assert!(y < f64::from(FLOOR_Y), "{y}");
        assert_eq!(
            t.block_at(x0 + L37_HANDLE_A.0, cell((0.0, y, 0.0)).1, L37_HANDLE_A.1),
            crate::palette::WATER
        );
        // Handle B is on the dry floor of the Well.
        assert_eq!(
            t.block_at(x0 + L37_HANDLE_B.0, STAND_Y, L37_HANDLE_B.1),
            AIR
        );
        assert_ne!(
            t.block_at(x0 + L37_HANDLE_B.0, STAND_Y - 1, L37_HANDLE_B.1),
            AIR
        );
        // The stems stand where the levers hang.
        for (i, valve) in BARE_VALVES.into_iter().enumerate() {
            let (lx, y, lz) = L37_STEMS[i];
            assert_eq!(
                crate::geom::node_location(Level::L37, valve),
                Some((x0 + lx, y, lz)),
                "{valve}"
            );
        }
        // Wheels stand on the causeway's floor, in air.
        for x in L37_WHEELS {
            assert_ne!(t.block_at(x0 + x, FLOOR_Y, L37_WHEEL_Z), AIR, "wheel at {x}");
            assert_eq!(t.block_at(x0 + x, STAND_Y, L37_WHEEL_Z), AIR, "wheel at {x}");
        }
    }

    #[test]
    fn the_winch_dials_stand_in_their_rooms_and_the_marks_on_their_fronts() {
        let t = template();
        for (f, front) in FRONTS.iter().enumerate() {
            let (u, v) = L188_DIALS[f];
            let [u1, v1, u2, v2] = front.room;
            assert!(
                u >= u1 && u <= u2 && v >= v1 && v <= v2,
                "dial {f} outside its room"
            );
            let (x, y, z) = level188::world(u, level188::floor_y(front.storey) + 2, v);
            assert_eq!(t.block_at(x, y, z), AIR, "dial {f} in a block");
            assert!(
                (u - front.cord.0).abs() <= 3 && (v - front.cord.1).abs() <= 3,
                "dial {f} far from its cord"
            );
            let part = mark(f, 0);
            let Shape::Text { yaw, .. } = part.shape else {
                panic!()
            };
            let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
            let (px, py, pz) = part.pos;
            let (bx, by, bz) = cell((px + sin * 0.5, py, pz - cos * 0.5));
            assert_ne!(t.block_at(bx, by, bz), AIR, "mark {f} not on a wall");
            let (ax, ay, az) = cell((px - sin * 1.0, py, pz + cos * 1.0));
            assert_eq!(t.block_at(ax, ay, az), AIR, "mark {f} not in the court");
        }
    }

    #[test]
    fn an_open_locker_and_fitted_handles_leave_the_scene() {
        let t = template();
        let mut s = state(3);
        let closed = scene(t, Level::L0, &s);
        assert!(closed.iter().any(|p| matches!(p.key, Key::LockerHit(_))));
        assert!(!closed.iter().any(|p| p.key == Key::PageHit(2)));
        s.locker.open = true;
        let open = scene(t, Level::L0, &s);
        assert!(!open.iter().any(|p| matches!(p.key, Key::LockerHit(_))));
        assert!(open.iter().any(|p| p.key == Key::PageHit(2)));
        let before = scene(t, Level::L37, &s);
        assert!(before.iter().any(|p| p.key == Key::HandleHit(0)));
        assert!(before.iter().any(|p| p.key == Key::StemHit(0)));
        s.handles[0] = Handle {
            found: true,
            fitted: true,
        };
        let after = scene(t, Level::L37, &s);
        assert!(!after.iter().any(|p| p.key == Key::HandleHit(0)));
        assert!(!after.iter().any(|p| p.key == Key::StemHit(0)));
        assert!(after.iter().any(|p| p.key == Key::StemHit(1)));
    }

    #[test]
    fn the_codes_ink_says_what_the_locker_wants() {
        let t = template();
        let s = state(5);
        let words: Vec<String> = scene(t, Level::L0, &s)
            .into_iter()
            .filter_map(|p| match (p.key, p.shape) {
                (
                    Key::Mark(_),
                    Shape::Text {
                        words: Words::Raw(w),
                        ..
                    },
                ) => Some(w),
                _ => None,
            })
            .collect();
        assert_eq!(words.len(), 3);
        for (i, word) in words.iter().enumerate() {
            assert_eq!(
                *word,
                format!("{} {}", "\u{2022}".repeat(i + 1), s.locker.code[i])
            );
        }
    }

    #[test]
    fn every_action_is_on_a_hit_box_of_its_scene() {
        let t = template();
        let s = state(9);
        for level in [Level::L0, Level::L37, Level::L4, Level::L188] {
            for part in scene(t, level, &s) {
                let clickable = action(part.key).is_some();
                assert_eq!(
                    clickable,
                    matches!(part.shape, Shape::Hit { .. }),
                    "{level:?} {:?}",
                    part.key
                );
            }
        }
    }
}

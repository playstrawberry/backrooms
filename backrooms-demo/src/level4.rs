//! Level 4's rules (`design/level-4.md`, "What a party does"), pure. The map's
//! tables are `geom`'s Level 4 part; what differs per party is shown by fake blocks
//! (`game::level4` sends them), never built.
//!
//! - **The exit that leaves**. Of the four exit signs one is lit for a party. When no
//!   living member has had it in sight for [`UNSEEN_TICKS`], it goes dark and the next one of the
//!   run's order lights. A member who comes within [`OPEN_REACH`] blocks of the lit door while a
//!   member has its sign in sight opens it for the party, for good. Behind it, the dark lobby
//!   leads to the stair's foot.
//! - **In sight**: the sign is within [`SIGHT_RANGE`] blocks of the eyes, within 60 degrees of the
//!   look ([`SIGHT_COS`]), and nothing solid lies between ([`see_through`]). Glass counts as clear,
//!   on purpose: a player who sees the green light through a glass wall sees it, and a sign must
//!   never go dark before his eyes.
//! - **The blinds**: a cord lowers them over the hall's window for the party for
//!   [`BLINDS_TICKS`]; they rattle in the last [`RATTLE_TICKS`]. While they are up, a member in
//!   the hall loses a point of his mind every [`HALL_DRAIN_TICKS`] (two seconds).
//! - **The camp**: three notes on the wall; three cases, each with a juice and a
//!   keepsake for every member.

use std::collections::HashMap;

use crate::geom::{
    self, FLOOR_Y, L4_CASES, L4_CORD_Y, L4_CORDS, L4_EXITS, L4_HALL_FLOOR, L4_LOCKED_DOORS,
    L4_NOTES, L4_SIGN_Y, L4_UPPER_CEILING_Y, L4_UPPER_FLOOR_Y, L4_WINDOW_X, L4_WINDOW_Y,
    L4_WINDOW_Z, L4Exit, Level, Spot, l4_world,
};
use crate::palette::{
    AIR, BLINDS, CAULDRON, CHAIN, CHAIR_N, COMPUTER_N, DARK_OAK_FENCE, DESK_N, EXIT_SIGN_LIT,
    GLASS, IRON_BARS, IRON_TRAPDOOR, LADDER, LIGHT_BLUE_STAINED_GLASS, PARTITION_TOP,
    QUARTZ_SLAB_BOTTOM, SPRUCE_SLAB, TABLE_TOP, TASK_CHAIR_N, WHITE_PANE, WORKTOP, kind,
};

/// A world block.
pub type Pos = (i32, i32, i32);

/// How far the eyes reach for a sign.
pub const SIGHT_RANGE: f64 = 96.0;
/// The cosine of 60 degrees: the widest angle between the look and a sign still in sight.
pub const SIGHT_COS: f64 = 0.5;
/// The lit sign goes dark after this long out of every living member's sight: 4 s.
pub const UNSEEN_TICKS: u64 = 80;
/// The sight check runs this often: 4 times a second, only for a party in Level 4.
pub const LOOK_TICKS: u64 = 5;
/// A member this close to the lit door (blocks, from the door's face) opens it while it is seen.
pub const OPEN_REACH: f64 = 2.0;
/// The blinds stay down 25 s.
pub const BLINDS_TICKS: u64 = 500;
/// ... and rattle in their last 3 s.
pub const RATTLE_TICKS: u64 = 60;
/// The mind falls one point this often in the hall while the blinds are up: once every two seconds (before
/// it was once a second).
pub const HALL_DRAIN_TICKS: u64 = 40;
/// A party none of whose members is in Level 4 any more loses its run there: looked at once a second.
pub const SWEEP_TICKS: u64 = 20;
/// The juice claims of the camp's three cases (`juice::Juice`), past every station's number.
pub const CASE_CLAIM: usize = 50;

/// The three notes' lines, in the order of `geom::L4_NOTES`.
pub const NOTES: [&str; 3] = [
    "backrooms.l4.note.0",
    "backrooms.l4.note.1",
    "backrooms.l4.note.2",
];

// ---------------------------------------------------------------- sight

/// A block the eye sees through or over: air, glass, panes, bars, chains, ladders and the low
/// things of the office (desks, chairs, tables, slabs, cauldrons, fences). Glass counts as clear on
/// purpose (see the module's notes).
#[must_use]
pub const fn see_through(index: u8) -> bool {
    matches!(
        kind(index),
        AIR | GLASS
            | WHITE_PANE
            | PARTITION_TOP
            | LIGHT_BLUE_STAINED_GLASS
            | CHAIN
            | LADDER
            | DESK_N
            | CHAIR_N
            | WORKTOP
            | TASK_CHAIR_N
            | COMPUTER_N
            | TABLE_TOP
            | IRON_BARS
            | IRON_TRAPDOOR
            | QUARTZ_SLAB_BOTTOM
            | CAULDRON
            | DARK_OAK_FENCE
            | SPRUCE_SLAB
    )
}

/// The way a player looks, as a unit vector (the game's yaw and pitch: yaw 0 is south, +Z).
#[must_use]
pub fn look_vector(yaw: f32, pitch: f32) -> (f64, f64, f64) {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    (
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

/// Whether every block the straight line from `from` to `to` passes through is clear
/// ([`see_through`]): each block it enters, once (a walk through the grid, so no thin wall is
/// stepped over).
#[must_use]
pub fn clear_line(
    block: &dyn Fn(i32, i32, i32) -> u8,
    from: (f64, f64, f64),
    to: (f64, f64, f64),
) -> bool {
    let d = [to.0 - from.0, to.1 - from.1, to.2 - from.2];
    let start = [from.0, from.1, from.2];
    #[allow(clippy::cast_possible_truncation)]
    let mut cell = start.map(|v| v.floor() as i32);
    #[allow(clippy::cast_possible_truncation)]
    let end = [to.0, to.1, to.2].map(|v| v.floor() as i32);
    let mut step = [0_i32; 3];
    let mut next = [f64::INFINITY; 3];
    let mut delta = [f64::INFINITY; 3];
    for k in 0..3 {
        if d[k] > 0.0 {
            step[k] = 1;
            delta[k] = 1.0 / d[k];
            next[k] = (f64::from(cell[k]) + 1.0 - start[k]) / d[k];
        } else if d[k] < 0.0 {
            step[k] = -1;
            delta[k] = -1.0 / d[k];
            next[k] = (f64::from(cell[k]) - start[k]) / d[k];
        }
    }
    // A line of at most `SIGHT_RANGE` blocks enters fewer cells than this.
    for _ in 0..1_024 {
        if !see_through(block(cell[0], cell[1], cell[2])) {
            return false;
        }
        if cell == end {
            return true;
        }
        let k = if next[0] <= next[1] && next[0] <= next[2] {
            0
        } else if next[1] <= next[2] {
            1
        } else {
            2
        };
        if next[k] > 1.0 {
            return true;
        }
        cell[k] += step[k];
        next[k] += delta[k];
    }
    false
}

/// Whether a point is in sight of eyes that look along `look` (a unit vector): near enough, within
/// 60 degrees of the look, and nothing solid between.
#[must_use]
pub fn in_sight(
    block: &dyn Fn(i32, i32, i32) -> u8,
    eye: (f64, f64, f64),
    look: (f64, f64, f64),
    target: (f64, f64, f64),
) -> bool {
    let d = (target.0 - eye.0, target.1 - eye.1, target.2 - eye.2);
    let length = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
    if length > SIGHT_RANGE {
        return false;
    }
    if length < 0.01 {
        return true;
    }
    let cos = (look.0 * d.0 + look.1 * d.1 + look.2 * d.2) / length;
    cos >= SIGHT_COS && clear_line(block, eye, target)
}

/// The points of an exit's sign the eye may catch, in the world: on each of its two blocks, the
/// middle of the face towards the arm first, then four points near its corners. Each lies a
/// fiftieth of a block in front of the face, in the arm's air.
#[must_use]
pub fn sign_points(exit: &L4Exit) -> Vec<(f64, f64, f64)> {
    let (dx, dz) = (f64::from(exit.face.dx()), f64::from(exit.face.dz()));
    // Across the arm, along the face.
    let (ax, az) = (dz.abs(), dx.abs());
    let middles: Vec<(f64, f64, f64)> = exit
        .door
        .iter()
        .map(|&(x, z)| {
            let (wx, wy, wz) = l4_world((x, L4_SIGN_Y, z));
            (
                f64::from(wx) + 0.5 - 0.52 * dx,
                f64::from(wy) + 0.5,
                f64::from(wz) + 0.5 - 0.52 * dz,
            )
        })
        .collect();
    let mut out = middles.clone();
    for (cx, cy, cz) in middles {
        for across in [-0.45, 0.45] {
            for up in [-0.45, 0.45] {
                out.push((cx + ax * across, cy + up, cz + az * across));
            }
        }
    }
    out
}

/// Whether eyes at `eye` looking along `look` have an exit's sign in sight.
#[must_use]
pub fn sees_sign(
    block: &dyn Fn(i32, i32, i32) -> u8,
    eye: (f64, f64, f64),
    look: (f64, f64, f64),
    exit: &L4Exit,
) -> bool {
    sign_points(exit)
        .into_iter()
        .any(|to| in_sight(block, eye, look, to))
}

// ---------------------------------------------------------------- doors

/// Where a player's feet stand against an exit's door: how far past the door's face towards the
/// lobby (negative: still in the arm), and how far beside the doorway (0 inside its width).
fn door_offsets(exit: &L4Exit, (x, z): (f64, f64)) -> (f64, f64) {
    let (dx, dz) = (exit.face.dx(), exit.face.dz());
    let (lx, lz) = (
        x - f64::from(Level::L4.min_x()),
        z - f64::from(Level::L4.min_z()),
    );
    let [(ax, az), (bx, bz)] = exit.door;
    // The face towards the arm: on the side of the door's block the arm comes from.
    let (along, face, across, lo, hi) = if dx == 0 {
        let face = f64::from(az) + 0.5 - 0.5 * f64::from(dz);
        (
            lz,
            face,
            lx,
            f64::from(ax.min(bx)),
            f64::from(ax.max(bx) + 1),
        )
    } else {
        let face = f64::from(ax) + 0.5 - 0.5 * f64::from(dx);
        (
            lx,
            face,
            lz,
            f64::from(az.min(bz)),
            f64::from(az.max(bz) + 1),
        )
    };
    let sign = f64::from(dx + dz);
    let past = (along - face) * sign;
    let beside = if across < lo {
        lo - across
    } else if across > hi {
        across - hi
    } else {
        0.0
    };
    (past, beside)
}

/// Feet on the lower floor (the arms, the lobbies), not on the stair or upstairs.
fn on_lower_floor(y: f64) -> bool {
    y >= f64::from(FLOOR_Y + 1) && y < f64::from(FLOOR_Y + 4)
}

/// Whether feet at `pos` are within [`OPEN_REACH`] blocks of an exit's door.
#[must_use]
pub fn near_door(exit: &L4Exit, (x, y, z): (f64, f64, f64)) -> bool {
    let (past, beside) = door_offsets(exit, (x, z));
    on_lower_floor(y)
        && past <= 4.0
        && (past.min(0.0)).hypot(beside) <= OPEN_REACH
        && geom::level_at(x.floor() as i32, z.floor() as i32) == Some(Level::L4)
}

/// Whether a player steps into an open exit: his body touches the doorway's face (the server
/// still holds the shut door, so he may be held there) or is past it, in the dark lobby.
#[must_use]
pub fn steps_in(exit: &L4Exit, (x, y, z): (f64, f64, f64)) -> bool {
    let (past, beside) = door_offsets(exit, (x, z));
    on_lower_floor(y) && past >= -0.4 && past <= 4.0 && beside < 0.3
}

/// The exit whose door (either of its two blocks) is at a world block.
#[must_use]
pub fn exit_door_at((x, y, z): Pos) -> Option<usize> {
    if !(FLOOR_Y + 1..=FLOOR_Y + 2).contains(&y) {
        return None;
    }
    L4_EXITS.iter().position(|e| {
        e.door.iter().any(|&c| {
            let (wx, _, wz) = l4_world((c.0, y, c.1));
            (wx, wz) == (x, z)
        })
    })
}

/// Whether a world block is one of the core's two locked stair doors.
#[must_use]
pub fn locked_door_at((x, y, z): Pos) -> bool {
    (FLOOR_Y + 1..=FLOOR_Y + 2).contains(&y)
        && L4_LOCKED_DOORS.iter().any(|(columns, _)| {
            columns.iter().any(|&c| {
                let (wx, _, wz) = l4_world((c.0, y, c.1));
                (wx, wz) == (x, z)
            })
        })
}

/// What a party sees of the four exits (palette indices; `None`: the world's dark sign and shut
/// door): the lit sign, and the open door once it opened.
#[must_use]
pub fn exit_view(lit: usize, open: bool) -> Vec<(Pos, Option<u8>)> {
    let mut out = Vec::new();
    for (i, e) in L4_EXITS.iter().enumerate() {
        for &(x, z) in &e.door {
            out.push((
                l4_world((x, L4_SIGN_Y, z)),
                (i == lit).then_some(EXIT_SIGN_LIT),
            ));
            for y in FLOOR_Y + 1..=FLOOR_Y + 2 {
                out.push((l4_world((x, y, z)), (i == lit && open).then_some(AIR)));
            }
        }
    }
    out
}

/// Where the dark lobby behind an open exit leads: the stair's foot, the same way he faced.
#[must_use]
pub fn stair_foot(yaw: f32, pitch: f32) -> Spot {
    let (x, y, z) = l4_world(geom::L4_CHECKPOINTS[1]);
    Spot {
        x: f64::from(x) + 0.5,
        y: f64::from(y),
        z: f64::from(z) + 0.5,
        yaw,
        pitch,
    }
}

/// The run's order of the four signs: a shuffle by `random` (a number below its argument).
#[must_use]
pub fn order(random: &mut dyn FnMut(u64) -> u64) -> [u8; 4] {
    let mut out = [0, 1, 2, 3];
    for i in (1..out.len()).rev() {
        let j = usize::try_from(random(i as u64 + 1)).unwrap_or(0).min(i);
        out.swap(i, j);
    }
    out
}

/// One party's exit in one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitRun {
    order: [u8; 4],
    step: usize,
    last_seen: u64,
    open: bool,
}

/// What one look at the lit sign changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Same,
    /// Unseen too long: `dark` went dark, `lit` lit.
    Moved {
        dark: usize,
        lit: usize,
    },
    /// The lit door opened for good.
    Opened(usize),
}

impl ExitRun {
    /// A new run: the order's first sign is lit, and counts as just seen.
    #[must_use]
    pub const fn new(order: [u8; 4], now: u64) -> Self {
        Self {
            order,
            step: 0,
            last_seen: now,
            open: false,
        }
    }

    /// The lit sign's exit (an index of `geom::L4_EXITS`).
    #[must_use]
    pub const fn lit(&self) -> usize {
        self.order[self.step % 4] as usize
    }

    #[must_use]
    pub const fn open(&self) -> bool {
        self.open
    }

    /// One look: `seen`, whether a living member has the lit sign in sight now; `reached`, whether
    /// a member is within reach of its door.
    pub fn look(&mut self, now: u64, seen: bool, reached: bool) -> Look {
        if self.open {
            return Look::Same;
        }
        if seen {
            self.last_seen = now;
            if reached {
                self.open = true;
                return Look::Opened(self.lit());
            }
            return Look::Same;
        }
        if now.saturating_sub(self.last_seen) >= UNSEEN_TICKS {
            let dark = self.lit();
            self.step += 1;
            self.last_seen = now;
            return Look::Moved {
                dark,
                lit: self.lit(),
            };
        }
        Look::Same
    }
}

// ---------------------------------------------------------------- the hall and its blinds

/// The window's blocks, in the world.
pub fn window() -> impl Iterator<Item = Pos> {
    (L4_WINDOW_Z[0]..=L4_WINDOW_Z[1])
        .flat_map(|z| (L4_WINDOW_Y[0]..=L4_WINDOW_Y[1]).map(move |y| l4_world((L4_WINDOW_X, y, z))))
}

/// What a party sees of the window: the blinds while they are down, else the world's glass. While
/// they are down the hall's dark fittings show lit (`geom::L4_HALL_LIGHTS`), so the hall
/// turns white; when they rise, the world's own dark block again.
#[must_use]
pub fn blinds_view(down: bool) -> Vec<(Pos, Option<u8>)> {
    let lights = geom::L4_HALL_LIGHTS
        .iter()
        .map(|&(x, z)| l4_world((x, L4_UPPER_CEILING_Y, z)))
        .map(|p| (p, down.then_some(geom::L4_HALL_LIGHT_LIT)));
    window()
        .map(|p| (p, down.then_some(BLINDS)))
        .chain(lights)
        .collect()
}

/// Whether feet at `pos` stand in the conference hall.
#[must_use]
pub fn in_hall((x, y, z): (f64, f64, f64)) -> bool {
    let [x1, z1, x2, z2] = L4_HALL_FLOOR;
    let (lx, lz) = (
        x - f64::from(Level::L4.min_x()),
        z - f64::from(Level::L4.min_z()),
    );
    y >= f64::from(L4_UPPER_FLOOR_Y + 1)
        && y < f64::from(L4_UPPER_CEILING_Y)
        && lx >= f64::from(x1)
        && lx < f64::from(x2 + 1)
        && lz >= f64::from(z1)
        && lz < f64::from(z2 + 1)
}

/// Whether a world block is a link of one of the blinds' two cords.
#[must_use]
pub fn cord_at((x, y, z): Pos) -> bool {
    (L4_CORD_Y[0]..=L4_CORD_Y[1]).contains(&y)
        && L4_CORDS.iter().any(|&(cx, cz)| {
            let (wx, _, wz) = l4_world((cx, y, cz));
            (wx, wz) == (x, z)
        })
}

/// The mind one step in the hall leaves ([`HALL_DRAIN_TICKS`] apart): one point less while the blinds are
/// up, none while they are down or outside the hall.
#[must_use]
pub const fn mind_after(food: u8, in_hall: bool, blinds_down: bool) -> u8 {
    if in_hall && !blinds_down {
        food.saturating_sub(1)
    } else {
        food
    }
}

// ---------------------------------------------------------------- the camp

/// The camp's note on a world block: the wall block it hangs on, or the one over it.
#[must_use]
pub fn note_at((x, y, z): Pos) -> Option<usize> {
    L4_NOTES.iter().position(|&n| {
        let (wx, wy, wz) = l4_world(n);
        (wx, wz) == (x, z) && (y == wy || y == wy + 1)
    })
}

/// The camp's case at a world block (a case on the floor).
#[must_use]
pub fn case_at((x, y, z): Pos) -> Option<usize> {
    if y != FLOOR_Y + 1 {
        return None;
    }
    L4_CASES.iter().position(|&c| {
        let (wx, _, wz) = l4_world((c.0, y, c.1));
        (wx, wz) == (x, z)
    })
}

// ---------------------------------------------------------------- per party

/// Every party's exit and blinds (by session), while a member of it is in Level 4.
#[derive(Debug, Default)]
pub struct Office {
    exits: HashMap<u64, ExitRun>,
    blinds: HashMap<u64, u64>,
}

impl Office {
    /// The party's exit, if its run in Level 4 began.
    #[must_use]
    pub fn exit(&self, session: u64) -> Option<&ExitRun> {
        self.exits.get(&session)
    }

    pub fn exit_mut(&mut self, session: u64) -> Option<&mut ExitRun> {
        self.exits.get_mut(&session)
    }

    /// The party's run in Level 4 begins (its first member came in): `false` if it runs already.
    pub fn begin(&mut self, session: u64, run: ExitRun) -> bool {
        if self.exits.contains_key(&session) {
            return false;
        }
        self.exits.insert(session, run);
        true
    }

    /// Whether the party opened its exit.
    #[must_use]
    pub fn opened(&self, session: u64) -> bool {
        self.exits.get(&session).is_some_and(ExitRun::open)
    }

    /// A cord pulled: the blinds are down until 25 s from now. `true` if they were up.
    pub fn pull(&mut self, session: u64, now: u64) -> bool {
        let was_down = self.blinds_down(session, now);
        self.blinds.insert(session, now + BLINDS_TICKS);
        !was_down
    }

    /// Whether the party's blinds are down.
    #[must_use]
    pub fn blinds_down(&self, session: u64, now: u64) -> bool {
        self.blinds.get(&session).is_some_and(|until| now < *until)
    }

    /// Whether the party's blinds rattle now (their last 3 s).
    #[must_use]
    pub fn rattling(&self, session: u64, now: u64) -> bool {
        self.blinds
            .get(&session)
            .is_some_and(|until| now < *until && until - now <= RATTLE_TICKS)
    }

    /// The parties whose blinds went up by `now`; they are forgotten.
    pub fn blinds_up(&mut self, now: u64) -> Vec<u64> {
        let up: Vec<u64> = self
            .blinds
            .iter()
            .filter(|(_, until)| now >= **until)
            .map(|(s, _)| *s)
            .collect();
        for s in &up {
            self.blinds.remove(s);
        }
        up
    }

    /// The parties with a run in Level 4.
    pub fn sessions(&self) -> impl Iterator<Item = u64> + '_ {
        self.exits.keys().copied()
    }

    /// Only the parties `keep` keeps stay (a party none of whose members is in Level 4 any more:
    /// its run there is over).
    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        self.exits.retain(|s, _| keep(*s));
        self.blinds.retain(|s, _| keep(*s));
    }

    /// How many parties this holds anything for.
    #[must_use]
    pub fn parties(&self) -> usize {
        self.exits.len().max(self.blinds.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Template;
    use crate::geom::{Face, L4_RING};

    /// The rebuilt cubicles. The panel's upper pane, the worktop and the task
    /// chair in all four facings are below or under the eye's line, as the old white pane, desk and
    /// chair were; the panel's lower block and the pedestal stay solid, as the wool was.
    #[test]
    fn the_new_cubicles_read_as_the_old_ones_did() {
        use crate::palette::{PARTITION, PARTITION_TOP, PEDESTAL, TASK_CHAIR_N, WORKTOP};
        assert!(see_through(PARTITION_TOP));
        assert!(see_through(WORKTOP));
        for facing in 0..4 {
            assert!(see_through(TASK_CHAIR_N + facing), "task chair {facing}");
            assert!(
                see_through(COMPUTER_N + facing),
                "computer {facing}"
            );
        }
        assert!(!see_through(PARTITION));
        assert!(!see_through(PEDESTAL));
    }

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    fn block(x: i32, y: i32, z: i32) -> u8 {
        template().block_at(x, y, z)
    }

    /// The eyes of a player on the lower floor's carpet at a local column.
    fn eye((x, z): (i32, i32)) -> (f64, f64, f64) {
        let (wx, _, wz) = l4_world((x, 0, z));
        (
            f64::from(wx) + 0.5,
            f64::from(FLOOR_Y) + 1.0 + 1.62,
            f64::from(wz) + 0.5,
        )
    }

    /// The look of a player facing straight down an arm (towards its door).
    fn down_the_arm(e: &L4Exit) -> (f64, f64, f64) {
        (f64::from(e.face.dx()), 0.0, f64::from(e.face.dz()))
    }

    /// Each sign is in sight from the ring end of its own arm, looking down it.
    #[test]
    fn each_sign_is_seen_from_its_ring_end() {
        for e in &L4_EXITS {
            for from in e.ring_end() {
                assert!(
                    sees_sign(&block, eye(from), down_the_arm(e), e),
                    "{:?} from {from:?}",
                    e.face
                );
            }
        }
    }

    /// ... not when he looks away (back towards the ring, or across the arm), and not from the
    /// ring end of another arm.
    #[test]
    fn a_sign_is_not_seen_looking_away_or_from_another_arm() {
        for e in &L4_EXITS {
            let from = eye(e.ring_end()[1]);
            let (dx, _, dz) = down_the_arm(e);
            assert!(!sees_sign(&block, from, (-dx, 0.0, -dz), e), "{:?}", e.face);
            assert!(!sees_sign(&block, from, (dz, 0.0, dx), e), "{:?}", e.face);
            for other in L4_EXITS.iter().filter(|o| o.face != e.face) {
                for f in other.ring_end() {
                    let to = sign_points(e)[0];
                    let at = eye(f);
                    let d = (to.0 - at.0, to.1 - at.1, to.2 - at.2);
                    let n = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
                    // Even looking straight at it.
                    let look = (d.0 / n, d.1 / n, d.2 / n);
                    assert!(
                        !sees_sign(&block, at, look, e),
                        "{:?} seen from {:?}'s ring end",
                        e.face,
                        other.face
                    );
                }
            }
        }
    }

    /// ... and not from the field behind the arm's solid wall, looking straight at it: the last 24
    /// blocks of an arm have no glass and no doorway.
    #[test]
    fn a_sign_is_not_seen_from_a_field_behind_the_arms_wall() {
        // The west exit: its arm runs west at Z 102..105, its north wall at Z 101; the field north
        // of it, near its door.
        let e = &L4_EXITS[0];
        assert_eq!(e.face, Face::West);
        let mut tried = 0;
        for x in 18..=40 {
            for z in 92..=100 {
                let (wx, _, wz) = l4_world((x, 0, z));
                if block(wx, FLOOR_Y + 1, wz) != AIR || block(wx, FLOOR_Y + 2, wz) != AIR {
                    continue;
                }
                tried += 1;
                let at = eye((x, z));
                for to in sign_points(e) {
                    let d = (to.0 - at.0, to.1 - at.1, to.2 - at.2);
                    let n = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
                    assert!(
                        !sees_sign(&block, at, (d.0 / n, d.1 / n, d.2 / n), e),
                        "seen from the field at {x} {z}"
                    );
                }
            }
        }
        assert!(tried > 100, "{tried} places in the field");
    }

    /// Beyond 96 blocks, nothing is in sight, even on an open line.
    #[test]
    fn sight_ends_at_96_blocks() {
        let air = |_: i32, _: i32, _: i32| AIR;
        let eye = (0.5, 70.0, 0.5);
        let ahead = (0.0, 0.0, 1.0);
        assert!(in_sight(&air, eye, ahead, (0.5, 70.0, 96.0)));
        assert!(!in_sight(&air, eye, ahead, (0.5, 70.0, 97.0)));
        // 59 degrees off the look: seen; 61: not.
        for (deg, seen) in [(59.0_f64, true), (61.0, false)] {
            let r = deg.to_radians();
            let to = (0.5 + 10.0 * r.sin(), 70.0, 0.5 + 10.0 * r.cos());
            assert_eq!(in_sight(&air, eye, ahead, to), seen, "{deg}");
        }
        // A wall between.
        let wall = |_: i32, _: i32, z: i32| {
            if z == 5 {
                crate::palette::SMOOTH_STONE
            } else {
                AIR
            }
        };
        assert!(!in_sight(&wall, eye, ahead, (0.5, 70.0, 9.0)));
        // Glass between is clear, on purpose.
        let glass = |_: i32, _: i32, z: i32| if z == 5 { GLASS } else { AIR };
        assert!(in_sight(&glass, eye, ahead, (0.5, 70.0, 9.0)));
    }

    /// The look of the game's yaw and pitch.
    #[test]
    fn the_look_of_a_yaw() {
        let close = |a: (f64, f64, f64), b: (f64, f64, f64)| {
            (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 1e-6
        };
        assert!(close(look_vector(0.0, 0.0), (0.0, 0.0, 1.0)), "south");
        assert!(close(look_vector(90.0, 0.0), (-1.0, 0.0, 0.0)), "west");
        assert!(close(look_vector(-90.0, 0.0), (1.0, 0.0, 0.0)), "east");
        assert!(close(look_vector(0.0, -90.0), (0.0, 1.0, 0.0)), "up");
    }

    /// The order is a shuffle of the four; the lit sign changes after 4 s unseen, never to itself,
    /// cycling the run's order; a sign seen stays.
    #[test]
    fn the_sign_moves_after_four_seconds_unseen() {
        let mut n = 7_u64;
        let mut random = |k: u64| {
            n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (n >> 33) % k
        };
        let o = order(&mut random);
        let mut sorted = o;
        sorted.sort_unstable();
        assert_eq!(sorted, [0, 1, 2, 3]);
        let mut run = ExitRun::new(o, 100);
        assert_eq!(run.lit(), usize::from(o[0]));
        assert_eq!(run.look(100 + UNSEEN_TICKS - 1, false, false), Look::Same);
        // Seen just in time: the 4 s start again.
        assert_eq!(run.look(100 + UNSEEN_TICKS - 1, true, false), Look::Same);
        assert_eq!(
            run.look(100 + 2 * UNSEEN_TICKS - 2, false, false),
            Look::Same
        );
        let mut now = 100 + 2 * UNSEEN_TICKS - 1;
        let mut seen = vec![run.lit()];
        for k in 1..=8 {
            let Look::Moved { dark, lit } = run.look(now, false, false) else {
                panic!("no move at {now}");
            };
            assert_ne!(dark, lit);
            assert_eq!(lit, usize::from(o[k % 4]));
            seen.push(lit);
            assert_eq!(run.look(now + UNSEEN_TICKS - 1, false, false), Look::Same);
            now += UNSEEN_TICKS;
        }
        assert!(seen.windows(2).all(|w| w[0] != w[1]));
        // Unseen, a member at the door opens nothing.
        assert!(matches!(run.look(now, false, true), Look::Moved { .. }));
        assert!(!run.open());
    }

    /// The door opens only when it is the lit one, seen, and reached; then for good.
    #[test]
    fn the_door_opens_only_lit_seen_and_reached() {
        let mut run = ExitRun::new([2, 0, 3, 1], 0);
        assert_eq!(run.look(5, true, false), Look::Same);
        assert_eq!(run.look(10, true, true), Look::Opened(2));
        assert!(run.open());
        // For good: no move, however long unseen.
        assert_eq!(run.look(10_000, false, false), Look::Same);
        assert_eq!(run.lit(), 2);
        let view = exit_view(2, true);
        let lit: Vec<_> = view
            .iter()
            .filter(|(_, b)| *b == Some(EXIT_SIGN_LIT))
            .collect();
        let open: Vec<_> = view.iter().filter(|(_, b)| *b == Some(AIR)).collect();
        assert_eq!((lit.len(), open.len()), (2, 4));
        for (p, _) in open {
            assert_eq!(exit_door_at(*p), Some(2));
        }
        // Shut doors and dark signs are the world's.
        assert_eq!(view.iter().filter(|(_, b)| b.is_none()).count(), 3 * 6);
        assert_eq!(
            exit_view(1, false)
                .iter()
                .filter(|(_, b)| *b == Some(AIR))
                .count(),
            0
        );
    }

    /// Two blocks from the door's face opens it; the lobby behind leads to the stair's foot.
    #[test]
    fn reach_and_the_step_into_the_lobby() {
        let e = &L4_EXITS[1];
        assert_eq!(e.face, Face::East);
        let x = f64::from(Level::L4.min_x());
        let floor = f64::from(FLOOR_Y + 1);
        // The door's face is local X 203; the door's columns Z 103 and 104.
        assert!(near_door(e, (x + 201.0, floor, 104.0)));
        assert!(!near_door(e, (x + 200.9, floor, 104.0)));
        assert!(near_door(e, (x + 202.0, floor, 102.5)));
        assert!(!near_door(e, (x + 201.5, floor, 101.0)));
        assert!(!near_door(
            e,
            (x + 202.5, f64::from(L4_UPPER_FLOOR_Y + 1), 104.0)
        ));
        assert!(!steps_in(e, (x + 202.5, floor, 104.0)));
        assert!(steps_in(e, (x + 202.7, floor, 104.0)), "pressed against it");
        assert!(steps_in(e, (x + 204.5, floor, 103.5)), "in the lobby");
        assert!(
            !steps_in(e, (x + 204.5, floor, 102.5)),
            "beside the doorway"
        );
        // Each exit: its ring end is far out of reach, the block before its door within.
        for e in &L4_EXITS {
            let (rx, rz) = e.ring_end()[1];
            let (wx, _, wz) = l4_world((rx, 0, rz));
            assert!(!near_door(
                e,
                (f64::from(wx) + 0.5, floor, f64::from(wz) + 0.5)
            ));
            let (dx, dz) = e.door[0];
            let (wx, _, wz) = l4_world((dx - e.face.dx(), 0, dz - e.face.dz()));
            let before = (f64::from(wx) + 0.5, floor, f64::from(wz) + 0.5);
            assert!(near_door(e, before), "{:?}", e.face);
            assert!(!steps_in(e, before), "{:?}", e.face);
        }
        let foot = stair_foot(90.0, 5.0);
        let local = (
            foot.x.floor() as i32 - Level::L4.min_x(),
            foot.z.floor() as i32,
        );
        let [x1, z1, x2, z2] = geom::L4_STAIR_FOOT;
        assert!(local.0 >= x1 && local.0 <= x2 && local.1 >= z1 && local.1 <= z2);
        assert_eq!((foot.yaw, foot.pitch), (90.0, 5.0), "facing the same way");
        assert!(!L4_RING.is_empty());
    }

    /// The mind falls in the hall with the blinds up, not with them down, never outside.
    #[test]
    fn the_hall_drains_the_mind_while_the_blinds_are_up() {
        let (x, z) = (f64::from(Level::L4.min_x()) + 196.5, 100.5);
        let up = f64::from(L4_UPPER_FLOOR_Y + 1);
        assert!(in_hall((x, up, z)));
        assert!(!in_hall((x, f64::from(FLOOR_Y + 1), z)), "the floor below");
        assert!(!in_hall((x, up, 60.5)), "the skywalk lobby");
        assert_eq!(mind_after(20, true, false), 19);
        assert_eq!(mind_after(0, true, false), 0);
        assert_eq!(mind_after(20, true, true), 20);
        assert_eq!(mind_after(20, false, false), 20);
    }

    /// One point every two seconds in the hall (it was one a second), from a full mind: ten seconds
    /// with the blinds up leave 15; the run's sweep stays once a second.
    #[test]
    fn the_hall_takes_one_point_every_two_seconds() {
        assert_eq!(HALL_DRAIN_TICKS, 2 * 20, "two seconds of 20 ticks");
        assert_eq!(
            SWEEP_TICKS, 20,
            "the sweep of finished runs is still once a second"
        );
        assert_eq!(
            HALL_DRAIN_TICKS % LOOK_TICKS,
            0,
            "it falls on a sight check's tick"
        );
        assert_eq!(
            SWEEP_TICKS % LOOK_TICKS,
            0,
            "it falls on a sight check's tick"
        );
        let mut mind = 20;
        for tick in 1..=10_u64 * 20 {
            if tick.is_multiple_of(HALL_DRAIN_TICKS) {
                mind = mind_after(mind, true, false);
            }
        }
        assert_eq!(mind, 15);
    }

    /// 25 s for the whole party, a rattle in the last 3, pulled again at once.
    #[test]
    fn the_blinds_stay_down_25_seconds_for_the_party() {
        let mut o = Office::default();
        assert!(!o.blinds_down(1, 0));
        assert!(o.pull(1, 100));
        assert!(o.blinds_down(1, 100) && o.blinds_down(1, 100 + BLINDS_TICKS - 1));
        assert!(!o.blinds_down(2, 200), "another party's are up");
        assert!(!o.rattling(1, 100 + BLINDS_TICKS - RATTLE_TICKS - 1));
        assert!(o.rattling(1, 100 + BLINDS_TICKS - RATTLE_TICKS));
        assert!(o.blinds_up(100 + BLINDS_TICKS - 1).is_empty());
        // Pulled again at once: 25 s from the new pull.
        assert!(!o.pull(1, 400));
        assert!(o.blinds_up(100 + BLINDS_TICKS).is_empty());
        assert!(o.blinds_down(1, 400 + BLINDS_TICKS - 1));
        assert_eq!(o.blinds_up(400 + BLINDS_TICKS), vec![1]);
        assert!(!o.blinds_down(1, 400 + BLINDS_TICKS));
        assert_eq!(window().count(), 88 * 3);
        assert!(window().all(|(x, y, z)| block(x, y, z) == GLASS));
        assert!(blinds_view(false).iter().all(|(_, b)| b.is_none()));
        // With the blinds down the hall's 24 dark fittings show lit, and go dark again
        // (the world's own block) when the blinds rise.
        let down = blinds_view(true);
        let lights: Vec<Pos> = crate::geom::L4_HALL_LIGHTS
            .iter()
            .map(|&(x, z)| l4_world((x, L4_UPPER_CEILING_Y, z)))
            .collect();
        assert_eq!(down.len(), 88 * 3 + 24);
        for (p, b) in &down {
            let want = if lights.contains(p) {
                assert_eq!(block(p.0, p.1, p.2), crate::palette::HALL_LIGHT_OFF);
                crate::geom::L4_HALL_LIGHT_LIT
            } else {
                BLINDS
            };
            assert_eq!(*b, Some(want), "{p:?}");
        }
        assert!(lights.iter().all(|p| down.iter().any(|(q, _)| q == p)));
        let up = blinds_view(false);
        assert_eq!(up.len(), down.len());
    }

    /// The old tasks left Level 4: no word of them in its code, its map's part of
    /// `geom`, its tests or its lines in any language (spelled in parts, so that this file passes).
    /// The survey's panel gives the exit signs their power, so that word is no sign of
    /// them any more.
    #[test]
    fn the_old_tasks_left_level4() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let geom = read("src/geom.rs");
        let from = geom.find("-- Level 4\n").unwrap();
        let to = geom.find("-- Reality: the office").unwrap();
        let mut texts = vec![("geom.rs, Level 4".to_string(), geom[from..to].to_string())];
        for p in [
            "src/level4.rs",
            "src/game/level4.rs",
            "src/build/level4.rs",
            "src/build/level4_tests.rs",
        ] {
            texts.push((p.to_string(), read(p)));
        }
        for lang in ["en", "fr", "es", "tr"] {
            let text = read(&format!("lang/{lang}.lang"));
            let lines: Vec<&str> = text
                .lines()
                .filter(|l| l.contains(".l4") || l.contains("level4"))
                .collect();
            assert!(lines.len() > 10, "{lang}");
            let lines = lines.join("\n").to_lowercase();
            // No barrel either: the juice comes from coolers and machines.
            for word in [
                ["barr", "el"].concat(),
                ["tonn", "eau"].concat(),
                ["barr", "il"].concat(),
                ["var", "il"].concat(),
                ["gener", "ator"].concat(),
            ] {
                assert!(!lines.contains(word.as_str()), "{lang}.lang names {word}");
            }
            texts.push((format!("{lang}.lang"), lines));
        }
        let banned = [
            ["mar", "ble"].concat(),
            ["exit ", "wall"].concat(),
            ["panne", "aux"].concat(),
            ["pane", "les"].concat(),
            ["pane", "li"].concat(),
        ];
        for (name, text) in &texts {
            let low = text.to_lowercase();
            for word in &banned {
                assert!(!low.contains(word.as_str()), "{name} names {word}");
            }
        }
    }

    /// The cords, the notes and the cases are found where the map puts them.
    #[test]
    fn cords_notes_and_cases() {
        for (x, z) in L4_CORDS {
            for y in L4_CORD_Y[0]..=L4_CORD_Y[1] {
                let p = l4_world((x, y, z));
                assert!(cord_at(p));
                assert_eq!(block(p.0, p.1, p.2), CHAIN);
            }
        }
        assert!(!cord_at(l4_world((194, L4_CORD_Y[0] - 1, 158))));
        for (i, n) in L4_NOTES.iter().enumerate() {
            assert_eq!(note_at(l4_world(*n)), Some(i));
        }
        for (i, (x, z)) in L4_CASES.iter().enumerate() {
            let p = l4_world((*x, FLOOR_Y + 1, *z));
            assert_eq!(case_at(p), Some(i));
            assert_eq!(block(p.0, p.1, p.2), crate::palette::LODESTONE);
        }
        assert_eq!(NOTES.len(), L4_NOTES.len());
        for e in &L4_EXITS {
            for (x, z) in e.door {
                assert!(exit_door_at(l4_world((x, FLOOR_Y + 1, z))).is_some());
                assert!(exit_door_at(l4_world((x, L4_SIGN_Y, z))).is_none());
            }
        }
        let ((x, z), _) = (L4_LOCKED_DOORS[0].0[0], ());
        assert!(locked_door_at(l4_world((x, FLOOR_Y + 2, z))));
    }
}

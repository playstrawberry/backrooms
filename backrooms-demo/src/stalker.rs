//! Level 0's stalker (pure rules): a Creaking enters at a fixed point on the player's Level 0
//! arrival and roams near its owner, visible to his party. It notices him
//! within 20 blocks with a clear line, then chases for at most 8 to 15 s. A catch within 2.35
//! blocks needs an open line. It keeps moving when watched. The Manila Room is a
//! refuge: the Creaking cannot notice or catch its owner there.
//!
//! Everything here reads the generated blocks (the world is protected, so it equals them) and makes
//! no host call. `game::stalker` drives the entity.

use crate::build::outskirts;
use crate::data::Id;
use crate::geom::{self, FLOOR_Y, Level, Spot};
use crate::manila;
use crate::palette::{AIR, COBWEB, LEVER_N, kind};

/// A chasing stalker is looked at every 2 ticks.
pub const HUNT_PERIOD: u64 = 2;
/// A roaming one once a second: where it is, whether it notices him, where it goes next.
pub const IDLE_PERIOD: u64 = 20;
/// Its path to the owner is asked for every 1.25 s.
pub const PATH_TICKS: u64 = 25;
/// The stuck check, every 2 s.
pub const STUCK_TICKS: u64 = 40;
/// A stuck call counts only 7 s after the last move by hand.
pub const REPOSITION_TICKS: u64 = 140;
/// The first notice comes 31 to 64 s after he enters Level 0 (and after a catch, when he is back).
pub const FIRST_CALM: (u64, u64) = (620, 1_280);
/// After it lost him it cannot notice him for 15 to 30 s.
pub const CALM: (u64, u64) = (300, 600);
/// A chase lasts 8 to 15 s at most.
pub const HUNT_LENGTH: (u64, u64) = (160, 300);
/// A roam target stands for 10 to 20 s at most.
pub const ROAM_TIME: (u64, u64) = (200, 400);
/// It loses him after more than 2.5 s continuously without sight.
pub const LOSE_SIGHT_TICKS: u64 = 50;
/// How many random spots a pick tries before it gives up until the next second.
pub const SPOT_TRIES: u32 = 16;

/// Authored Level 0 arrival encounter, on the cleared edge of the landing room.
pub const ARRIVAL_SPOT: (f64, f64, f64) = (68.5, (FLOOR_Y + 1) as f64, 20.5);
/// The approach to the Manila Room's north entrance, outside the brown wall.
pub const REFUGE_EXIT: (f64, f64, f64) = (
    manila::ENTRY.0 as f64 + 0.5,
    (FLOOR_Y + 1) as f64,
    manila::ENTRY.1 as f64 - 1.5,
);

/// Blocks from its owner (horizontally) where it roams to.
pub const ROAM_RANGE: (f64, f64) = (12.0, 32.0);

/// Squared distances for pressure sounds, pathing, noticing, catching, and watching.
pub const PRESSURE_D2: f64 = 16.0 * 16.0;
pub const FAR_D2: f64 = 48.0 * 48.0;
pub const TOO_CLOSE_D2: f64 = 2.2 * 2.2;
pub const KILL_D2: f64 = 2.35 * 2.35;
pub const NOTICE_D2: f64 = 20.0 * 20.0;
/// The survey's lamp, held, is noticed from farther.
pub const NOTICE_LAMP_D2: f64 = 26.0 * 26.0;
pub const LOSE_D2: f64 = 32.0 * 32.0;
/// A roam target is reached within 2 blocks.
pub const ARRIVED_D2: f64 = 2.0 * 2.0;
/// A member of the party can see a spot within 64 blocks (a line is cast beyond no more).
pub const SEEN_D2: f64 = 64.0 * 64.0;
/// Sculk particles within 9 blocks.
pub const PARTICLE_D2: f64 = 9.0 * 9.0;
/// The height of a player's eyes, and of a stalker's (the "chest" of `watching` is 1.1).
pub const EYE: f64 = 1.62;
pub const STALKER_EYE: f64 = 1.2;
/// A stalker stands two blocks tall: a spot is seen if its feet or its head are.
const SPOT_HEIGHTS: [f64; 2] = [0.6, 1.8];
/// Its roam is this share of its slowest chase: a walking pace, and a watched step of the same share.
pub const ROAM_PACE: f64 = 0.6;
/// The view cone of "watching": about 39 degrees.
const WATCH_DOT: f64 = 0.78;
/// The chase factor, slowed twice and later reduced a further 15%.
const CHASE: f64 = 1.70 * 0.90 * 0.90 * 0.85;
/// How far it moves per chase step while watched.
const WATCHED_STEP: f64 = 0.26 * CHASE;
/// ... and only 0.55 of it when it goes by a wall's corner.
const CLEAR_STEP: f64 = WATCHED_STEP * 0.55;
const STEERING: [f64; 7] = [0.0, 28.0, -28.0, 55.0, -55.0, 82.0, -82.0];
const SIDES: [f64; 5] = [0.0, 0.75, -0.75, 1.35, -1.35];

/// The entity custom data of a stalker.
pub const TAG_STALKER: &str = "level0_stalker";

/// How a block's kind reads for a walker and for a line of sight: passable or not.
#[must_use]
pub const fn passable(block: u8) -> bool {
    matches!(kind(block), AIR | COBWEB | LEVER_N)
}

/// Whether a column is the stalker's refuge, the Manila Room: its 8 x 8 inside and its
/// wall line with the four doors (`manila::ROOM`, edge included). The corridor round the room and
/// the brown wall in front of it are not: it may come to the doors, never through them.
#[must_use]
pub const fn in_refuge(x: i32, z: i32) -> bool {
    x >= manila::ROOM[0] && x <= manila::ROOM[2] && z >= manila::ROOM[1] && z <= manila::ROOM[3]
}

/// Whether a position (his feet, or the stalker's) is in the refuge: four comparisons, no lookup.
#[must_use]
pub fn sheltered(at: (f64, f64, f64)) -> bool {
    let (x, _, z) = geom::block_of(at.0, 0.0, at.2);
    in_refuge(x, z)
}

/// Standing is safe in Level 0 but not in the Manila Room, with floor under him and two
/// free blocks.
#[must_use]
pub fn safe_stand(block: &dyn Fn(i32, i32, i32) -> u8, x: i32, z: i32) -> bool {
    geom::level_at(x, z) == Some(Level::L0)
        && !in_refuge(x, z)
        && !passable(block(x, FLOOR_Y, z))
        && passable(block(x, FLOOR_Y + 1, z))
        && passable(block(x, FLOOR_Y + 2, z))
}

/// Safe for all four corners of its box.
#[must_use]
pub fn safe_move(block: &dyn Fn(i32, i32, i32) -> u8, x: f64, z: f64) -> bool {
    [(-0.35, -0.35), (-0.35, 0.35), (0.35, -0.35), (0.35, 0.35)]
        .into_iter()
        .all(|(dx, dz)| {
            let (bx, _, bz) = geom::block_of(x + dx, 0.0, z + dz);
            safe_stand(block, bx, bz)
        })
}

/// No solid block on the straight line.
#[must_use]
pub fn clear_line(
    block: &dyn Fn(i32, i32, i32) -> u8,
    from: (f64, f64, f64),
    to: (f64, f64, f64),
) -> bool {
    let d = (to.0 - from.0, to.1 - from.1, to.2 - from.2);
    let length = (d.0 * d.0 + d.1 * d.1 + d.2 * d.2).sqrt();
    if length < 0.01 {
        return true;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (length / 0.25).ceil() as u32;
    (0..=n).all(|i| {
        let f = f64::from(i) / f64::from(n);
        let (x, y, z) = geom::block_of(from.0 + d.0 * f, from.1 + d.1 * f, from.2 + d.2 * f);
        passable(block(x, y, z))
    })
}

/// The horizontal direction a yaw faces (Bukkit's `getDirection`, flattened).
#[must_use]
pub fn facing(yaw: f32) -> (f64, f64) {
    let yaw = f64::from(yaw).to_radians();
    (-yaw.sin(), yaw.cos())
}

/// The yaw that looks from one place to another.
#[must_use]
pub fn yaw_toward(from: (f64, f64), to: (f64, f64)) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        (-(to.0 - from.0)).atan2(to.1 - from.1).to_degrees() as f32
    }
}

/// A random value in `[0, 1)` from the game's seeded random (`rng(n)` is below `n`).
fn unit(rng: &mut dyn FnMut(u64) -> u64) -> f64 {
    const STEPS: u32 = 1 << 20;
    f64::from(u32::try_from(rng(u64::from(STEPS))).unwrap_or(0)) / f64::from(STEPS)
}

/// Whether a spot (at its feet) is in sight of one of these eyes (members of the party, at their
/// eyes): within `SEEN_D2` and with a clear line to its feet or to its head. The distance is
/// checked first, so a member far away costs no line.
#[must_use]
pub fn seen_by(
    block: &dyn Fn(i32, i32, i32) -> u8,
    eyes: &[(f64, f64, f64)],
    spot: (f64, f64, f64),
) -> bool {
    eyes.iter().any(|&eye| {
        distance2(eye, spot) <= SEEN_D2
            && SPOT_HEIGHTS
                .into_iter()
                .any(|up| clear_line(block, eye, (spot.0, spot.1 + up, spot.2)))
    })
}

/// A random safe spot in Level 0, `near` to `far` blocks (horizontally) from `center`, in the part
/// of Level 0 that `center` is in (the core, or the outskirts), at most
/// `SPOT_TRIES` tries, so a pick costs a fixed few lookups. `None`: no spot this time.
fn spot_in_ring(
    block: &dyn Fn(i32, i32, i32) -> u8,
    center: (f64, f64, f64),
    (near, far): (f64, f64),
    rng: &mut dyn FnMut(u64) -> u64,
) -> Option<Spot> {
    let (cx, _, cz) = geom::block_of(center.0, 0.0, center.2);
    let core = outskirts::in_core(cx, cz);
    for _ in 0..SPOT_TRIES {
        let angle = unit(rng) * std::f64::consts::TAU;
        let radius = near + unit(rng) * (far - near);
        let (x, z) = (
            center.0 + angle.cos() * radius,
            center.2 + angle.sin() * radius,
        );
        let (bx, _, bz) = geom::block_of(x, 0.0, z);
        if outskirts::in_core(bx, bz) != core || !safe_stand(block, bx, bz) {
            continue;
        }
        let (sx, sz) = (f64::from(bx) + 0.5, f64::from(bz) + 0.5);
        let d2 = (sx - center.0).powi(2) + (sz - center.2).powi(2);
        if d2 < near * near || d2 > far * far {
            continue;
        }
        return Some(Spot {
            yaw: yaw_toward((sx, sz), (center.0, center.2)),
            ..Spot::at(sx, f64::from(FLOOR_Y + 1), sz)
        });
    }
    None
}

/// Where it roams to next: a safe spot 12 to 32 blocks from its owner.
#[must_use]
pub fn roam_spot(
    block: &dyn Fn(i32, i32, i32) -> u8,
    owner: (f64, f64, f64),
    rng: &mut dyn FnMut(u64) -> u64,
) -> Option<Spot> {
    spot_in_ring(block, owner, ROAM_RANGE, rng)
}

/// A Creaking found inside the refuge can return to its fixed approach once the party cannot
/// see it at either end.
#[must_use]
pub fn refuge_exit(
    block: &dyn Fn(i32, i32, i32) -> u8,
    at: (f64, f64, f64),
    eyes: &[(f64, f64, f64)],
) -> Option<(f64, f64, f64)> {
    (sheltered(at) && !seen_by(block, eyes, at) && !seen_by(block, eyes, REFUGE_EXIT))
        .then_some(REFUGE_EXIT)
}

/// Whether the owner watches it: within 48 blocks, in his view cone, with a clear line. The "chest"
/// of a Creaking is 1.1 above its feet.
#[must_use]
pub fn watching(
    block: &dyn Fn(i32, i32, i32) -> u8,
    eye: (f64, f64, f64),
    (yaw, pitch): (f32, f32),
    stalker: (f64, f64, f64),
) -> bool {
    let target = (stalker.0, stalker.1 + 1.1, stalker.2);
    let d = (target.0 - eye.0, target.1 - eye.1, target.2 - eye.2);
    let length2 = d.0 * d.0 + d.1 * d.1 + d.2 * d.2;
    if length2 > FAR_D2 {
        return false;
    }
    if length2 < 0.01 {
        return true;
    }
    let (fx, fz) = facing(yaw);
    let pitch = f64::from(pitch).to_radians();
    let look = (fx * pitch.cos(), -pitch.sin(), fz * pitch.cos());
    let dot = (look.0 * d.0 + look.1 * d.1 + look.2 * d.2) / length2.sqrt();
    dot >= WATCH_DOT && clear_line(block, eye, target)
}

/// One step towards a waypoint while watched: a short step (`clear_step` at most), sideways round a
/// corner if it must, standing safely, with a clear line on to the waypoint.
fn step_to(
    block: &dyn Fn(i32, i32, i32) -> u8,
    current: (f64, f64),
    waypoint: (f64, f64),
    clear_step: f64,
) -> Option<(f64, f64)> {
    let delta = (waypoint.0 - current.0, waypoint.1 - current.1);
    let length = delta.0.hypot(delta.1);
    if length * length < 0.0025 {
        return None;
    }
    let step = clear_step.min(length);
    let (dx, dz) = (delta.0 / length, delta.1 / length);
    let y = f64::from(FLOOR_Y + 2);
    SIDES.into_iter().find_map(|side| {
        let (x, z) = (
            current.0 + dx * step - dz * side,
            current.1 + dz * step + dx * side,
        );
        (safe_move(block, x, z) && clear_line(block, (x, y, z), (waypoint.0, y, waypoint.1)))
            .then_some((x, z))
    })
}

/// The step while watched, by local steering: straight at the owner or up to 82 degrees off, a step
/// that stays clear of the walls. `None`: it has no way on from here this tick.
#[must_use]
pub fn watched_step(
    block: &dyn Fn(i32, i32, i32) -> u8,
    current: (f64, f64),
    owner: (f64, f64),
) -> Option<(f64, f64)> {
    paced_step(block, current, owner, 1.0)
}

/// The same step towards any target at a share of the chase's pace: a roaming stalker that is
/// looked at walks on at its own pace, it does not freeze.
#[must_use]
pub fn paced_step(
    block: &dyn Fn(i32, i32, i32) -> u8,
    current: (f64, f64),
    target: (f64, f64),
    pace: f64,
) -> Option<(f64, f64)> {
    let toward = (target.0 - current.0, target.1 - current.1);
    let length = toward.0.hypot(toward.1);
    if length * length < 0.0025 {
        return None;
    }
    STEERING.into_iter().find_map(|angle| {
        let (s, c) = f64::to_radians(angle).sin_cos();
        let dir = (
            (toward.0 * c - toward.1 * s) / length,
            (toward.0 * s + toward.1 * c) / length,
        );
        let waypoint = (
            current.0 + dir.0 * WATCHED_STEP * pace,
            current.1 + dir.1 * WATCHED_STEP * pace,
        );
        step_to(block, current, waypoint, CLEAR_STEP * pace)
    })
}

/// How fast it paths: faster the farther it is.
#[must_use]
pub fn chase_speed(d2: f64) -> f64 {
    let base = if d2 > 26.0 * 26.0 {
        1.35
    } else if d2 > 11.0 * 11.0 {
        1.12
    } else {
        0.82
    };
    base * CHASE
}

/// How fast it walks while it roams: a share of its slowest chase.
#[must_use]
pub fn roam_speed() -> f64 {
    chase_speed(0.0) * ROAM_PACE
}

/// A stalker's timers and what it did last. `hunting` is the chase (the name of its first design,
/// kept: a hit lands only while it is set); outside a chase it roams.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stalk {
    pub hunting: bool,
    pub hunt_ends: u64,
    /// It cannot notice him before this tick: the first 31 to 64 s, then 15 to 30 s after a chase.
    pub next_hunt: u64,
    pub next_path: u64,
    pub next_stuck: u64,
    pub last_reposition: u64,
    /// Where it was when it was last looked at, and at the last stuck check.
    pub pos: (f64, f64, f64),
    pub stuck_from: (f64, f64, f64),
    pub stuck_checks: u8,
    /// Where it roams to, and the tick at which it picks another spot at the latest.
    pub roam_to: (f64, f64, f64),
    pub roam_until: u64,
    /// The first blocked sight check since it last saw its owner.
    unseen_since: Option<u64>,
    /// Someone of his party looks at it while it roams: it is stepped by hand then (a roaming
    /// stalker does not freeze when looked at).
    pub watched: bool,
    /// Until this tick it stays where a ringing clock called it.
    pub lured_until: u64,
}

impl Stalk {
    /// A stalker that just appeared at `pos`: it picks its first roam spot at once and cannot notice
    /// him for `first_calm` ticks.
    #[must_use]
    pub const fn new(now: u64, pos: (f64, f64, f64), first_calm: u64) -> Self {
        Self {
            hunting: false,
            hunt_ends: 0,
            next_hunt: now + first_calm,
            next_path: now,
            next_stuck: now + STUCK_TICKS,
            last_reposition: now,
            pos,
            stuck_from: pos,
            stuck_checks: 0,
            roam_to: pos,
            roam_until: now,
            unseen_since: None,
            watched: false,
            lured_until: 0,
        }
    }

    /// It picks a new spot: it arrived, its time is up, or (the caller asks `stuck`) it is stuck.
    /// One a clock called stays by it until the clock stops.
    #[must_use]
    pub fn roam_due(&self, now: u64) -> bool {
        now >= self.roam_until
            || (now >= self.lured_until && distance2(self.pos, self.roam_to) <= ARRIVED_D2)
    }

    /// A clock rings at `to` until `until`: any chase is over, it goes there, and it
    /// notices nobody until the clock stops.
    pub fn lure(&mut self, now: u64, to: (f64, f64, f64), until: u64) {
        self.end_chase(now, until.saturating_sub(now));
        self.retarget(now, to, until.saturating_sub(now));
        self.lured_until = until;
    }

    /// It heard something: no more waiting, it goes to `to`.
    pub fn rouse(&mut self, now: u64, to: (f64, f64, f64), ticks: u64) {
        self.next_hunt = now;
        self.retarget(now, to, ticks);
    }

    /// A new roam target for `ticks`; what the last one counted for being stuck goes.
    pub const fn retarget(&mut self, now: u64, to: (f64, f64, f64), ticks: u64) {
        self.roam_to = to;
        self.roam_until = now + ticks;
        self.stuck_from = self.pos;
        self.stuck_checks = 0;
    }

    /// A clear line resets the timer. The first blocked check starts a new interval.
    pub fn observe_sight(&mut self, now: u64, visible: bool) {
        if visible {
            self.unseen_since = None;
        } else {
            self.unseen_since.get_or_insert(now);
        }
    }

    /// The chase begins and lasts `length` ticks at most; it saw him just now.
    pub const fn begin_chase(&mut self, now: u64, length: u64) {
        self.hunting = true;
        self.hunt_ends = now + length;
        self.next_path = now;
        self.unseen_since = None;
        self.watched = false;
    }

    /// The chase is over (it lost him, or it caught him): it roams again from where it stands and
    /// cannot notice him for `calm` ticks.
    pub const fn end_chase(&mut self, now: u64, calm: u64) {
        self.hunting = false;
        self.hunt_ends = 0;
        self.next_hunt = now + calm;
        self.roam_until = now;
        self.stuck_from = self.pos;
        self.stuck_checks = 0;
        self.unseen_since = None;
    }

    /// Stuck: every 2 s, three times running hardly moved while far from its owner, and not
    /// repositioned for 7 s.
    pub fn stuck(&mut self, now: u64, d2: f64) -> bool {
        if now < self.next_stuck {
            return false;
        }
        self.next_stuck = now + STUCK_TICKS;
        if distance2(self.stuck_from, self.pos) < 0.55 && d2 > 13.0 * 13.0 {
            self.stuck_checks = self.stuck_checks.saturating_add(1);
        } else {
            self.stuck_checks = 0;
        }
        self.stuck_from = self.pos;
        self.stuck_checks >= 3 && now >= self.last_reposition + REPOSITION_TICKS
    }

    /// Repositioned to `pos` at `now`.
    pub const fn moved(&mut self, now: u64, pos: (f64, f64, f64)) {
        self.last_reposition = now;
        self.pos = pos;
        self.stuck_from = pos;
        self.stuck_checks = 0;
    }
}

/// A chase starts when its calm is over, but never in the dark: one due in a blackout waits for the
/// lights, and no blackout starts during a chase, so the two never run together.
#[must_use]
pub const fn hunt_starts(now: u64, next_hunt: u64, blackout: bool) -> bool {
    now >= next_hunt && !blackout
}

/// The squared distance between two positions.
#[must_use]
pub fn distance2(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)
}

/// Whether a hit by a stalker lands, and whom it may target: only its owner, only during a hunt.
#[must_use]
pub fn may_strike(owner: Id, hunting: bool, target: Option<Id>) -> bool {
    hunting && target == Some(owner)
}

/// An open line between a stalker at `at` and its owner at `owner` (both at their feet): at the
/// height of the legs or at the height of the head. A wall stands in both lines; a door's lintel
/// or a low prop stands in one only, and never leaves a stalker unable to reach him.
#[must_use]
pub fn open_between(
    block: &dyn Fn(i32, i32, i32) -> u8,
    at: (f64, f64, f64),
    owner: (f64, f64, f64),
) -> bool {
    [0.5, 1.5].into_iter().any(|up| {
        clear_line(
            block,
            (at.0, at.1 + up, at.2),
            (owner.0, owner.1 + up, owner.2),
        )
    })
}

/// Whether a stalker catches its owner: within `KILL_D2` and with an open line between them. Reach
/// alone let one catch through a one-block wall. The line runs only when it is within
/// reach, so the common tick costs one distance.
#[must_use]
pub fn may_catch(
    block: &dyn Fn(i32, i32, i32) -> u8,
    at: (f64, f64, f64),
    owner: (f64, f64, f64),
) -> bool {
    distance2(at, owner) <= KILL_D2 && open_between(block, at, owner)
}

/// Whether a stalker at `at` has a clear line to its owner's eyes (from its own eye height).
#[must_use]
pub fn sees(
    block: &dyn Fn(i32, i32, i32) -> u8,
    at: (f64, f64, f64),
    owner: (f64, f64, f64),
) -> bool {
    clear_line(
        block,
        (at.0, at.1 + STALKER_EYE, at.2),
        (owner.0, owner.1 + EYE, owner.2),
    )
}

/// Whether a roaming stalker notices its owner now: its calm is over (the first 31 to
/// 64 s, then 15 to 30 s after a chase), no lights out runs, he does not lie in a duct nor stand in
/// the Manila Room (`in_refuge`: a chase would end at once), he is within 20 blocks and
/// the line between them is clear. The cheap checks come first: the line is cast only when
/// everything else passed.
#[must_use]
pub fn notices(
    block: &dyn Fn(i32, i32, i32) -> u8,
    now: u64,
    stalk: &Stalk,
    owner: (f64, f64, f64),
    blackout: bool,
    in_duct: bool,
    in_refuge: bool,
) -> bool {
    hunt_starts(now, stalk.next_hunt, blackout)
        && !in_duct
        && !in_refuge
        && distance2(stalk.pos, owner) <= NOTICE_D2
        && sees(block, stalk.pos, owner)
}

/// [`notices`] for an owner who holds the survey's lamp: from farther.
#[must_use]
pub fn notices_lamp(
    block: &dyn Fn(i32, i32, i32) -> u8,
    now: u64,
    stalk: &Stalk,
    owner: (f64, f64, f64),
    blackout: bool,
    in_duct: bool,
    in_refuge: bool,
) -> bool {
    hunt_starts(now, stalk.next_hunt, blackout)
        && !in_duct
        && !in_refuge
        && distance2(stalk.pos, owner) <= NOTICE_LAMP_D2
        && sees(block, stalk.pos, owner)
}

/// Why a chase ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lose {
    /// A lights out began.
    Blackout,
    /// He lies in a duct.
    Duct,
    /// He, or it, is in the Manila Room: it loses him at the door, as at a duct.
    Refuge,
    /// 8 to 15 s are over.
    Time,
    /// He is beyond 32 blocks.
    Far,
    /// More than 2.5 s without sight.
    Sight,
}

/// Whether a chase ends now. The driver updates sight every hunt tick within 32 blocks.
/// `in_refuge`: he or it stands in the Manila Room (`sheltered`).
#[must_use]
pub const fn loses(
    now: u64,
    stalk: &Stalk,
    d2: f64,
    blackout: bool,
    in_duct: bool,
    in_refuge: bool,
) -> Option<Lose> {
    if blackout {
        Some(Lose::Blackout)
    } else if in_duct {
        Some(Lose::Duct)
    } else if in_refuge {
        Some(Lose::Refuge)
    } else if now >= stalk.hunt_ends {
        Some(Lose::Time)
    } else if d2 > LOSE_D2 {
        Some(Lose::Far)
    } else if let Some(since) = stalk.unseen_since
        && now.saturating_sub(since) > LOSE_SIGHT_TICKS
    {
        Some(Lose::Sight)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Template;

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    fn block(x: i32, y: i32, z: i32) -> u8 {
        template().block_at(x, y, z)
    }

    /// A wall on the line blocks the trace, the open room does not.
    #[test]
    fn walls_block_the_line_of_sight() {
        let open = clear_line(&block, (72.5, 66.2, 19.5), (88.5, 66.6, 19.5));
        assert!(open, "the chamber");
        let through = clear_line(&block, (80.5, 66.2, 19.5), (80.5, 66.6, -5.5));
        assert!(!through, "the level's outer wall");
    }

    /// Watching: in the view cone, not behind him, and not through a wall.
    #[test]
    fn the_owner_watches_what_he_faces() {
        let eye = (80.5, 66.62, 19.5);
        let ahead = (80.5, 65.0, 25.5);
        assert!(watching(&block, eye, (0.0, 0.0), ahead), "south, ahead");
        assert!(
            !watching(&block, eye, (180.0, 0.0), ahead),
            "it is behind him"
        );
        assert!(!watching(&block, eye, (90.0, 0.0), ahead), "to his side");
        assert!(watching(&block, eye, (20.0, 0.0), ahead), "inside the cone");
        let far = (80.5, 65.0, 80.5);
        assert!(!watching(&block, eye, (0.0, 0.0), far), "beyond 48 blocks");
    }

    /// While watched it comes nearer in short steps and never onto a wall; the step is what the
    /// original game takes (about 2.4 blocks a second when it must keep clear).
    #[test]
    fn a_watched_stalker_steps_towards_its_owner() {
        let owner: (f64, f64) = (80.5, 26.5);
        let mut at: (f64, f64) = (80.5, 12.5);
        let before = (at.1 - owner.1).abs();
        for _ in 0..20 {
            let next = watched_step(&block, at, owner).expect("a step");
            let moved = (next.0 - at.0).hypot(next.1 - at.1);
            assert!(moved < 1.5, "{moved}");
            assert!(safe_move(&block, next.0, next.1));
            at = next;
        }
        assert!((at.1 - owner.1).abs() < before, "it came nearer");
    }

    #[test]
    fn level_zero_chase_and_roam_are_fifteen_percent_slower() {
        let before = 1.377;
        let scale = 0.85;
        assert!((CHASE - before * scale).abs() < 1e-12);
        for (distance, base) in [(30.0, 1.35), (20.0, 1.12), (5.0, 0.82)] {
            assert!((chase_speed(distance * distance) - base * before * scale).abs() < 1e-12);
        }
        assert!((roam_speed() - 0.82 * before * ROAM_PACE * scale).abs() < 1e-12);
        assert!((WATCHED_STEP - 0.26 * before * scale).abs() < 1e-12);
        assert!((CLEAR_STEP - 0.26 * before * 0.55 * scale).abs() < 1e-12);
    }

    /// Stuck: three checks in a row with hardly a move, far from the owner, and 7 s since the last
    /// repositioning.
    #[test]
    fn stuck_takes_three_checks() {
        let mut s = Stalk::new(0, (10.0, 65.0, 10.0), 700);
        let far = 20.0 * 20.0;
        assert!(!s.stuck(0, far), "not due");
        assert!(!s.stuck(40, far));
        assert!(!s.stuck(80, far));
        assert!(!s.stuck(100, far), "not due");
        assert!(
            !s.stuck(120, far),
            "third check, but only 6 s since the last move"
        );
        assert!(s.stuck(160, far));
        s.moved(160, (20.0, 65.0, 20.0));
        assert_eq!(s.stuck_checks, 0);
        s.next_stuck = 200;
        s.pos = (30.0, 65.0, 30.0);
        assert!(!s.stuck(200, far), "it moves");
        assert_eq!(s.stuck_checks, 0);
    }

    /// A hunt waits for the end of a blackout.
    #[test]
    fn a_hunt_waits_for_the_lights() {
        assert!(!hunt_starts(99, 100, false), "not due");
        assert!(hunt_starts(100, 100, false));
        assert!(!hunt_starts(500, 100, true), "lights out");
        assert!(hunt_starts(501, 100, false), "the lights came back");
    }

    /// Pairs of safe cells two blocks apart on one row, by what stands in the block between them: a
    /// wall (both heights solid), nothing (both passable), or only one height (a lintel or a low
    /// prop).
    #[derive(Default)]
    struct Pairs {
        walled: Vec<(i32, i32)>,
        open: Vec<(i32, i32)>,
        half: Vec<(i32, i32)>,
    }

    fn pairs_two_blocks_apart() -> Pairs {
        let mut pairs = Pairs::default();
        for x in 8..168 {
            for z in 8..168 {
                if !(safe_stand(&block, x, z) && safe_stand(&block, x + 2, z)) {
                    continue;
                }
                let legs = passable(block(x + 1, FLOOR_Y + 1, z));
                let head = passable(block(x + 1, FLOOR_Y + 2, z));
                match (legs, head) {
                    (true, true) => pairs.open.push((x, z)),
                    (false, false) => pairs.walled.push((x, z)),
                    _ => pairs.half.push((x, z)),
                }
            }
        }
        pairs
    }

    fn feet(x: i32, z: i32) -> (f64, f64, f64) {
        (
            f64::from(x) + 0.5,
            f64::from(FLOOR_Y + 1),
            f64::from(z) + 0.5,
        )
    }

    /// A stalker two blocks from its owner with a wall between does not catch him; the
    /// same distance in the open does, and so does one with only a lintel or a low prop between.
    #[test]
    fn a_wall_between_stops_the_catch() {
        let pairs = pairs_two_blocks_apart();
        assert!(pairs.walled.len() > 20, "{} walled", pairs.walled.len());
        assert!(pairs.open.len() > 20, "{} open", pairs.open.len());
        for (x, z) in pairs.walled {
            let (a, b) = (feet(x, z), feet(x + 2, z));
            assert!(distance2(a, b) <= KILL_D2, "two blocks is within reach");
            assert!(!may_catch(&block, a, b), "through the wall at {x},{z}");
            assert!(!may_catch(&block, b, a), "and the other way at {x},{z}");
        }
        for (x, z) in pairs.open {
            let (a, b) = (feet(x, z), feet(x + 2, z));
            assert!(may_catch(&block, a, b), "in the open at {x},{z}");
            assert!(may_catch(&block, b, a), "and the other way at {x},{z}");
        }
        for (x, z) in pairs.half {
            let (a, b) = (feet(x, z), feet(x + 2, z));
            assert!(may_catch(&block, a, b), "one open height at {x},{z}");
        }
    }

    /// A block in the way at the legs only (a low prop) or at the head only (a door's lintel) does
    /// not keep a stalker from its owner: the other line is open. Both together are a wall.
    #[test]
    fn a_low_prop_or_a_lintel_does_not_stop_the_catch() {
        use crate::palette::YELLOW_TERRACOTTA as SOLID;
        let pairs = pairs_two_blocks_apart();
        assert!(pairs.open.len() > 20, "{} open pairs", pairs.open.len());
        for (x, z) in pairs.open {
            let (a, b) = (feet(x, z), feet(x + 2, z));
            let with = |legs: bool, head: bool| {
                move |bx: i32, by: i32, bz: i32| {
                    let at_the_gap = bx == x + 1 && bz == z;
                    if at_the_gap && ((legs && by == FLOOR_Y + 1) || (head && by == FLOOR_Y + 2)) {
                        SOLID
                    } else {
                        block(bx, by, bz)
                    }
                }
            };
            assert!(may_catch(&with(true, false), a, b), "a low prop at {x},{z}");
            assert!(may_catch(&with(false, true), a, b), "a lintel at {x},{z}");
            assert!(
                !may_catch(&with(true, true), a, b),
                "both is a wall at {x},{z}"
            );
        }
    }

    /// Reach is a distance too: an open line beyond 2.35 blocks catches nobody.
    #[test]
    fn it_catches_only_within_reach() {
        let open = (80.5, f64::from(FLOOR_Y + 1), 12.5);
        assert!(may_catch(&block, open, (80.5, open.1, 14.5)), "2 blocks");
        assert!(!may_catch(&block, open, (80.5, open.1, 15.5)), "3 blocks");
    }

    /// A stalker coming round a wall's corner does not step through it: every step it takes while
    /// watched stands safely and the line from where it was to where it is runs clear.
    #[test]
    fn a_watched_step_never_crosses_a_wall() {
        let mut steps = 0;
        for (x, z) in pairs_two_blocks_apart().walled.into_iter().step_by(7) {
            let owner = (f64::from(x) + 2.5, f64::from(z) + 0.5);
            let mut at = (f64::from(x) + 0.5, f64::from(z) + 0.5);
            for _ in 0..40 {
                let Some(next) = watched_step(&block, at, owner) else {
                    break;
                };
                assert!(safe_move(&block, next.0, next.1), "{next:?}");
                let (y0, y1) = (f64::from(FLOOR_Y) + 1.5, f64::from(FLOOR_Y) + 2.5);
                assert!(
                    clear_line(&block, (at.0, y0, at.1), (next.0, y0, next.1))
                        && clear_line(&block, (at.0, y1, at.1), (next.0, y1, next.1)),
                    "a step from {at:?} to {next:?} crosses a block"
                );
                at = next;
                steps += 1;
            }
        }
        assert!(steps > 100, "{steps} steps");
    }

    /// A seeded random like the game's (xorshift): a test run is the same every time.
    fn seeded(seed: u64) -> impl FnMut(u64) -> u64 {
        let mut x = seed | 1;
        move |n| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n.max(1)
        }
    }

    /// Safe cells to stand on over the core and the outskirts of Level 0.
    fn cells() -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for x in (4..172).step_by(7) {
            for z in (4..172).step_by(7) {
                if safe_stand(&block, x, z) {
                    out.push((x, z));
                }
            }
        }
        for x in (-205..-12).step_by(11) {
            for z in (-105..268).step_by(13) {
                if safe_stand(&block, x, z) {
                    out.push((x, z));
                }
            }
        }
        out
    }

    fn eye_of(feet: (f64, f64, f64)) -> (f64, f64, f64) {
        (feet.0, feet.1 + EYE, feet.2)
    }

    #[test]
    fn the_authored_arrival_spot_is_safe_and_near_the_landing() {
        assert!(safe_move(&block, ARRIVAL_SPOT.0, ARRIVAL_SPOT.2));
        let landing = geom::level_spawn(Level::L0);
        assert!(distance2(ARRIVAL_SPOT, (landing.x, landing.y, landing.z)) <= NOTICE_D2);
    }

    /// A roam target is a safe spot 12 to 32 blocks from its owner.
    #[test]
    fn a_roam_target_is_safe_and_twelve_to_thirty_two_away() {
        let cells = cells();
        let mut found = 0;
        for (i, &(x, z)) in cells.iter().enumerate() {
            let owner = feet(x, z);
            let mut rng = seeded(0xC0FF_EE11 + u64::try_from(i).unwrap_or(0));
            let Some(spot) = roam_spot(&block, owner, &mut rng) else {
                continue;
            };
            found += 1;
            let (bx, _, bz) = geom::block_of(spot.x, spot.y, spot.z);
            assert!(safe_stand(&block, bx, bz));
            assert_eq!(outskirts::in_core(bx, bz), outskirts::in_core(x, z));
            let d = (spot.x - owner.0).hypot(spot.z - owner.2);
            assert!((12.0..=32.0).contains(&d), "{d} blocks for {owner:?}");
        }
        assert!(found > cells.len() / 2, "{found} roam targets");
    }

    /// A spot is seen from an eye within 64 blocks with a clear line and not beyond, not through a
    /// wall.
    #[test]
    fn a_spot_is_seen_within_range_through_a_clear_line_only() {
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let eye = (100.5, 66.62, 100.5);
        let east = |dx: f64| (100.5 + dx, 65.0, 100.5);
        assert!(seen_by(&open, &[eye], east(60.0)), "60 blocks in the open");
        assert!(!seen_by(&open, &[eye], east(70.0)), "70 blocks is beyond");
        assert!(!seen_by(&open, &[], east(5.0)), "nobody to see it");
        for (x, z) in pairs_two_blocks_apart().walled.into_iter().step_by(5) {
            let (eye, behind) = (eye_of(feet(x, z)), feet(x + 2, z));
            assert!(
                !seen_by(&block, &[eye], behind),
                "through the wall at {x},{z}"
            );
        }
    }

    /// Refuge recovery only happens when both ends are out of the party's sight.
    #[test]
    fn only_an_unseen_creaking_inside_the_refuge_returns_to_the_fixed_approach() {
        let at = (manila::MIDDLE.0, 65.0, manila::MIDDLE.1);
        assert!(safe_move(&block, REFUGE_EXIT.0, REFUGE_EXIT.2));
        assert_eq!(refuge_exit(&block, at, &[]), Some(REFUGE_EXIT));
        assert_eq!(refuge_exit(&block, REFUGE_EXIT, &[]), None);
        for seen in [at, REFUGE_EXIT] {
            assert_eq!(refuge_exit(&block, at, &[eye_of(seen)]), None);
        }
    }

    /// It notices him within 20 blocks, with a clear line, when its calm is over,
    /// when no lights out runs and when he does not lie in a duct. Not through a wall.
    #[test]
    fn it_notices_within_twenty_blocks_with_a_clear_line_and_no_calm_lights_or_duct() {
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let owner = (100.5, 65.0, 100.5);
        let stalk = |dx: f64, first_calm: u64| Stalk::new(0, (100.5 + dx, 65.0, 100.5), first_calm);
        assert!(
            notices(&open, 100, &stalk(19.0, 0), owner, false, false, false),
            "19 blocks"
        );
        assert!(
            notices(&open, 100, &stalk(20.0, 0), owner, false, false, false),
            "20 blocks"
        );
        assert!(
            !notices(&open, 100, &stalk(21.0, 0), owner, false, false, false),
            "21 blocks"
        );
        // The calm: the first 31 to 64 s, and 15 to 30 s after it lost him.
        let calm = stalk(10.0, 620);
        assert!(
            !notices(&open, 619, &calm, owner, false, false, false),
            "in its calm"
        );
        assert!(notices(&open, 620, &calm, owner, false, false, false), "calm over");
        // A lights out, and a duct.
        assert!(
            !notices(&open, 700, &calm, owner, true, false, false),
            "lights out"
        );
        assert!(!notices(&open, 700, &calm, owner, false, true, false), "in a duct");
        assert!(notices(&open, 700, &calm, owner, false, false, false));
        // A wall between: two blocks away, no line.
        let pairs = pairs_two_blocks_apart();
        assert!(!pairs.walled.is_empty() && !pairs.open.is_empty());
        for (x, z) in pairs.walled.into_iter().step_by(5) {
            let st = Stalk::new(0, feet(x + 2, z), 0);
            assert!(
                !notices(&block, 100, &st, feet(x, z), false, false, false),
                "wall at {x},{z}"
            );
        }
        for (x, z) in pairs.open.into_iter().step_by(5) {
            let st = Stalk::new(0, feet(x + 2, z), 0);
            assert!(
                notices(&block, 100, &st, feet(x, z), false, false, false),
                "open at {x},{z}"
            );
        }
    }

    /// An owner who holds the survey's lamp is noticed from farther, under the same
    /// calm, lights and duct rules.
    #[test]
    fn a_held_lamp_is_noticed_from_farther() {
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let owner = (100.5, 65.0, 100.5);
        let at = |dx: f64| Stalk::new(0, (100.5 + dx, 65.0, 100.5), 0);
        assert!(!notices(&open, 100, &at(25.0), owner, false, false, false));
        assert!(notices_lamp(&open, 100, &at(25.0), owner, false, false, false));
        assert!(!notices_lamp(&open, 100, &at(27.0), owner, false, false, false));
        assert!(!notices_lamp(&open, 100, &at(25.0), owner, true, false, false));
        assert!(!notices_lamp(&open, 100, &at(25.0), owner, false, true, false));
    }

    /// A ringing clock calls it off a chase; it stays by the clock until it stops and
    /// notices nobody meanwhile. A rouse ends its calm and sends it on.
    #[test]
    fn a_clock_lures_it_and_a_rouse_ends_its_calm() {
        let mut st = Stalk::new(0, (100.5, 65.0, 100.5), 1000);
        st.hunting = true;
        let clock = (110.5, 65.0, 100.5);
        st.lure(50, clock, 210);
        assert!(!st.hunting, "the chase is over");
        assert_eq!(st.roam_to, clock);
        st.pos = clock;
        assert!(!st.roam_due(100), "it stays by the ringing");
        assert!(st.roam_due(210), "the clock stopped");
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let near = (111.5, 65.0, 100.5);
        assert!(!notices(&open, 200, &st, near, false, false, false));
        let mut calm = Stalk::new(0, (100.5, 65.0, 100.5), 1000);
        calm.rouse(60, near, 200);
        assert_eq!(calm.roam_to, near);
        assert!(notices(&open, 60, &calm, near, false, false, false), "no more calm");
    }

    /// A chase ends at a lights out, when he lies in a duct, after its 8 to 15 s,
    /// beyond 32 blocks, or after more than 2.5 s without sight.
    #[test]
    fn a_chase_ends_for_each_reason_of_the_design() {
        let near = 10.0 * 10.0;
        let mut st = Stalk::new(0, (10.0, 65.0, 10.0), 0);
        st.begin_chase(1000, 200);
        assert!(st.hunting);
        assert_eq!(st.hunt_ends, 1200);
        assert_eq!(loses(1000, &st, near, false, false, false), None);
        assert_eq!(
            loses(1000, &st, near, true, false, false),
            Some(Lose::Blackout)
        );
        assert_eq!(loses(1000, &st, near, false, true, false), Some(Lose::Duct));
        assert_eq!(
            loses(1000, &st, 33.0 * 33.0, false, false, false),
            Some(Lose::Far)
        );
        assert_eq!(
            loses(1000, &st, 32.0 * 32.0, false, false, false),
            None,
            "32 stays"
        );
        assert_eq!(loses(1199, &st, near, false, false, false), None);
        assert_eq!(
            loses(1200, &st, near, false, false, false),
            Some(Lose::Time),
            "its time"
        );
        // A lights out wins over anything else.
        assert_eq!(
            loses(1200, &st, 40.0 * 40.0, true, true, false),
            Some(Lose::Blackout)
        );
    }

    /// After it lost him it roams again at once and cannot notice him for 15 to 30 s;
    /// the first window is 31 to 64 s; and the numbers of the design are the constants.
    #[test]
    fn after_a_chase_it_roams_again_and_cannot_notice_him_for_a_while() {
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let owner = (100.5, 65.0, 100.5);
        let mut st = Stalk::new(0, (110.5, 65.0, 100.5), 0);
        st.begin_chase(1000, 200);
        st.observe_sight(900, false);
        st.end_chase(1100, CALM.0);
        assert!(!st.hunting);
        assert_eq!((st.hunt_ends, st.unseen_since), (0, None));
        assert!(st.roam_due(1100), "it picks a spot at once");
        assert!(!notices(
            &open,
            1100 + CALM.0 - 1,
            &st,
            owner,
            false,
            false,
            false
        ));
        assert!(notices(
            &open,
            1100 + CALM.0,
            &st,
            owner,
            false,
            false,
            false
        ));
        let seconds = |t: u64| t / 20;
        assert_eq!((seconds(CALM.0), seconds(CALM.1)), (15, 30));
        assert_eq!((seconds(FIRST_CALM.0), seconds(FIRST_CALM.1)), (31, 64));
        assert_eq!((seconds(HUNT_LENGTH.0), seconds(HUNT_LENGTH.1)), (8, 15));
        assert_eq!((seconds(ROAM_TIME.0), seconds(ROAM_TIME.1)), (10, 20));
        assert_eq!(LOSE_SIGHT_TICKS, 50);
        assert_eq!(ROAM_RANGE, (12.0, 32.0));
        assert!((NOTICE_D2 - 400.0).abs() < 1e-9 && (LOSE_D2 - 1024.0).abs() < 1e-9);
        assert!((FAR_D2 - 2304.0).abs() < 1e-9);
        assert_eq!(IDLE_PERIOD, 20, "the roam is looked at once a second");
    }

    /// A new spot on arrival (within 2 blocks), after its 10 to 20 s, and a new
    /// target forgets the stuck count of the old one.
    #[test]
    fn it_picks_a_new_spot_on_arrival_or_when_its_time_is_up() {
        let mut st = Stalk::new(0, (10.0, 65.0, 10.0), 700);
        assert!(st.roam_due(0), "its first spot at once");
        st.retarget(0, (40.0, 65.0, 10.0), 300);
        assert!(!st.roam_due(299), "on its way");
        assert!(st.roam_due(300), "its time is up");
        st.pos = (37.0, 65.0, 10.0);
        assert!(!st.roam_due(100), "3 blocks away: not arrived");
        st.pos = (38.5, 65.0, 10.0);
        assert!(st.roam_due(100), "within 2 blocks: arrived");
        st.stuck_checks = 2;
        st.retarget(100, (60.0, 65.0, 10.0), 200);
        assert_eq!(st.stuck_checks, 0, "a new target is not stuck yet");
        assert_eq!(st.roam_until, 300);
        assert!(!st.roam_due(100));
    }

    #[test]
    fn sight_loss_needs_more_than_fifty_continuous_ticks_and_resets_on_sight() {
        let mut st = Stalk::new(0, (10.0, 65.0, 10.0), 0);
        st.begin_chase(1000, 200);
        st.observe_sight(1002, false);
        assert_eq!(loses(1052, &st, 100.0, false, false, false), None);
        assert_eq!(
            loses(1053, &st, 100.0, false, false, false),
            Some(Lose::Sight)
        );
        st.observe_sight(1052, true);
        st.observe_sight(1054, false);
        st.observe_sight(1104, false);
        assert_eq!(loses(1104, &st, 100.0, false, false, false), None);
        assert_eq!(
            loses(1106, &st, 100.0, false, false, false),
            Some(Lose::Sight)
        );
    }

    /// A roaming stalker that is looked at walks on, slower than a chaser; its roam is
    /// slower than the slowest chase.
    #[test]
    fn a_watched_roamer_walks_on_slower_than_a_chaser() {
        let (at, target): ((f64, f64), (f64, f64)) = ((80.5, 12.5), (80.5, 26.5));
        let chase = watched_step(&block, at, target).expect("a chase step");
        let roam = paced_step(&block, at, target, ROAM_PACE).expect("a roam step");
        let (c, r) = (
            (chase.0 - at.0).hypot(chase.1 - at.1),
            (roam.0 - at.0).hypot(roam.1 - at.1),
        );
        assert!(r > 0.0 && r < c, "{r} against {c}");
        assert!(safe_move(&block, roam.0, roam.1));
        assert!(ROAM_PACE < 1.0);
        assert!(
            roam_speed() < chase_speed(5.0 * 5.0),
            "slower than the slowest chase"
        );
    }

    /// A stalker strikes only its owner, only while it hunts.
    #[test]
    fn it_strikes_only_its_hunted_owner() {
        assert!(may_strike(1, true, Some(1)));
        assert!(!may_strike(1, false, Some(1)), "idle");
        assert!(!may_strike(1, true, Some(2)), "a party member");
        assert!(!may_strike(1, true, None));
    }

    /// The columns of the Manila Room's box a player can stand on: the corridor round the room,
    /// the doors and the room's inside (where an owner may stand).
    fn box_columns() -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        for x in manila::BOX[0]..=manila::BOX[2] {
            for z in manila::BOX[1]..=manila::BOX[3] {
                if geom::level_at(x, z) == Some(Level::L0)
                    && !passable(block(x, FLOOR_Y, z))
                    && passable(block(x, FLOOR_Y + 1, z))
                    && passable(block(x, FLOOR_Y + 2, z))
                {
                    out.push((x, z));
                }
            }
        }
        out
    }

    /// The Manila Room is the stalker's refuge. No column of the room or of its wall
    /// line is safe for it, though the room's floor is one a player stands on; the corridor in
    /// front of each door is.
    #[test]
    fn no_column_of_the_manila_room_is_safe_for_the_stalker() {
        let mut inside = 0;
        for x in manila::ROOM[0]..=manila::ROOM[2] {
            for z in manila::ROOM[1]..=manila::ROOM[3] {
                assert!(in_refuge(x, z), "({x}, {z}) is in the room");
                assert!(!safe_stand(&block, x, z), "({x}, {z}) is safe for it");
                if manila::in_room(x, z) && !manila::blocked(x, z) {
                    assert!(passable(block(x, FLOOR_Y + 1, z)), "({x}, {z}) is open");
                    inside += 1;
                }
            }
        }
        assert!(inside > 50, "{inside} open columns inside the room");
        let south_door = (f64::from(manila::DOOR_X) + 0.5, 65.0, f64::from(manila::ROOM[3]) + 0.5);
        assert!(sheltered(south_door), "a door's column");
        let fronts = [
            (manila::DOOR_X, manila::ROOM[3] + 1),
            (manila::ROOM[2] + 1, manila::DOOR_Z),
            (manila::ROOM[0] - 1, manila::DOOR_Z),
            (manila::DOOR_X, manila::BROWN_Z - 1),
        ];
        for (x, z) in fronts {
            assert!(!in_refuge(x, z), "({x}, {z}) is outside");
            assert!(safe_stand(&block, x, z), "the corridor at ({x}, {z})");
        }
    }

    /// A roam target never lies in the room or its wall line.
    #[test]
    fn no_roam_target_lies_in_the_manila_room() {
        let mut roams = 0;
        for (i, (x, z)) in box_columns().into_iter().enumerate() {
            for seed in 0..4 {
                let mut rng = seeded(0x0123_4567 + u64::try_from(i).unwrap_or(0) * 8 + seed);
                if let Some(s) = roam_spot(&block, feet(x, z), &mut rng) {
                    assert!(!sheltered((s.x, s.y, s.z)), "roam target {s:?}");
                    roams += 1;
                }
            }
        }
        assert!(roams > 50, "{roams}");
    }

    /// A stalker in front of a door, stepped (roaming or chasing, watched) towards the
    /// table in the middle of the room, never sets a foot through the door.
    #[test]
    fn a_watched_step_never_goes_through_a_door_of_the_manila_room() {
        let fronts = [
            (manila::DOOR_X, manila::ROOM[3] + 1),
            (manila::ROOM[2] + 1, manila::DOOR_Z),
            (manila::ROOM[0] - 1, manila::DOOR_Z),
            (manila::DOOR_X, manila::BROWN_Z - 1),
        ];
        let table = manila::MIDDLE;
        for (x, z) in fronts {
            for pace in [1.0, ROAM_PACE] {
                let mut at = (f64::from(x) + 0.5, f64::from(z) + 0.5);
                for _ in 0..200 {
                    let Some(next) = paced_step(&block, at, table, pace) else {
                        break;
                    };
                    for (dx, dz) in [(-0.35, -0.35), (-0.35, 0.35), (0.35, -0.35), (0.35, 0.35)] {
                        assert!(
                            !sheltered((next.0 + dx, 65.0, next.1 + dz)),
                            "from ({x}, {z}) a step to {next:?}"
                        );
                    }
                    at = next;
                }
            }
        }
    }

    /// A chase ends when he steps into the Manila Room (a door's column counts), as at
    /// a duct: before its time, its distance or its sight are looked at; a lights out and a duct
    /// still come first. It does not notice him there either.
    #[test]
    fn a_chase_that_reaches_a_door_of_the_manila_room_ends_there() {
        let mut st = Stalk::new(0, (0.0, 65.0, 0.0), 0);
        st.begin_chase(1000, 300);
        let near = 4.0;
        let door = (f64::from(manila::DOOR_X) + 0.5, 65.0, f64::from(manila::ROOM[3]) + 0.5);
        let front = (door.0, 65.0, door.2 + 1.0);
        assert!(sheltered(door) && !sheltered(front));
        assert_eq!(loses(1000, &st, near, false, false, sheltered(front)), None, "in front");
        assert_eq!(
            loses(1000, &st, near, false, false, sheltered(door)),
            Some(Lose::Refuge),
            "in the door"
        );
        assert_eq!(loses(1000, &st, near, true, false, true), Some(Lose::Blackout));
        assert_eq!(loses(1000, &st, near, false, true, true), Some(Lose::Duct));
        assert_eq!(loses(1000, &st, 40.0 * 40.0, false, false, true), Some(Lose::Refuge));
        let open = |_x: i32, y: i32, _z: i32| {
            if y <= FLOOR_Y {
                crate::palette::YELLOW_TERRACOTTA
            } else {
                AIR
            }
        };
        let calm = Stalk::new(0, (door.0, 65.0, door.2 + 5.0), 0);
        assert!(notices(&open, 100, &calm, front, false, false, sheltered(front)));
        assert!(!notices(&open, 100, &calm, door, false, false, sheltered(door)), "in the door");
    }
}

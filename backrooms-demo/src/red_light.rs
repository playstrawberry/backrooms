//! Level 0's red light (pure): a few patches of the floor plan whose ceiling lights are
//! red, at places that change.
//!
//! The light of those parts is red, nothing else differs (the carpet and the ceiling are Level 0's
//! own), they stand at random places and the places change, and a player who walks on to the
//! patch's middle sees red for good (`red_zone`).
//!
//! The world never changes: each session is told through the fake-block layer that the ceiling
//! lights inside its patches are lit redstone lamps ([`PATCH_RADIUS`] round a centre), the way the
//! blackout is told (a redstone light sent by packets, since magma gives no red light). This file
//! only decides where the patches stand and when they move; the game (`game::flow`) makes the fake
//! blocks and the red middle's check.
//!
//! - Every session has [`SPOTS`] patches, each on a ceiling light with open floor round it, away
//!   from the fixed rooms and from the landing.
//! - A patch stays [`LIFE_TICKS`] and then moves to another light, but only while no member is
//!   within [`KEEP_AWAY`] blocks of it or of its new place: nobody sees a patch appear or go.
//! - The middle of a patch is its centre's block and [`MIDDLE`] blocks round it.

use std::collections::BTreeMap;

use crate::fake_blocks::Pos;
use crate::geom::{FLOOR_Y, block_of};
use crate::red_zone::FilterStep;

/// Patches per session.
pub const SPOTS: usize = 3;
/// Ceiling lights within this many blocks (flat) of a patch's centre are red.
pub const PATCH_RADIUS: i32 = 22;
/// A patch's middle: the centre's block and this many blocks round it, each way.
pub const MIDDLE: i32 = 2;
/// How long a patch stays where it is: at the least and at the most (5 to 9 minutes).
pub const LIFE_TICKS: (u64, u64) = (20 * 300, 20 * 540);
/// A patch appears, and moves away, only while every member is at least this far from it.
pub const KEEP_AWAY: i32 = 64;
/// Two patches of a session are at least this far apart.
pub const SPACING: i32 = 70;
/// The landing of Level 0; no patch is within [`ARRIVAL_CLEAR`] blocks of it.
pub const ARRIVAL: (i32, i32) = (80, 19);
pub const ARRIVAL_CLEAR: i32 = 45;
/// The patches are looked at this often (ticks).
pub const EVERY: u64 = 20;
/// Tries to find a place for one patch before it waits for the next look.
const TRIES: usize = 48;

/// A patch: the ceiling light it stands on, and when it moves on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    pub center: Pos,
    pub until: u64,
}

/// A patch that appeared or moved: `off` is the centre it left (none when it is new).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub session: u64,
    pub off: Option<Pos>,
    pub on: Pos,
}

/// Every session's patches.
#[derive(Debug, Default, Clone)]
pub struct RedLight {
    sessions: BTreeMap<u64, Vec<Spot>>,
}

fn flat(a: Pos, b: Pos) -> i64 {
    let d = |x: i32, y: i32| i64::from(x - y).pow(2);
    d(a.0, b.0) + d(a.2, b.2)
}

/// Whether the light at `light` is inside the patch round `center`.
#[must_use]
pub fn in_patch(center: Pos, light: Pos) -> bool {
    flat(center, light) <= i64::from(PATCH_RADIUS).pow(2)
}

/// Whether the block `(x, y, z)` is in the middle of the patch round `center`: where a player's
/// feet turn him red.
#[must_use]
pub fn in_middle(center: Pos, x: i32, y: i32, z: i32) -> bool {
    (FLOOR_Y + 1..=FLOOR_Y + 3).contains(&y)
        && (x - center.0).abs() <= MIDDLE
        && (z - center.2).abs() <= MIDDLE
}

/// The ceiling lights a patch can stand on: not in a room of its own (`places`), not in the
/// Blackout Zone or near the Manila Room, not near the landing, and with an open floor of
/// `2 * MIDDLE + 1` blocks each way under it, so the middle can be walked into. `open(x, z)` says
/// whether a column is open from the floor to the head.
#[must_use]
pub fn candidates(lights: &[Pos], open: &dyn Fn(i32, i32) -> bool) -> Vec<Pos> {
    lights
        .iter()
        .copied()
        .filter(|&(x, _, z)| {
            crate::places::room_at(x, z).is_none()
                && !crate::blackout::contains(x, z)
                && !crate::manila::near(x, z)
                && flat((x, 0, z), (ARRIVAL.0, 0, ARRIVAL.1)) > i64::from(ARRIVAL_CLEAR).pow(2)
                && (-MIDDLE..=MIDDLE).all(|dx| (-MIDDLE..=MIDDLE).all(|dz| open(x + dx, z + dz)))
        })
        .collect()
}

impl RedLight {
    /// The patches of `session`.
    #[must_use]
    pub fn spots(&self, session: u64) -> &[Spot] {
        self.sessions.get(&session).map_or(&[], Vec::as_slice)
    }

    /// The strength at this position in the player's own session. The lamp radius is a circle
    /// and the middle is a square, so measure the walk to the square along the player's radius.
    #[must_use]
    pub fn filter_step(&self, session: u64, (x, y, z): (f64, f64, f64)) -> FilterStep {
        let (bx, by, bz) = block_of(x, y, z);
        if !(FLOOR_Y + 1..=FLOOR_Y + 3).contains(&by) {
            return FilterStep::CLEAR;
        }
        let radius = f64::from(PATCH_RADIUS);
        let half_middle = f64::from(MIDDLE) + 0.5;
        self.spots(session)
            .iter()
            .map(|spot| {
                if in_middle(spot.center, bx, by, bz) {
                    return FilterStep::FULL;
                }
                let dx = (x - f64::from(spot.center.0) - 0.5).abs();
                let dz = (z - f64::from(spot.center.2) - 0.5).abs();
                let distance = dx.hypot(dz);
                if distance >= radius {
                    return FilterStep::CLEAR;
                }
                let middle = half_middle * distance / dx.max(dz);
                FilterStep::before_middle((radius - distance) / (radius - middle))
            })
            .max()
            .unwrap_or(FilterStep::CLEAR)
    }

    /// Whether the column is in or next to the middle of any session's patch (a respawn spot is
    /// never chosen there).
    #[must_use]
    pub fn near_any_middle(&self, x: i32, z: i32) -> bool {
        self.sessions.values().flatten().any(|s| {
            (x - s.center.0).abs() <= MIDDLE + 1 && (z - s.center.2).abs() <= MIDDLE + 1
        })
    }

    /// Whether the light at `light` is red for `session`.
    #[must_use]
    pub fn is_red(&self, session: u64, light: Pos) -> bool {
        self.spots(session)
            .iter()
            .any(|s| in_patch(s.center, light))
    }

    /// Sessions that are gone lose their patches.
    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        self.sessions.retain(|s, _| keep(*s));
    }

    /// A patch for a test, standing where it is told.
    #[cfg(test)]
    pub fn put(&mut self, session: u64, center: Pos, until: u64) {
        self.sessions
            .entry(session)
            .or_default()
            .push(Spot { center, until });
    }

    /// One look at tick `now` over `parties`: each session's members in Level 0 and where they
    /// stand. Gives the patches that appeared or moved. Nothing happens between two looks
    /// ([`EVERY`]), for a session without members, or for a patch nobody is far enough from.
    pub fn tick(
        &mut self,
        now: u64,
        parties: &[(u64, Vec<Pos>)],
        candidates: &[Pos],
        random: &mut dyn FnMut(u64) -> u64,
    ) -> Vec<Move> {
        let mut moves = Vec::new();
        if !now.is_multiple_of(EVERY) || candidates.is_empty() {
            return moves;
        }
        for (session, members) in parties {
            if members.is_empty() {
                continue;
            }
            let spots = self.sessions.entry(*session).or_default();
            // Missing patches first (a new session), then the ones whose time is up.
            let due: Vec<usize> = (0..SPOTS)
                .filter(|i| spots.get(*i).is_none_or(|s| s.until <= now))
                .collect();
            for i in due {
                let old = spots.get(i).map(|s| s.center);
                if let Some(old) = old
                    && members.iter().any(|m| near(*m, old))
                {
                    continue;
                }
                let others: Vec<Pos> = spots
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, s)| s.center)
                    .collect();
                let Some(on) = pick(candidates, members, &others, old, random) else {
                    continue;
                };
                let life = LIFE_TICKS.0 + random(LIFE_TICKS.1 - LIFE_TICKS.0 + 1);
                let spot = Spot {
                    center: on,
                    until: now + life,
                };
                if i < spots.len() {
                    spots[i] = spot;
                } else {
                    spots.push(spot);
                }
                moves.push(Move {
                    session: *session,
                    off: old,
                    on,
                });
            }
        }
        moves
    }
}

/// Whether `member` is within [`KEEP_AWAY`] blocks (flat) of `at`.
fn near(member: Pos, at: Pos) -> bool {
    flat(member, at) < i64::from(KEEP_AWAY).pow(2)
}

/// A light for a patch: far from every member and from the session's other patches, never the
/// place it leaves; `None` after [`TRIES`] tries.
fn pick(
    candidates: &[Pos],
    members: &[Pos],
    others: &[Pos],
    old: Option<Pos>,
    random: &mut dyn FnMut(u64) -> u64,
) -> Option<Pos> {
    for _ in 0..TRIES {
        let at = candidates[usize::try_from(random(candidates.len() as u64)).unwrap_or(0)];
        if Some(at) == old
            || members.iter().any(|m| near(*m, at))
            || others
                .iter()
                .any(|o| flat(*o, at) < i64::from(SPACING).pow(2))
        {
            continue;
        }
        return Some(at);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of lights every 10 blocks over 600 x 600, all candidates.
    fn grid() -> Vec<Pos> {
        (0..60)
            .flat_map(|i| (0..60).map(move |j| (-300 + i * 10 + 5, 72, -300 + j * 10 + 5)))
            .collect()
    }

    fn rng(seed: u64) -> impl FnMut(u64) -> u64 {
        let mut s = seed;
        move |n| {
            s = s
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (s >> 33) % n.max(1)
        }
    }

    fn far_party() -> Vec<(u64, Vec<Pos>)> {
        vec![(1, vec![(0, 65, 0)])]
    }

    #[test]
    fn a_session_gets_its_patches_far_from_its_members_and_from_each_other() {
        let mut r = RedLight::default();
        let table = grid();
        let moves = r.tick(0, &far_party(), &table, &mut rng(7));
        assert_eq!(moves.len(), SPOTS);
        assert!(moves.iter().all(|m| m.off.is_none() && m.session == 1));
        let spots = r.spots(1);
        assert_eq!(spots.len(), SPOTS);
        for (i, a) in spots.iter().enumerate() {
            assert!(!near((0, 65, 0), a.center), "far from the member");
            assert!(a.until >= LIFE_TICKS.0 && a.until <= LIFE_TICKS.1);
            for b in &spots[i + 1..] {
                assert!(flat(a.center, b.center) >= i64::from(SPACING).pow(2));
            }
        }
    }

    #[test]
    fn nothing_between_looks_and_nothing_without_members() {
        let mut r = RedLight::default();
        let table = grid();
        assert!(r.tick(1, &far_party(), &table, &mut rng(1)).is_empty());
        assert!(r.tick(20, &[(1, vec![])], &table, &mut rng(1)).is_empty());
        assert!(r.tick(20, &far_party(), &[], &mut rng(1)).is_empty());
        assert!(r.spots(1).is_empty());
    }

    #[test]
    fn a_patch_moves_when_its_time_is_up_and_nobody_is_near() {
        let mut r = RedLight::default();
        let table = grid();
        let mut rand = rng(3);
        r.tick(0, &far_party(), &table, &mut rand);
        let first: Vec<Pos> = r.spots(1).iter().map(|s| s.center).collect();
        // Not yet.
        assert!(r.tick(20 * 100, &far_party(), &table, &mut rand).is_empty());
        // Past every end of life: all three move, each from where it was.
        let later = LIFE_TICKS.1 + 20;
        let moves = r.tick(later - later % EVERY, &far_party(), &table, &mut rand);
        assert_eq!(moves.len(), SPOTS);
        for m in &moves {
            assert!(first.contains(&m.off.unwrap()));
            assert_ne!(Some(m.on), m.off, "it goes somewhere else");
        }
        let now: Vec<Pos> = r.spots(1).iter().map(|s| s.center).collect();
        assert_ne!(first, now, "the places changed");
    }

    #[test]
    fn a_patch_a_member_stands_near_stays_put() {
        let mut r = RedLight::default();
        let table = grid();
        let mut rand = rng(5);
        r.tick(0, &far_party(), &table, &mut rand);
        let held = r.spots(1)[0].center;
        let near_it = vec![(1, vec![(held.0 + 10, 65, held.2)])];
        let later = LIFE_TICKS.1 + 20;
        r.tick(later - later % EVERY, &near_it, &table, &mut rand);
        assert!(
            r.spots(1).iter().any(|s| s.center == held),
            "his neighbour patch is not moved under his eyes"
        );
        for s in r.spots(1) {
            assert!(
                s.center == held || !near((held.0 + 10, 65, held.2), s.center),
                "and no patch appears in front of him"
            );
        }
    }

    #[test]
    fn sessions_have_their_own_patches() {
        let mut r = RedLight::default();
        let table = grid();
        let mut rand = rng(11);
        let parties = vec![(1, vec![(0, 65, 0)]), (2, vec![(100, 65, 100)])];
        r.tick(0, &parties, &table, &mut rand);
        assert_eq!(r.spots(1).len(), SPOTS);
        assert_eq!(r.spots(2).len(), SPOTS);
        assert_ne!(r.spots(1), r.spots(2));
        r.retain(|s| s == 2);
        assert!(r.spots(1).is_empty() && r.spots(2).len() == SPOTS);
    }

    #[test]
    fn the_middle_is_the_centres_block_and_two_round_it() {
        let c = (10, 72, 20);
        assert!(in_middle(c, 10, FLOOR_Y + 1, 20));
        assert!(in_middle(c, 12, FLOOR_Y + 3, 18));
        assert!(!in_middle(c, 13, FLOOR_Y + 1, 20));
        assert!(!in_middle(c, 10, FLOOR_Y, 20), "under the floor");
        assert!(!in_middle(c, 10, FLOOR_Y + 4, 20), "above a head");
        let mut r = RedLight::default();
        r.put(7, c, 1);
        let pos = (11.5, f64::from(FLOOR_Y + 1), 21.5);
        assert_eq!(r.filter_step(7, pos), FilterStep::FULL);
        assert_eq!(
            r.filter_step(8, pos),
            FilterStep::CLEAR,
            "another session's"
        );
        assert!(r.near_any_middle(13, 20));
        assert!(!r.near_any_middle(14, 20));
    }

    #[test]
    fn the_lights_of_a_patch_are_those_within_its_radius() {
        let c = (0, 72, 0);
        assert!(in_patch(c, (PATCH_RADIUS, 72, 0)));
        assert!(!in_patch(c, (PATCH_RADIUS + 1, 72, 0)));
        let mut r = RedLight::default();
        r.put(1, c, 1);
        assert!(r.is_red(1, (5, 72, 5)));
        assert!(!r.is_red(1, (30, 72, 30)));
        assert!(!r.is_red(2, (5, 72, 5)));
    }

    #[test]
    fn the_filter_grows_in_steps_from_the_patch_edge_to_its_middle() {
        let mut patches = RedLight::default();
        patches.put(7, (0, 72, 0), 1);
        let y = f64::from(FLOOR_Y + 1);
        let steps = [22.0, 17.0, 14.0, 11.0, 7.5, 4.0, 2.4]
            .map(|distance| patches.filter_step(7, (0.5 + distance, y, 0.5)));
        assert_eq!(steps[0], FilterStep::CLEAR);
        assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(steps[6], FilterStep::FULL);
        let diagonal = patches.filter_step(7, (3.1, y, 3.1));
        assert!(diagonal > steps[4] && diagonal < FilterStep::FULL);
        assert_eq!(patches.filter_step(7, (2.9, y, 2.9)), FilterStep::FULL);
        assert_eq!(
            patches.filter_step(7, (0.5, y - 1.0, 0.5)),
            FilterStep::CLEAR
        );
    }

    #[test]
    fn candidates_leave_out_rooms_the_landing_and_closed_floors() {
        let lights = vec![
            (ARRIVAL.0 + 5, 72, ARRIVAL.1 + 5),
            (-150, 72, 150),
            (-300, 72, -300),
        ];
        // Everything open: only the landing's neighbour goes, and a light inside a room.
        let open = |_: i32, _: i32| true;
        let got = candidates(&lights, &open);
        assert!(!got.contains(&lights[0]), "the landing");
        assert!(got.contains(&lights[2]));
        // A closed column under a light takes it out.
        let closed = |x: i32, _: i32| x != -299;
        assert!(!candidates(&lights, &closed).contains(&lights[2]));
        // A light inside a hall (the first room) is a room's.
        let hall = crate::places::ROOMS[0].bounds;
        let inside = (hall[0] + 10, 72, hall[1] + 10);
        assert!(!candidates(&[inside], &open).contains(&inside));
    }
}

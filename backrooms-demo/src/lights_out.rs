//! Lights out in Level 0 (pure): per party, a short flicker, then 20 s of dark, every 2 to 3
//! minutes. The world never changes: each member's client is told that the ceiling lights are
//! unlit lamps, through the fake-block layer ([`crate::fake_blocks`]), which sends a member only
//! the lights in the chunks his client holds, nearest first.
//!
//! - **The flicker:** the [`FLICKER_LIGHTS`] lights nearest to each member go off for
//!   [`FLICKER_TICKS`] ticks and come back once.
//! - **The dark:** [`DARK_AFTER`] ticks after the flicker began every light goes out, for
//!   [`DARK_TICKS`] ticks.
//! - **The return:** one lit wave, no closing stutter.
//!
//! [`LightsOut::tick`] feeds the Creator Kit's gated cycle with the members in Level 0 and hands
//! its [`Step`]s out. The caller makes the fake blocks, the action-bar lines and the sounds.

use std::collections::{BTreeMap, BTreeSet};

use creator_kit::cycle::{Cycle, GatedCycle, Phase, Step as KitStep};

use crate::build::Template;
use crate::data::Id;
use crate::fake_blocks::Pos;
use crate::geom::Level;
use crate::palette::OCHRE_FROGLIGHT;

/// The ceiling's height in Level 0, where the lights hang.
pub const LIGHT_Y: i32 = 72;
/// The first blackout comes this long after the session's first member arrived in Level 0, at
/// the least and at the most; the next ones as long after the previous one began.
pub const INTERVAL_TICKS: (u64, u64) = (20 * 120, 20 * 180);
/// No blackout begins within this time after any member arrived in Level 0.
pub const QUIET_AFTER_ARRIVAL_TICKS: u64 = 20 * 30;
/// The flicker: this many lights nearest to each member, off for this long.
pub const FLICKER_LIGHTS: usize = 9;
pub const FLICKER_TICKS: u64 = 4;
/// The dark wave starts this long after the flicker began, and lasts this long until the lit
/// wave starts.
pub const DARK_AFTER: u64 = 12;
pub const DARK_TICKS: u64 = 20 * 20;

/// Every light of Level 0: the ochre froglights of the core's ceiling, in X then Z order, then the
/// outskirts' (`build::outskirts::lights`).
#[must_use]
pub fn lights(template: &Template) -> Vec<Pos> {
    let grid = template.level(Level::L0);
    let mut out = Vec::new();
    for lx in 0..grid.width {
        for lz in 0..grid.length {
            if grid.get(lx, LIGHT_Y, lz) == OCHRE_FROGLIGHT {
                out.push((grid.origin_x + lx, LIGHT_Y, grid.origin_z + lz));
            }
        }
    }
    out.extend(crate::build::outskirts::lights());
    out
}

fn distance2(a: Pos, b: Pos) -> i64 {
    let d = |x: i32, y: i32| i64::from(x - y).pow(2);
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

/// The `n` lights nearest to `at` (ties in table order).
#[must_use]
pub fn nearest(lights: &[Pos], at: Pos, n: usize) -> Vec<Pos> {
    let mut sorted: Vec<Pos> = lights.to_vec();
    sorted.sort_by_key(|p| distance2(*p, at));
    sorted.truncate(n);
    sorted
}

/// A session's members in Level 0 this tick, and whether a blackout may not begin now (a
/// stalker hunt of a member; a rebuild of Level 0).
#[derive(Debug, Clone)]
pub struct Party {
    pub session: u64,
    /// The living members in Level 0 and where they stand.
    pub members: Vec<(Id, Pos)>,
    pub blocked: bool,
}

/// What the caller does for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// These lights go off; the warning line; the bulb sound at each member's nearest light.
    FlickerOff { session: u64, lights: Vec<Pos> },
    /// The flicker's lights come back.
    FlickerOn { session: u64, lights: Vec<Pos> },
    /// Every light goes out; the dark line and the lamp's click.
    Dark { session: u64 },
    /// Every light comes back; the return line and the lamp's click.
    Lit { session: u64 },
}

/// A lamp's own click, the only sound of the lights going and coming (no beacon's sound
/// while the lights go and come).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Off,
    On,
}

/// The click a member hears at a step, with its pitch, at the light nearest to him: the flicker's
/// lights going off, every light going out (a little lower, the whole floor's power), every light
/// coming back. The flicker's lights come back without one.
#[must_use]
pub const fn click(step: &Step) -> Option<(Click, f32)> {
    match step {
        Step::FlickerOff { .. } => Some((Click::Off, 1.0)),
        Step::FlickerOn { .. } => None,
        Step::Dark { .. } => Some((Click::Off, 0.8)),
        Step::Lit { .. } => Some((Click::On, 1.0)),
    }
}

/// The kit's gated cycle with Backrooms' blackout timing: the flicker is its warning (the lights
/// nearest each member), the dark its event.
const CYCLE: Cycle = Cycle {
    warn_for: FLICKER_TICKS,
    start_after: DARK_AFTER,
    run_for: DARK_TICKS,
    between: INTERVAL_TICKS,
    quiet_after_arrival: QUIET_AFTER_ARRIVAL_TICKS,
};

/// Every session's lights-out schedule: the Creator Kit's [`GatedCycle`], fed each tick with the
/// sessions' members in Level 0 and whether a blackout is held back. Only changes reach the cycle;
/// it wakes at its own deadlines.
#[derive(Debug)]
pub struct LightsOut {
    cycle: GatedCycle<u64, Id, Vec<Pos>>,
    /// The members each session had in Level 0 on the last tick (sorted), and whether it was
    /// blocked: what the cycle was last told.
    told: BTreeMap<u64, (Vec<Id>, bool)>,
}

impl Default for LightsOut {
    fn default() -> Self {
        Self {
            cycle: GatedCycle::new(CYCLE),
            told: BTreeMap::new(),
        }
    }
}

fn step_of(step: KitStep<u64, Vec<Pos>>) -> Step {
    match step {
        KitStep::Warning { group, payload } => Step::FlickerOff {
            session: group,
            lights: payload,
        },
        KitStep::WarningOver { group, payload } => Step::FlickerOn {
            session: group,
            lights: payload,
        },
        KitStep::Started { group } => Step::Dark { session: group },
        KitStep::Ended { group } => Step::Lit { session: group },
    }
}

impl LightsOut {
    /// Whether the session's lights are out now (dark, or the flicker before it).
    #[must_use]
    pub fn is_dark(&self, session: u64) -> bool {
        self.cycle.phase(&session) == Some(Phase::Running)
    }

    /// Whether a blackout of the session is running (the flicker or the dark).
    #[must_use]
    pub fn running(&self, session: u64) -> bool {
        self.cycle
            .phase(&session)
            .is_some_and(|p| p != Phase::Waiting)
    }

    /// An operator's test: the session's next blackout begins on its next tick in Level 0,
    /// whatever the schedule and the quiet time say.
    pub fn begin_now(&mut self, session: u64, now: u64) {
        self.told.entry(session).or_default();
        self.cycle.begin_now(&session, now);
    }

    /// One tick for every session with a member in Level 0 (`parties`); a session not named
    /// has nobody there. `draw(n)` is a random number below `n`. The cycle hears only what
    /// changed (in the old order: the sessions that emptied, then the others by session), then
    /// hands over what is due.
    pub fn tick(
        &mut self,
        now: u64,
        parties: &[Party],
        lights: &[Pos],
        draw: &mut dyn FnMut(u64) -> u64,
    ) -> Vec<Step> {
        let mut out = Vec::new();
        let named: BTreeSet<u64> = parties.iter().map(|p| p.session).collect();
        let gone: Vec<u64> = self
            .told
            .iter()
            .filter(|(s, (members, _))| !members.is_empty() && !named.contains(s))
            .map(|(s, _)| *s)
            .collect();
        for session in gone {
            if let Some(told) = self.told.get_mut(&session) {
                told.0.clear();
            }
            out.extend(
                self.cycle
                    .presence(&session, &[], now, &mut |n| draw(n))
                    .map(step_of),
            );
        }
        for party in parties {
            let mut ids: Vec<Id> = party.members.iter().map(|m| m.0).collect();
            ids.sort_unstable();
            ids.dedup();
            let told = self.told.entry(party.session).or_default();
            if told.1 != party.blocked {
                told.1 = party.blocked;
                self.cycle.set_blocked(&party.session, party.blocked);
            }
            let told = self.told.entry(party.session).or_default();
            if told.0 != ids {
                told.0.clone_from(&ids);
                out.extend(
                    self.cycle
                        .presence(&party.session, &ids, now, &mut |n| draw(n))
                        .map(step_of),
                );
            }
        }
        if self.cycle.next_wake().is_some_and(|t| t <= now) {
            let pick = |session: &u64, _: &[Id]| {
                let mut set: Vec<Pos> = parties
                    .iter()
                    .filter(|p| p.session == *session)
                    .flat_map(|p| p.members.iter())
                    .flat_map(|m| nearest(lights, m.1, FLICKER_LIGHTS))
                    .collect();
                set.sort_unstable();
                set.dedup();
                set
            };
            out.extend(
                self.cycle
                    .due(now, pick, &mut |n| draw(n))
                    .into_iter()
                    .map(step_of),
            );
        }
        out
    }

    /// Sessions that ended are forgotten (nobody of them was in Level 0 any more, so nothing of
    /// theirs is still dark).
    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        let ended: Vec<u64> = self.told.keys().copied().filter(|s| !keep(*s)).collect();
        for session in ended {
            self.told.remove(&session);
            let left = self.cycle.leave_group(&session, 0);
            debug_assert!(left.is_none(), "an ended session was still dark");
        }
    }
}

#[cfg(test)]
#[path = "lights_out_reference.rs"]
mod reference;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::fake_blocks::Held;

    fn table() -> Vec<Pos> {
        lights(&Template::build())
    }

    /// The light table: 18 x 18 lights where local X and Z end in 5, at Y 72, all in the chunk
    /// section Y 64..79.
    #[test]
    fn level_0_has_324_lights_on_a_10_block_grid() {
        let t = table();
        let outskirts = crate::build::outskirts::lights();
        assert!(
            outskirts.len() > 3 * 324,
            "{} in the outskirts",
            outskirts.len()
        );
        assert_eq!(
            t.len(),
            324 + outskirts.len(),
            "the core's 324 and the outskirts'"
        );
        assert!(outskirts.iter().all(|p| t.contains(p)));
        assert!(
            t.iter()
                .all(|p| p.0.rem_euclid(10) == 5 && p.2.rem_euclid(10) == 5 && p.1 == LIGHT_Y)
        );
        assert!(t.iter().all(|p| (64..80).contains(&p.1)));
    }

    /// The lights a client holds, and how they fall into chunk sections (4, 2 or 1 per section),
    /// for the four cases.
    #[test]
    fn the_held_lights_match_the_four_cases() {
        let t = table();
        let case = |at: Pos, distance: i32| {
            let held = Held::around(at, distance);
            let mut sections: BTreeMap<(i32, i32), usize> = BTreeMap::new();
            for p in t.iter().filter(|p| held.contains(**p)) {
                *sections.entry((p.0 >> 4, p.2 >> 4)).or_default() += 1;
            }
            let n: usize = sections.values().sum();
            let count = |k: usize| sections.values().filter(|v| **v == k).count();
            (n, count(4), count(2), count(1))
        };
        let middle = (88, 65, 88);
        let corner = (8, 65, 8);
        assert_eq!(case(middle, 4), (196, 25, 40, 16), "the middle, 4");
        // The core's corner, and the core's middle at 6, hold the outskirts' lights around too.
        assert_eq!(case(corner, 4), (180, 21, 36, 18), "a corner, 4");
        // The Blackout Zone west of the core has none.
        assert_eq!(case(corner, 6), (400, 50, 74, 31), "a corner, 6");
        assert_eq!(
            case(middle, 6),
            (410, 57, 69, 23),
            "the middle, 6: the whole core and the outskirts' near rows"
        );
    }

    fn party(session: u64, members: &[(Id, Pos)]) -> Party {
        Party {
            session,
            members: members.to_vec(),
            blocked: false,
        }
    }

    /// Runs `ticks` ticks with the same parties; the steps with their tick.
    fn run(
        l: &mut LightsOut,
        from: u64,
        ticks: u64,
        parties: &[Party],
        draw: u64,
    ) -> Vec<(u64, Step)> {
        let t = table();
        let mut out = Vec::new();
        for now in from..from + ticks {
            for step in l.tick(now, parties, &t, &mut |n| draw.min(n - 1)) {
                out.push((now, step));
            }
        }
        out
    }

    /// The first blackout 2 to 3 minutes after the first member arrived; the flicker, 4 ticks
    /// later its lights back, 12 ticks after it began the dark, 20 s later the light; the next
    /// blackout 2 to 3 minutes after this one began.
    #[test]
    fn the_schedule_runs_flicker_dark_and_light() {
        let mut l = LightsOut::default();
        let p = [party(7, &[(1, (88, 65, 88))])];
        let steps = run(&mut l, 1_000, 20_000, &p, 0);
        let kinds: Vec<(u64, &str)> = steps
            .iter()
            .map(|(t, s)| {
                (
                    *t,
                    match s {
                        Step::FlickerOff { .. } => "off",
                        Step::FlickerOn { .. } => "on",
                        Step::Dark { .. } => "dark",
                        Step::Lit { .. } => "lit",
                    },
                )
            })
            .collect();
        let b = 1_000 + INTERVAL_TICKS.0;
        assert_eq!(
            &kinds[..4],
            &[
                (b, "off"),
                (b + FLICKER_TICKS, "on"),
                (b + DARK_AFTER, "dark"),
                (b + DARK_AFTER + DARK_TICKS, "lit")
            ]
        );
        assert_eq!(kinds[4], (b + INTERVAL_TICKS.0, "off"), "start to start");
        if let Step::FlickerOff { lights, .. } = &steps[0].1 {
            assert_eq!(lights.len(), FLICKER_LIGHTS);
        }
        // The longest draw: 3 minutes.
        let mut l = LightsOut::default();
        let steps = run(&mut l, 0, 4_000, &p, u64::MAX);
        assert_eq!(steps[0].0, INTERVAL_TICKS.1);
    }

    /// No blackout during a hunt or a rebuild, nor within 30 s after any member arrived; the
    /// countdown waits while nobody is in Level 0.
    #[test]
    fn never_during_the_quiet_rules_and_paused_without_members() {
        let b = INTERVAL_TICKS.0;
        // Blocked at the due tick: it begins as soon as it is allowed.
        let mut l = LightsOut::default();
        let mut p = party(7, &[(1, (88, 65, 88))]);
        assert!(run(&mut l, 0, b, std::slice::from_ref(&p), 0).is_empty());
        p.blocked = true;
        assert!(run(&mut l, b, 100, std::slice::from_ref(&p), 0).is_empty());
        p.blocked = false;
        assert_eq!(
            run(&mut l, b + 100, 1, std::slice::from_ref(&p), 0).len(),
            1
        );
        // A second member arrives 10 s before it is due: 30 s of quiet from his arrival.
        let mut l = LightsOut::default();
        let one = party(7, &[(1, (88, 65, 88))]);
        let two = party(7, &[(1, (88, 65, 88)), (2, (90, 65, 90))]);
        run(&mut l, 0, b - 200, std::slice::from_ref(&one), 0);
        let steps = run(&mut l, b - 200, 2_000, std::slice::from_ref(&two), 0);
        assert_eq!(steps[0].0, b - 200 + QUIET_AFTER_ARRIVAL_TICKS);
        // Nobody in Level 0 for 500 ticks: the blackout comes 500 ticks later.
        let mut l = LightsOut::default();
        run(&mut l, 0, 100, std::slice::from_ref(&one), 0);
        run(&mut l, 100, 500, &[], 0);
        let steps = run(&mut l, 600, 3_000, std::slice::from_ref(&one), 0);
        // His return is an arrival too: the later of the two.
        assert_eq!(steps[0].0, (b + 500).max(600 + QUIET_AFTER_ARRIVAL_TICKS));
    }

    /// Each session has its own schedule; a session whose members all leave Level 0 during the
    /// dark gets its lights back at once.
    #[test]
    fn sessions_are_separate_and_leaving_ends_the_dark() {
        let mut l = LightsOut::default();
        let a = party(1, &[(1, (88, 65, 88))]);
        let b = party(2, &[(2, (20, 65, 20))]);
        run(&mut l, 0, 100, std::slice::from_ref(&a), 0);
        let both = [a.clone(), b];
        let steps = run(&mut l, 100, INTERVAL_TICKS.0 + 5, &both, 0);
        let dark: Vec<u64> = steps
            .iter()
            .filter_map(|(_, s)| match s {
                Step::Dark { session } => Some(*session),
                _ => None,
            })
            .collect();
        assert_eq!(dark, vec![1], "only the first session is due");
        assert!(l.is_dark(1) && !l.is_dark(2));
        let steps = run(&mut l, INTERVAL_TICKS.0 + 105, 1, &[], 0);
        assert!(steps.contains(&(INTERVAL_TICKS.0 + 105, Step::Lit { session: 1 })));
        assert!(!l.is_dark(1));
    }

    /// The flicker takes the nine lights nearest to each member, once each.
    #[test]
    fn the_flicker_takes_the_nearest_lights_of_each_member() {
        let t = table();
        let near = nearest(&t, (85, 65, 85), FLICKER_LIGHTS);
        assert_eq!(near.len(), 9);
        assert!(near.contains(&(85, 72, 85)));
        assert!(
            near.iter()
                .all(|p| (p.0 - 85).abs() <= 10 && (p.2 - 85).abs() <= 10)
        );
        let mut l = LightsOut::default();
        l.begin_now(3, 0);
        let p = [party(3, &[(1, (85, 65, 85)), (2, (86, 65, 85))])];
        let steps = run(&mut l, 0, 1, &p, 0);
        match &steps[0].1 {
            Step::FlickerOff { lights, .. } => assert_eq!(lights.len(), 9, "shared"),
            s => panic!("{s:?}"),
        }
    }

    /// The operator's test starts a blackout at once, even within the quiet time.
    /// The lights going and coming are heard as a lamp's click at the nearest light,
    /// and the game plays no beacon's sound for them.
    #[test]
    fn the_lights_click_and_no_beacon_sounds() {
        let lights = vec![(85, 72, 85)];
        let off = Step::FlickerOff {
            session: 1,
            lights: lights.clone(),
        };
        let on = Step::FlickerOn { session: 1, lights };
        assert_eq!(click(&off), Some((Click::Off, 1.0)));
        assert_eq!(click(&on), None);
        assert_eq!(click(&Step::Dark { session: 1 }), Some((Click::Off, 0.8)));
        assert_eq!(click(&Step::Lit { session: 1 }), Some((Click::On, 1.0)));
        let flow = include_str!("game/flow.rs");
        let apply = &flow[flow.find("fn apply_lights(").unwrap()..];
        let apply = &apply[..apply.find("\n}\n").unwrap()];
        assert!(apply.contains("crate::lights_out::click(step)"));
        assert!(apply.contains("host::sound_at_pos("), "heard where the light hangs");
        assert!(!apply.contains("Beacon"), "no beacon's sound");
        for beacon in ["BlockBeaconActivate", "BlockBeaconDeactivate"] {
            assert!(!flow.contains(beacon), "{beacon}");
        }
    }

    #[test]
    fn begin_now_skips_the_wait() {
        let mut l = LightsOut::default();
        let p = [party(5, &[(1, (88, 65, 88))])];
        run(&mut l, 0, 10, &p, 0);
        l.begin_now(5, 10);
        let steps = run(&mut l, 10, 1, &p, 0);
        assert!(matches!(steps[0].1, Step::FlickerOff { .. }));
        assert!(l.running(5));
    }

    /// The kit-driven schedule gives the same steps, in the same order, on the same ticks,
    /// and draws the game's random numbers the same (its xorshift state after every tick), as the
    /// state machine of 0.1.2: four sessions of up to three members coming and going in Level 0,
    /// hunts and rebuilds, operator starts and ended sessions, 8 seeds of 60,000 ticks each.
    #[test]
    fn it_runs_tick_for_tick_as_before() {
        use super::reference::OldLightsOut;
        let t = table();
        let spots: [Pos; 6] = [
            (88, 65, 88),
            (20, 65, 20),
            (150, 65, 40),
            (60, 65, 130),
            (5, 65, 170),
            (175, 65, 175),
        ];
        let mut steps_seen = 0;
        for seed in 1..=8u64 {
            let mut events = creator_kit::Rng::new(seed);
            // The game's own draw (Game::random), one stream per side, from the same seed.
            let xorshift = |state: &mut u64, n: u64| {
                let mut x = *state;
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                *state = x;
                x % n.max(1)
            };
            let (mut rng_old, mut rng_new) = (seed * 0x9E37_79B9 + 1, seed * 0x9E37_79B9 + 1);
            let mut old = OldLightsOut::default();
            let mut new = LightsOut::default();
            // Per session: which of three members are there, where, and whether blocked.
            let mut there = [0u8; 4];
            let mut at = [[0usize; 3]; 4];
            let mut blocked = [false; 4];
            for now in 0..60_000u64 {
                if events.between(0, 249) == 0 {
                    let s = events.between(0, 3) as usize;
                    there[s] = events.between(0, 7) as u8;
                    for m in &mut at[s] {
                        *m = events.between(0, 5) as usize;
                    }
                }
                if events.between(0, 999) == 0 {
                    let s = events.between(0, 3) as usize;
                    blocked[s] = !blocked[s];
                }
                if events.between(0, 3_999) == 0 {
                    let s = events.between(0, 3);
                    old.begin_now(s, now);
                    new.begin_now(s, now);
                }
                let parties: Vec<Party> = (0..4)
                    .filter(|s| there[*s] != 0)
                    .map(|s| Party {
                        session: s as u64,
                        members: (0..3)
                            .filter(|m| there[s] & (1 << m) != 0)
                            .map(|m| ((s * 3 + m + 1) as Id, spots[at[s][m]]))
                            .collect(),
                        blocked: blocked[s],
                    })
                    .collect();
                let a = old.tick(now, &parties, &t, &mut |n| xorshift(&mut rng_old, n));
                let b = new.tick(now, &parties, &t, &mut |n| xorshift(&mut rng_new, n));
                assert_eq!(b, a, "seed {seed}, tick {now}");
                assert_eq!(rng_new, rng_old, "seed {seed}, tick {now}: the draws");
                for s in 0..4 {
                    assert_eq!(new.running(s), old.running(s), "seed {seed}, tick {now}");
                    assert_eq!(new.is_dark(s), old.is_dark(s), "seed {seed}, tick {now}");
                }
                if now.is_multiple_of(200) {
                    let keep = |s: u64| s != 3 || there[3] != 0;
                    old.retain(keep);
                    new.retain(keep);
                }
                steps_seen += a.len();
            }
        }
        assert!(steps_seen > 500, "only {steps_seen} steps");
    }
}

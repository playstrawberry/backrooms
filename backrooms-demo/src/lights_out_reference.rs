//! The lights-out state machine of `backrooms-demo` 0.1.2, kept only as the reference the
//! kit-driven [`super::LightsOut`] is compared with, tick for tick.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    DARK_AFTER, DARK_TICKS, FLICKER_LIGHTS, FLICKER_TICKS, INTERVAL_TICKS, Party,
    QUIET_AFTER_ARRIVAL_TICKS, Step, nearest,
};
use crate::data::Id;
use crate::fake_blocks::Pos;

fn interval(draw: &mut dyn FnMut(u64) -> u64) -> u64 {
    INTERVAL_TICKS.0 + draw(INTERVAL_TICKS.1 - INTERVAL_TICKS.0 + 1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// Lit; the next blackout begins at `next` (moved on while nobody is in Level 0).
    Lit { next: u64 },
    Flicker {
        began: u64,
        lights: Vec<Pos>,
        back: bool,
    },
    /// Dark since `began` (the dark wave); the blackout began `DARK_AFTER` before.
    Dark { began: u64 },
}

#[derive(Debug)]
struct Session {
    phase: Phase,
    present: BTreeSet<Id>,
    quiet_until: u64,
    /// An operator asked for the next blackout now: the quiet time does not hold it back.
    forced: bool,
}

/// Every session's lights-out schedule.
#[derive(Debug, Default)]
pub struct OldLightsOut {
    sessions: BTreeMap<u64, Session>,
}

impl OldLightsOut {
    /// Whether the session's lights are out now (dark, or the flicker before it).
    #[must_use]
    pub fn is_dark(&self, session: u64) -> bool {
        self.sessions
            .get(&session)
            .is_some_and(|s| matches!(s.phase, Phase::Dark { .. }))
    }

    /// Whether a blackout of the session is running (the flicker or the dark).
    #[must_use]
    pub fn running(&self, session: u64) -> bool {
        self.sessions
            .get(&session)
            .is_some_and(|s| !matches!(s.phase, Phase::Lit { .. }))
    }

    /// An operator's test: the session's next blackout begins on its next tick in Level 0,
    /// whatever the schedule and the quiet time say.
    pub fn begin_now(&mut self, session: u64, now: u64) {
        let s = self.sessions.entry(session).or_insert_with(|| Session {
            phase: Phase::Lit { next: now },
            present: BTreeSet::new(),
            quiet_until: 0,
            forced: true,
        });
        if let Phase::Lit { next } = &mut s.phase {
            *next = now;
            s.forced = true;
        }
    }

    /// One tick for every session with a member in Level 0 (`parties`); a session not named
    /// has nobody there. `draw(n)` is a random number below `n`.
    pub fn tick(
        &mut self,
        now: u64,
        parties: &[Party],
        lights: &[Pos],
        draw: &mut dyn FnMut(u64) -> u64,
    ) -> Vec<Step> {
        let mut out = Vec::new();
        let named: BTreeSet<u64> = parties.iter().map(|p| p.session).collect();
        // Nobody of a session in Level 0: a running blackout ends at once, and the countdown
        // waits.
        for (&session, s) in &mut self.sessions {
            if named.contains(&session) {
                continue;
            }
            s.present.clear();
            match std::mem::replace(&mut s.phase, Phase::Lit { next: now }) {
                Phase::Lit { next } => s.phase = Phase::Lit { next: next + 1 },
                Phase::Flicker { lights, back, .. } => {
                    if !back {
                        out.push(Step::FlickerOn { session, lights });
                    }
                    s.phase = Phase::Lit {
                        next: now + interval(draw),
                    };
                }
                Phase::Dark { .. } => {
                    out.push(Step::Lit { session });
                    s.phase = Phase::Lit {
                        next: now + interval(draw),
                    };
                }
            }
        }
        for party in parties {
            let session = party.session;
            // The first member arrived: the first blackout is a full interval away.
            let s = self.sessions.entry(session).or_insert_with(|| Session {
                phase: Phase::Lit {
                    next: now + interval(draw),
                },
                present: BTreeSet::new(),
                quiet_until: 0,
                forced: false,
            });
            let here: BTreeSet<Id> = party.members.iter().map(|m| m.0).collect();
            if here.iter().any(|id| !s.present.contains(id)) {
                s.quiet_until = s.quiet_until.max(now + QUIET_AFTER_ARRIVAL_TICKS);
            }
            s.present = here;
            match &mut s.phase {
                Phase::Lit { next } => {
                    if now >= *next && (s.forced || now >= s.quiet_until) && !party.blocked {
                        s.forced = false;
                        let mut set: Vec<Pos> = party
                            .members
                            .iter()
                            .flat_map(|m| nearest(lights, m.1, FLICKER_LIGHTS))
                            .collect();
                        set.sort_unstable();
                        set.dedup();
                        out.push(Step::FlickerOff {
                            session,
                            lights: set.clone(),
                        });
                        s.phase = Phase::Flicker {
                            began: now,
                            lights: set,
                            back: false,
                        };
                    }
                }
                Phase::Flicker {
                    began,
                    lights,
                    back,
                } => {
                    if !*back && now >= *began + FLICKER_TICKS {
                        *back = true;
                        out.push(Step::FlickerOn {
                            session,
                            lights: lights.clone(),
                        });
                    }
                    if now >= *began + DARK_AFTER {
                        out.push(Step::Dark { session });
                        s.phase = Phase::Dark { began: now };
                    }
                }
                Phase::Dark { began } => {
                    if now >= *began + DARK_TICKS {
                        out.push(Step::Lit { session });
                        let start = began.saturating_sub(DARK_AFTER);
                        s.phase = Phase::Lit {
                            next: start + interval(draw),
                        };
                    }
                }
            }
        }
        out
    }

    /// Sessions that ended are forgotten.
    pub fn retain(&mut self, keep: impl Fn(u64) -> bool) {
        self.sessions.retain(|s, _| keep(*s));
    }
}

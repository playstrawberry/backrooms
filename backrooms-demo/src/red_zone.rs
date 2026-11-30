//! Level 0's red screen tint and its visibility lock (pure), one state per player.
//!
//! The depth into a red patch asks for a strength; the tint walks there one step at a time, so it
//! never jumps. Walking back before the middle fades it a step every half-second. Reaching the
//! middle locks it at full strength and hides the player from everyone else, both ways. Death,
//! leaving Level 0 or quitting clears it. A [`FilterChange`] exists only when a step changes: it is
//! the one call the game makes to that player's screen.

use std::collections::BTreeMap;

use crate::data::Id;

/// The tint's colour, `0xRRGGBB`: the platform's red.
pub const TINT: u32 = 0xFF_0000;
/// Whether a red player's sight lasts through his death (no, a death ends it).
pub const KEEP_THROUGH_DEATH: bool = false;
/// Whether a red player and the others see each other (no, both ways).
pub const SEES_OTHERS: bool = false;
/// Ticks between steps while fading towards a weaker tint.
const FADE_STEP_TICKS: u64 = 10;
/// One step of the tint is a tenth of its strength: a Java client draws the strength in tenths.
const STEPS_PER_UNIT: f32 = 10.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FilterStep(u8);

impl FilterStep {
    pub const CLEAR: Self = Self(0);
    /// The locked tint. A strength of 1 would be the colour alone, with nothing seen behind it:
    /// this one is deep red and still lets the player walk by what he sees.
    pub const FULL: Self = Self(6);

    /// The strength this step asks of the screen tint, 0 to 1.
    #[must_use]
    pub fn strength(self) -> f32 {
        f32::from(self.0) / STEPS_PER_UNIT
    }

    /// The fraction of the walk from the patch's edge to its middle. The middle itself is
    /// checked separately, so only reaching it can select full strength.
    pub fn before_middle(depth: f64) -> Self {
        Self(((depth * f64::from(Self::FULL.0)) as u8).min(Self::FULL.0 - 1))
    }
}

/// The next filter strength for one recipient. Stable strength produces no change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterChange {
    pub player: Id,
    pub previous: FilterStep,
    pub step: FilterStep,
}

#[derive(Debug, Default, Clone)]
struct Filter {
    step: FilterStep,
    fade_at: Option<u64>,
}

/// The players with a tint in progress or locked at full strength.
#[derive(Debug, Default, Clone)]
pub struct Red {
    players: BTreeMap<Id, Filter>,
}

/// Where a red player stands now, for [`Red::check`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub online: bool,
    pub in_level0: bool,
    /// Dead, on his death bar, or on his way back to Level 0 by a respawn.
    pub dead: bool,
}

impl Red {
    /// Apply a player's current depth, or advance a fade when he is standing still.
    pub fn update(&mut self, id: Id, target: FilterStep, tick: u64) -> Option<FilterChange> {
        let filter = if target == FilterStep::CLEAR {
            self.players.get_mut(&id)?
        } else {
            self.players.entry(id).or_default()
        };
        let previous = filter.step;
        if previous == FilterStep::FULL {
            return None;
        }

        let step = if target >= previous {
            filter.fade_at = None;
            // One step per change, also for a player who is put deep into a patch at once.
            FilterStep(target.0.min(previous.0 + 1))
        } else {
            let fade_at = filter
                .fade_at
                .get_or_insert_with(|| tick.saturating_add(FADE_STEP_TICKS));
            if tick < *fade_at {
                return None;
            }
            *fade_at = tick.saturating_add(FADE_STEP_TICKS);
            FilterStep(previous.0 - 1)
        };
        if step == previous {
            return None;
        }
        filter.step = step;
        if step == FilterStep::CLEAR {
            self.players.remove(&id);
        }
        Some(FilterChange {
            player: id,
            previous,
            step,
        })
    }

    #[must_use]
    pub fn is_red(&self, id: Id) -> bool {
        self.players
            .get(&id)
            .is_some_and(|filter| filter.step == FilterStep::FULL)
    }

    /// A player who has walked to a middle, for a test.
    #[cfg(test)]
    pub fn lock(&mut self, id: Id) {
        while !self.is_red(id) {
            self.update(id, FilterStep::FULL, 0);
        }
    }

    /// Players with a filter in progress or locked, in id order.
    pub fn players(&self) -> impl Iterator<Item = Id> + '_ {
        self.players.keys().copied()
    }

    /// A death or departure clears any tint, including a partial tint that was fading.
    pub fn check(&mut self, id: Id, now: Now) -> Option<FilterChange> {
        if now.online && now.in_level0 && (!now.dead || KEEP_THROUGH_DEATH) {
            return None;
        }
        self.end(id)
    }

    /// Clear the player's tint without fading, for death or departure.
    pub fn end(&mut self, id: Id) -> Option<FilterChange> {
        self.players.remove(&id).map(|filter| FilterChange {
            player: id,
            previous: filter.step,
            step: FilterStep::CLEAR,
        })
    }

    /// Whether `viewer` may see the player `target` as far as the red zones go: never while
    /// either of them is red (both ways).
    #[must_use]
    pub fn sees(&self, viewer: Id, target: Id) -> bool {
        viewer == target || SEES_OTHERS || !(self.is_red(viewer) || self.is_red(target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Now = Now {
        online: true,
        in_level0: true,
        dead: false,
    };

    /// The tint climbs one step per change, also when the depth jumps, and says nothing while
    /// the step stays; only the player whose step changed is named.
    #[test]
    fn the_tint_climbs_one_step_at_a_time_and_only_a_change_is_told() {
        let mut red = Red::default();
        assert!(red.update(2, FilterStep::CLEAR, 0).is_none());
        let mut strengths = Vec::new();
        for tick in 0..20 {
            if let Some(change) = red.update(1, FilterStep::FULL, tick) {
                assert_eq!(change.player, 1);
                assert_eq!(change.step.0, change.previous.0 + 1, "no jump");
                strengths.push(change.step.strength());
            }
        }
        assert_eq!(strengths, [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        assert!(red.players().eq([1]), "nobody else has a tint");

        let two = FilterStep(2);
        assert_eq!(red.update(3, two, 0).map(|c| c.step), Some(FilterStep(1)));
        assert_eq!(red.update(3, two, 1).map(|c| c.step), Some(two));
        assert!(red.update(3, two, 2).is_none(), "standing still sends nothing");
    }

    #[test]
    fn red_starts_at_the_middle_and_lasts_until_he_leaves_level0() {
        let mut red = Red::default();
        assert!(!red.is_red(1));
        red.lock(1);
        assert!(red.is_red(1));
        assert!(red.update(1, FilterStep::FULL, 1).is_none());
        assert!(
            red.update(1, FilterStep::CLEAR, 100).is_none(),
            "walked out"
        );
        assert!(red.is_red(1));
        assert!(red.check(1, HERE).is_none(), "still in Level 0");

        let clear = Some(FilterChange {
            player: 1,
            previous: FilterStep::FULL,
            step: FilterStep::CLEAR,
        });
        let dead = Now { dead: true, ..HERE };
        assert_eq!(red.check(1, dead), clear, "death inside Level 0");
        assert!(!red.is_red(1));
        assert!(red.check(1, HERE).is_none(), "his respawn is clear");

        red.lock(1);
        let next = Now {
            in_level0: false,
            ..HERE
        };
        assert_eq!(red.check(1, next), clear, "leaving Level 0 alive");
        assert!(!red.is_red(1));
        assert!(red.check(1, next).is_none(), "clear is sent once");

        red.lock(1);
        let gone = Now {
            online: false,
            ..HERE
        };
        assert_eq!(red.check(1, gone), clear, "a quit clears the session");
    }

    #[test]
    fn retreat_before_the_middle_fades_for_only_the_player_whose_step_changed() {
        let mut red = Red::default();
        let deep = FilterStep::before_middle(0.99);
        assert_ne!(deep, FilterStep::FULL);
        for tick in 0..=5 {
            red.update(7, deep, tick);
        }
        assert!(red.sees(7, 8), "a partial tint never hides anyone");

        let mut changes = Vec::new();
        for tick in 6..=85 {
            for id in [7, 8, 9] {
                if let Some(change) = red.update(id, FilterStep::CLEAR, tick) {
                    changes.push((tick, change));
                }
            }
        }
        assert_eq!(
            changes.iter().map(|(tick, _)| *tick).collect::<Vec<_>>(),
            [16, 26, 36, 46, 56]
        );
        assert!(changes.iter().all(|(_, change)| change.player == 7));
        assert!(
            changes
                .iter()
                .all(|(_, change)| change.step < change.previous)
        );
        assert_eq!(
            changes.last().map(|(_, change)| change.step),
            Some(FilterStep::CLEAR)
        );
        assert!(red.players().next().is_none());
    }

    /// A red player sees nobody and nobody sees him, both ways; the others see each other; once he
    /// is red no more, all see each other again.
    #[test]
    fn a_red_player_and_the_others_do_not_see_each_other_both_ways() {
        let mut red = Red::default();
        red.lock(1);
        assert!(!red.sees(1, 2) && !red.sees(1, 3), "he sees nobody");
        assert!(!red.sees(2, 1) && !red.sees(3, 1), "nobody sees him");
        assert!(red.sees(1, 1));
        assert!(red.sees(2, 3), "the others see each other");
        assert!(
            red.check(
                1,
                Now {
                    in_level0: false,
                    ..HERE
                }
            )
            .is_some()
        );
        assert!(red.sees(1, 2) && red.sees(2, 1), "both ways again");
    }
}

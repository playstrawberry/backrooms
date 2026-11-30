//! The story state of one player: nodes found, objective counts, narration guards, story beats.
//! None of it is saved: it lives until the player quits; only the level flags in [`crate::data`]
//! survive.

use crate::data::Progress;
use crate::geom::Level;
use crate::spectate::Stop;

/// The colours of the objective boss bar (`BarColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarColor {
    Yellow,
    Blue,
    White,
    Green,
    Purple,
    Red,
}

/// What the objective bar shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    /// The language key of the title, with `%done%` and `%target%` filled from `done`/`target`.
    pub title_key: &'static str,
    pub done: usize,
    pub target: usize,
    pub color: BarColor,
}

impl Bar {
    /// The bar's fill, 0 to 1.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.target == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let p = self.done as f32 / self.target as f32;
        p.clamp(0.0, 1.0)
    }
}

/// The answer to a node click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeOutcome {
    /// The level's objective is already done.
    AlreadyComplete,
    /// This node was already found in this session.
    AlreadyFound,
    /// Level 37: an earlier node comes first. Level 0: the party has not found what this event
    /// needs (the key for the lock, the lock for the dead man).
    OutOfOrder,
    /// Found: `done` of `target`; `completed` when that finished the objective.
    Activated {
        done: usize,
        target: usize,
        completed: bool,
    },
}

/// One player's story session.
#[derive(Debug, Clone, Default)]
pub struct Story {
    // One of each per level, in `Level::index` order (the city's too).
    narrated: [bool; 4],
    epilogue: bool,
    beat: [usize; 4],
    objective: [usize; 4],
    nodes: [u8; 4],
    level0_done: bool,
    has_bar: bool,
    /// Level 37's one-time lines of this run ([`HINT_CULVERT`]).
    l37_hints: u8,
    /// The furthest checkpoint he reached on foot in this run: its stop and its index
    /// in that stop's table (`kit::checkpoint_spot`).
    checkpoint: Option<(Stop, usize)>,
}

/// The Siphon Room's line at the dam: the way on is under the wall. (Bit 1 was the marble room's
/// line, since gone: nothing in the game speaks of a false ending.)
pub const HINT_CULVERT: u8 = 2;

fn node_bit(level: Level, id: &str) -> Option<u8> {
    level
        .nodes()
        .iter()
        .position(|n| *n == id)
        .and_then(|i| u8::try_from(i).ok())
        .map(|i| 1 << i)
}

impl Story {
    /// Whether the level's objective is done.
    #[must_use]
    pub fn objective_complete(&self, level: Level, progress: &Progress) -> bool {
        match level {
            Level::L0 => self.level0_done || progress.l0_done,
            Level::L37 => progress.l37_done,
            Level::L4 => progress.story_completed,
            // The city is done when the story is (the circle).
            Level::L188 => progress.finished,
        }
    }

    /// How far the level's objective is, at most its target.
    #[must_use]
    pub fn objective_progress(&self, level: Level, progress: &Progress) -> usize {
        let target = level.objective_target();
        if self.objective_complete(level, progress) {
            target
        } else {
            self.objective[level.index()].min(target)
        }
    }

    /// The nodes of the level not found yet, in route order.
    #[must_use]
    pub fn unresolved(&self, level: Level) -> Vec<&'static str> {
        let found = self.nodes[level.index()];
        level
            .nodes()
            .iter()
            .copied()
            .filter(|id| node_bit(level, id).is_some_and(|b| found & b == 0))
            .collect()
    }

    /// The nodes of a level found in this session, as a mask in route order.
    #[must_use]
    pub const fn found(&self, level: Level) -> u8 {
        self.nodes[level.index()]
    }

    /// A node click for a player alone (state only; the caller sends the texts and sounds).
    pub fn activate(&mut self, level: Level, id: &str, progress: &Progress) -> NodeOutcome {
        let own = self.found(level);
        self.activate_with(level, id, progress, own)
    }

    /// A node click with what the player's party found in the level (`party`, a mask like
    /// [`Story::found`]). Level 0's events: the key, the lock once the party has the
    /// key, the dead man once it has the lock; an event found takes the party's other finds with
    /// it, so a member who came later stands where his party stands. The bar counts all three
    /// (`places::Event::bar_bits`).
    pub fn activate_with(
        &mut self,
        level: Level,
        id: &str,
        progress: &Progress,
        party: u8,
    ) -> NodeOutcome {
        let Some(bit) = node_bit(level, id) else {
            return NodeOutcome::AlreadyFound;
        };
        if self.objective_complete(level, progress) {
            return NodeOutcome::AlreadyComplete;
        }
        let found = &mut self.nodes[level.index()];
        if *found & bit != 0 {
            return NodeOutcome::AlreadyFound;
        }
        if level == Level::L0 {
            let needs = crate::places::Event::of(id).map_or(0, crate::places::Event::needs);
            let known = *found | party;
            if known & needs != needs {
                return NodeOutcome::OutOfOrder;
            }
            *found = known | bit;
            let count = crate::places::Event::bar_bits(*found).count_ones() as usize;
            let target = level.objective_target();
            self.objective[level.index()] = count.min(target);
            return NodeOutcome::Activated {
                done: count,
                target,
                completed: count >= target,
            };
        }
        if level.ordered_nodes()
            && let Some(expected) = level
                .nodes()
                .iter()
                .find(|n| node_bit(level, n).is_some_and(|b| *found & b == 0))
            && *expected != id
        {
            return NodeOutcome::OutOfOrder;
        }
        *found |= bit;
        let count = found.count_ones() as usize;
        let target = level.objective_target();
        let done = count.min(target);
        self.objective[level.index()] = done;
        NodeOutcome::Activated {
            done: count,
            target,
            completed: done >= target,
        }
    }

    /// Level 0 is done: the session remembers it before the flag is saved.
    pub fn mark_level0_done(&mut self) {
        self.level0_done = true;
    }

    /// The bar for a level. A new bar starts yellow whatever the level (a quirk of the original
    /// game); the level's own colour comes with the next update. Level 4's bar counts nothing:
    /// "Find the way out." until the level is done.
    pub fn bar(&mut self, level: Level, progress: &Progress) -> Bar {
        let target = level.objective_target();
        let done = self.objective_progress(level, progress);
        let complete = if level == Level::L4 {
            self.objective_complete(level, progress)
        } else {
            done >= target
        };
        let title_key = if complete {
            "backrooms.objective.done"
        } else {
            match level {
                Level::L0 => "backrooms.objective.l0",
                Level::L37 => "backrooms.objective.l37",
                Level::L4 => "backrooms.objective.l4",
                // The city's bar counts the party's fronts (`game::city_windows::bar`).
                Level::L188 => "backrooms.objective.done",
            }
        };
        let level_color = if self.has_bar {
            match level {
                Level::L0 => BarColor::Yellow,
                Level::L37 => BarColor::Blue,
                Level::L4 => BarColor::White,
                Level::L188 => BarColor::Red,
            }
        } else {
            BarColor::Yellow
        };
        self.has_bar = true;
        let color = if complete {
            BarColor::Green
        } else {
            level_color
        };
        Bar {
            title_key,
            done,
            target,
            color,
        }
    }

    /// The bar was taken away: the next one is new again.
    pub fn drop_bar(&mut self) {
        self.has_bar = false;
    }

    /// The entry narration's guard: true the first time per level in this session.
    pub fn first_entry(&mut self, level: Level) -> bool {
        !std::mem::replace(&mut self.narrated[level.index()], true)
    }

    /// The epilogue's guard.
    pub fn first_epilogue(&mut self) -> bool {
        !std::mem::replace(&mut self.epilogue, true)
    }

    /// The next of the level's three beats (0, 1, 2, 0, ...).
    pub fn next_beat(&mut self, level: Level) -> usize {
        let i = &mut self.beat[level.index()];
        let beat = *i % 3;
        *i += 1;
        beat
    }

    /// Forget the level's nodes and count.
    pub fn reset_run(&mut self, level: Level) {
        self.nodes[level.index()] = 0;
        self.objective[level.index()] = 0;
    }

    /// Forget one level for this session: the run, the narration and the beats, and the bar.
    pub fn reset_level_session(&mut self, level: Level) {
        self.reset_run(level);
        self.narrated[level.index()] = false;
        self.beat[level.index()] = 0;
        self.has_bar = false;
        if level == Level::L37 {
            self.l37_hints = 0;
        }
    }

    /// He reached checkpoint `index` of `stop`: true when it is further than any he reached there
    /// in this run (a new stop starts over).
    pub fn reach_checkpoint(&mut self, stop: Stop, index: usize) -> bool {
        if self
            .checkpoint
            .is_some_and(|(at, best)| at == stop && best >= index)
        {
            return false;
        }
        self.checkpoint = Some((stop, index));
        true
    }

    /// The furthest checkpoint of `stop` he reached in this run (0, its start, when none).
    #[must_use]
    pub fn checkpoint(&self, stop: Stop) -> usize {
        self.checkpoint
            .filter(|(at, _)| *at == stop)
            .map_or(0, |(_, index)| index)
    }

    /// True the first time this run that the Level 37 line `hint` is due.
    pub fn first_l37_hint(&mut self, hint: u8) -> bool {
        let new = self.l37_hints & hint == 0;
        self.l37_hints |= hint;
        new
    }
}

/// What the online party found of Level 0's events, as a mask: every event once a member finished
/// the level.
#[must_use]
pub fn party_l0_events<'a>(members: impl IntoIterator<Item = (&'a Story, &'a Progress)>) -> u8 {
    let mut found = 0;
    for (story, progress) in members {
        if story.objective_complete(Level::L0, progress) {
            return crate::places::Event::ALL
                .iter()
                .fold(0, |all, e| all | e.bit());
        }
        found |= story.found(Level::L0);
    }
    found
}

/// `level37ValveProgress`: the best valve count of the online party, all of them once anyone
/// finished the level.
#[must_use]
pub fn party_valve_progress<'a>(
    members: impl IntoIterator<Item = (&'a Story, &'a Progress)>,
) -> i32 {
    let all = Level::L37.objective_target();
    let mut best = 0;
    for (story, progress) in members {
        if progress.l37_done {
            best = all;
            break;
        }
        best = best.max(story.objective_progress(Level::L37, progress));
    }
    i32::try_from(best.min(all)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Manila key, then the lock (only with the key), then the dead man (only behind
    /// the lock). The bar counts three.
    #[test]
    fn level0_the_key_then_the_lock_then_the_dead_man() {
        let p = Progress::default();
        let mut s = Story::default();
        assert_eq!(s.activate(Level::L0, "door", &p), NodeOutcome::OutOfOrder);
        assert_eq!(s.activate(Level::L0, "body", &p), NodeOutcome::OutOfOrder);
        assert_eq!(
            s.activate(Level::L0, "manila_key", &p),
            NodeOutcome::Activated {
                done: 1,
                target: 3,
                completed: false
            }
        );
        assert_eq!(
            s.activate(Level::L0, "manila_key", &p),
            NodeOutcome::AlreadyFound
        );
        assert_eq!(
            s.activate(Level::L0, "body", &p),
            NodeOutcome::OutOfOrder,
            "the lock first"
        );
        assert_eq!(
            s.activate(Level::L0, "door", &p),
            NodeOutcome::Activated {
                done: 2,
                target: 3,
                completed: false
            }
        );
        assert_eq!(
            s.activate(Level::L0, "body", &p),
            NodeOutcome::Activated {
                done: 3,
                target: 3,
                completed: true
            }
        );
        assert_eq!(s.objective_progress(Level::L0, &p), 3);
        s.mark_level0_done();
        assert_eq!(
            s.activate(Level::L0, "manila_key", &p),
            NodeOutcome::AlreadyComplete
        );
    }

    /// The party's finds count for every member: a member who found nothing opens the lock with
    /// his party's key; one who came later takes the wind charge's event at the body with all of
    /// them, and a new run forgets them.
    #[test]
    fn a_party_shares_its_events_and_a_late_member_catches_up() {
        let p = Progress::default();
        let (mut a, mut b, mut late) = (Story::default(), Story::default(), Story::default());
        assert_eq!(a.activate(Level::L0, "door", &p), NodeOutcome::OutOfOrder);
        b.activate(Level::L0, "manila_key", &p);
        let party = party_l0_events([(&a, &p), (&b, &p)]);
        assert_eq!(party, 1);
        assert_eq!(
            late.activate_with(Level::L0, "door", &p, party),
            NodeOutcome::Activated {
                done: 2,
                target: 3,
                completed: false
            },
            "the key and the door"
        );
        let party = party_l0_events([(&a, &p), (&b, &p), (&late, &p)]);
        assert_eq!(party, 1 | 2);
        let mut later = Story::default();
        assert_eq!(
            later.activate_with(Level::L0, "body", &p, party),
            NodeOutcome::Activated {
                done: 3,
                target: 3,
                completed: true
            }
        );
        assert_eq!(later.found(Level::L0), 7);
        let done = Progress {
            l0_done: true,
            ..Progress::default()
        };
        assert_eq!(party_l0_events([(&b, &p), (&Story::default(), &done)]), 7);
        later.reset_run(Level::L0);
        assert_eq!(later.found(Level::L0), 0, "a new run");
        assert_eq!(later.objective_progress(Level::L0, &p), 0);
    }

    /// Level 4 has no node; its bar reads "Find the way out." and counts nothing until
    /// the level is done.
    #[test]
    fn level4s_bar_counts_nothing() {
        let (mut s, p) = (Story::default(), Progress::default());
        assert!(Level::L4.nodes().is_empty());
        assert_eq!(s.activate(Level::L4, "any", &p), NodeOutcome::AlreadyFound);
        let bar = s.bar(Level::L4, &p);
        assert_eq!(bar.title_key, "backrooms.objective.l4");
        assert_eq!((bar.done, bar.target), (0, 0));
        assert_eq!(s.bar(Level::L4, &p).color, BarColor::White);
        let done = Progress {
            story_completed: true,
            ..Progress::default()
        };
        let bar = s.bar(Level::L4, &done);
        assert_eq!(
            (bar.title_key, bar.color),
            ("backrooms.objective.done", BarColor::Green)
        );
    }

    /// Level 0's bar asks "How far are we?" instead of "Events found", in the four
    /// languages, with its colours and its count.
    #[test]
    fn level0s_bar_asks_how_far_we_are() {
        use crate::lang::{Lang, raw};
        for (lang, words) in [
            (Lang::En, "How far are we?"),
            (Lang::Fr, "Où en sommes-nous ?"),
            (Lang::Es, "¿Hasta dónde hemos llegado?"),
            (Lang::Tr, "Ne kadar ilerledik?"),
        ] {
            assert_eq!(
                raw(lang, "backrooms.objective.l0"),
                format!("&e&lLevel 0 &7— {words} &f%done%/%target%"),
                "{lang:?}"
            );
        }
    }

    #[test]
    fn a_new_bar_is_yellow_then_takes_the_level_colour() {
        let (mut s, p) = (Story::default(), Progress::default());
        let first = s.bar(Level::L37, &p);
        assert_eq!(
            (first.title_key, first.color, first.done, first.target),
            ("backrooms.objective.l37", BarColor::Yellow, 0, 5)
        );
        assert_eq!(s.bar(Level::L37, &p).color, BarColor::Blue);
        s.drop_bar();
        assert_eq!(s.bar(Level::L37, &p).color, BarColor::Yellow);
        let done = Progress {
            l37_done: true,
            ..Progress::default()
        };
        let bar = s.bar(Level::L37, &done);
        assert_eq!((bar.color, bar.progress()), (BarColor::Green, 1.0));
    }

    #[test]
    fn guards_beats_and_resets() {
        let mut s = Story::default();
        assert!(s.first_entry(Level::L0));
        assert!(!s.first_entry(Level::L0));
        assert!(s.first_entry(Level::L4));
        assert!(s.first_epilogue() && !s.first_epilogue());
        assert_eq!(
            [
                s.next_beat(Level::L0),
                s.next_beat(Level::L0),
                s.next_beat(Level::L0),
                s.next_beat(Level::L0)
            ],
            [0, 1, 2, 0]
        );
        s.reset_level_session(Level::L0);
        assert!(s.first_entry(Level::L0));
        assert_eq!(s.next_beat(Level::L0), 0);
    }

    #[test]
    fn the_party_shares_its_best_valve_count() {
        let p = Progress::default();
        let (mut a, b) = (Story::default(), Story::default());
        a.activate(Level::L37, "valve_1", &p);
        a.activate(Level::L37, "valve_2", &p);
        assert_eq!(party_valve_progress([(&a, &p), (&b, &p)]), 2);
        let done = Progress {
            l37_done: true,
            ..Progress::default()
        };
        assert_eq!(party_valve_progress([(&b, &p), (&b, &done)]), 5);
        a.activate(Level::L37, "valve_3", &p);
        a.activate(Level::L37, "valve_4", &p);
        assert_eq!(party_valve_progress([(&a, &p), (&b, &p)]), 4);
        assert!(matches!(
            a.activate(Level::L37, "valve_5", &p),
            NodeOutcome::Activated {
                done: 5,
                target: 5,
                completed: true
            }
        ));
    }

    /// The furthest checkpoint of his stop; a new stop starts over.
    #[test]
    fn the_checkpoint_is_the_furthest_of_its_stop() {
        let l4 = Stop::Level(Level::L4);
        let city = Stop::Level(Level::L188);
        let mut s = Story::default();
        assert_eq!(s.checkpoint(l4), 0);
        assert!(s.reach_checkpoint(l4, 1));
        assert!(!s.reach_checkpoint(l4, 1));
        assert!(!s.reach_checkpoint(l4, 0), "never back");
        assert!(s.reach_checkpoint(l4, 2));
        assert_eq!(s.checkpoint(l4), 2);
        assert_eq!(s.checkpoint(city), 0);
        assert!(s.reach_checkpoint(city, 0), "a new stop");
        assert_eq!(s.checkpoint(l4), 0);
        assert_eq!(s.checkpoint(city), 0);
    }

    #[test]
    fn the_level37_hints_show_once_per_run() {
        let mut s = Story::default();
        assert!(s.first_l37_hint(HINT_CULVERT));
        assert!(!s.first_l37_hint(HINT_CULVERT));
        s.reset_level_session(Level::L0);
        assert!(
            !s.first_l37_hint(HINT_CULVERT),
            "another level's reset keeps them"
        );
        s.reset_level_session(Level::L37);
        assert!(s.first_l37_hint(HINT_CULVERT));
    }
}

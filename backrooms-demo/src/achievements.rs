//! The one place the game talks to Play Strawberry achievements.
//!
//! The `achievements` interface is not part of the plugin API yet, so every call here is a no-op
//! that answers `Status::Unavailable`, exactly what the designed interface answers on a server
//! where the feature is off. When the interface lands, only this file changes: `declare` in
//! `on_load`, `unlock` / `set_progress` where the game calls them below. Which achievements exist,
//! their texts and their points are not settled here; the keys only mark the places where the game
//! marks a milestone.

use crate::data::Id;
use crate::geom::Level;

/// What the achievements interface answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Queued,
    AlreadyUnlocked,
    Unverified,
    NoAccount,
    UnknownAchievement,
    Retired,
    Unavailable,
}

/// The milestones of the game: each would become one achievement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Achievement {
    /// Entered the Backrooms for the first time.
    Entered,
    /// The first activation of a clue node.
    Node(Level, &'static str),
    /// Level 0 done.
    Level0Done,
    /// Level 37 done.
    Level37Done,
    /// Level 4 escaped, the story complete.
    StoryComplete,
    /// All five valves claimed (the chat tag).
    Pool,
    /// The story's end reached, in Level 188: the Backrooms finished.
    Finished,
}

impl Achievement {
    /// The key it would have (`[a-z0-9_.-]{1,48}`).
    #[must_use]
    pub fn key(self) -> String {
        match self {
            Self::Entered => "entered".into(),
            Self::Node(level, node) => format!("{}.{node}", level.id()),
            Self::Level0Done => "level0_done".into(),
            Self::Level37Done => "level37_done".into(),
            Self::StoryComplete => "story_complete".into(),
            Self::Pool => "pool".into(),
            Self::Finished => "backrooms_finished".into(),
        }
    }
}

/// `achievements.declare`, called once in `on_load`. No-op until the interface exists.
pub const fn declare() -> Result<(), String> {
    Ok(())
}

/// `achievements.unlock`. No-op until the interface exists.
#[must_use]
pub fn unlock(_player: Id, achievement: Achievement) -> Status {
    let _ = achievement.key();
    Status::Unavailable
}

/// `achievements.set-progress`. No-op until the interface exists.
#[must_use]
pub fn set_progress(_player: Id, achievement: Achievement, _value: u32) -> Status {
    let _ = achievement.key();
    Status::Unavailable
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_fit_the_designed_pattern_and_calls_are_no_ops() {
        let all = [
            Achievement::Entered,
            Achievement::Node(Level::L37, "valve_2"),
            Achievement::Level0Done,
            Achievement::Level37Done,
            Achievement::StoryComplete,
            Achievement::Pool,
            Achievement::Finished,
        ];
        assert_eq!(Achievement::Finished.key(), "backrooms_finished");
        for a in all {
            let key = a.key();
            assert!((1..=48).contains(&key.len()));
            assert!(
                key.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b)),
                "{key}"
            );
            assert_eq!(unlock(1, a), Status::Unavailable);
        }
        assert_eq!(set_progress(1, Achievement::Pool, 1), Status::Unavailable);
        assert!(declare().is_ok());
    }
}

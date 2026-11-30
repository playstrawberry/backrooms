//! The player's Backrooms record on Play Strawberry, pure: what the game writes to the
//! platform's player data (`platform.player-data`) so the lobby can show it in its sidebar.
//!
//! - `total_games` (int, shared): one more each time a run starts. Every join starts the
//!   Backrooms from the beginning, so a join is a new game; a `/continue` is not. A player
//!   who has a kept run when he joins may still `/continue` it, so his new game counts only once
//!   he plays it: a node he uses, or a level or section he reaches that the `/continue` did not
//!   take him to.
//! - `levels_reached` (int, shared): how many different levels he has ever reached; the set itself
//!   is the shared json key `levels_seen` (`[0,37,4]`, the level numbers; the lobby's notebook
//!   marks each one).
//! - `tag` (text, shared): his tag from the game's achievements, the rarest one he has
//!   ([`Tag`]); absent without one. The lobby shows it; the game shows no tag.
//!
//! The platform keeps data only for a linked account, and only once the player's data is ready;
//! until then what he earned waits here ([`Owed`]) and goes out at the ready event. Nothing here
//! runs per tick.

use std::collections::{BTreeSet, HashMap};

use crate::data::{Id, Progress};
use crate::geom::Level;

/// Shared: the runs he started.
pub const TOTAL_GAMES: &str = "total_games";
/// Shared: how many different levels he reached.
pub const LEVELS_REACHED: &str = "levels_reached";
/// Shared: which levels he reached, as json numbers.
pub const LEVELS_SEEN: &str = "levels_seen";
/// Shared: his tag's key ([`Tag::key`]).
pub const TAG: &str = "tag";
/// The size cap of `levels_seen` and `tag`.
pub const SMALL_BYTES: u16 = 64;
/// Shared text, the stop his party plays now ([`stop_word`]); absent outside a stop. A
/// lobby's friend page reads it as "where".
pub const STOP: &str = "stop";
/// Shared text, his party's session on this server (a number); absent without one.
/// Friends with the same value play together, so a lobby's friend page shows them as one party.
pub const PARTY: &str = "party";
/// The size cap of `stop` and `party`.
pub const WHERE_BYTES: u16 = 24;

/// The word `stop` holds for a stop: the same words in every language (a lobby names it in the
/// viewer's).
#[must_use]
pub const fn stop_word(stop: crate::spectate::Stop) -> &'static str {
    use crate::geom::Section;
    use crate::spectate::Stop;
    match stop {
        Stop::Level(Level::L0) => "l0",
        Stop::Level(Level::L37) => "l37",
        Stop::Level(Level::L4) => "l4",
        Stop::Level(Level::L188) => "l188",
        Stop::Section(Section::EchoMaze) => "dark",
    }
}

/// What `stop` and `party` hold for a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Where {
    pub stop: Option<&'static str>,
    pub party: Option<u64>,
}

/// A tag from the game's achievements, rarest last (the order is the rank).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tag {
    /// All five valves of Level 37 claimed by himself (the Pool achievement, the chat tag the
    /// game had already).
    Pool,
    /// The story's last door passed: the whole Backrooms finished (the Finished achievement).
    Finished,
}

impl Tag {
    pub const ALL: [Self; 2] = [Self::Pool, Self::Finished];

    /// The value of the `tag` key.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Pool => "pool",
            Self::Finished => "finished",
        }
    }

    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    /// The rarest tag his saved progress gives (Finished above Pool: it needs the whole story, Pool
    /// one level), or none.
    #[must_use]
    pub const fn of(progress: &Progress) -> Option<Self> {
        if progress.finished {
            Some(Self::Finished)
        } else if progress.pool {
            Some(Self::Pool)
        } else {
            None
        }
    }
}

/// The rarer of two tags.
#[must_use]
pub fn best(a: Option<Tag>, b: Option<Tag>) -> Option<Tag> {
    a.max(b)
}

/// A level's number in `levels_seen`.
#[must_use]
pub const fn number(level: Level) -> u8 {
    match level {
        Level::L0 => 0,
        Level::L37 => 37,
        Level::L4 => 4,
        Level::L188 => 188,
    }
}

/// The levels his saved progress proves he reached: Level 0 once he entered, every level with
/// a node he used, and Level 4 once he finished it (it has no node any more).
#[must_use]
pub fn levels_of(progress: &Progress) -> BTreeSet<u8> {
    let mut out = BTreeSet::new();
    if progress.unlocked {
        out.insert(number(Level::L0));
    }
    for level in Level::ALL {
        if level
            .nodes()
            .iter()
            .filter_map(|n| Progress::claim_bit(level, n))
            .any(|bit| progress.claims & bit != 0)
        {
            out.insert(number(level));
        }
    }
    if progress.story_completed {
        out.insert(number(Level::L4));
    }
    out
}

/// `levels_seen` as stored: a json list of level numbers. Anything else reads as none.
#[must_use]
pub fn parse_levels(json: &str) -> BTreeSet<u8> {
    let inner = json.trim();
    let Some(inner) = inner.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return BTreeSet::new();
    };
    inner
        .split(',')
        .filter_map(|n| n.trim().parse::<u8>().ok())
        .filter(|n| Level::ALL.iter().any(|l| number(*l) == *n))
        .collect()
}

/// The json of `levels_seen`, in a fixed order.
#[must_use]
pub fn levels_json(levels: &BTreeSet<u8>) -> String {
    let list: Vec<String> = levels.iter().map(u8::to_string).collect();
    format!("[{}]", list.join(","))
}

/// What a player earned that the platform does not have yet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owed {
    /// New games not added yet.
    pub games: i64,
    /// Levels reached.
    pub levels: BTreeSet<u8>,
    /// The tag his progress gives.
    pub tag: Option<Tag>,
}

impl Owed {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.games == 0 && self.levels.is_empty() && self.tag.is_none()
    }
}

/// What the platform has for him now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stored {
    pub levels: BTreeSet<u8>,
    /// The json was there (a malformed one is written again).
    pub levels_json: Option<String>,
    pub levels_reached: Option<i64>,
    pub tag: Option<Tag>,
}

/// One write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// `increment(total_games, n)`.
    AddGames(i64),
    /// `set(levels_seen, json)` and `set(levels_reached, count)`.
    Levels { json: String, count: i64 },
    /// `set(tag, key)`.
    Tag(Tag),
}

/// The writes that bring the platform up to what he earned; none when it has it all.
#[must_use]
pub fn writes(owed: &Owed, stored: &Stored) -> Vec<Write> {
    let mut out = Vec::new();
    if owed.games > 0 {
        out.push(Write::AddGames(owed.games));
    }
    let all: BTreeSet<u8> = stored.levels.union(&owed.levels).copied().collect();
    let json = levels_json(&all);
    let count = i64::try_from(all.len()).unwrap_or(0);
    let json_differs = !all.is_empty() && stored.levels_json.as_deref() != Some(json.as_str());
    let count_differs = !all.is_empty() && stored.levels_reached != Some(count);
    if json_differs || count_differs {
        out.push(Write::Levels { json, count });
    }
    if let Some(tag) = owed.tag
        && best(Some(tag), stored.tag) != stored.tag
    {
        out.push(Write::Tag(tag));
    }
    out
}

/// What the writes already made cover of `owed`: for a batch cut short, so only those count
/// as sent and nothing is added twice.
#[must_use]
pub fn covered(owed: &Owed, made: &[Write]) -> Owed {
    let mut out = Owed::default();
    for write in made {
        match write {
            Write::AddGames(_) => out.games = owed.games,
            Write::Levels { .. } => out.levels = owed.levels.clone(),
            Write::Tag(_) => out.tag = owed.tag,
        }
    }
    out
}

/// Where a joined player's new game stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewGame {
    /// Counted (added to [`Owed`]).
    Counted,
    /// He had a kept run: it counts when he plays the new one, not if he `/continue`s.
    Waiting,
    /// He took up his kept run: no new game this join.
    Continued,
}

/// Every online player's record work.
#[derive(Debug, Default)]
pub struct Records {
    owed: HashMap<Id, Owed>,
    games: HashMap<Id, NewGame>,
    /// What `stop` and `party` were last written as.
    wheres: HashMap<Id, Where>,
}

impl Records {
    /// `now` differs from what was last written for him (nothing written yet counts as
    /// empty, so a player outside any stop and party is written nothing).
    #[must_use]
    pub fn where_changed(&self, id: Id, now: Where) -> bool {
        self.wheres.get(&id).copied().unwrap_or_default() != now
    }

    /// `now` was written for him.
    pub fn where_written(&mut self, id: Id, now: Where) {
        self.wheres.insert(id, now);
    }

    /// Forgets what was written for players no longer online: a rejoin writes again.
    pub fn forget_wheres(&mut self, online: impl Fn(Id) -> bool) {
        self.wheres.retain(|id, _| online(*id));
    }

    /// He joined: a new game, counted at once unless he has a kept run to `/continue`; the levels
    /// and the tag his saved progress proves are owed (written only if the platform lacks them).
    pub fn joined(&mut self, id: Id, progress: &Progress, kept_run: bool) {
        let owed = self.owed.entry(id).or_default();
        owed.levels.extend(levels_of(progress));
        owed.tag = best(owed.tag, Tag::of(progress));
        if kept_run {
            self.games.insert(id, NewGame::Waiting);
        } else {
            owed.games += 1;
            self.games.insert(id, NewGame::Counted);
        }
    }

    /// He plays his new run (a node, a level, a section): a waiting new game counts now.
    pub fn played(&mut self, id: Id) {
        if self.games.get(&id) == Some(&NewGame::Waiting) {
            self.games.insert(id, NewGame::Counted);
            self.owed.entry(id).or_default().games += 1;
        }
    }

    /// He took up his kept run with `/continue`: no new game this join.
    pub fn continued(&mut self, id: Id) {
        if self.games.get(&id) == Some(&NewGame::Waiting) {
            self.games.insert(id, NewGame::Continued);
        }
    }

    /// He reached a level.
    pub fn reached(&mut self, id: Id, level: Level) {
        self.owed
            .entry(id)
            .or_default()
            .levels
            .insert(number(level));
    }

    /// He earned a tag (or the progress he has now gives one): owed if rarer than the one owed.
    pub fn earned(&mut self, id: Id, tag: Option<Tag>) {
        let owed = self.owed.entry(id).or_default();
        owed.tag = best(owed.tag, tag);
    }

    /// What he is owed.
    #[must_use]
    pub fn owed(&self, id: Id) -> Option<&Owed> {
        self.owed.get(&id).filter(|o| !o.is_empty())
    }

    /// The writes went out: what they carried is no longer owed.
    pub fn sent(&mut self, id: Id, written: &Owed) {
        if let Some(owed) = self.owed.get_mut(&id) {
            owed.games -= written.games;
            owed.levels.retain(|l| !written.levels.contains(l));
            if owed.tag == written.tag {
                owed.tag = None;
            }
        }
    }

    /// The new game of this join, for tests and the log.
    #[must_use]
    pub fn new_game(&self, id: Id) -> Option<NewGame> {
        self.games.get(&id).copied()
    }

    /// He left: what was not written is dropped (the platform keeps nothing for an account it
    /// could not load).
    pub fn left(&mut self, id: Id) {
        self.owed.remove(&id);
        self.games.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The friend page's keys.
    #[test]
    fn where_is_written_once_per_change_and_forgotten_when_he_leaves() {
        use crate::spectate::Stop;
        let mut r = Records::default();
        assert!(
            !r.where_changed(1, Where::default()),
            "nothing to write outside a stop"
        );
        let here = Where {
            stop: Some(stop_word(Stop::Level(Level::L37))),
            party: Some(7),
        };
        assert!(r.where_changed(1, here));
        r.where_written(1, here);
        assert!(!r.where_changed(1, here));
        assert!(
            r.where_changed(1, Where::default()),
            "leaving the stop deletes it"
        );
        r.forget_wheres(|_| false);
        assert!(r.where_changed(1, here), "a rejoin writes again");
    }

    #[test]
    fn every_stop_has_a_word_that_fits() {
        use crate::spectate::Stop;
        let stops = Level::ALL
            .map(Stop::Level)
            .into_iter()
            .chain(crate::geom::Section::ALL.map(Stop::Section));
        let words: Vec<&str> = stops.map(stop_word).collect();
        assert_eq!(words, ["l0", "l37", "l4", "l188", "dark"]);
        assert!(words.iter().all(|w| w.len() <= usize::from(WHERE_BYTES)));
        assert!(u64::MAX.to_string().len() <= usize::from(WHERE_BYTES));
    }

    fn progress() -> Progress {
        Progress::default()
    }

    #[test]
    fn the_keys_fit_the_platforms_rules() {
        for key in [TOTAL_GAMES, LEVELS_REACHED, LEVELS_SEEN, TAG] {
            assert!((1..=48).contains(&key.len()));
            assert!(
                key.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
            );
        }
        // The longest levels_seen fits its cap.
        let all: BTreeSet<u8> = Level::ALL.into_iter().map(number).collect();
        assert_eq!(levels_json(&all), "[0,4,37,188]");
        assert!(levels_json(&all).len() <= usize::from(SMALL_BYTES));
        for t in Tag::ALL {
            assert!(t.key().len() <= usize::from(SMALL_BYTES));
            assert_eq!(Tag::from_key(t.key()), Some(t));
        }
        assert_eq!(Tag::from_key("gold"), None);
    }

    #[test]
    fn a_join_without_a_kept_run_is_a_new_game() {
        let mut r = Records::default();
        r.joined(1, &progress(), false);
        assert_eq!(r.new_game(1), Some(NewGame::Counted));
        assert_eq!(r.owed(1).map(|o| o.games), Some(1));
        // Playing it changes nothing more.
        r.played(1);
        assert_eq!(r.owed(1).map(|o| o.games), Some(1));
    }

    #[test]
    fn continue_is_not_a_new_game() {
        let mut r = Records::default();
        r.joined(1, &progress(), true);
        assert_eq!(r.new_game(1), Some(NewGame::Waiting));
        assert!(r.owed(1).is_none());
        r.continued(1);
        r.played(1);
        assert_eq!(r.new_game(1), Some(NewGame::Continued));
        assert!(
            r.owed(1).is_none(),
            "the run he took up is not counted again"
        );
    }

    #[test]
    fn a_kept_run_left_behind_counts_once_he_plays() {
        let mut r = Records::default();
        r.joined(1, &progress(), true);
        r.played(1);
        r.played(1);
        assert_eq!(r.owed(1).map(|o| o.games), Some(1));
        // A /continue after that does not take it back.
        r.continued(1);
        assert_eq!(r.new_game(1), Some(NewGame::Counted));
    }

    #[test]
    fn every_join_is_its_own_game_and_a_leave_drops_what_was_not_sent() {
        let mut r = Records::default();
        r.joined(1, &progress(), false);
        let owed = r.owed(1).cloned().unwrap_or_default();
        r.sent(1, &owed);
        assert!(r.owed(1).is_none());
        r.left(1);
        r.joined(1, &progress(), false);
        assert_eq!(r.owed(1).map(|o| o.games), Some(1));
        r.left(1);
        assert!(r.owed(1).is_none());
    }

    #[test]
    fn levels_are_counted_once_each() {
        let mut r = Records::default();
        r.joined(1, &progress(), false);
        r.reached(1, Level::L0);
        r.reached(1, Level::L0);
        r.reached(1, Level::L37);
        let owed = r.owed(1).cloned().unwrap_or_default();
        let stored = Stored {
            levels: parse_levels("[0]"),
            levels_json: Some("[0]".into()),
            levels_reached: Some(1),
            tag: None,
        };
        assert_eq!(
            writes(&owed, &stored),
            vec![
                Write::AddGames(1),
                Write::Levels {
                    json: "[0,37]".into(),
                    count: 2
                }
            ]
        );
        // Nothing new: no level write.
        let stored = Stored {
            levels: parse_levels("[0,37]"),
            levels_json: Some("[0,37]".into()),
            levels_reached: Some(2),
            tag: None,
        };
        let owed = Owed {
            levels: parse_levels("[37,0]"),
            ..Owed::default()
        };
        assert!(writes(&owed, &stored).is_empty());
        // A count that went wrong elsewhere is set right from the set.
        let stored = Stored {
            levels_reached: Some(5),
            ..stored
        };
        assert_eq!(
            writes(&owed, &stored),
            vec![Write::Levels {
                json: "[0,37]".into(),
                count: 2
            }]
        );
    }

    #[test]
    fn saved_progress_proves_the_levels_he_reached() {
        let mut p = progress();
        assert!(levels_of(&p).is_empty());
        p.unlocked = true;
        assert_eq!(levels_json(&levels_of(&p)), "[0]");
        p.claim(Level::L37, Level::L37.nodes()[0]);
        assert_eq!(levels_json(&levels_of(&p)), "[0,37]");
        p.story_completed = true;
        assert_eq!(levels_json(&levels_of(&p)), "[0,4,37]");
    }

    #[test]
    fn stored_levels_are_read_strictly() {
        assert_eq!(levels_json(&parse_levels("[0, 37,4]")), "[0,4,37]");
        assert!(parse_levels("").is_empty());
        assert!(parse_levels("{\"a\":1}").is_empty());
        // Numbers that are no level are dropped.
        assert_eq!(levels_json(&parse_levels("[0,999,12,37]")), "[0,37]");
    }

    #[test]
    fn the_tag_is_the_rarest_achievement_he_has() {
        let mut p = progress();
        assert_eq!(Tag::of(&p), None);
        p.pool = true;
        assert_eq!(Tag::of(&p), Some(Tag::Pool));
        p.finished = true;
        assert_eq!(Tag::of(&p), Some(Tag::Finished));
        p.pool = false;
        assert_eq!(Tag::of(&p), Some(Tag::Finished));
        assert_eq!(
            best(Some(Tag::Pool), Some(Tag::Finished)),
            Some(Tag::Finished)
        );
        assert_eq!(best(None, Some(Tag::Pool)), Some(Tag::Pool));
        assert_eq!(
            best(Some(Tag::Finished), Some(Tag::Pool)),
            Some(Tag::Finished)
        );
    }

    #[test]
    fn a_tag_is_written_only_when_it_is_rarer_than_the_stored_one() {
        let owed = Owed {
            tag: Some(Tag::Pool),
            ..Owed::default()
        };
        assert_eq!(
            writes(&owed, &Stored::default()),
            vec![Write::Tag(Tag::Pool)]
        );
        let stored = Stored {
            tag: Some(Tag::Finished),
            ..Stored::default()
        };
        assert!(
            writes(&owed, &stored).is_empty(),
            "never a lower tag over a rarer one"
        );
        let owed = Owed {
            tag: Some(Tag::Finished),
            ..Owed::default()
        };
        let stored = Stored {
            tag: Some(Tag::Pool),
            ..Stored::default()
        };
        assert_eq!(writes(&owed, &stored), vec![Write::Tag(Tag::Finished)]);
    }

    #[test]
    fn the_owed_tag_only_rises() {
        let mut r = Records::default();
        let mut p = progress();
        p.pool = true;
        r.joined(1, &p, false);
        assert_eq!(r.owed(1).and_then(|o| o.tag), Some(Tag::Pool));
        r.earned(1, Some(Tag::Finished));
        r.earned(1, Some(Tag::Pool));
        assert_eq!(r.owed(1).and_then(|o| o.tag), Some(Tag::Finished));
    }

    #[test]
    fn a_batch_cut_short_counts_only_the_writes_made() {
        let mut r = Records::default();
        r.joined(1, &progress(), false);
        r.reached(1, Level::L0);
        let owed = r.owed(1).cloned().unwrap_or_default();
        assert_eq!(owed.games, 1);
        // The games were added, then the platform was not ready for the levels.
        let made = [Write::AddGames(owed.games)];
        r.sent(1, &covered(&owed, &made));
        let left = r.owed(1).cloned().unwrap_or_default();
        assert_eq!(left.games, 0, "the next flush must not add the game again");
        assert_eq!(
            levels_json(&left.levels),
            "[0]",
            "the levels are still owed"
        );
        assert!(covered(&owed, &[]).is_empty());
    }

    #[test]
    fn what_was_sent_is_no_longer_owed_but_what_came_after_is() {
        let mut r = Records::default();
        r.joined(1, &progress(), false);
        r.reached(1, Level::L0);
        let sent = r.owed(1).cloned().unwrap_or_default();
        // While the writes were made he reached another level.
        r.reached(1, Level::L37);
        r.sent(1, &sent);
        let owed = r.owed(1).cloned().unwrap_or_default();
        assert_eq!(owed.games, 0);
        assert_eq!(levels_json(&owed.levels), "[37]");
    }
}

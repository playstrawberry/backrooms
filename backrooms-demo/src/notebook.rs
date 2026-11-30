//! The survey's notebook on the L key, pure: the values the game pushes to the market
//! script `user_interface` for each player, and the notes his party has found.
//!
//! - **The window is a file** (`ui/game/screens/notebook.json`): the key, `/notebook` and the
//!   buttons are the script's. The game only pushes the values its labels name (`placeholders/1`):
//!   `nb_stop` (the party's stop, once), `nb_member_1` to `_4` (a member's name, or his name and
//!   his state), `nb_notes` ("2 found", "None yet"), and for the levels' window `lock_l37`,
//!   `lock_l4` ("locked" while the level is locked; Level 0 never is).
//! - **Only what changed is sent**, and a value that no longer holds is cleared (a missing value
//!   hides its line). Nothing here talks to the server.
//! - **Never a place inside a level**: the party's stop and each member's state, nothing else.
//! - **The notes**: a note is found when a member of the party reads it (the Manila Room's, Level
//!   4's three, Level 188's notice). `/backrooms notes` reads the party's found notes again, in
//!   the reader's language.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::data::Id;
use crate::geom::{Level, Section};
use crate::lang::{self, Lang};
use crate::spectate::Stop;

/// The plugin that draws the windows and fills their values.
pub const UI_PLUGIN: &str = "user_interface";
/// A party has at most four members: the notebook has four lines.
pub const MEMBER_LINES: usize = 4;
/// The longest name written on a member's line (a Java name has at most 16 letters; a longer
/// Bedrock name is cut so his state still fits the line's ~150 pixels).
pub const NAME_LETTERS: usize = 16;

/// The language keys of the log's pages, in order.
pub const PAGE_LINES: [&str; 9] = [
    "backrooms.survey.page.1",
    "backrooms.survey.page.2",
    "backrooms.survey.page.3",
    "backrooms.survey.page.4",
    "backrooms.survey.page.5",
    "backrooms.survey.page.6",
    "backrooms.survey.page.7",
    "backrooms.survey.page.8",
    "backrooms.survey.page.9",
];

/// A note of the survey a party can find.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Note {
    /// The dead wanderer's note on the Manila Room's table (Level 0).
    Manila,
    /// One of the camp's three notes in Level 4 (`geom::L4_NOTES`' order).
    Camp(u8),
    /// The survey's notice on Level 188's arrival storey.
    Notice,
    /// A page of the survey's log (`survey::PAGES`), 1 to 9.
    Page(u8),
}

impl Note {
    /// Its lines in the language files, in order.
    #[must_use]
    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Manila => &crate::game::level0::NOTE,
            Self::Camp(i) => crate::level4::NOTES
                .get(usize::from(i))
                .map_or(&[], std::slice::from_ref),
            Self::Notice => &crate::game::city::NOTICE_LINES,
            Self::Page(n) => PAGE_LINES
                .get(usize::from(n).wrapping_sub(1))
                .map_or(&[], std::slice::from_ref),
        }
    }
}

/// How a member stands, as his line says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberState {
    /// He plays: his name alone.
    Playing,
    /// He has fallen and watches the party.
    Watching,
    /// He waits at his stop's exit for the rest of the party.
    AtExit,
}

/// **The one place a member's line gets its state.** `None`: his name alone. A new state (the
/// party rule's "at the exit") is one more arm here and one key in the language files.
#[must_use]
pub const fn member_suffix(state: MemberState) -> Option<&'static str> {
    match state {
        MemberState::Playing => None,
        MemberState::Watching => Some("backrooms.notebook.watching"),
        MemberState::AtExit => Some("backrooms.notebook.at_exit"),
    }
}

/// A member's line: "Wanderer_7", or "Deniz · watching".
#[must_use]
pub fn member_line(lang: Lang, name: &str, state: MemberState) -> String {
    let name: String = name.chars().take(NAME_LETTERS).collect();
    match member_suffix(state) {
        None => name,
        Some(key) => format!("{name} · {}", lang::text(lang, key, &[])),
    }
}

/// The language key of a stop's name on the party's line.
#[must_use]
pub const fn stop_key(stop: Stop) -> &'static str {
    match stop {
        Stop::Level(Level::L0) => "backrooms.notebook.stop.l0",
        Stop::Level(Level::L37) => "backrooms.notebook.stop.l37",
        Stop::Level(Level::L4) => "backrooms.notebook.stop.l4",
        Stop::Level(Level::L188) => "backrooms.notebook.stop.l188",
        Stop::Section(Section::EchoMaze) => "backrooms.notebook.stop.dark",
    }
}

/// The levels of the levels' window that can be locked, with their value's key.
pub const LOCKS: [(Level, &str); 2] = [(Level::L37, "lock_l37"), (Level::L4, "lock_l4")];
/// Every key the notebook pushes (the levels' window's too), so a key that no longer holds is
/// cleared.
pub const KEYS: [&str; 9] = [
    "nb_stop",
    "nb_member_1",
    "nb_member_2",
    "nb_member_3",
    "nb_member_4",
    "nb_notes",
    "lock_l0",
    "lock_l37",
    "lock_l4",
];

/// What a player's notebook shows, before the words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The party's stop; none while it is in no stop (the office).
    pub stop: Option<Stop>,
    /// The members, his own line first, at most [`MEMBER_LINES`].
    pub members: Vec<(String, MemberState)>,
    /// How many notes the party has found.
    pub notes: usize,
    /// The levels of [`LOCKS`] he may not enter yet.
    pub locked: Vec<Level>,
}

/// The values of `page` in `lang`, by key. A key left out is cleared.
#[must_use]
pub fn values(lang: Lang, page: &Page) -> BTreeMap<&'static str, String> {
    let mut out = BTreeMap::new();
    if let Some(stop) = page.stop {
        out.insert("nb_stop", lang::text(lang, stop_key(stop), &[]));
    }
    for (key, (name, state)) in KEYS[1..=MEMBER_LINES].iter().zip(&page.members) {
        out.insert(*key, member_line(lang, name, *state));
    }
    let notes = if page.notes == 0 {
        lang::text(lang, "backrooms.notebook.notes_none", &[])
    } else {
        let count = page.notes.to_string();
        lang::text(lang, "backrooms.notebook.notes_found", &[("count", &count)])
    };
    out.insert("nb_notes", notes);
    for (level, key) in LOCKS {
        if page.locked.contains(&level) {
            out.insert(key, lang::text(lang, "backrooms.notebook.locked", &[]));
        }
    }
    out
}

/// The `placeholders/1` message that takes `player`'s values from `old` to `new`: `set` for a
/// value that is new or changed, `clear` for one that went. `None` when nothing differs.
#[must_use]
pub fn message(
    player: &str,
    old: &BTreeMap<&'static str, String>,
    new: &BTreeMap<&'static str, String>,
) -> Option<String> {
    let mut out = String::from("placeholders/1\n");
    let mut any = false;
    for (key, value) in new {
        if old.get(key) != Some(value) {
            out.push_str(&format!("set\t{player}\t{key}\t{}\n", one_line(value)));
            any = true;
        }
    }
    for key in old.keys().filter(|k| !new.contains_key(*k)) {
        out.push_str(&format!("clear\t{player}\t{key}\n"));
        any = true;
    }
    any.then_some(out)
}

/// One value of one player: `set`, or `clear` with `None`.
#[must_use]
pub fn one_value(player: &str, key: &str, value: Option<&str>) -> String {
    match value {
        Some(v) => format!("placeholders/1\nset\t{player}\t{key}\t{}\n", one_line(v)),
        None => format!("placeholders/1\nclear\t{player}\t{key}\n"),
    }
}

/// A value is one field of one record: no tab, no line break, at most 256 characters.
fn one_line(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(256)
        .collect()
}

/// Whether `user_interface` took a `placeholders/1` message.
#[must_use]
pub fn accepted(answer: &[u8]) -> bool {
    answer.starts_with(b"placeholders/1\tok")
}

/// Who a set of found notes belongs to: a party's session, or a player alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Session(u64),
    Alone(Id),
}

impl Owner {
    #[must_use]
    pub const fn of(session: Option<u64>, id: Id) -> Self {
        match session {
            Some(s) => Self::Session(s),
            None => Self::Alone(id),
        }
    }
}

/// The notes each party (or lone player) has found in its run. Kept while the game runs; a server
/// restart starts every list empty.
#[derive(Debug, Default)]
pub struct Found {
    notes: HashMap<Owner, BTreeSet<Note>>,
}

impl Found {
    /// A member read `note`. `true` when it is new to his party.
    pub fn found(&mut self, owner: Owner, note: Note) -> bool {
        self.notes.entry(owner).or_default().insert(note)
    }

    /// The notes `owner` has found, in the path's order.
    #[must_use]
    pub fn of(&self, owner: Owner) -> Vec<Note> {
        self.notes
            .get(&owner)
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default()
    }

    /// Every owner with a list.
    #[must_use]
    pub fn owners(&self) -> Vec<Owner> {
        self.notes.keys().copied().collect()
    }

    /// A new run for a player alone: his list starts again.
    pub fn forget(&mut self, owner: Owner) {
        self.notes.remove(&owner);
    }

    /// Drops the lists of owners that are gone (a session without members, a lone player offline).
    pub fn retain(&mut self, keep: impl Fn(Owner) -> bool) {
        self.notes.retain(|owner, _| keep(*owner));
    }
}

/// The values each player was last sent, by player and his client's entity (a rejoin is a new
/// entity: everything is sent again, as `user_interface` forgets a player's values when he leaves).
#[derive(Debug, Default)]
pub struct Pushed {
    sent: HashMap<Id, (i32, BTreeMap<&'static str, String>)>,
}

impl Pushed {
    /// What `id` (as `entity`) was last sent; empty for a new join.
    #[must_use]
    pub fn of(&self, id: Id, entity: i32) -> BTreeMap<&'static str, String> {
        self.sent
            .get(&id)
            .filter(|(e, _)| *e == entity)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// `id` (as `entity`) now has `values`.
    pub fn set(&mut self, id: Id, entity: i32, values: BTreeMap<&'static str, String>) {
        self.sent.insert(id, (entity, values));
    }

    /// Forgets the players `online` no longer holds.
    pub fn retain(&mut self, online: impl Fn(Id) -> bool) {
        self.sent.retain(|id, _| online(*id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page {
            stop: Some(Stop::Level(Level::L37)),
            members: vec![
                ("Wanderer_7".into(), MemberState::Playing),
                ("Deniz".into(), MemberState::Watching),
            ],
            notes: 2,
            locked: vec![Level::L4],
        }
    }

    /// The design's lines (`design/platform-features.md`, the game's notebook): the stop once, a
    /// member's name alone or with "· watching", the notes' count, in each language.
    #[test]
    fn the_notebook_says_the_designs_words_in_each_language() {
        let en = values(Lang::En, &page());
        assert_eq!(en["nb_stop"], "Level 37");
        assert_eq!(en["nb_member_1"], "Wanderer_7");
        assert_eq!(en["nb_member_2"], "Deniz · watching");
        assert!(!en.contains_key("nb_member_3"), "no third member: no line");
        assert_eq!(en["nb_notes"], "2 found");
        assert_eq!(en["lock_l4"], "locked");
        assert!(!en.contains_key("lock_l37"), "an open level has no mark");
        assert!(!en.contains_key("lock_l0"), "Level 0 is never locked");
        let words = |lang| {
            let v = values(lang, &page());
            (
                v["nb_member_2"].clone(),
                v["nb_notes"].clone(),
                v["lock_l4"].clone(),
            )
        };
        assert_eq!(
            words(Lang::Fr),
            (
                "Deniz · regarde".into(),
                "2 trouvées".into(),
                "verrouillé".into()
            )
        );
        assert_eq!(
            words(Lang::Es),
            (
                "Deniz · mira".into(),
                "2 encontradas".into(),
                "bloqueado".into()
            )
        );
        assert_eq!(
            words(Lang::Tr),
            (
                "Deniz · izliyor".into(),
                "2 bulundu".into(),
                "kilitli".into()
            )
        );
        let none = Page { notes: 0, ..page() };
        for (lang, said) in [
            (Lang::En, "None yet"),
            (Lang::Fr, "Aucune encore"),
            (Lang::Es, "Ninguna aún"),
            (Lang::Tr, "Henüz yok"),
        ] {
            assert_eq!(values(lang, &none)["nb_notes"], said);
        }
    }

    /// Every stop has a plain name (no colour codes: the window draws our letters), and the
    /// office has none, so the party's line is hidden there.
    #[test]
    fn every_stop_has_a_plain_name_and_the_office_none() {
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for stop in Level::ALL
                .map(Stop::Level)
                .into_iter()
                .chain(Section::ALL.map(Stop::Section))
            {
                let name = lang::text(lang, stop_key(stop), &[]);
                assert!(!name.contains('&') && !name.is_empty(), "{stop:?}: {name}");
            }
        }
        let office = Page {
            stop: None,
            ..page()
        };
        assert!(!values(Lang::En, &office).contains_key("nb_stop"));
    }

    /// The words the notebook pushes are drawn with the window's letter sheet: every letter they
    /// use is in it (`ui/game/sheets/letters.json`), in every language.
    #[test]
    fn every_pushed_word_is_in_the_letter_sheet() {
        let sheet: serde_json::Value =
            serde_json::from_str(include_str!("../../ui/game/sheets/letters.json")).unwrap();
        let letters: String = sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        let mut keys: Vec<&str> = [
            "backrooms.notebook.watching",
            "backrooms.notebook.at_exit",
            "backrooms.notebook.locked",
            "backrooms.notebook.notes_none",
            "backrooms.notebook.notes_found",
        ]
        .to_vec();
        for stop in Level::ALL
            .map(Stop::Level)
            .into_iter()
            .chain(Section::ALL.map(Stop::Section))
        {
            keys.push(stop_key(stop));
        }
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for key in &keys {
                let text = lang::text(lang, key, &[("count", "2")]);
                for c in text.chars().filter(|c| *c != ' ') {
                    assert!(
                        letters.contains(c),
                        "{lang:?} {key}: '{c}' is not in the sheet"
                    );
                }
            }
        }
    }

    /// A member's state has one place: his name alone while he plays, his name and the state's
    /// word otherwise; a long name is cut so the state still fits.
    #[test]
    fn a_members_line_is_his_name_and_his_state() {
        assert_eq!(member_suffix(MemberState::Playing), None);
        // The member who waits at the exit (design/platform-features.md).
        for (lang, want) in [
            (Lang::En, "Mira · at the exit"),
            (Lang::Fr, "Mira · à la sortie"),
            (Lang::Es, "Mira · en la salida"),
            (Lang::Tr, "Mira · çıkışta"),
        ] {
            assert_eq!(member_line(lang, "Mira", MemberState::AtExit), want);
        }
        assert_eq!(
            member_line(Lang::En, "A_very_long_bedrock_name", MemberState::Watching),
            "A_very_long_bedr · watching"
        );
    }

    /// Only what changed is sent; what went is cleared; nothing at all when nothing differs.
    #[test]
    fn only_changes_are_sent_and_gone_values_are_cleared() {
        let old = values(Lang::En, &page());
        assert_eq!(message("u", &old, &old), None);
        let mut moved = page();
        moved.stop = Some(Stop::Level(Level::L4));
        moved.members.pop();
        moved.locked.clear();
        let new = values(Lang::En, &moved);
        let m = message("u", &old, &new).unwrap();
        assert_eq!(
            m,
            "placeholders/1\nset\tu\tnb_stop\tLevel 4\nclear\tu\tlock_l4\nclear\tu\tnb_member_2\n"
        );
        let first = message("u", &BTreeMap::new(), &new).unwrap();
        assert_eq!(
            first.lines().filter(|l| l.starts_with("set\t")).count(),
            new.len()
        );
        assert!(KEYS.iter().all(|k| k.len() <= 64));
    }

    /// A value is one field: a tab or a line break in it would break the record.
    #[test]
    fn a_value_never_breaks_its_record() {
        assert_eq!(
            one_value("u", "partners", Some("Mira\tDeniz\nPaco")),
            "placeholders/1\nset\tu\tpartners\tMira Deniz Paco\n"
        );
        assert_eq!(
            one_value("u", "partners", None),
            "placeholders/1\nclear\tu\tpartners\n"
        );
        assert!(accepted(b"placeholders/1\tok"));
        assert!(!accepted(b"placeholders/1\terror\tlimit"));
    }

    /// A rejoin is a new entity: everything is sent again.
    #[test]
    fn a_rejoin_gets_every_value_again() {
        let mut pushed = Pushed::default();
        let v = values(Lang::En, &page());
        pushed.set(1, 10, v.clone());
        assert_eq!(pushed.of(1, 10), v);
        assert!(pushed.of(1, 11).is_empty());
        pushed.retain(|id| id != 1);
        assert!(pushed.of(1, 10).is_empty());
    }

    /// A note is found once per party, kept in the path's order, each with its lines; a party that
    /// is gone loses its list.
    #[test]
    fn a_party_finds_each_note_once() {
        let mut found = Found::default();
        let party = Owner::of(Some(7), 1);
        assert!(found.found(party, Note::Notice));
        assert!(found.found(party, Note::Manila));
        assert!(!found.found(party, Note::Manila));
        assert!(found.found(party, Note::Camp(2)));
        assert_eq!(
            found.of(party),
            vec![Note::Manila, Note::Camp(2), Note::Notice]
        );
        assert_eq!(
            found.of(Owner::of(None, 1)),
            vec![],
            "alone is another list"
        );
        assert_eq!(Note::Manila.lines().len(), 6);
        assert_eq!(Note::Camp(1).lines(), &["backrooms.l4.note.1"]);
        assert_eq!(Note::Camp(9).lines().len(), 0);
        assert_eq!(Note::Notice.lines().len(), 3);
        found.retain(|o| o != party);
        assert!(found.of(party).is_empty());
    }
}

//! The game's windows of their own look, pure: the levels and the party's two questions
//! as `user_interface`'s inventory menus, sent by the game (`{"op": "open", ...}`), in place of
//! today's chest and dialog.
//!
//! - **The windows are the design's files** (`ui/game/screens/travel.json`, `party_choice.json`,
//!   `party_invitation.json`), built into the script: what the server owner copies to the data
//!   folder (the look's images and letters) and what the script sends are the same file. A screen a
//!   script sends runs nothing itself (the README: no `command`, `close`, `open`, `message`), so
//!   those fields are taken out and the click comes back to the game by its button's id.
//! - **A locked level keeps its button** and its click gives the reason, as today; on the plain
//!   chest (the look not shown yet) its item is a barrier and its line the reason.
//! - **A window that cannot be drawn** (`bad_look`: the data folder lacks the images) is sent again
//!   without its look; when `user_interface` is not there or refuses, the caller shows today's
//!   chest, dialog or form.
//! - Nothing here talks to the server.

use serde_json::{Map, Value, json};

use crate::data::Id;
use crate::geom::Level;
use crate::lang::{self, Lang};
use crate::notebook::Note;
use crate::screens::{Action, Screen};

pub use crate::notebook::UI_PLUGIN;

const TRAVEL: &str = include_str!("../../ui/game/screens/travel.json");
const PARTY_CHOICE: &str = include_str!("../../ui/game/screens/party_choice.json");
const PARTY_INVITATION: &str = include_str!("../../ui/game/screens/party_invitation.json");

/// What a file screen does that a script's screen may not (the README: "the same format as the
/// files, without `open`/`message`/`command`/`close`/`open_command`"; a key and an item are the
/// files' only).
const FILE_ONLY: [&str; 7] = [
    "open",
    "message",
    "command",
    "close",
    "open_command",
    "open_key",
    "open_item",
];

/// The window's id (the file's `id`, which every click names).
#[must_use]
pub const fn id(screen: Screen) -> &'static str {
    match screen {
        Screen::Travel => "travel",
        Screen::Choice {
            leader_choice: true,
            ..
        } => "party_choice",
        Screen::Choice {
            leader_choice: false,
            ..
        } => "party_invitation",
    }
}

const fn file(screen: Screen) -> &'static str {
    match screen {
        Screen::Travel => TRAVEL,
        Screen::Choice {
            leader_choice: true,
            ..
        } => PARTY_CHOICE,
        Screen::Choice {
            leader_choice: false,
            ..
        } => PARTY_INVITATION,
    }
}

/// The travel window's buttons and their levels.
const LEVEL_BUTTONS: [(&str, Level); 3] =
    [("l0", Level::L0), ("l37", Level::L37), ("l4", Level::L4)];

/// What a button of `screen` does; `None` for a button it does not have.
#[must_use]
pub fn action(screen: Screen, button: &str) -> Option<Action> {
    match screen {
        Screen::Travel => match button {
            "exit" => Some(Action::Exit),
            _ => LEVEL_BUTTONS
                .iter()
                .find(|(b, _)| *b == button)
                .map(|(_, level)| Action::Travel(*level)),
        },
        Screen::Choice {
            leader_choice,
            leader,
            request,
        } => {
            let yes = match button {
                "yes" => true,
                "no" => false,
                _ => return None,
            };
            Some(Action::Answer {
                leader_choice,
                leader,
                request,
                yes,
            })
        }
    }
}

/// A text of the language files as plain words (a chest's tooltip line is plain: no `&` codes).
pub fn plain(lang: Lang, key: &str) -> String {
    let raw = lang::text(lang, key, &[]);
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// The screen the game sends to `lang`'s player: the file's, without what only a file may do, with
/// the levels in `locked` marked (a barrier and the reason on the plain chest), and without its
/// `look` when `with_look` is false.
///
/// # Panics
/// Never for the files built in (a test reads each one).
#[must_use]
pub fn screen(screen: Screen, lang: Lang, locked: &[Level], with_look: bool) -> Value {
    let mut s: Map<String, Value> =
        serde_json::from_str(file(screen)).expect("the window files are JSON objects");
    for key in FILE_ONLY {
        s.remove(key);
    }
    if !with_look {
        s.remove("look");
    }
    if let Some(Value::Array(buttons)) = s.get_mut("buttons") {
        for b in buttons.iter_mut().filter_map(Value::as_object_mut) {
            for key in FILE_ONLY {
                b.remove(key);
            }
            let locked_level = LEVEL_BUTTONS.iter().find(|(id, level)| {
                b.get("id").and_then(Value::as_str) == Some(*id) && locked.contains(level)
            });
            if locked_level.is_some() {
                b.insert("item".into(), json!("minecraft:barrier"));
                b.insert(
                    "tooltip".into(),
                    json!(plain(lang, "backrooms.previous_level_required")),
                );
            }
        }
    }
    Value::Object(s)
}

/// The request that opens `screen` for `player` (his uuid).
#[must_use]
pub fn open_request(player: &str, screen: &Value) -> String {
    json!({"op": "open", "player": player, "screen": screen}).to_string()
}

/// The request that takes the game's window off `player`'s screen.
#[must_use]
pub fn close_request(player: &str) -> String {
    json!({"op": "close", "player": player}).to_string()
}

/// What `user_interface` answered to an open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// Shown (as a chest, or a form on Bedrock).
    Shown,
    /// The look cannot be drawn on this server (its images are not in the data folder): send it
    /// again without its look.
    BadLook,
    /// Refused, or not an answer: the caller shows today's menu.
    Refused(String),
}

/// Reads the answer to `{"op": "open"}`.
#[must_use]
pub fn opened(answer: &[u8]) -> Opened {
    let Ok(v) = serde_json::from_slice::<Value>(answer) else {
        return Opened::Refused("not an answer".into());
    };
    if v.get("ok") == Some(&Value::Bool(true)) {
        return Opened::Shown;
    }
    let error = v
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("refused")
        .to_owned();
    if error.starts_with("bad_look") {
        Opened::BadLook
    } else {
        Opened::Refused(error)
    }
}

/// A click or a close on one of the game's windows, as `user_interface` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Click {
        player: Id,
        screen: String,
        button: String,
    },
    /// `reason`: `player` (Esc), `replaced`, `quit`, `request` (a script's close) or `invalid`.
    Close {
        player: Id,
        screen: String,
        reason: String,
    },
}

impl Event {
    #[must_use]
    pub const fn player(&self) -> Id {
        match self {
            Self::Click { player, .. } | Self::Close { player, .. } => *player,
        }
    }

    #[must_use]
    pub fn screen(&self) -> &str {
        match self {
            Self::Click { screen, .. } | Self::Close { screen, .. } => screen,
        }
    }
}

/// Reads an event of a window; anything else (a page's event, another script's, a malformed
/// message) is `None`. The game still checks it against the window the player has open.
#[must_use]
pub fn event(message: &[u8]) -> Option<Event> {
    let v: Value = serde_json::from_slice(message).ok()?;
    let screen = v.get("screen")?.as_str()?.to_owned();
    let player = crate::data::parse_id(v.get("player")?.as_str()?)?;
    match v.get("event")?.as_str()? {
        "click" => Some(Event::Click {
            player,
            screen,
            button: v.get("button")?.as_str()?.to_owned(),
        }),
        "close" => Some(Event::Close {
            player,
            screen,
            reason: v
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------- the notes

const NOTE_MANILA: &str = include_str!("../../ui/game/screens/note_manila.json");
const NOTE_CAMP: [&str; 3] = [
    include_str!("../../ui/game/screens/note_camp_0.json"),
    include_str!("../../ui/game/screens/note_camp_1.json"),
    include_str!("../../ui/game/screens/note_camp_2.json"),
];
const NOTE_NOTICE: &str = include_str!("../../ui/game/screens/note_notice.json");
const NOTE_PAGES: [&str; 9] = [
    include_str!("../../ui/game/screens/note_page_1.json"),
    include_str!("../../ui/game/screens/note_page_2.json"),
    include_str!("../../ui/game/screens/note_page_3.json"),
    include_str!("../../ui/game/screens/note_page_4.json"),
    include_str!("../../ui/game/screens/note_page_5.json"),
    include_str!("../../ui/game/screens/note_page_6.json"),
    include_str!("../../ui/game/screens/note_page_7.json"),
    include_str!("../../ui/game/screens/note_page_8.json"),
    include_str!("../../ui/game/screens/note_page_9.json"),
];
const PAGE_IDS: [&str; 9] = [
    "note_page_1",
    "note_page_2",
    "note_page_3",
    "note_page_4",
    "note_page_5",
    "note_page_6",
    "note_page_7",
    "note_page_8",
    "note_page_9",
];

/// The note's window id (its file's `id`, which its clicks name); `None` for a note the game
/// does not have.
#[must_use]
pub fn note_id(note: Note) -> Option<&'static str> {
    match note {
        Note::Manila => Some("note_manila"),
        Note::Camp(0) => Some("note_camp_0"),
        Note::Camp(1) => Some("note_camp_1"),
        Note::Camp(2) => Some("note_camp_2"),
        Note::Camp(_) => None,
        Note::Notice => Some("note_notice"),
        Note::Page(n) => PAGE_IDS.get(usize::from(n).wrapping_sub(1)).copied(),
    }
}

fn note_file(note: Note) -> Option<Map<String, Value>> {
    let raw = match note {
        Note::Manila => NOTE_MANILA,
        Note::Camp(i) => NOTE_CAMP.get(usize::from(i))?,
        Note::Notice => NOTE_NOTICE,
        Note::Page(n) => NOTE_PAGES.get(usize::from(n).wrapping_sub(1))?,
    };
    serde_json::from_str(raw).ok()
}

/// The note's sheet as the game sends it: its file (one `close` button over the 54 slots, the
/// sheet as its look, its words drawn from the language files), without what only a file may do.
/// `None` for a note the game does not have.
#[must_use]
pub fn note_sheet(note: Note) -> Option<Value> {
    let mut s = note_file(note)?;
    for key in FILE_ONLY {
        s.remove(key);
    }
    if let Some(Value::Array(buttons)) = s.get_mut("buttons") {
        for b in buttons.iter_mut().filter_map(Value::as_object_mut) {
            for key in FILE_ONLY {
                b.remove(key);
            }
        }
    }
    Some(Value::Object(s))
}

const fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Fr => "fr",
        Lang::Es => "es",
        Lang::Tr => "tr",
    }
}

/// The note's window title in `lang` (English when the file lacks it).
#[must_use]
pub fn note_title(note: Note, lang: Lang) -> String {
    let Some(file) = note_file(note) else {
        return String::new();
    };
    match file.get("title") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Object(t)) => t
            .get(code(lang))
            .or_else(|| t.get("en"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

/// The note's lines of the language files in `lang`, as they are read today, colour codes out.
#[must_use]
pub fn note_lines(note: Note, lang: Lang) -> Vec<String> {
    note.lines().iter().map(|key| plain(lang, key)).collect()
}

/// The note's words where the sheet cannot show: a `notice` (a native dialog on Java, a form on
/// Bedrock) with the window's title and the note's lines, under the window's id, so its click is
/// the note's.
#[must_use]
pub fn note_notice(note: Note, lang: Lang) -> Option<Value> {
    let id = note_id(note)?;
    Some(json!({
        "id": id,
        "kind": "notice",
        "title": note_title(note, lang),
        "body": note_lines(note, lang),
    }))
}

/// How a note was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteShown {
    /// Its sheet of paper.
    Sheet,
    /// `user_interface`'s notice of its words.
    Notice,
    /// `user_interface` is not there or refused both: the game shows its own notice.
    NotShown,
}

/// Shows `note` to `player` (his uuid) through `ask` (one request to `user_interface`, `None` when
/// it is not on the server): the sheet to a Java player; the notice to a Bedrock player (the look
/// is the Java client's), and where the sheet cannot show (`bad_look`, refused).
pub fn show_note(
    player: &str,
    note: Note,
    lang: Lang,
    java: bool,
    ask: &mut dyn FnMut(&str) -> Option<Opened>,
) -> NoteShown {
    if java && let Some(sheet) = note_sheet(note) {
        match ask(&open_request(player, &sheet)) {
            Some(Opened::Shown) => return NoteShown::Sheet,
            None => return NoteShown::NotShown,
            Some(Opened::BadLook | Opened::Refused(_)) => {}
        }
    }
    let Some(notice) = note_notice(note, lang) else {
        return NoteShown::NotShown;
    };
    match ask(&open_request(player, &notice)) {
        Some(Opened::Shown) => NoteShown::Notice,
        _ => NoteShown::NotShown,
    }
}

/// The note after `current` among `found` (in their order); `None` after the last.
#[must_use]
pub fn next_note(found: &[Note], current: Note) -> Option<Note> {
    let at = found.iter().position(|n| *n == current)?;
    found.get(at + 1).copied()
}

/// What an event on an open note does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteStep {
    /// Not the note's, or not his doing.
    Ignore,
    /// Put down: `close` when the game takes the window off his screen (a click; Esc closed it).
    Done { close: bool },
    /// Read the notes again: the next note found.
    Next(Note),
}

/// What `event` does to the note `open` shows (`again`: opened by Read the notes again, over the
/// party's `found` notes). Its one button (a sheet's `close`, a notice's OK) puts it down or turns
/// to the next; Esc puts it down; the game's own close and another window taking its place are
/// not his.
#[must_use]
pub fn note_step(open: Note, again: bool, found: &[Note], event: &Event) -> NoteStep {
    if note_id(open) != Some(event.screen()) {
        return NoteStep::Ignore;
    }
    match event {
        Event::Close { reason, .. } => {
            if matches!(reason.as_str(), "request" | "replaced") {
                NoteStep::Ignore
            } else {
                NoteStep::Done { close: false }
            }
        }
        Event::Click { .. } => match again.then(|| next_note(found, open)).flatten() {
            Some(next) => NoteStep::Next(next),
            None => NoteStep::Done { close: true },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: [Note; 5] = [
        Note::Manila,
        Note::Camp(0),
        Note::Camp(1),
        Note::Camp(2),
        Note::Notice,
    ];

    /// The right click: each note's window is its file, sent as it is (one `close`
    /// over all 54 slots, no tooltips, its look), with nothing only a file may do.
    #[test]
    fn each_note_is_its_sheet() {
        let ids: Vec<&str> = NOTES.iter().map(|n| note_id(*n).unwrap()).collect();
        assert_eq!(
            ids,
            [
                "note_manila",
                "note_camp_0",
                "note_camp_1",
                "note_camp_2",
                "note_notice"
            ]
        );
        assert_eq!(note_id(Note::Camp(3)), None);
        assert_eq!(note_sheet(Note::Camp(3)), None);
        for note in NOTES {
            let s = note_sheet(note).unwrap();
            assert_eq!(s["id"], note_id(note).unwrap());
            assert_eq!(s["kind"], "menu");
            assert_eq!(s["rows"], 6);
            assert_eq!(s["tooltips"], false);
            assert!(s.get("look").is_some(), "{note:?}: the sheet is its look");
            let buttons = s["buttons"].as_array().unwrap();
            assert_eq!(buttons.len(), 1);
            assert_eq!(buttons[0]["id"], "close");
            assert_eq!(buttons[0]["slots"].as_array().unwrap().len(), 54);
            let text = s.to_string();
            for key in FILE_ONLY {
                assert!(!text.contains(&format!("\"{key}\":")), "{note:?}: {key}");
            }
        }
    }

    /// A Java player gets the sheet; the page is not asked for twice and no notice follows.
    #[test]
    fn a_java_player_gets_the_sheet() {
        for note in NOTES {
            let mut asked = Vec::new();
            let shown = show_note("u", note, Lang::Fr, true, &mut |r: &str| {
                asked.push(r.to_owned());
                Some(Opened::Shown)
            });
            assert_eq!(shown, NoteShown::Sheet);
            assert_eq!(asked.len(), 1);
            assert_eq!(
                asked[0],
                open_request("u", &note_sheet(note).unwrap()),
                "{note:?}"
            );
        }
    }

    /// Where the sheet cannot show, the same words as a `notice`: a Bedrock player always, a
    /// look this server cannot draw, `user_interface` refusing. Without `user_interface`, nothing
    /// more is asked of it (the game shows its own notice).
    #[test]
    fn where_the_sheet_cannot_show_a_notice() {
        let notice = |note| open_request("u", &note_notice(note, Lang::Tr).unwrap());
        let run = |java: bool, first: Option<Opened>| {
            let mut asked = Vec::new();
            let shown = show_note("u", Note::Manila, Lang::Tr, java, &mut |r: &str| {
                asked.push(r.to_owned());
                if asked.len() == 1 {
                    first.clone()
                } else {
                    Some(Opened::Shown)
                }
            });
            (shown, asked)
        };
        let (shown, asked) = run(false, Some(Opened::Shown));
        assert_eq!(shown, NoteShown::Notice, "Bedrock");
        assert_eq!(asked, [notice(Note::Manila)]);
        let sheet = open_request("u", &note_sheet(Note::Manila).unwrap());
        for first in [Some(Opened::BadLook), Some(Opened::Refused("busy".into()))] {
            let (shown, asked) = run(true, first.clone());
            assert_eq!(shown, NoteShown::Notice, "{first:?}");
            assert_eq!(asked, [sheet.clone(), notice(Note::Manila)]);
        }
        let (shown, asked) = run(true, None);
        assert_eq!(shown, NoteShown::NotShown, "no user_interface");
        assert_eq!(asked.len(), 1);
        let mut refused = |_: &str| Some(Opened::Refused("no".into()));
        assert_eq!(
            show_note("u", Note::Notice, Lang::En, false, &mut refused),
            NoteShown::NotShown
        );
    }

    /// The notice: the window's title in the player's language and the note's lines of the
    /// language files, colour codes out; the same id, so its click is the note's.
    #[test]
    fn the_notice_is_the_title_and_the_lines() {
        for note in NOTES {
            for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
                let n = note_notice(note, lang).unwrap();
                assert_eq!(n["id"], note_id(note).unwrap());
                assert_eq!(n["kind"], "notice");
                let sheet = note_sheet(note).unwrap();
                let code = ["en", "fr", "es", "tr"][lang as usize];
                assert_eq!(n["title"], sheet["title"][code], "{note:?} {code}");
                assert_eq!(n["title"], note_title(note, lang));
                let body: Vec<&str> = n["body"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| l.as_str().unwrap())
                    .collect();
                assert_eq!(body.len(), note.lines().len());
                assert_eq!(body, note_lines(note, lang));
                for (line, key) in body.iter().zip(note.lines()) {
                    assert!(!line.is_empty() && !line.contains('&'), "{line}");
                    assert_eq!(*line, plain(lang, key));
                }
            }
        }
        assert_eq!(
            note_lines(Note::Notice, Lang::En)[0],
            "Stay out of the open when the music plays."
        );
        assert_eq!(note_notice(Note::Camp(7), Lang::En), None);
    }

    /// The `close` button and Esc put the sheet down; the game's own close and another window
    /// taking its place are not his; another window's event is not the note's.
    #[test]
    fn closing_a_note() {
        let uuid = "00000000-0000-0000-0000-000000000007";
        let ev = |json: String| event(json.as_bytes()).unwrap();
        let click = |screen: &str, button: &str| {
            ev(format!(
                r#"{{"event": "click", "player": "{uuid}", "screen": "{screen}", "button": "{button}"}}"#
            ))
        };
        let close = |screen: &str, reason: &str| {
            ev(format!(
                r#"{{"event": "close", "player": "{uuid}", "screen": "{screen}", "reason": "{reason}"}}"#
            ))
        };
        let found = [Note::Manila, Note::Camp(1)];
        assert_eq!(
            note_step(Note::Manila, false, &found, &click("note_manila", "close")),
            NoteStep::Done { close: true }
        );
        assert_eq!(
            note_step(Note::Manila, false, &found, &close("note_manila", "player")),
            NoteStep::Done { close: false }
        );
        assert_eq!(
            note_step(Note::Manila, false, &found, &close("note_manila", "quit")),
            NoteStep::Done { close: false }
        );
        for reason in ["request", "replaced"] {
            assert_eq!(
                note_step(Note::Manila, true, &found, &close("note_manila", reason)),
                NoteStep::Ignore
            );
        }
        assert_eq!(
            note_step(Note::Manila, false, &found, &click("note_camp_1", "close")),
            NoteStep::Ignore
        );
        assert_eq!(
            note_step(Note::Camp(1), false, &found, &click("travel", "l0")),
            NoteStep::Ignore
        );
        // A notice's OK button: whatever its id, its click puts it down.
        assert_eq!(
            note_step(Note::Notice, false, &[], &click("note_notice", "ok")),
            NoteStep::Done { close: true }
        );
    }

    /// Read the notes again: a click turns to the next note found, the last one's click closes;
    /// Esc ends the reading.
    #[test]
    fn reading_the_notes_again() {
        let uuid = "00000000-0000-0000-0000-000000000007";
        let click = |screen: &str| {
            event(
                format!(
                    r#"{{"event": "click", "player": "{uuid}", "screen": "{screen}", "button": "close"}}"#
                )
                .as_bytes(),
            )
            .unwrap()
        };
        let found = [Note::Manila, Note::Camp(2), Note::Notice];
        assert_eq!(next_note(&found, Note::Manila), Some(Note::Camp(2)));
        assert_eq!(next_note(&found, Note::Camp(2)), Some(Note::Notice));
        assert_eq!(next_note(&found, Note::Notice), None);
        assert_eq!(next_note(&[], Note::Manila), None);
        assert_eq!(
            note_step(Note::Manila, true, &found, &click("note_manila")),
            NoteStep::Next(Note::Camp(2))
        );
        assert_eq!(
            note_step(Note::Camp(2), true, &found, &click("note_camp_2")),
            NoteStep::Next(Note::Notice)
        );
        assert_eq!(
            note_step(Note::Notice, true, &found, &click("note_notice")),
            NoteStep::Done { close: true }
        );
        let esc = event(
            format!(r#"{{"event": "close", "player": "{uuid}", "screen": "note_manila", "reason": "player"}}"#)
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(
            note_step(Note::Manila, true, &found, &esc),
            NoteStep::Done { close: false }
        );
    }

    const CHOICE: Screen = Screen::Choice {
        leader_choice: true,
        leader: 7,
        request: 3,
    };
    const INVITATION: Screen = Screen::Choice {
        leader_choice: false,
        leader: 7,
        request: 3,
    };

    /// Every window is its file, with nothing only a file may do, and every button of it does what
    /// today's menu does (the design: the clicks come back as `l0`, `l37`, `l4`, `exit`, `yes`,
    /// `no`).
    #[test]
    fn each_window_is_its_file_and_each_button_its_action() {
        for (screen, buttons) in [
            (Screen::Travel, vec!["l0", "l37", "l4", "exit"]),
            (CHOICE, vec!["yes", "no"]),
            (INVITATION, vec!["yes", "no"]),
        ] {
            let s = super::screen(screen, Lang::En, &[], true);
            assert_eq!(s["id"], id(screen));
            assert_eq!(s["kind"], "menu");
            assert_eq!(s["rows"], 6);
            assert!(
                s.get("look").is_some(),
                "{}: the look goes with it",
                id(screen)
            );
            let ids: Vec<&str> = s["buttons"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b["id"].as_str().unwrap())
                .collect();
            assert_eq!(ids, buttons);
            let text = s.to_string();
            for key in FILE_ONLY {
                assert!(
                    !text.contains(&format!("\"{key}\":")),
                    "{}: {key}",
                    id(screen)
                );
            }
            for b in &buttons {
                assert!(action(screen, b).is_some(), "{}: {b}", id(screen));
            }
            assert_eq!(action(screen, "nothing"), None);
            assert!(
                super::screen(screen, Lang::En, &[], false)
                    .get("look")
                    .is_none()
            );
        }
        assert_eq!(
            action(Screen::Travel, "l37"),
            Some(Action::Travel(Level::L37))
        );
        assert_eq!(action(Screen::Travel, "exit"), Some(Action::Exit));
        assert_eq!(
            action(INVITATION, "no"),
            Some(Action::Answer {
                leader_choice: false,
                leader: 7,
                request: 3,
                yes: false
            })
        );
        assert!(
            open_request("u", &super::screen(CHOICE, Lang::En, &[], true))
                .starts_with(r#"{"op":"open","player":"u","screen":{"#)
        );
        assert_eq!(close_request("u"), r#"{"op":"close","player":"u"}"#);
    }

    /// A locked level keeps its button; on the plain chest it is a barrier with the reason, in the
    /// player's language and without colour codes.
    #[test]
    fn a_locked_level_shows_its_reason() {
        let s = super::screen(Screen::Travel, Lang::Tr, &[Level::L4], true);
        let b = |id: &str| {
            s["buttons"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["id"] == id)
                .unwrap()
                .clone()
        };
        assert_eq!(b("l4")["item"], "minecraft:barrier");
        let reason = b("l4")["tooltip"].as_str().unwrap().to_owned();
        assert!(!reason.is_empty() && !reason.contains('&'), "{reason}");
        assert_eq!(reason, plain(Lang::Tr, "backrooms.previous_level_required"));
        assert_ne!(b("l37")["item"], "minecraft:barrier");
        assert_eq!(
            b("l4")["model"],
            "minecraft:air",
            "the look still draws the panel"
        );
    }

    /// The answers: shown, a look this server cannot draw (sent again without it), or refused.
    #[test]
    fn the_answers_to_an_open() {
        assert_eq!(
            opened(br#"{"ok": true, "shown_as": "chest"}"#),
            Opened::Shown
        );
        assert_eq!(
            opened(br#"{"ok": false, "error": "bad_look: there is no image notebook"}"#),
            Opened::BadLook
        );
        assert_eq!(
            opened(br#"{"ok": false, "error": "busy"}"#),
            Opened::Refused("busy".into())
        );
        assert!(matches!(opened(b"nope"), Opened::Refused(_)));
    }

    /// The events of a window; a page's event (the death bar's) is not one.
    #[test]
    fn the_events_of_a_window() {
        let uuid = "00000000-0000-0000-0000-000000000007";
        let id = crate::data::parse_id(uuid).unwrap();
        let click = format!(
            r#"{{"event": "click", "player": "{uuid}", "screen": "travel", "button": "l0"}}"#
        );
        assert_eq!(
            event(click.as_bytes()),
            Some(Event::Click {
                player: id,
                screen: "travel".into(),
                button: "l0".into()
            })
        );
        let close = format!(
            r#"{{"event": "close", "player": "{uuid}", "screen": "party_choice", "reason": "player"}}"#
        );
        assert_eq!(
            event(close.as_bytes()).map(|e| (e.player(), e.screen().to_owned())),
            Some((id, "party_choice".into()))
        );
        let page = format!(
            r#"{{"event": "page_click", "player": "{uuid}", "page": "backrooms_death", "element": "lobby", "generation": 1}}"#
        );
        assert_eq!(event(page.as_bytes()), None);
        assert_eq!(
            event(br#"{"event": "click", "player": "x", "screen": "travel", "button": "l0"}"#),
            None
        );
    }
}

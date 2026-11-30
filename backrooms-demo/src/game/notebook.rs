//! The survey's notebook on the server: the values its window shows, the notes a party
//! has found, and `/backrooms notes`. The window, its key (L) and `/notebook` are the market
//! script `user_interface`'s (`ui/game/`); the rules are in [`crate::notebook`].
//!
//! - **Each tick**: the windows' clicks and closes that came (`menu::window_event`).
//! - **Once a second**: each online player's values are made again and only what differs is sent,
//!   one `placeholders/1` message for a player whose values changed (none when nothing did). So a
//!   change anywhere (a member falls, the party moves on, a note is read, a level opens) reaches the
//!   window within a second without a hook in the game's flow, and a rejoin gets every value
//!   again. When `user_interface` does not take them (not on the server), nothing is sent for 30 s.
//! - **On an event**: a member reads a note (`found_at`, `show_note`: its sheet);
//!   `/backrooms notes`; a click or Esc on a note's window (`note_event`).

use strawberry_plugin_api::forms::SimpleFormBuilder;
use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::ipc;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Server};

use super::{Area, Game, Menu, host};
use crate::data::{Id, id_to_string};
use crate::edition::{self, Edition};
use crate::geom::Level;
use crate::notebook::{self as nb, MemberState, Note, Owner, Page};
use crate::windows::{self, NoteShown};

/// The values are looked at once a second.
pub const PERIOD: u64 = 20;
/// `user_interface` did not take them: again in 30 s.
pub const QUIET: u64 = 600;

/// Whose list of notes `id` reads and writes: his party's, or his own when he plays alone.
fn owner(g: &Game, id: Id) -> Owner {
    Owner::of(g.parties.session_of(id), id)
}

/// The stop `id`'s party is in: his own, or (in the office, on a seat kept) the first member's.
pub fn party_stop(g: &Game, id: Id) -> Option<crate::spectate::Stop> {
    g.area(id).stop().or_else(|| {
        g.parties
            .session_members(id)
            .iter()
            .find_map(|m| g.area(*m).stop())
    })
}

/// What `id`'s notebook shows now.
fn page(g: &Game, id: Id) -> Page {
    let members = g.parties.session_members(id);
    let stop = party_stop(g, id);
    let members = members
        .into_iter()
        .take(nb::MEMBER_LINES)
        .map(|m| {
            let state = if g.is_fallen(m) || g.spectators.is_spectating(m) {
                MemberState::Watching
            } else if super::one_stop::waiting_at_exit(g, m) {
                MemberState::AtExit
            } else {
                MemberState::Playing
            };
            (g.name_of(m).unwrap_or_default(), state)
        })
        .collect();
    Page {
        stop,
        members,
        notes: g.notes.of(owner(g, id)).len(),
        locked: nb::LOCKS
            .iter()
            .map(|(level, _)| *level)
            .filter(|level| !g.can_access(id, *level))
            .collect(),
    }
}

/// Sends one `placeholders/1` message. `false` when `user_interface` is not there or refused it.
pub fn send(message: &str) -> bool {
    match ipc::send_ipc_message(nb::UI_PLUGIN, message.as_bytes()) {
        Ok(Ok(answer)) => nb::accepted(&answer),
        _ => false,
    }
}

/// Sends `id` what differs from what he was last sent. `false`: `user_interface` did not take it.
pub fn push(g: &mut Game, id: Id) -> bool {
    let Some(o) = g.online.get(&id) else {
        return true;
    };
    let (entity, lang) = (o.entity_id, o.lang);
    let new = nb::values(lang, &page(g, id));
    let old = g.notebook.of(id, entity);
    let Some(message) = nb::message(&id_to_string(id), &old, &new) else {
        return true;
    };
    if !send(&message) {
        return false;
    }
    g.notebook.set(id, entity, new);
    true
}

/// One tick: the windows' events; once a second, the values that changed.
pub fn tick(g: &mut Game, server: &Server) {
    for event in std::mem::take(&mut g.window_events) {
        if !note_event(g, server, &event) {
            super::menu::window_event(g, server, event);
        }
    }
    if g.tick % PERIOD != 0 {
        return;
    }
    forget_gone(g);
    if g.tick < g.ui_quiet_until || g.online.is_empty() {
        return;
    }
    let ids: Vec<Id> = g.online.keys().copied().collect();
    for id in ids {
        if !push(g, id) {
            g.ui_quiet_until = g.tick + QUIET;
            return;
        }
    }
}

/// Forgets what belongs to nobody any more: the sent values of a player who left, the notes of a
/// party without members and of a lone player who left without a kept run.
fn forget_gone(g: &mut Game) {
    let online: std::collections::HashSet<Id> = g.online.keys().copied().collect();
    g.notebook.retain(|id| online.contains(&id));
    let keep: std::collections::HashSet<Owner> = g
        .notes
        .owners()
        .into_iter()
        .filter(|o| match *o {
            Owner::Session(s) => g.parties.has_session(s),
            Owner::Alone(id) => online.contains(&id) || g.has_seat(id),
        })
        .collect();
    g.notes.retain(|o| keep.contains(&o));
}

/// A right click of a member on a block: the note there, if any, is found by his party, and
/// returned (the game opens its window).
pub fn found_at(g: &mut Game, id: Id, area: Area, (x, y, z): (i32, i32, i32)) -> Option<Note> {
    let note = match area {
        Area::Level(Level::L0) if crate::manila::note_at(x, y, z) => Some(Note::Manila),
        Area::Level(Level::L4) => crate::level4::note_at((x, y, z))
            .and_then(|i| u8::try_from(i).ok())
            .map(Note::Camp),
        Area::Level(Level::L188) if super::city::is_notice((x, y, z)) => Some(Note::Notice),
        _ => None,
    }?;
    let owner = owner(g, id);
    g.notes.found(owner, note);
    Some(note)
}

/// Opens `note` on `id`'s screen as its sheet of paper, with the page-turn sound; where
/// the sheet cannot show, its words as a notice (`windows::show_note`); without `user_interface`,
/// the game's own notice. `again`: from Read the notes again (a click turns to the next). Nothing
/// goes to chat.
pub fn show_note(g: &mut Game, p: &Player, id: Id, note: Note, again: bool) {
    host::sound_at(p, Sound::ItemBookPageTurn, 0.6, 1.0);
    if open_note(g, id, note, again) == NoteShown::NotShown {
        let lang = g.lang(id);
        own_notice(
            p,
            &windows::note_title(note, lang),
            &windows::note_lines(note, lang),
        );
    }
}

/// `note` as `user_interface`'s window (the sheet, or its notice); the window he has open is then
/// the note's.
fn open_note(g: &mut Game, id: Id, note: Note, again: bool) -> NoteShown {
    let lang = g.lang(id);
    let java = g.edition(id) == Edition::Java;
    let player = id_to_string(id);
    let shown = windows::show_note(&player, note, lang, java, &mut |request| {
        let answer = ask_ui(request);
        if let Some(windows::Opened::Refused(why)) = &answer {
            refused(windows::note_id(note).unwrap_or("note"), why);
        }
        answer
    });
    if let Some(o) = g.online.get_mut(&id) {
        o.menu = if shown == NoteShown::NotShown {
            Menu::None
        } else {
            Menu::Note { note, again }
        };
    }
    shown
}

/// One request to `user_interface`; `None` when it is not on the server.
fn ask_ui(request: &str) -> Option<windows::Opened> {
    match ipc::send_ipc_message(nb::UI_PLUGIN, request.as_bytes()) {
        Ok(Ok(answer)) => Some(windows::opened(&answer)),
        Ok(Err(e)) => Some(windows::Opened::Refused(e)),
        Err(()) => None,
    }
}

/// The game's own notice, without `user_interface`: a native dialog on Java, a form on Bedrock.
fn own_notice(p: &Player, title: &str, lines: &[String]) {
    use strawberry_plugin_api::java_dialog::{Dialog, DialogBody, DialogType};
    let body = lines.join("\n");
    if let Some(java) = edition::java(p) {
        java.show_dialog(Dialog {
            title: TextComponent::text(title),
            type_: DialogType::Notice,
            body: vec![DialogBody::PlainMessage(TextComponent::text(&body))],
            inputs: Vec::new(),
            buttons: Vec::new(),
            links: Vec::new(),
            after_action: None,
            can_close_with_escape: true,
            external_title: None,
        });
        return;
    }
    let form =
        SimpleFormBuilder::new(TextComponent::text(title), TextComponent::text(&body)).build();
    let _ = edition::open_form(p, form);
}

/// `/backrooms notes` (the notebook's Read the notes again): the notes his party has found, one
/// window after another in his language; "None yet" as before. Without
/// `user_interface`, all of them in the game's own notice.
pub fn read(g: &mut Game, p: &Player, id: Id) {
    let lang = g.lang(id);
    let notes = g.notes.of(owner(g, id));
    let Some(first) = notes.first().copied() else {
        host::say(p, lang, "backrooms.notebook.read_none", &[]);
        return;
    };
    host::sound_at(p, Sound::ItemBookPageTurn, 0.6, 1.0);
    if open_note(g, id, first, true) != NoteShown::NotShown {
        return;
    }
    let mut lines = Vec::new();
    for note in &notes {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(windows::note_title(*note, lang));
        lines.extend(windows::note_lines(*note, lang));
    }
    own_notice(
        p,
        &windows::plain(lang, "backrooms.notebook.read_title"),
        &lines,
    );
}

/// An event on the note `id` has open: the click turns to the next (Read the notes
/// again) or puts it down, Esc puts it down. `false`: he has no note open (another window's).
fn note_event(g: &mut Game, server: &Server, event: &windows::Event) -> bool {
    let id = event.player();
    let Some(Menu::Note { note, again }) = g.online.get(&id).map(|o| o.menu) else {
        return false;
    };
    let found = g.notes.of(owner(g, id));
    match windows::note_step(note, again, &found, event) {
        windows::NoteStep::Ignore => {}
        windows::NoteStep::Done { close } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.menu = Menu::None;
            }
            if close {
                let _ = ask_ui(&windows::close_request(&id_to_string(id)));
            }
        }
        windows::NoteStep::Next(next) => {
            if let Some(p) = super::flow::player(server, id) {
                show_note(g, &p, id, next, true);
            }
        }
    }
    true
}

/// An event of a window from `user_interface`: handled on the next tick.
pub fn window_event(g: &mut Game, event: crate::windows::Event) {
    // At most a few per player and tick (the script drops clicks closer than 100 ms).
    if g.window_events.len() < 256 {
        g.window_events.push(event);
    }
}

/// `user_interface` refused a window: said in the log.
pub fn refused(what: &str, why: &str) {
    log(
        LogLevel::Warn,
        &format!(
            "Backrooms Demo: the {what} window could not be shown ({why}); today's menu instead"
        ),
    );
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::build::Template;
    use crate::data::Store;
    use crate::geom::Spot;
    use crate::lang::Lang;
    use crate::spectate::Stop;

    fn game() -> Game {
        let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
        Game::new(
            Arc::new(Template::build()),
            states,
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        )
    }

    /// `ids` online in `area`, one session.
    fn party(g: &mut Game, ids: &[Id], area: Area) {
        for id in ids {
            let o = super::super::Online::new(
                format!("P{id}"),
                Lang::En,
                i32::try_from(*id).unwrap(),
                area,
            );
            g.online.insert(*id, o);
            g.store.entry(*id).name = format!("P{id}");
            g.parties.start_group(*id, 0x43, ids, 0);
        }
    }

    /// A party in Level 37: the stop once, each member by name, a fallen one watching, his own
    /// line first; the notes its members read, once each, for the whole party.
    #[test]
    fn a_partys_notebook() {
        let mut g = game();
        party(&mut g, &[1, 2, 3], Area::Level(Level::L37));
        g.fall(2, Stop::Level(Level::L37), Spot::at(0.0, 70.0, 0.0));
        let shown = page(&g, 3);
        assert_eq!(shown.stop, Some(Stop::Level(Level::L37)));
        assert_eq!(shown.members[0], ("P3".into(), MemberState::Playing));
        assert!(
            shown
                .members
                .contains(&("P2".into(), MemberState::Watching))
        );
        assert!(shown.members.contains(&("P1".into(), MemberState::Playing)));
        assert_eq!(shown.notes, 0);
        let (cx, cy, cz) = crate::manila::KEY_BLOCK;
        let at = (cx + 1, cy, cz - 1);
        assert!(
            crate::manila::note_at(at.0, at.1, at.2),
            "the table's block under the paper"
        );
        found_at(&mut g, 1, Area::Level(Level::L0), at);
        found_at(&mut g, 2, Area::Level(Level::L0), at);
        found_at(&mut g, 1, Area::Level(Level::L37), at);
        assert_eq!(page(&g, 3).notes, 1, "one note, found by the party once");
        assert_eq!(g.notes.of(owner(&g, 3)), vec![Note::Manila]);
        let notice = crate::build::level188::NOTICE;
        found_at(&mut g, 3, Area::Level(Level::L188), notice);
        assert_eq!(page(&g, 1).notes, 2);
    }

    /// The right click: a click on the Manila Room's table, on each of the camp's notes
    /// and on the survey's notice is that note (the game opens its window and the party has found
    /// it); a click on the same block in another level is none.
    #[test]
    fn a_right_click_on_a_note_is_that_note() {
        let mut g = game();
        party(&mut g, &[1], Area::Level(Level::L0));
        let (cx, cy, cz) = crate::manila::KEY_BLOCK;
        let table = (cx + 1, cy, cz - 1);
        assert_eq!(
            found_at(&mut g, 1, Area::Level(Level::L0), table),
            Some(Note::Manila)
        );
        assert_eq!(found_at(&mut g, 1, Area::Level(Level::L37), table), None);
        for (i, n) in crate::geom::L4_NOTES.iter().enumerate() {
            let at = crate::geom::l4_world(*n);
            assert_eq!(
                found_at(&mut g, 1, Area::Level(Level::L4), at),
                Some(Note::Camp(u8::try_from(i).unwrap()))
            );
        }
        let notice = crate::build::level188::NOTICE;
        assert_eq!(
            found_at(&mut g, 1, Area::Level(Level::L188), notice),
            Some(Note::Notice)
        );
        assert_eq!(found_at(&mut g, 1, Area::Level(Level::L0), notice), None);
        assert_eq!(
            g.notes.of(owner(&g, 1)),
            vec![
                Note::Manila,
                Note::Camp(0),
                Note::Camp(1),
                Note::Camp(2),
                Note::Notice
            ],
            "reading still finds them"
        );
    }

    /// The levels he may not enter yet are marked; a new player sees both later levels locked.
    #[test]
    fn the_locked_levels_are_marked() {
        let mut g = game();
        party(&mut g, &[5], Area::Office);
        assert_eq!(page(&g, 5).locked, vec![Level::L37, Level::L4]);
        assert_eq!(page(&g, 5).stop, None, "the office is no stop");
        g.progress_mut(5).l0_done = true;
        assert_eq!(page(&g, 5).locked, vec![Level::L4]);
    }

    /// A party's list goes with its session; a lone player's with him, unless his run is kept.
    #[test]
    fn the_lists_of_the_gone_are_forgotten() {
        let mut g = game();
        g.notes.found(Owner::Session(999), Note::Notice);
        g.notes.found(Owner::Alone(77), Note::Manila);
        party(&mut g, &[8], Area::Level(Level::L0));
        g.notes.found(Owner::Alone(8), Note::Manila);
        forget_gone(&mut g);
        assert!(g.notes.of(Owner::Session(999)).is_empty());
        assert!(g.notes.of(Owner::Alone(77)).is_empty());
        assert_eq!(g.notes.of(Owner::Alone(8)), vec![Note::Manila]);
    }
}

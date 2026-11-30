//! The menus on a player's screen: the travel chest, and the forms that show the same screens to a
//! Bedrock client. A pressed button runs the same action from either.
//!
//! With `user_interface` on the server, the levels and the party's two questions are its
//! windows of their own look (`crate::windows`), sent by the game; their clicks come back by button
//! (`window_event`) and run the same actions. Without it (or when it refuses), today's chest,
//! dialog and form.

use strawberry_plugin_api::forms::{ModalFormBuilder, SimpleFormBuilder};
use strawberry_plugin_api::gui::Gui;
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Screen as ChestScreen, Server};

use strawberry_plugin_api::wit::strawberry::plugin::ipc;

use super::host;
use super::{Game, Menu, flow};
use crate::data::{Id, id_to_string};
use crate::edition::{self, Edition};
use crate::geom::Level;
use crate::lang::Lang;
use crate::screens::{self, Action, Answered, Screen};
use crate::windows::{self, Opened};

const LEVEL0_SLOT: u32 = 1;
const LEVEL37_SLOT: u32 = 3;
const LEVEL4_SLOT: u32 = 5;
const EXIT_SLOT: u32 = 8;
/// The chest's slots of [`Screen::Travel`]'s buttons, in their order.
const TRAVEL_SLOTS: [u32; 4] = [LEVEL0_SLOT, LEVEL37_SLOT, LEVEL4_SLOT, EXIT_SLOT];

/// A pane with no name: the chest's filler.
fn blank(key: &str) -> ItemStack {
    let stack = ItemStack::new(key, 1);
    stack.set_custom_name(Some(TextComponent::text(" ")));
    stack
}

/// An entry of the menu: its name in white and one grey line under it, no kind.
fn named(key: &str, lang: Lang, name_key: &str, line_key: &str) -> ItemStack {
    let stack = ItemStack::new(key, 1);
    let (name, line) = crate::items::menu_entry(lang, name_key, line_key);
    stack.set_custom_name(Some(host::span(&name)));
    stack.set_lore(vec![host::line(&line)]);
    stack
}

/// One request to `user_interface`; `None` when it is not on the server.
fn ask_ui(request: &str) -> Option<Opened> {
    match ipc::send_ipc_message(windows::UI_PLUGIN, request.as_bytes()) {
        Ok(Ok(answer)) => Some(windows::opened(&answer)),
        Ok(Err(e)) => Some(Opened::Refused(e)),
        Err(()) => None,
    }
}

/// Shows `screen` as `user_interface`'s window (without its look when this server's data
/// folder cannot draw it). `false`: not shown, the caller shows today's menu.
fn open_window(g: &mut Game, id: Id, screen: Screen) -> bool {
    let lang = g.lang(id);
    let locked: Vec<Level> = if screen == Screen::Travel {
        [Level::L37, Level::L4]
            .into_iter()
            .filter(|level| !g.can_access(id, *level))
            .collect()
    } else {
        Vec::new()
    };
    let player = id_to_string(id);
    let request = |with_look| {
        windows::open_request(&player, &windows::screen(screen, lang, &locked, with_look))
    };
    let mut answer = ask_ui(&request(true));
    if answer == Some(Opened::BadLook) {
        answer = ask_ui(&request(false));
    }
    match answer {
        Some(Opened::Shown) => {
            if let Some(o) = g.online.get_mut(&id) {
                o.menu = Menu::Window(screen);
            }
            true
        }
        Some(Opened::Refused(why)) => {
            super::notebook::refused(windows::id(screen), &why);
            false
        }
        Some(Opened::BadLook) | None => false,
    }
}

/// The party's question as a window: the partners' names (the leader's question) or the
/// leader's (a partner's invitation) are pushed first, as the window's line. `false`: not shown.
pub fn open_choice_window(
    g: &mut Game,
    id: Id,
    leader_choice: bool,
    leader: Id,
    request: u64,
    partners: &str,
) -> bool {
    let (key, value) = if leader_choice {
        ("partners", partners.to_owned())
    } else {
        ("inviter", g.name_of(leader).unwrap_or_default())
    };
    let player = id_to_string(id);
    if !super::notebook::send(&crate::notebook::one_value(&player, key, Some(&value))) {
        return false;
    }
    let screen = Screen::Choice {
        leader_choice,
        leader,
        request,
    };
    if open_window(g, id, screen) {
        return true;
    }
    super::notebook::send(&crate::notebook::one_value(&player, key, None));
    false
}

/// The window is done with: off his screen (unless he closed it), its question's line cleared.
fn window_done(g: &mut Game, id: Id, screen: Screen, close: bool) {
    if let Some(o) = g.online.get_mut(&id)
        && o.menu == Menu::Window(screen)
    {
        o.menu = Menu::None;
    }
    let player = id_to_string(id);
    if close {
        let _ = ask_ui(&windows::close_request(&player));
    }
    if let Screen::Choice { leader_choice, .. } = screen {
        let key = if leader_choice { "partners" } else { "inviter" };
        super::notebook::send(&crate::notebook::one_value(&player, key, None));
    }
}

/// A click or a close on one of the game's windows, on the tick after it came. Only the
/// window he has open from the game counts; a locked level keeps it open with the reason; any other
/// button closes it and runs its action, as the chest and the form do. A spectator runs nothing.
pub fn window_event(g: &mut Game, server: &Server, event: windows::Event) {
    let id = event.player();
    let Some(Menu::Window(screen)) = g.online.get(&id).map(|o| o.menu) else {
        return;
    };
    if event.screen() != windows::id(screen) {
        return;
    }
    let button = match event {
        windows::Event::Close { reason, .. } => {
            // Our own close and another window taking its place are not his.
            if !matches!(reason.as_str(), "request" | "replaced") {
                window_done(g, id, screen, false);
            }
            return;
        }
        windows::Event::Click { button, .. } => button,
    };
    let Some(action) = windows::action(screen, &button) else {
        return;
    };
    if let Action::Travel(level) = action
        && !g.can_access(id, level)
    {
        if let Some(p) = flow::player(server, id) {
            try_travel(g, &p, id, level);
        }
        return;
    }
    window_done(g, id, screen, true);
    if g.spectators.is_spectating(id) {
        return;
    }
    if let Some(p) = flow::player(server, id) {
        run(g, server, &p, id, action);
    }
}

/// `open`: the levels' window; else black glass, the three levels and the way back to
/// reality; a form on Bedrock.
pub fn open_travel(g: &mut Game, p: &Player, id: Id) {
    // The locks' marks are fresh when it opens (they are pushed once a second otherwise).
    super::notebook::push(g, id);
    if open_window(g, id, Screen::Travel) {
        return;
    }
    if g.edition(id) != Edition::Java {
        show_form(g, p, id, Screen::Travel, TextComponent::text(""));
        return;
    }
    let lang = g.lang(id);
    let gui = Gui::new(
        ChestScreen::Generic9x1,
        host::text(lang, Screen::Travel.title(), &[]),
    );
    for slot in 0..9 {
        gui.set_item(slot, blank("minecraft:black_stained_glass_pane"));
    }
    for (slot, level, block) in [
        (LEVEL0_SLOT, Level::L0, "minecraft:yellow_terracotta"),
        (LEVEL37_SLOT, Level::L37, "minecraft:light_blue_concrete"),
        (LEVEL4_SLOT, Level::L4, "minecraft:gray_concrete"),
    ] {
        let open = g.can_access(id, level);
        let (block, lore) = if open {
            (block, "menu.backrooms.click_travel")
        } else {
            ("minecraft:barrier", "backrooms.previous_level_required")
        };
        gui.set_item(slot, named(block, lang, level.title_key(), lore));
    }
    gui.set_item(
        EXIT_SLOT,
        named(
            "minecraft:oak_door",
            lang,
            "menu.backrooms.exit_name",
            "menu.backrooms.exit_hint",
        ),
    );
    gui.set_allow_grab_items(false);
    gui.set_allow_put_items(false);
    if let Some(o) = g.online.get_mut(&id) {
        o.menu = Menu::Travel;
    }
    p.open_gui(gui);
}

/// A screen as a Bedrock form, plain text: its title, `body` and buttons. A yes-or-no question is a
/// modal form, anything else a simple one.
pub fn show_form(g: &mut Game, p: &Player, id: Id, screen: Screen, body: TextComponent) {
    let lang = g.lang(id);
    let title = host::text(lang, screen.title(), &[]);
    let mut buttons = screen
        .buttons()
        .into_iter()
        .map(|b| host::text(lang, &b.key, &[]));
    let form = if screen.is_yes_or_no() {
        let mut modal = ModalFormBuilder::new(title, body);
        if let Some(yes) = buttons.next() {
            modal = modal.button1(yes);
        }
        if let Some(no) = buttons.next() {
            modal = modal.button2(no);
        }
        modal.build()
    } else {
        buttons
            .fold(SimpleFormBuilder::new(title, body), |form, text| {
                form.button(text, None)
            })
            .build()
    };
    if let Some(form_id) = edition::open_form(p, form)
        && let Some(o) = g.online.get_mut(&id)
    {
        o.menu = Menu::Form {
            id: form_id,
            screen,
        };
    }
}

/// Travels to a level, or says why not.
fn try_travel(g: &mut Game, p: &Player, id: Id, level: Level) {
    if !super::one_stop::may_travel(g, id) {
        // A party travels together, through its exits; the list is for one alone.
        host::say(p, g.lang(id), super::one_stop::TRAVELS_TOGETHER, &[]);
        if let Some(o) = g.online.get_mut(&id) {
            o.menu = Menu::None;
        }
        return;
    }
    if !g.can_access(id, level) {
        host::say(p, g.lang(id), "backrooms.previous_level_required", &[]);
        host::sound_at(p, Sound::EntityVillagerNo, 1.0, 1.0);
        return;
    }
    if let Some(o) = g.online.get_mut(&id) {
        o.menu = Menu::None;
    }
    flow::teleport_to_level(g, p, id, level);
}

/// What a pressed button does, whichever client drew it.
fn run(g: &mut Game, server: &Server, p: &Player, id: Id, action: Action) {
    match action {
        Action::Travel(level) => try_travel(g, p, id, level),
        Action::Exit => {
            if let Some(o) = g.online.get_mut(&id) {
                o.menu = Menu::None;
            }
            flow::exit(g, server, p, id);
        }
        Action::Answer {
            leader_choice,
            leader,
            request,
            yes,
        } => super::events::answer(g, server, id, leader_choice, leader, request, yes),
    }
}

/// A client's answer to a form. Only an answer to the form on his screen does anything; a spectator
/// (he died with the form open) runs nothing.
pub fn form_answer(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    form_id: u32,
    data: Option<&str>,
) {
    let open = match g.online.get(&id).map(|o| o.menu) {
        Some(Menu::Form { id, screen }) => Some((id, screen)),
        _ => None,
    };
    let answered = screens::read_answer(open, form_id, data);
    if answered == Answered::Ignored {
        return;
    }
    if let Some(o) = g.online.get_mut(&id) {
        o.menu = Menu::None;
    }
    if let Answered::Run(action) = answered
        && !g.spectators.is_spectating(id)
    {
        run(g, server, p, id, action);
    }
}

/// The action of a slot of the travel chest.
fn travel_action(raw_slot: i16) -> Option<Action> {
    let slot = u32::try_from(raw_slot).ok()?;
    let index = TRAVEL_SLOTS.iter().position(|s| *s == slot)?;
    Screen::Travel
        .buttons()
        .into_iter()
        .nth(index)
        .map(|b| b.action)
}

/// Whether a click closes the chest first: a travel to a level the player may enter and the way
/// back to reality. A locked level keeps the menu open with its feedback.
#[must_use]
pub fn closes(menu: Menu, raw_slot: i16, open: &dyn Fn(Level) -> bool) -> bool {
    if menu != Menu::Travel {
        return false;
    }
    match travel_action(raw_slot) {
        Some(Action::Travel(level)) => open(level),
        Some(Action::Exit) => true,
        _ => false,
    }
}

/// A click while the travel chest is open. Returns whether the click belongs to our menu (then it
/// is cancelled, whatever slot it hit).
pub fn click(g: &mut Game, server: &Server, p: &Player, id: Id, raw_slot: i16) -> bool {
    let menu = g.online.get(&id).map_or(Menu::None, |o| o.menu);
    if menu != Menu::Travel {
        return false;
    }
    if closes(menu, raw_slot, &|level| g.can_access(id, level)) {
        if let Some(o) = g.online.get_mut(&id) {
            o.menu = Menu::None;
        }
        // The close event fires inside this call and finds the game busy: the menu is already
        // marked closed here.
        p.close_inventory();
    }
    if let Some(action) = travel_action(raw_slot) {
        run(g, server, p, id, action);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A travel the player may make and the exit close the menu first; a locked level keeps it
    /// open; other slots do nothing.
    #[test]
    fn a_click_closes_the_chest_as_the_java_does() {
        let only_l0 = |level: Level| level == Level::L0;
        let travel = |slot: u32| closes(Menu::Travel, i16::try_from(slot).unwrap(), &only_l0);
        assert!(travel(LEVEL0_SLOT));
        assert!(
            !travel(LEVEL37_SLOT),
            "locked: the feedback, the menu stays"
        );
        assert!(!travel(LEVEL4_SLOT));
        assert!(travel(EXIT_SLOT));
        assert!(!travel(0), "a pane");
        assert!(!closes(Menu::Travel, -999, &only_l0), "outside the chest");
        assert!(!closes(Menu::None, 1, &only_l0));
        let form = Menu::Form {
            id: 1,
            screen: Screen::Travel,
        };
        assert!(!closes(form, 1, &only_l0), "a form closes itself");
    }

    /// Every slot of the chest runs what the same button of the form runs.
    #[test]
    fn the_chest_and_the_form_run_the_same_actions() {
        let buttons = Screen::Travel.buttons();
        assert_eq!(buttons.len(), TRAVEL_SLOTS.len());
        for (slot, button) in TRAVEL_SLOTS.iter().zip(&buttons) {
            assert_eq!(
                travel_action(i16::try_from(*slot).unwrap()),
                Some(button.action)
            );
        }
        assert_eq!(travel_action(0), None);
        assert_eq!(travel_action(-999), None);
    }
}

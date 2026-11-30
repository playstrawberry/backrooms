//! The hazmat suit at run time (the rules are in `crate::suit`): put on when a player
//! comes into the game, taken off when his part of it ends (a leave, or the way back to the lobby's
//! world in one server). It is only ever worn; a piece anywhere else is taken away.
//! It is worn in the game only: `take_off` empties every place a piece can be.

use strawberry_plugin_api::enchantment::Enchantment;
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::wit::strawberry::plugin::data_components::DataComponent;
use strawberry_plugin_api::{Entity, Equippable, EquippableSlot, Player};

use super::host;
use crate::components;
use crate::lang::Lang;
use crate::suit::{ASSET, LORE, PIECES, Piece, Place, Slot, TAG_SUIT, stays};

/// The vanilla lines the game would add under a piece by itself; the suit hides them (design:
/// every line the game adds is hidden, the piece's own "Use:" line says why it stays on).
const HIDDEN_LINES: [DataComponent; 2] = [DataComponent::Enchantments, DataComponent::Unbreakable];

/// One piece, in his language: worn it is the pack's `hazmat` equipment asset on his body, in the
/// inventory and the hand it is the pack's item of that piece (`item_model`). It is no longer dyed.
fn piece(lang: Lang, p: Piece) -> ItemStack {
    let stack = host::item(p.item, lang, p.name, &LORE, &[TAG_SUIT]);
    host::set_look(&stack, p.model);
    let slot = match p.slot {
        Slot::Chest => EquippableSlot::Chest,
        Slot::Legs => EquippableSlot::Legs,
        Slot::Feet => EquippableSlot::Feet,
    };
    let equippable = Equippable {
        slot,
        asset_id: Some(ASSET.to_owned()),
        camera_overlay: None,
        dispensable: false,
        swappable: false,
        damage_on_hurt: false,
        equip_on_interact: false,
        can_be_sheared: false,
    };
    // The asset is in the pack, so the look is never missing; a refusal means a malformed id, which
    // a test pins, and the piece then keeps its vanilla look rather than going unworn.
    let _ = stack.set_equippable(&equippable);
    stack.add_enchantment(Enchantment::BindingCurse, 1);
    stack.set_component(
        DataComponent::EnchantmentGlintOverride,
        &components::glint_override(false),
    );
    stack.set_component(
        DataComponent::AttributeModifiers,
        &components::no_attribute_modifiers(),
    );
    stack.set_component(DataComponent::Unbreakable, &components::unbreakable());
    stack.set_tooltip_display(false, &HIDDEN_LINES);
    stack
}

fn worn(p: &Player, slot: Slot) -> Option<ItemStack> {
    let inventory = p.get_inventory();
    match slot {
        Slot::Chest => inventory.get_chestplate(),
        Slot::Legs => inventory.get_leggings(),
        Slot::Feet => inventory.get_boots(),
    }
}

fn wear(p: &Player, slot: Slot, stack: Option<ItemStack>) {
    let inventory = p.get_inventory();
    match slot {
        Slot::Chest => inventory.set_chestplate(stack),
        Slot::Legs => inventory.set_leggings(stack),
        Slot::Feet => inventory.set_boots(stack),
    }
}

/// Whether a stack is a piece of the suit.
#[must_use]
pub fn is_piece(stack: &ItemStack) -> bool {
    host::has_tag(stack, TAG_SUIT)
}

/// Whether a piece of the suit is a stray at `place`: it may not stay there.
fn strays(stack: &ItemStack, place: Place) -> bool {
    is_piece(stack) && !stays(&stack.get_registry_key(), place)
}

/// Keeps the suit on him and only on him. Every piece found where it may not stay
/// (`crate::suit::stays`: a main slot, the off hand, the cursor, the head, another piece's armour
/// slot) is taken away; then each piece he does not wear is put on. At a join and the tick after a
/// respawn, a click on a piece or a throw of one; at most 41 slots read, two writes for a stray.
pub fn keep(p: &Player, lang: Lang) {
    for (slot, stack) in host::main_items(p).into_iter().enumerate() {
        if let Some(stack) = stack
            && let Ok(slot) = u8::try_from(slot)
            && strays(&stack, Place::Main(slot))
        {
            p.set_inventory_item(slot, None);
        }
    }
    let inventory = p.get_inventory();
    if inventory
        .get_off_hand()
        .is_some_and(|s| strays(&s, Place::OffHand))
    {
        inventory.set_off_hand(None);
    }
    if p.cursor_item().is_some_and(|s| strays(&s, Place::Cursor)) {
        p.set_cursor_item(None);
    }
    if inventory
        .get_helmet()
        .is_some_and(|s| strays(&s, Place::Head))
    {
        inventory.set_helmet(None);
    }
    for slot in [Slot::Chest, Slot::Legs, Slot::Feet] {
        if worn(p, slot).is_some_and(|s| strays(&s, Place::Worn(slot))) {
            wear(p, slot, None);
        }
    }
    put_on(p, lang);
}

/// Whether an item entity (`event.event-item-entity`) is a piece of the suit. No piece
/// lies loose in the world: it is never spawned and never picked up.
#[must_use]
pub fn loose(item: Option<&Entity>) -> bool {
    item.and_then(Entity::get_item_stack)
        .is_some_and(|s| is_piece(&s))
}

/// Puts the suit on him: each piece he does not wear yet (a slot of a kept run or a rejoin already
/// holds it, and is not sent again). The game gives no other armour, so a slot is never taken
/// from something of his.
fn put_on(p: &Player, lang: Lang) {
    for each in PIECES {
        if !worn(p, each.slot).is_some_and(|s| is_piece(&s)) {
            wear(p, each.slot, Some(piece(lang, each)));
        }
    }
}

/// Takes the suit off him, wherever it is (the suit is worn in the game only, never in
/// the lobby): every place `keep` looks at (the main slots, the off hand, the cursor, the head and
/// the three armour slots) that holds a piece is emptied, a piece in its own slot as well as a
/// stray. Nothing is put on. Called when his part of the game ends (`events::leave_game`: a leave
/// and, in one server, every way to the lobby's world); the next join puts it on again (`keep`).
/// At most 41 slots read, one write for each piece found.
pub fn take_off(p: &Player) {
    for (slot, stack) in host::main_items(p).into_iter().enumerate() {
        if let Some(stack) = stack
            && let Ok(slot) = u8::try_from(slot)
            && is_piece(&stack)
        {
            p.set_inventory_item(slot, None);
        }
    }
    let inventory = p.get_inventory();
    if inventory.get_off_hand().is_some_and(|s| is_piece(&s)) {
        inventory.set_off_hand(None);
    }
    if p.cursor_item().is_some_and(|s| is_piece(&s)) {
        p.set_cursor_item(None);
    }
    if inventory.get_helmet().is_some_and(|s| is_piece(&s)) {
        inventory.set_helmet(None);
    }
    for each in PIECES {
        if worn(p, each.slot).is_some_and(|s| is_piece(&s)) {
            wear(p, each.slot, None);
        }
    }
}

#[cfg(test)]
mod tests {
    fn src(file: &str) -> String {
        std::fs::read_to_string(format!("{}/src/game/{file}", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .replace("\r\n", "\n")
    }

    fn body(text: &str, head: &str) -> String {
        let at = text.find(head).unwrap_or_else(|| panic!("{head}"));
        let rest = &text[at..];
        rest[..rest.find("\n}\n").unwrap()].to_owned()
    }

    /// A piece is the suit's own look, not dyed leather: `equippable` with the pack's
    /// asset (its slot, not dispensable, not swappable, no damage on hurt), the pack item as its
    /// `item_model`, no dye, and the vanilla lines the game adds by itself hidden. The tooltip is
    /// set after the enchantment and the unbreakable component whose lines it hides.
    #[test]
    fn a_piece_wears_the_packs_hazmat_look_and_hides_the_vanilla_lines() {
        let own = src("suit.rs");
        let piece = body(&own, "fn piece(");
        for part in [
            "host::set_look(&stack, p.model)",
            "asset_id: Some(ASSET.to_owned())",
            "dispensable: false",
            "swappable: false",
            "damage_on_hurt: false",
            "stack.set_equippable(&equippable)",
            "EquippableSlot::Chest",
            "EquippableSlot::Legs",
            "EquippableSlot::Feet",
            "stack.set_tooltip_display(false, &HIDDEN_LINES)",
        ] {
            assert!(piece.contains(part), "piece: {part}");
        }
        assert!(!piece.contains(concat!("Dyed", "Color")), "no dye");
        assert_eq!(super::HIDDEN_LINES.len(), 2, "enchantments and unbreakable");
        assert!(
            piece.find("add_enchantment").unwrap() < piece.find("set_tooltip_display").unwrap()
        );
        assert_eq!(crate::suit::ASSET, "backrooms_demo:hazmat");
    }

    /// A piece found anywhere but its own armour slot is taken away: every main slot,
    /// the off hand, the cursor, the head and the other armour slots, by the rule of
    /// `crate::suit::stays`; then the missing pieces are put on.
    #[test]
    fn keeping_the_suit_looks_everywhere_a_piece_could_be() {
        let own = src("suit.rs");
        let keep = body(&own, "pub fn keep(");
        for place in [
            "host::main_items(p)",
            "get_off_hand()",
            "cursor_item()",
            "get_helmet()",
            "worn(p, slot)",
            "strays(",
            "put_on(p, lang)",
        ] {
            assert!(keep.contains(place), "keep looks at {place}");
        }
        assert!(keep.rfind("strays(").unwrap() < keep.find("put_on(p, lang)").unwrap());
        assert!(body(&own, "fn strays(").contains("!stays("));
    }

    /// The suit is worn in the game
    /// only. `take_off` looks at every place `keep` does (all main slots, the off hand, the cursor,
    /// the head, the three armour slots), takes a piece wherever it is (no `stays` exemption for
    /// the worn one) and puts nothing on.
    #[test]
    fn taking_the_suit_off_looks_everywhere_and_puts_nothing_on() {
        let own = src("suit.rs");
        let off = body(&own, "pub fn take_off(");
        for place in [
            "host::main_items(p)",
            "set_inventory_item(slot, None)",
            "get_off_hand()",
            "cursor_item()",
            "get_helmet()",
            "worn(p, each.slot)",
            "wear(p, each.slot, None)",
        ] {
            assert!(off.contains(place), "take_off looks at {place}");
        }
        assert!(!off.contains("put_on(") && !off.contains("Some(piece("), "puts nothing on");
        assert!(!off.contains("strays(") && !off.contains("stays("), "a worn piece goes too");
    }

    /// Every way into the lobby's world in one server takes the suit off before the
    /// lobby takes him in: "Return to hub", `/backrooms` leave, a death's way to the lobby, a
    /// run's end and the city's end all end in `death::to_lobby` → `one_server::to_lobby` →
    /// `events::leave_game` (→ `suit::take_off`), and only afterwards is he queued for the
    /// lobby's `enter`; the quit of the server ends in the same `leave_game`. The suit job and the
    /// join's keep only run for a player the game still has (`g.online`), so neither puts it back.
    #[test]
    fn every_way_to_the_lobby_world_takes_the_suit_off_first() {
        let events = src("events.rs");
        assert!(body(&events, "pub fn leave_game(").contains("super::suit::take_off(p);"));
        assert!(events.contains("leave_game(g, &server, &event.player, id);"), "the leave");
        let one = src("one_server.rs");
        let to_lobby = body(&one, "pub fn to_lobby(");
        assert!(
            to_lobby.find("super::events::leave_game(g, server, p, id)").unwrap()
                < to_lobby.find("g.to_lobby.push(").unwrap(),
            "the suit is off before he is queued for the lobby"
        );
        let death = src("death.rs");
        let hub = body(&death, "fn return_to_lobby(");
        assert!(
            hub.contains("LobbyAt::World => {")
                && hub.contains("super::one_server::to_lobby(g, server, p, id)")
        );
        // The paths that end in the lobby's world all go through that one function.
        for (file, caller) in [
            ("death.rs", "return_to_lobby(g, server, p, id, true);"),
            ("city_end.rs", "super::death::to_lobby(g, server, p, id);"),
            ("city_end.rs", "super::death::to_lobby(g, server, &p, id);"),
            ("commands.rs", "super::death::to_lobby(g, server, p, id);"),
        ] {
            assert!(src(file).contains(caller), "{file}: {caller}");
        }
        let flow = src("flow.rs");
        let jobs = body(&flow, "pub fn run_job(");
        let job = &jobs[jobs.find("Job::Suit { id } =>").unwrap()..];
        let job = &job[..job.find("\n        }\n").unwrap()];
        assert!(job.contains("g.online.contains_key(&id)"), "not for a player in the lobby's world");
        assert!(job.find("g.online.contains_key(&id)").unwrap() < job.find("suit::keep(").unwrap());
    }

    /// The suit is kept at each moment a piece could have strayed: a join (a saved
    /// inventory, `/continue`, the way in from the lobby), the tick after a respawn (a death may
    /// throw a worn piece on the ground), and the tick after a click on or a throw of a piece. A
    /// piece never lies loose in the world: none is spawned as an item and none is picked up.
    #[test]
    fn the_suit_is_kept_wherever_a_piece_could_stray() {
        let flow = src("flow.rs");
        assert!(body(&flow, "pub fn joined_with(").contains("super::suit::keep(p, lang);"));
        assert!(
            !flow.contains("suit::put_on("),
            "every arrival keeps, not only puts on"
        );
        assert!(body(&flow, "pub fn respawned(").contains("g.later(1, Job::Suit { id });"));
        let jobs = body(&flow, "pub fn run_job(");
        let job = &jobs[jobs.find("Job::Suit { id } =>").expect("the job runs")..];
        assert!(job[..job.find("\n        }\n").unwrap()].contains("super::suit::keep(&p, "));
        let events = src("events.rs");
        let handler = |name: &str| body(&events, &format!("for {name} {{"));
        assert!(handler("Pickup").contains("super::suit::loose("));
        assert!(handler("SuitSpawn").contains("super::suit::loose("));
        assert!(events.contains("register_event_handler_with_options::<ItemSpawnEvent, _>("));
        for name in ["Drop", "Click"] {
            assert!(handler(name).contains("Job::Suit { id }"), "{name}");
        }
    }
}

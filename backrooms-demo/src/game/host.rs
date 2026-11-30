//! Small wrappers around the host calls the game makes: texts, titles, sounds, items, inventory.

use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::common::{NbtTag, NbtTree, RgbColor};
use strawberry_plugin_api::wit::strawberry::plugin::data_components::DataComponent;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::{Sound, SoundCategory};
use strawberry_plugin_api::wit::strawberry::plugin::uuid::Uuid;
use strawberry_plugin_api::{Player, World};

use crate::data::Id;
use crate::items::{self, Item, Span};
use crate::lang::{self, Lang};

/// The custom-data namespace of the game's items.
pub const NAMESPACE: &str = "backrooms_demo";
/// Item tags: every temporary item, the gate charge.
pub const TAG_FLAVOR: &str = "flavor";
pub const TAG_WIND_CHARGE: &str = "gate_wind_charge";

#[must_use]
pub const fn id_of(uuid: Uuid) -> Id {
    ((uuid.high as u128) << 64) | uuid.low as u128
}

#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub const fn uuid_of(id: Id) -> Uuid {
    Uuid {
        high: (id >> 64) as u64,
        low: id as u64,
    }
}

/// A text from the language files, `&` colour codes applied.
#[must_use]
pub fn text(lang: Lang, key: &str, args: &[(&str, &str)]) -> TextComponent {
    TextComponent::from_legacy_string_with_code(&lang::text(lang, key, args), '&')
}

/// A chat line.
pub fn say(p: &Player, lang: Lang, key: &str, args: &[(&str, &str)]) {
    p.send_system_message(text(lang, key, args), false);
}

/// Vanilla's answer to a command a player cannot run, as the server words it: "Unknown or
/// incomplete command" and, on the next line, the command with `<--[HERE]`; the parts are
/// translatable, so each client shows them in its own language. For a command name the player
/// may not use the error is at its start, so the whole command is the marked part.
#[must_use]
pub fn unknown_command(command: &str) -> TextComponent {
    use strawberry_plugin_api::common::NamedColor;
    let typed = command.trim_start_matches('/');
    let context = TextComponent::text("")
        .color_named(NamedColor::Gray)
        .click_suggest_command(&format!("/{typed}"))
        .add_child(
            TextComponent::text(typed)
                .color_named(NamedColor::Red)
                .underlined(true),
        )
        .add_child(
            TextComponent::translate("command.context.here", Vec::new())
                .color_named(NamedColor::Red)
                .italic(true),
        );
    TextComponent::text("")
        .color_named(NamedColor::Red)
        .add_child(TextComponent::translate(
            "command.unknown.command",
            Vec::new(),
        ))
        .add_text("\n")
        .add_child(context)
}

/// The action bar (`sendActionBar`).
pub fn bar_text(p: &Player, lang: Lang, key: &str, args: &[(&str, &str)]) {
    p.show_actionbar(text(lang, key, args));
}

/// A title with its subtitle (Paper's `showTitle` with `Title.Times` in milliseconds; ticks = ms /
/// 50).
pub fn title(p: &Player, title: TextComponent, subtitle: TextComponent, times_ms: (i32, i32, i32)) {
    p.send_title_animation(times_ms.0 / 50, times_ms.1 / 50, times_ms.2 / 50);
    p.show_subtitle(subtitle);
    p.show_title(title);
}

/// The one switch of the game's sounds: they all go through [`sound`], [`sound_at`],
/// [`sound_at_pos`], [`custom_loop`] and [`vanilla_loop`], each to one player: none to everyone
/// near a place (another group could be there).
pub const SOUNDS: bool = true;

/// A loop of the server's pack played at the player, for a client that has the pack: a bed, a
/// sound in two channels, which his client plays at one loudness wherever he walks and turns;
/// where it starts does not matter.
pub fn custom_loop(p: &Player, name: &str, volume: f32) {
    if !SOUNDS {
        return;
    }
    p.play_custom_sound_at(p.get_position(), name, SoundCategory::Ambient, volume, 1.0);
}

/// The vanilla sound that stands in for a loop, for a client without the pack.
pub fn vanilla_loop(p: &Player, sound: Sound, volume: f32) {
    if !SOUNDS {
        return;
    }
    p.play_sound_at(p.get_position(), sound, SoundCategory::Ambient, volume, 1.0);
}

/// `player.playSound(player.getLocation(), sound, volume, pitch)`: at the player's position.
pub fn sound_at(p: &Player, sound: Sound, volume: f32, pitch: f32) {
    if !SOUNDS {
        return;
    }
    p.play_sound_at(
        p.get_position(),
        sound,
        SoundCategory::Master,
        volume,
        pitch,
    );
}

/// `player.playSound(location, sound, volume, pitch)`: for this player, at a given place.
pub fn sound_at_pos(p: &Player, pos: (f64, f64, f64), sound: Sound, volume: f32, pitch: f32) {
    if !SOUNDS {
        return;
    }
    p.play_sound_at(pos, sound, SoundCategory::Master, volume, pitch);
}

/// A sound at a given place in a category of its own (a gramophone's music in `Records`), for this
/// player; [`stop_sound`] stops it by the same sound and category.
pub fn sound_in(
    p: &Player,
    pos: (f64, f64, f64),
    sound: Sound,
    category: SoundCategory,
    volume: f32,
    pitch: f32,
) {
    if !SOUNDS {
        return;
    }
    p.play_sound_at(pos, sound, category, volume, pitch);
}

/// A sound of the server's pack at a given place in a category, for this player; the
/// caller gives a client without the pack its vanilla stand-in ([`super::pack_sounds::Ears`]).
pub fn pack_sound_in(
    p: &Player,
    pos: (f64, f64, f64),
    name: &str,
    category: SoundCategory,
    volume: f32,
    pitch: f32,
) {
    if !SOUNDS {
        return;
    }
    p.play_custom_sound_at(pos, name, category, volume, pitch);
}

/// Stops a sound of the server's pack of one category for this player.
pub fn stop_pack_sound(p: &Player, name: &str, category: SoundCategory) {
    if !SOUNDS {
        return;
    }
    p.stop_custom_sound(Some(name), Some(category));
}

/// Stops a vanilla sound of one category for this player (others of the same sound go on).
pub fn stop_sound(p: &Player, sound: Sound, category: SoundCategory) {
    if !SOUNDS {
        return;
    }
    p.stop_sound(Some(sound), Some(category));
}

/// `player.playSound(player, sound, volume, pitch)`: the sound follows the player.
pub fn sound(p: &Player, sound: Sound, volume: f32, pitch: f32) {
    if !SOUNDS {
        return;
    }
    p.play_sound(sound, SoundCategory::Master, volume, pitch);
}

/// Tags a stack with one of the game's tags: [`has_tag`] and [`remove_tagged`] find it.
pub fn tag(stack: &ItemStack, tag: &str) {
    stack.set_custom_data(NAMESPACE, tag, &flag());
}

fn flag() -> NbtTree {
    NbtTree {
        root: 0,
        tags: vec![NbtTag::Byte(1)],
    }
}

/// A named item with one lore line per key and the given tags.
#[must_use]
pub fn item(key: &str, lang: Lang, name: &str, lore: &[&str], tags: &[&str]) -> ItemStack {
    let stack = ItemStack::new(key, 1);
    stack.set_custom_name(Some(text(lang, name, &[])));
    stack.set_lore(lore.iter().map(|l| text(lang, l, &[])).collect());
    for tag in tags {
        stack.set_custom_data(NAMESPACE, tag, &flag());
    }
    stack
}

/// One run of a description in its own colour and style; nothing of the lore's default purple
/// italic is left to the client.
#[must_use]
pub fn span(s: &Span) -> TextComponent {
    let [_, r, g, b] = s.colour.to_be_bytes();
    TextComponent::text(&s.text)
        .color_rgb(RgbColor { r, g, b })
        .italic(s.italic)
        .bold(s.bold)
}

/// One line of a description: its runs, or an empty line.
#[must_use]
pub fn line(spans: &[Span]) -> TextComponent {
    spans
        .iter()
        .fold(TextComponent::text("").italic(false), |line, s| {
            line.add_child(span(s))
        })
}

/// One of the game's items, described ([`items`]): its name, flavour, use and kind in
/// `lang`, its kind's description box, and the given tags. Built once, when it is given.
#[must_use]
pub fn described(item: Item, lang: Lang, tags: &[&str]) -> ItemStack {
    let stack = ItemStack::new(item.base(), 1);
    stack.set_custom_name(Some(span(&items::name(item, lang))));
    stack.set_lore(items::lore(item, lang).iter().map(|l| line(l)).collect());
    stack.set_component(
        DataComponent::TooltipStyle,
        &crate::components::tooltip_style(item.kind().tooltip_style()),
    );
    for tag in tags {
        stack.set_custom_data(NAMESPACE, tag, &flag());
    }
    stack
}

/// Gives a stack the pack's look `model` (`item_model`, one of `looks::MODELS`). Its base item and
/// everything the base item does stay as they are.
pub fn set_look(stack: &ItemStack, model: &str) {
    stack.set_component(
        DataComponent::ItemModel,
        &crate::components::item_model(model),
    );
}

/// Whether two item names are the same item: the server's events and stacks name a vanilla item
/// with or without its namespace.
#[must_use]
pub fn same_item(a: &str, b: &str) -> bool {
    a.trim_start_matches("minecraft:") == b.trim_start_matches("minecraft:")
}

/// Whether an item carries one of the game's tags.
#[must_use]
pub fn has_tag(stack: &ItemStack, tag: &str) -> bool {
    stack.has_custom_data(NAMESPACE, tag)
}

/// The 36 main slots, hotbar first (`getContents` for the storage part).
#[must_use]
pub fn main_items(p: &Player) -> Vec<Option<ItemStack>> {
    p.get_inventory().as_inventory().get_all_items()
}

/// `firstEmpty`.
#[must_use]
pub fn first_empty(items: &[Option<ItemStack>]) -> Option<u8> {
    items
        .iter()
        .position(Option::is_none)
        .and_then(|i| u8::try_from(i).ok())
}

/// Removes every main-inventory and off-hand item that carries `tag`; returns the count removed.
pub fn remove_tagged(p: &Player, tag: &str) -> u32 {
    let mut removed = 0;
    for (slot, stack) in main_items(p).into_iter().enumerate() {
        if let Some(stack) = stack
            && has_tag(&stack, tag)
            && let Ok(slot) = u8::try_from(slot)
        {
            removed += u32::from(stack.get_count());
            p.set_inventory_item(slot, None);
        }
    }
    let inventory = p.get_inventory();
    if let Some(off) = inventory.get_off_hand()
        && has_tag(&off, tag)
    {
        removed += u32::from(off.get_count());
        inventory.set_off_hand(None);
    }
    removed
}

/// Puts `stack` in place of the first item with `tag` among his main slots, else in his off
/// hand. When he holds none, the stack comes back unused.
pub fn replace_tagged(p: &Player, tag: &str, stack: ItemStack) -> Option<ItemStack> {
    if let Some(slot) = main_items(p)
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| has_tag(s, tag)))
        .and_then(|i| u8::try_from(i).ok())
    {
        p.set_inventory_item(slot, Some(stack));
        return None;
    }
    let inventory = p.get_inventory();
    if inventory.get_off_hand().is_some_and(|s| has_tag(&s, tag)) {
        inventory.set_off_hand(Some(stack));
        return None;
    }
    Some(stack)
}

/// A compass whose needle holds still on `at`, a block of `dimension`: its own
/// lodestone tracker, not tracked, and no shine (a lodestone compass shines by default).
pub fn still_needle(stack: &ItemStack, dimension: &str, at: (i32, i32, i32)) {
    stack.set_component(
        DataComponent::LodestoneTracker,
        &crate::components::lodestone_tracker(dimension, at),
    );
    stack.set_component(
        DataComponent::EnchantmentGlintOverride,
        &crate::components::glint_override(false),
    );
}

/// Whether the player holds an item with `tag` anywhere (main slots or off hand).
#[must_use]
pub fn holds_tagged(p: &Player, tag: &str) -> bool {
    main_items(p).iter().flatten().any(|s| has_tag(s, tag))
        || p.get_inventory()
            .get_off_hand()
            .is_some_and(|s| has_tag(&s, tag))
}

/// Whether an entity may be made at this spot now: [`crate::geom::spawn_chunks`].
#[must_use]
pub fn may_spawn(world: &World, x: f64, z: f64) -> bool {
    crate::geom::spawn_chunks(x, z)
        .into_iter()
        .all(|(chunk_x, chunk_z)| world.is_chunk_loaded(chunk_x, chunk_z))
}

/// Where the decoration job writes a chunk's marker and each decoration's number (the Creator
/// Kit's `decor::sdk::WorldGround`): the game's own namespace and key, so the worlds saved by
/// 0.1.2 keep their markers and Int numbers.
pub const DECOR_TAG: creator_kit::decor::sdk::Tag<'static> = creator_kit::decor::sdk::Tag {
    namespace: NAMESPACE,
    key: crate::decor::MARKER,
};

pub(super) fn transformation(
    translation: [f32; 3],
    scale: [f32; 3],
    rotation: [f32; 4],
) -> strawberry_plugin_api::display::DisplayTransformation {
    use strawberry_plugin_api::display::{DisplayTransformation, Quaternionf, Vector3f};
    DisplayTransformation {
        translation: Vector3f {
            x: translation[0],
            y: translation[1],
            z: translation[2],
        },
        scale: Vector3f {
            x: scale[0],
            y: scale[1],
            z: scale[2],
        },
        left_rotation: Quaternionf {
            x: rotation[0],
            y: rotation[1],
            z: rotation[2],
            w: rotation[3],
        },
        right_rotation: Quaternionf {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 1.0,
        },
    }
}

/// Makes one decoration with its look (the kit's decoration job tags it with its number, or takes
/// it away again when an older one with its number stands at its place).
pub fn decor_entity(
    world: &World,
    states: &[u16],
    d: &crate::decor::Decor,
) -> strawberry_plugin_api::Entity {
    use crate::decor::Shows;
    use crate::props::Look;
    use strawberry_plugin_api::display::{BillboardMode, BlockDisplayEntity, ItemDisplayEntity};
    use strawberry_plugin_api::{EntityType, TextDisplayEntity};
    let (piece, model) = match d.shows {
        Shows::Prop(p) => (Some(p), None),
        Shows::Thing(t) => (Some(t.piece), t.item_model),
        Shows::Painted { .. } => (None, None),
    };
    let kind = match piece.map(|p| p.look) {
        Some(Look::Block(_)) => EntityType::BlockDisplay,
        Some(Look::Item(_)) => EntityType::ItemDisplay,
        None => EntityType::TextDisplay,
    };
    let entity = world.spawn_entity(kind, d.pos);
    match (d.shows, piece) {
        (Shows::Painted { key, yaw }, _) => {
            // Painted on the wall: fixed to it (the entity's yaw turns the text to face out), no
            // background, no shadow, not seen through the wall, blood red; each viewer reads it
            // in his language from the pack's language files.
            entity.set_rotation(yaw, 0.0);
            if let Some(display) = TextDisplayEntity::from_entity(&entity) {
                display.set_text(
                    TextComponent::translate(key, vec![]).color_rgb(super::level0::blood()),
                );
                display.get_display().set_billboard(BillboardMode::Fixed);
                display.set_default_background(false);
                display.set_background(0);
                display.set_shadow(false);
                display.set_see_through(false);
                display.set_line_width(120);
            }
        }
        (_, None) => {}
        (_, Some(piece)) => match piece.look {
            Look::Block(b) => {
                if let Some(display) = BlockDisplayEntity::from_entity(&entity) {
                    display.get_display().set_transformation(transformation(
                        piece.translation,
                        piece.scale,
                        piece.rotation,
                    ));
                    // The block last: until it is set the display shows nothing, so no client ever
                    // draws it unturned. No brightness of its own: it takes its room's light.
                    if let Some(&state) = states.get(usize::from(b)) {
                        display.set_block_state_id(state);
                    }
                }
            }
            Look::Item(key) => {
                if let Some(display) = ItemDisplayEntity::from_entity(&entity) {
                    display.get_display().set_transformation(transformation(
                        piece.translation,
                        piece.scale,
                        piece.rotation,
                    ));
                    let stack = ItemStack::new(key, 1);
                    // A photograph of Level 188 wears its look of the pack.
                    if let Some(model) = model {
                        set_look(&stack, model);
                    }
                    display.set_item(Some(stack));
                }
            }
        },
    }
    entity
}

/// A warning line on the console, as [`log_error`].
pub fn log_warn(line: &str) {
    #[cfg(not(test))]
    strawberry_plugin_api::logging::log(strawberry_plugin_api::logging::LogLevel::Warn, line);
    #[cfg(test)]
    eprintln!("{line}");
}

/// An error line on the console: the server's log; in unit tests (no server) the test's own output.
pub fn log_error(line: &str) {
    #[cfg(not(test))]
    strawberry_plugin_api::logging::log(strawberry_plugin_api::logging::LogLevel::Error, line);
    #[cfg(test)]
    eprintln!("{line}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_item_is_the_same_with_or_without_its_namespace() {
        assert!(super::same_item("minecraft:honey_bottle", "honey_bottle"));
        assert!(super::same_item("honey_bottle", "minecraft:honey_bottle"));
        assert!(!super::same_item("minecraft:honey_bottle", "glass_bottle"));
    }

    /// Every sound of the game goes through this module, so the one switch [`super::SOUNDS`] covers
    /// all of them.
    #[test]
    fn every_sound_goes_through_this_module() {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let mut sources = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut sources,
        );
        let here = std::path::Path::new("game").join("host.rs");
        for (path, text) in sources {
            if path.ends_with(&here) {
                continue;
            }
            assert!(
                !text.contains(".play_sound")
                    && !text.contains(".play_custom_sound")
                    && !text.contains(".stop_custom_sound")
                    && !text.contains(".stop_sound("),
                "{} plays a sound without going through host",
                path.display()
            );
        }
    }
}

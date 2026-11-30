//! The survey's trail at run time (`design/survey.md`). The rules are pure in
//! `crate::survey`, what stands where in `crate::survey_scene`; this module makes the host calls.
//!
//! - **Parts**: twice a second, each party's parts of each level one of its members is in are
//!   brought up to its state: made (hidden, per party), changed in place, taken away, and shown to
//!   the members who are to see them. A member's own language is on the texts that have words.
//!   The ink the lamp shows is kept for the party; a winch's mark is for the member who holds the
//!   lamp in the room across the court, while he does.
//! - **Clicks** on a part's box ([`clicked_entity`]), the valves a lock holds ([`valve_blocked`]),
//!   the clock placed on a floor ([`use_item`]), the cover of the city's windows ([`covered`]).
//! - **The kit** is given through the market script `custom-models` (registered when it answers),
//!   else as the vanilla item with the same name and lines.
//! - Nothing of this is saved: a restart or a reload draws every party's locks anew. A player's
//!   pages and finished runs are written to the platform's player data for the lobby.

use std::collections::{HashMap, HashSet};

use creator_kit::props::EntityId;
use custom_models_api::{Behaviour, Model};
use strawberry_plugin_api::common::GameMode;
use strawberry_plugin_api::display::{
    BillboardMode, InteractionEntity, ItemDisplayEntity,
};
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::player_data::{self, DataState, Value};
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::common::{Hand, RgbColor};
use strawberry_plugin_api::wit::strawberry::plugin::data_components::DataComponent;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Entity, EntityType, Player, PlayerEntityVisibilityExt, Server, TextDisplayEntity, World};

use super::host::{self, TAG_FLAVOR};
use super::{Area, Game, flow};
use crate::data::Id;
use crate::items::Item;
use crate::lang::{self, Lang};
use crate::notebook::{Note, Owner};
use crate::spectate::Stop;
use crate::survey::{self as rules, KIT, Kit, MAX_CLOCKS, UMBRELLA_USES, WRONG_PULL_MIND};
use crate::survey_scene::{self as scene, Action, Key, Part, PartyState, Seen, Shape, Words};
use crate::geom::Level;

/// The parts of a party are brought up to date this often, and a ringing clock strikes.
const SYNC_TICKS: u64 = 10;
/// A part is made once a member is this near it; the winch marks are read across the court.
const SPAWN_REACH: f64 = 64.0;
/// A part is taken away once every member is this far.
const DROP_REACH: f64 = 96.0;
/// A member sees a part this near.
const SHOW_REACH: f64 = 72.0;
/// A click on a part's box counts this near.
const CLICK_REACH: f64 = 8.0;
/// The `player_data` keys of a player's pages (bits) and finished runs.
pub const PAGES_KEY: &str = "pages";
pub const FINISHES_KEY: &str = "finishes";
/// The light that stands at Level 0's post (an invisible light block of the party's view).
const POST_LIGHT: u8 = crate::palette::LIGHT_11;

/// What a member took once in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Claim {
    LockerLoot,
    Umbrella,
    StationClock,
}

/// One part in the world.
struct Spawned {
    prop: EntityId,
    network: i32,
    part: Part,
    shown: HashSet<Id>,
}

/// One party's survey.
pub struct Party {
    pub state: PartyState,
    /// The ink the lamp has shown them.
    revealed: HashSet<(Level, Key)>,
    spawned: HashMap<(Level, Key), Spawned>,
    claims: HashSet<(Id, Claim)>,
    /// The levels whose fake blocks (the post's light, the bare valves) are up.
    fixtures: HashSet<Level>,
}

impl Party {
    fn new(state: PartyState) -> Self {
        Self {
            state,
            revealed: HashSet::new(),
            spawned: HashMap::new(),
            claims: HashSet::new(),
            fixtures: HashSet::new(),
        }
    }
}

/// A clock ringing on a floor.
struct Ringing {
    session: u64,
    level: Level,
    pos: (f64, f64, f64),
    until: u64,
    owner: Id,
    prop: Option<EntityId>,
}

/// The survey of every party.
#[derive(Default)]
pub struct Survey {
    parties: HashMap<u64, Party>,
    /// A part's box, by its entity's network id.
    boxes: HashMap<i32, (u64, Level, Key)>,
    clocks: Vec<Ringing>,
    /// The ids `custom-models` gave the kit, once it took them.
    models: HashMap<Kit, String>,
    /// Members holding the lamp, as the last pass saw.
    lamps: HashSet<Id>,
    /// Each member's umbrella uses.
    worn: HashMap<Id, u32>,
    /// The tick each holder's umbrella wore last.
    worn_at: HashMap<Id, u64>,
    /// Pages found and runs finished that wait for a player's data.
    owed_pages: HashMap<Id, u16>,
    owed_finishes: HashMap<Id, i64>,
    last_click: HashMap<Id, u64>,
}

impl Survey {
    /// Whether he held the lamp in the last pass: the creature notices him from farther.
    #[must_use]
    pub fn holds_lamp(&self, id: Id) -> bool {
        self.lamps.contains(&id)
    }

    /// Whether `session`'s party powered the office's exit signs.
    #[must_use]
    pub fn office_powered(&self, session: u64) -> bool {
        self.parties
            .get(&session)
            .is_some_and(|p| p.state.office.powered)
    }

    /// Whether front `front`'s winch shows its mark.
    #[must_use]
    pub fn winch_right(&self, session: u64, front: usize) -> bool {
        self.parties
            .get(&session)
            .is_some_and(|p| p.state.winches.right(front))
    }

    /// The party's state, for tests and the other levels' rules.
    #[must_use]
    pub fn state(&self, session: u64) -> Option<&PartyState> {
        self.parties.get(&session).map(|p| &p.state)
    }
}

/// The party's survey, made on first need with its own numbers.
pub fn ensure_party(g: &mut Game, session: u64) {
    if g.survey.parties.contains_key(&session) {
        return;
    }
    let state = PartyState::new(&mut |n| g.random(n));
    g.survey.parties.insert(session, Party::new(state));
}

// ------------------------------------------------------------------ the kit

/// Registers the kit's models with `custom-models`, once it answers. Without it the kit stays
/// vanilla items with the same names.
pub fn register_models(g: &mut Game) {
    if g.survey.models.len() == KIT.len() {
        return;
    }
    let names: Vec<[(String, String); 4]> = KIT
        .iter()
        .map(|kit| {
            let key = kit.item().keys()[0];
            [Lang::En, Lang::Fr, Lang::Es, Lang::Tr]
                .map(|l| (code(l).to_owned(), crate::items::without_codes(&lang::text(l, key, &[]))))
        })
        .collect();
    let pairs: Vec<Vec<(&str, &str)>> = names
        .iter()
        .map(|four| four.iter().map(|(c, n)| (c.as_str(), n.as_str())).collect())
        .collect();
    let files: Vec<[(&str, &[u8]); 1]> = KIT
        .iter()
        .map(|kit| [("texture.png", kit.texture())])
        .collect();
    let models: Vec<Model> = KIT
        .iter()
        .enumerate()
        .map(|(i, kit)| Model {
            name: kit.model(),
            names: &pairs[i],
            base: Some(Item::SurveyLamp.base()),
            stack: Some(kit.stack()),
            files: &files[i],
            wear: None,
            behaviour: Behaviour::NONE,
            variant_of: None,
        })
        .collect();
    match custom_models_api::register_all(&models) {
        Ok(registered) => {
            for (kit, one) in KIT.iter().zip(registered) {
                g.survey.models.insert(*kit, one.id);
            }
        }
        // `custom-models` is not loaded yet or refused them: tried again at the next join.
        Err(e) => host::log_error(&format!("Backrooms Demo: the kit's models wait ({e})")),
    }
}

const fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Fr => "fr",
        Lang::Es => "es",
        Lang::Tr => "tr",
    }
}

fn dress(g: &Game, id: Id, kit: Kit, stack: &ItemStack) {
    let lang = g.lang(id);
    let item = kit.item();
    stack.set_custom_name(Some(host::span(&crate::items::name(item, lang))));
    stack.set_lore(
        crate::items::lore(item, lang)
            .iter()
            .map(|l| host::line(l))
            .collect(),
    );
    stack.set_component(
        DataComponent::TooltipStyle,
        &crate::components::tooltip_style(item.kind().tooltip_style()),
    );
    stack.set_component(
        DataComponent::MaxStackSize,
        &crate::components::var_int(u32::from(kit.stack())),
    );
    if kit == Kit::Umbrella {
        let used = g.survey.worn.get(&id).copied().unwrap_or(0);
        stack.set_component(
            DataComponent::MaxDamage,
            &crate::components::var_int(UMBRELLA_USES),
        );
        stack.set_component(DataComponent::Damage, &crate::components::var_int(used));
    }
    host::tag(stack, TAG_FLAVOR);
    host::tag(stack, kit.tag());
}

/// Gives `count` of a kit item (through `custom-models` when it took the kit), dressed as the
/// game's items are. False when there is no room.
pub fn give(g: &mut Game, p: &Player, id: Id, kit: Kit, count: u8) -> bool {
    register_models(g);
    let count = count.clamp(1, kit.stack());
    if let Some(model) = g.survey.models.get(&kit).cloned() {
        match custom_models_api::give(p, &model, count) {
            Ok(slot) => {
                if let Ok(slot) = u8::try_from(slot)
                    && let Some(stack) = p.get_inventory_item(slot)
                {
                    dress(g, id, kit, &stack);
                    p.set_inventory_item(slot, Some(stack));
                }
                return true;
            }
            Err(e) if e.kind == custom_models_api::ErrorKind::Full => {
                host::bar_text(p, g.lang(id), "backrooms.survey.no_room", &[]);
                return false;
            }
            Err(_) => {}
        }
    }
    let items = host::main_items(p);
    let Some(slot) = host::first_empty(&items) else {
        host::bar_text(p, g.lang(id), "backrooms.survey.no_room", &[]);
        return false;
    };
    let stack = ItemStack::new(kit.item().base(), count);
    dress(g, id, kit, &stack);
    p.set_inventory_item(slot, Some(stack));
    true
}

/// How many of a kit item he holds anywhere.
#[must_use]
pub fn count_of(p: &Player, kit: Kit) -> u32 {
    let mut total: u32 = host::main_items(p)
        .iter()
        .flatten()
        .filter(|s| host::has_tag(s, kit.tag()))
        .map(|s| u32::from(s.get_count()))
        .sum();
    if let Some(off) = p.get_inventory().get_off_hand()
        && host::has_tag(&off, kit.tag())
    {
        total += u32::from(off.get_count());
    }
    total
}

/// The kit item in his main hand.
#[must_use]
pub fn held(p: &Player) -> Option<Kit> {
    let stack = p.get_item_in_hand(Hand::Right)?;
    KIT.into_iter().find(|k| host::has_tag(&stack, k.tag()))
}

/// Takes one of a kit item from him.
fn take_one(p: &Player, kit: Kit) -> bool {
    for (slot, stack) in host::main_items(p).into_iter().enumerate() {
        if let Some(stack) = stack
            && host::has_tag(&stack, kit.tag())
            && let Ok(slot) = u8::try_from(slot)
        {
            let left = stack.get_count().saturating_sub(1);
            if left == 0 {
                p.set_inventory_item(slot, None);
            } else {
                stack.set_count(left);
                p.set_inventory_item(slot, Some(stack));
            }
            return true;
        }
    }
    false
}

// ------------------------------------------------------------------ who is where

/// Everyone of `session` in `level`: id, feet, whether he plays (not dead, not watching).
fn members(g: &Game, session: u64, level: Level) -> Vec<(Id, (f64, f64, f64), bool)> {
    let mut out: Vec<_> = g
        .online
        .iter()
        .filter(|(id, o)| {
            o.area == Area::Level(level) && g.parties.session_of(**id) == Some(session)
        })
        .map(|(id, o)| (*id, o.pos, !o.dead && super::city::alive(g, *id)))
        .collect();
    out.sort_unstable_by_key(|m| m.0);
    out
}

fn distance2(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    let (dx, dy, dz) = (a.0 - b.0, a.1 - b.1, a.2 - b.2);
    dx * dx + dy * dy + dz * dz
}

fn within(a: (f64, f64, f64), b: (f64, f64, f64), reach: f64) -> bool {
    distance2(a, b) <= reach * reach
}

// ------------------------------------------------------------------ the tick

/// One game tick: work only on its own ticks.
pub fn tick(g: &mut Game, server: &Server) {
    if g.tick.is_multiple_of(rules::STRIKE_TICKS) {
        ring_tick(g, server);
    }
    if g.tick.is_multiple_of(SYNC_TICKS) {
        sync(g, server);
    }
}

/// The parties that play now, level by level.
fn present(g: &Game) -> Vec<(u64, Level)> {
    let mut out: Vec<(u64, Level)> = g
        .online
        .iter()
        .filter_map(|(id, o)| match o.area {
            Area::Level(level) => g.parties.session_of(*id).map(|s| (s, level)),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn sync(g: &mut Game, server: &Server) {
    let here = present(g);
    // A party with nobody left in the game at all is forgotten, its parts with it.
    let online: HashSet<u64> = g
        .online
        .keys()
        .filter_map(|id| g.parties.session_of(*id))
        .collect();
    let gone: Vec<u64> = g
        .survey
        .parties
        .keys()
        .copied()
        .filter(|s| !online.contains(s))
        .collect();
    for session in gone {
        if let Some(party) = g.survey.parties.remove(&session) {
            for (_, spawned) in party.spawned {
                g.survey.boxes.remove(&spawned.network);
                g.entities.remove(spawned.prop);
            }
        }
    }
    // A level with nobody of the party in it: its parts go (its state stays).
    let sessions: Vec<u64> = g.survey.parties.keys().copied().collect();
    for session in sessions {
        let empty: Vec<(Level, Key)> = g
            .survey
            .parties
            .get(&session)
            .map(|p| {
                p.spawned
                    .keys()
                    .copied()
                    .filter(|(level, _)| !here.contains(&(session, *level)))
                    .collect()
            })
            .unwrap_or_default();
        for key in empty {
            drop_part(g, session, key);
        }
        if let Some(party) = g.survey.parties.get_mut(&session) {
            party
                .fixtures
                .retain(|level| here.contains(&(session, *level)));
        }
    }
    g.survey.lamps.clear();
    for (session, level) in here {
        sync_level(g, server, session, level);
    }
}

/// What the party's valves and doors already say: a run continued after a valve was pulled has
/// that valve's handle and gauges done.
fn catch_up(g: &mut Game, session: u64, id: Id) {
    let pulled = g.valve_progress(id);
    let Some(party) = g.survey.parties.get_mut(&session) else {
        return;
    };
    for (i, valve) in [(0, 2), (1, 4)] {
        if pulled >= valve {
            party.state.handles[i] = scene::Handle {
                found: true,
                fitted: true,
            };
        }
    }
    if pulled >= 3 {
        party.state.gauges.level = true;
        party.state.gauges.needles = [rules::LEVEL_MARK; 3];
    }
}

/// The fake blocks a level needs: the light at the first post, the levers of the bare valves taken
/// away. Fitting a handle gives its lever back.
fn fixtures(g: &mut Game, session: u64, level: Level) {
    let Some(party) = g.survey.parties.get(&session) else {
        return;
    };
    if party.fixtures.contains(&level) {
        return;
    }
    let mut changes: Vec<(crate::fake_blocks::Pos, Option<crate::fake_blocks::State>)> =
        Vec::new();
    match level {
        Level::L0 => {
            let (x, z) = scene::L0_POST;
            changes.push((
                (x + 1, crate::geom::FLOOR_Y + 3, z + 1),
                Some(g.states[usize::from(POST_LIGHT)]),
            ));
        }
        Level::L37 => {
            for (i, valve) in scene::BARE_VALVES.into_iter().enumerate() {
                if !party.state.handles[i].fitted
                    && let Some(pos) = crate::geom::node_location(Level::L37, valve)
                {
                    changes.push((pos, Some(g.states[usize::from(crate::palette::AIR)])));
                }
            }
        }
        Level::L4 | Level::L188 => {}
    }
    if !changes.is_empty() {
        g.fake_change((session, Stop::Level(level)), &changes);
    }
    if let Some(party) = g.survey.parties.get_mut(&session) {
        party.fixtures.insert(level);
    }
}

fn sync_level(g: &mut Game, server: &Server, session: u64, level: Level) {
    let here = members(g, session, level);
    let Some(&(first, ..)) = here.first() else {
        return;
    };
    ensure_party(g, session);
    if level == Level::L37 {
        catch_up(g, session, first);
    }
    fixtures(g, session, level);
    // Who holds what: only the living read the ink.
    let mut lamp = Vec::new();
    for &(id, pos, living) in &here {
        if living
            && let Some(p) = flow::player(server, id)
            && held(&p) == Some(Kit::Lamp)
        {
            lamp.push((id, pos));
            g.survey.lamps.insert(id);
        }
    }
    let template = g.template.clone();
    let Some(party) = g.survey.parties.get_mut(&session) else {
        return;
    };
    let parts = scene::scene(&template, level, &party.state);
    let mut newly = false;
    for part in &parts {
        if let Seen::Lamp(reach) = part.seen
            && lamp.iter().any(|(_, pos)| within(*pos, part.pos, reach))
        {
            newly |= party.revealed.insert((level, part.key));
        }
    }
    if newly {
        for &(id, ..) in &here {
            if let Some(p) = flow::player(server, id) {
                host::sound_at(&p, Sound::BlockAmethystBlockChime, 0.5, 1.2);
            }
        }
    }
    // What is not in the scene any more goes.
    let keys: HashSet<Key> = parts.iter().map(|p| p.key).collect();
    let stale: Vec<(Level, Key)> = party
        .spawned
        .keys()
        .copied()
        .filter(|(l, k)| *l == level && !keys.contains(k))
        .collect();
    for key in stale {
        drop_part(g, session, key);
    }
    for part in parts {
        sync_part(g, server, session, level, &here, &lamp, part);
    }
}

fn drop_part(g: &mut Game, session: u64, key: (Level, Key)) {
    let Some(party) = g.survey.parties.get_mut(&session) else {
        return;
    };
    if let Some(spawned) = party.spawned.remove(&key) {
        g.survey.boxes.remove(&spawned.network);
        g.entities.remove(spawned.prop);
    }
}

fn sync_part(
    g: &mut Game,
    server: &Server,
    session: u64,
    level: Level,
    here: &[(Id, (f64, f64, f64), bool)],
    lamp: &[(Id, (f64, f64, f64))],
    part: Part,
) {
    let key = (level, part.key);
    let nearest = here
        .iter()
        .map(|m| distance2(m.1, part.pos))
        .fold(f64::INFINITY, f64::min);
    let existing = g
        .survey
        .parties
        .get(&session)
        .and_then(|p| p.spawned.get(&key))
        .map(|s| (s.prop, s.part == part, s.part.shape.kind() == part.shape.kind()));
    match existing {
        Some((prop, same, kind)) => {
            let alive = g.entities.get(prop).is_some();
            if !alive || nearest > DROP_REACH * DROP_REACH || (!same && !kind) {
                drop_part(g, session, key);
                return;
            }
            if !same {
                if let Some(entity) = g.entities.get(prop) {
                    configure(entity, &part);
                }
                if let Some(party) = g.survey.parties.get_mut(&session)
                    && let Some(spawned) = party.spawned.get_mut(&key)
                {
                    spawned.part = part.clone();
                    // The new words in each viewer's language.
                    spawned.shown.clear();
                }
            }
        }
        None => {
            if nearest > SPAWN_REACH * SPAWN_REACH {
                return;
            }
            let Some(world) = world_of(server, here) else {
                return;
            };
            if !spawn(g, &world, session, level, &part) {
                return;
            }
        }
    }
    show(g, server, session, level, here, lamp, &part);
}

fn world_of(server: &Server, here: &[(Id, (f64, f64, f64), bool)]) -> Option<World> {
    here.iter()
        .find_map(|m| flow::player(server, m.0))
        .map(|p| p.get_world())
}

fn spawn(g: &mut Game, world: &World, session: u64, level: Level, part: &Part) -> bool {
    if !host::may_spawn(world, part.pos.0, part.pos.2) {
        return false;
    }
    let kind = match part.shape {
        Shape::Text { .. } => EntityType::TextDisplay,
        Shape::Item { .. } => EntityType::ItemDisplay,
        Shape::Hit { .. } => EntityType::Interaction,
    };
    let owner = Id::from(session);
    let made = g.entities.spawn(world, kind, part.pos, owner, g.tick, |entity| {
        entity.set_visible_by_default(false);
        configure(entity, part);
    });
    let Some((prop, network)) = made else {
        return false;
    };
    if matches!(part.shape, Shape::Hit { .. }) {
        g.survey.boxes.insert(network, (session, level, part.key));
    }
    let Some(party) = g.survey.parties.get_mut(&session) else {
        return false;
    };
    party.spawned.insert(
        (level, part.key),
        Spawned {
            prop,
            network,
            part: part.clone(),
            shown: HashSet::new(),
        },
    );
    true
}

fn colour(rgb: u32) -> RgbColor {
    let [_, r, g, b] = rgb.to_be_bytes();
    RgbColor { r, g, b }
}

/// A part's words in `lang`.
fn words(words: &Words, lang: Lang, rgb: u32) -> TextComponent {
    let text = match words {
        Words::Raw(text) => text.clone(),
        Words::Line(key) => crate::items::without_codes(&lang::text(lang, key, &[])),
    };
    TextComponent::text(&text).color_rgb(colour(rgb))
}

/// The plate behind a text: the screens' dark, mostly opaque.
const PLATE: i32 = i32::from_be_bytes([0xB0, 0x1B, 0x1A, 0x17]);
/// A display's brightness at its fullest (block light 15, sky light 15).
const FULL_BRIGHT: i32 = (15 << 4) | (15 << 20);

fn configure(entity: &Entity, part: &Part) {
    match &part.shape {
        Shape::Text {
            words: w,
            scale,
            yaw,
            turning,
            colour: rgb,
            plate,
        } => {
            entity.set_rotation(*yaw, 0.0);
            let Some(display) = TextDisplayEntity::from_entity(entity) else {
                return;
            };
            display.set_text(words(w, Lang::En, *rgb));
            let base = display.get_display();
            base.set_billboard(if *turning {
                BillboardMode::Vertical
            } else {
                BillboardMode::Fixed
            });
            base.set_transformation(host::transformation(
                [0.0; 3],
                [*scale; 3],
                [0.0, 0.0, 0.0, 1.0],
            ));
            display.set_default_background(false);
            display.set_background(if *plate { PLATE } else { 0 });
            display.set_shadow(false);
            display.set_see_through(false);
            display.set_line_width(200);
            // The ink glows faintly; a mark across the court is read from far.
            if matches!(part.seen, Seen::Lamp(_) | Seen::Across(_)) {
                base.set_brightness(FULL_BRIGHT);
            }
            if matches!(part.seen, Seen::Across(_)) {
                base.set_view_range(2.0);
            }
        }
        Shape::Item {
            item,
            size,
            rotation,
            turning,
        } => {
            let Some(display) = ItemDisplayEntity::from_entity(entity) else {
                return;
            };
            let base = display.get_display();
            base.set_billboard(if *turning {
                BillboardMode::Vertical
            } else {
                BillboardMode::Fixed
            });
            base.set_transformation(host::transformation([0.0; 3], *size, *rotation));
            display.set_item(Some(ItemStack::new(item, 1)));
        }
        Shape::Hit { width, height } => {
            let Some(hit) = InteractionEntity::from_entity(entity) else {
                return;
            };
            hit.set_width(*width);
            hit.set_height(*height);
            hit.set_response(true);
        }
    }
}

/// Shows a part to the members who are to see it, hides it from the others.
fn show(
    g: &mut Game,
    server: &Server,
    session: u64,
    level: Level,
    here: &[(Id, (f64, f64, f64), bool)],
    lamp: &[(Id, (f64, f64, f64))],
    part: &Part,
) {
    let key = (level, part.key);
    let want: Vec<(Id, (f64, f64, f64))> = {
        let Some(party) = g.survey.parties.get(&session) else {
            return;
        };
        let revealed = party.revealed.contains(&key);
        here.iter()
            .filter(|(id, pos, _)| {
                within(*pos, part.pos, SHOW_REACH)
                    && match part.seen {
                        Seen::Party => true,
                        Seen::Lamp(_) => revealed,
                        Seen::Across(front) => {
                            lamp.iter().any(|(l, _)| l == id)
                                && crate::city_waves::room_at(*pos)
                                    == Some(rules::opposite(usize::from(front)))
                        }
                    }
            })
            .map(|(id, pos, _)| (*id, *pos))
            .collect()
    };
    let Some(party) = g.survey.parties.get_mut(&session) else {
        return;
    };
    let Some(spawned) = party.spawned.get_mut(&key) else {
        return;
    };
    let Some(entity) = g.entities.get(spawned.prop) else {
        return;
    };
    let wanted: HashSet<Id> = want.iter().map(|w| w.0).collect();
    spawned.shown.retain(|id| {
        if wanted.contains(id) {
            return true;
        }
        if let Some(p) = flow::player(server, *id) {
            p.hide(entity);
        }
        false
    });
    for (id, _) in want {
        if spawned.shown.contains(&id) {
            continue;
        }
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        p.show(entity);
        if let Shape::Text {
            words: w @ Words::Line(_),
            colour: rgb,
            ..
        } = &part.shape
        {
            let lang = g.online.get(&id).map_or(Lang::En, |o| o.lang);
            if lang != Lang::En
                && let Some(display) = TextDisplayEntity::from_entity(entity)
                && let Err(e) = display.set_text_for(&p, Some(words(w, lang, *rgb)))
            {
                host::log_error(&format!("Backrooms Demo: a line in his language: {e}"));
            }
        }
        spawned.shown.insert(id);
    }
}

// ------------------------------------------------------------------ arrivals

/// He arrived in `level`: past Level 0 he carries the lamp (Level 0's post gives it), and Level
/// 4 says its signs are dark.
pub fn arrived(g: &mut Game, p: &Player, id: Id, level: Level) {
    register_models(g);
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    ensure_party(g, session);
    if level != Level::L0 && count_of(p, Kit::Lamp) == 0 {
        give(g, p, id, Kit::Lamp, 1);
    }
    if level == Level::L4 && !g.survey.office_powered(session) {
        host::say(p, g.lang(id), "backrooms.survey.panel_dead", &[]);
    }
}

// ------------------------------------------------------------------ clicks

/// A right click on an entity: true when it was a part's box of his party.
pub fn clicked_entity(g: &mut Game, server: &Server, p: &Player, id: Id, network: i32) -> bool {
    let Some(&(session, level, key)) = g.survey.boxes.get(&network) else {
        return false;
    };
    if g.parties.session_of(id) != Some(session) || !g.in_level(id, level) {
        return true;
    }
    let Some(at) = g
        .survey
        .parties
        .get(&session)
        .and_then(|s| s.spawned.get(&(level, key)))
        .map(|s| s.part.pos)
    else {
        return true;
    };
    if !within(p.get_position(), at, CLICK_REACH) {
        return true;
    }
    // One click fires once for each hand.
    if g.survey.last_click.insert(id, g.tick) == Some(g.tick) {
        return true;
    }
    if let Some(action) = scene::action(key) {
        act(g, server, p, id, session, level, at, action);
        // What the click changed shows at once.
        sync_level(g, server, session, level);
    }
    true
}

fn click_sound(server: &Server, g: &Game, session: u64, level: Level, at: (f64, f64, f64), sound: Sound, pitch: f32) {
    for (id, ..) in members(g, session, level) {
        if let Some(p) = flow::player(server, id) {
            host::sound_at_pos(&p, at, sound, 0.8, pitch);
        }
    }
}

fn say_party(server: &Server, g: &Game, session: u64, level: Level, key: &str) {
    for (id, ..) in members(g, session, level) {
        if let Some(p) = flow::player(server, id) {
            host::say(&p, g.lang(id), key, &[]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn act(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    session: u64,
    level: Level,
    at: (f64, f64, f64),
    action: Action,
) {
    match action {
        Action::TakeLamp => {
            if count_of(p, Kit::Lamp) > 0 {
                host::bar_text(p, g.lang(id), "backrooms.survey.lamp_have", &[]);
            } else if give(g, p, id, Kit::Lamp, 1) {
                host::sound_at(p, Sound::BlockChainPlace, 0.8, 1.2);
                host::say(p, g.lang(id), "backrooms.survey.lamp_taken", &[]);
            }
        }
        Action::Read(page) => {
            found(g, p, id, page);
            if page == 7 {
                station(g, p, id, session);
            }
        }
        Action::Locker(i) => {
            let opened = g
                .survey
                .parties
                .get_mut(&session)
                .is_some_and(|s| s.state.locker.turn(usize::from(i)));
            click_sound(server, g, session, level, at, Sound::BlockLeverClick, 1.2);
            if opened {
                click_sound(server, g, session, level, at, Sound::BlockIronDoorOpen, 0.8);
                say_party(server, g, session, level, "backrooms.survey.locker_open");
                locker_loot(g, server, session);
            }
        }
        Action::PickHandle(i) => pick_handle(g, server, session, usize::from(i)),
        Action::FitHandle(i) => fit_handle(g, server, p, id, session, usize::from(i)),
        Action::Wheel(i) => {
            let outcome = g.survey.parties.get_mut(&session).map(|s| {
                let was = s.state.gauges.level;
                let levelled = s.state.gauges.turn(usize::from(i));
                (was, levelled)
            });
            match outcome {
                Some((false, false)) => {
                    click_sound(server, g, session, level, at, Sound::BlockLeverClick, 0.7);
                }
                Some((false, true)) => {
                    click_sound(server, g, session, level, at, Sound::BlockIronDoorOpen, 1.0);
                    say_party(server, g, session, level, "backrooms.survey.gauges_level");
                }
                _ => {}
            }
        }
        Action::Panel(i) => {
            if let Some(s) = g.survey.parties.get_mut(&session) {
                s.state.office.turn(usize::from(i));
            }
            click_sound(server, g, session, level, at, Sound::BlockLeverClick, 1.4);
        }
        Action::PullLever => pull_lever(g, server, session, at),
        Action::TakeUmbrella => take_umbrella(g, p, id, session),
        Action::Winch(i) => {
            if let Some(s) = g.survey.parties.get_mut(&session) {
                s.state.winches.turn(usize::from(i));
            }
            click_sound(server, g, session, level, at, Sound::BlockChainStep, 1.3);
        }
    }
}

/// The locker's loot, once for each member in Level 0.
fn locker_loot(g: &mut Game, server: &Server, session: u64) {
    for (id, ..) in members(g, session, Level::L0) {
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if !g
            .survey
            .parties
            .get_mut(&session)
            .is_some_and(|s| s.claims.insert((id, Claim::LockerLoot)))
        {
            continue;
        }
        let room = MAX_CLOCKS.saturating_sub(u8::try_from(count_of(&p, Kit::Clock)).unwrap_or(0));
        if room > 0 {
            give(g, &p, id, Kit::Clock, room.min(2));
        }
        let juice = host::described(
            Item::Juice,
            g.lang(id),
            &[crate::survival::TAG_JUICE, TAG_FLAVOR],
        );
        flow::add_flavour(&p, juice);
        host::say(&p, g.lang(id), "backrooms.survey.locker_loot", &[]);
    }
}

fn pick_handle(g: &mut Game, server: &Server, session: u64, i: usize) {
    let picked = g.survey.parties.get_mut(&session).is_some_and(|s| {
        let Some(handle) = s.state.handles.get_mut(i) else {
            return false;
        };
        let new = !handle.found;
        handle.found = true;
        new
    });
    if !picked {
        return;
    }
    for (id, ..) in members(g, session, Level::L37) {
        if let Some(p) = flow::player(server, id) {
            give(g, &p, id, Kit::Handle, 1);
            host::sound_at(&p, Sound::BlockChainPlace, 0.9, 0.8);
            host::say(&p, g.lang(id), "backrooms.survey.handle_picked", &[]);
        }
    }
}

fn fit_handle(g: &mut Game, server: &Server, p: &Player, id: Id, session: u64, stem: usize) {
    let fits = g.survey.parties.get_mut(&session).is_some_and(|s| {
        let found = s.state.handles.iter().filter(|h| h.found).count();
        let fitted = s.state.handles.iter().filter(|h| h.fitted).count();
        let Some(handle) = s.state.handles.get_mut(stem) else {
            return false;
        };
        if handle.fitted || found <= fitted {
            return false;
        }
        handle.fitted = true;
        true
    });
    if !fits {
        host::bar_text(p, g.lang(id), "backrooms.survey.handle_needed", &[]);
        host::sound_at(p, Sound::BlockNoteBlockBass, 0.6, 0.6);
        return;
    }
    for (member, ..) in members(g, session, Level::L37) {
        if let Some(mp) = flow::player(server, member) {
            take_one(&mp, Kit::Handle);
            host::sound_at(&mp, Sound::BlockIronDoorClose, 0.9, 1.1);
            host::say(&mp, g.lang(member), "backrooms.survey.handle_fitted", &[]);
        }
    }
    // The lever is the party's again.
    if let Some(pos) = crate::geom::node_location(Level::L37, scene::BARE_VALVES[stem]) {
        g.fake_change((session, Stop::Level(Level::L37)), &[(pos, None)]);
    }
}

fn pull_lever(g: &mut Game, server: &Server, session: u64, at: (f64, f64, f64)) {
    use crate::survey::Pull;
    let Some(pull) = g.survey.parties.get_mut(&session).map(|s| s.state.office.pull()) else {
        return;
    };
    match pull {
        Pull::Powered => {
            click_sound(server, g, session, Level::L4, at, Sound::BlockLeverClick, 0.8);
            say_party(server, g, session, Level::L4, "backrooms.survey.panel_powered");
            if super::level4::begin(g, session) {
                let changes = super::level4::view(g, session);
                g.fake_change((session, Stop::Level(Level::L4)), &changes);
            }
        }
        Pull::Wrong => {
            click_sound(server, g, session, Level::L4, at, Sound::BlockNoteBlockBass, 0.5);
            for (id, _, living) in members(g, session, Level::L4) {
                if living && let Some(p) = flow::player(server, id) {
                    let mind = p.get_food_level().saturating_sub(1);
                    if !matches!(p.get_gamemode(), GameMode::Creative | GameMode::Spectator) {
                        p.set_food_level(mind);
                        p.set_saturation(p.get_saturation().min(f32::from(mind)));
                    }
                    host::say(&p, g.lang(id), "backrooms.survey.panel_wrong", &[]);
                }
            }
        }
        Pull::Already => {}
    }
}

fn take_umbrella(g: &mut Game, p: &Player, id: Id, session: u64) {
    let new = g
        .survey
        .parties
        .get_mut(&session)
        .is_some_and(|s| s.claims.insert((id, Claim::Umbrella)));
    if !new || count_of(p, Kit::Umbrella) > 0 {
        host::bar_text(p, g.lang(id), "backrooms.survey.umbrella_have", &[]);
        return;
    }
    g.survey.worn.remove(&id);
    if give(g, p, id, Kit::Umbrella, 1) {
        host::sound_at(p, Sound::ItemArmorEquipLeather, 0.8, 0.8);
        host::say(p, g.lang(id), "backrooms.survey.umbrella_taken", &[]);
        found(g, p, id, 6);
    } else if let Some(s) = g.survey.parties.get_mut(&session) {
        s.claims.remove(&(id, Claim::Umbrella));
    }
}

/// The city's post: a clock, and an umbrella for who has none, once.
fn station(g: &mut Game, p: &Player, id: Id, session: u64) {
    if !g
        .survey
        .parties
        .get_mut(&session)
        .is_some_and(|s| s.claims.insert((id, Claim::StationClock)))
    {
        return;
    }
    if u8::try_from(count_of(p, Kit::Clock)).unwrap_or(MAX_CLOCKS) < MAX_CLOCKS
        && give(g, p, id, Kit::Clock, 1)
    {
        host::say(p, g.lang(id), "backrooms.survey.station_clock", &[]);
    }
    if count_of(p, Kit::Umbrella) == 0 {
        g.survey.worn.remove(&id);
        if give(g, p, id, Kit::Umbrella, 1) {
            host::say(p, g.lang(id), "backrooms.survey.umbrella_spare", &[]);
        }
    }
}

// ------------------------------------------------------------------ the log

/// A member read `page`: it is his party's note, and on his record. Its sheet opens.
pub fn found(g: &mut Game, p: &Player, id: Id, page: u8) {
    let note = Note::Page(page);
    let owner = Owner::of(g.parties.session_of(id), id);
    let new = g.notes.found(owner, note);
    record_page(g, p, id, page);
    if new {
        let all = rules::PAGES.to_string();
        let n = page.to_string();
        host::bar_text(
            p,
            g.lang(id),
            "backrooms.survey.page_found",
            &[("page", &n), ("all", &all)],
        );
    }
    super::notebook::show_note(g, p, id, note, false);
}

/// The page on his record: written at once when his data is ready, else when it is.
fn record_page(g: &mut Game, p: &Player, id: Id, page: u8) {
    *g.survey.owed_pages.entry(id).or_default() |= rules::page_bit(page);
    flush(g, p, id);
}

/// He finished a run: it is counted on his record, and the last page is his. No sheet opens over
/// the fall.
pub fn finished(g: &mut Game, p: &Player, id: Id) {
    *g.survey.owed_finishes.entry(id).or_default() += 1;
    let owner = Owner::of(g.parties.session_of(id), id);
    g.notes.found(owner, Note::Page(rules::LAST_PAGE));
    record_page(g, p, id, rules::LAST_PAGE);
}

/// Writes what is owed to his record, when his data is ready.
pub fn flush(g: &mut Game, p: &Player, id: Id) {
    if player_data::state(p) != DataState::Ready {
        return;
    }
    if let Some(owed) = g.survey.owed_pages.get(&id).copied() {
        let stored = match player_data::get(p, PAGES_KEY) {
            Ok(Some(Value::Int(n))) => n,
            _ => 0,
        };
        let bits = stored | i64::from(owed);
        if bits == stored || player_data::set(p, PAGES_KEY, &Value::Int(bits)).is_ok() {
            g.survey.owed_pages.remove(&id);
        }
    }
    if let Some(owed) = g.survey.owed_finishes.get(&id).copied()
        && player_data::increment(p, FINISHES_KEY, owed).is_ok()
    {
        g.survey.owed_finishes.remove(&id);
    }
}

// ------------------------------------------------------------------ clocks

/// A right click with a kit item in the main hand: a clock is set down on a floor. True when the
/// click was the clock's.
pub fn use_item(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    clicked: Option<(i32, i32, i32)>,
) -> bool {
    let Some(Kit::Clock) = held(p) else {
        return false;
    };
    let Area::Level(level) = g.area(id) else {
        return false;
    };
    let Some(session) = g.parties.session_of(id) else {
        return false;
    };
    // The floor under the click: its block solid, the one over it air.
    let floor = clicked.filter(|&(x, y, z)| {
        g.template.block_at(x, y, z) != crate::palette::AIR
            && g.template.block_at(x, y + 1, z) == crate::palette::AIR
    });
    let Some((x, y, z)) = floor else {
        host::bar_text(p, g.lang(id), "backrooms.survey.clock_floor", &[]);
        return true;
    };
    let now = g.tick;
    if g.survey.clocks.iter().any(|c| c.owner == id && now < c.until) {
        host::bar_text(p, g.lang(id), "backrooms.survey.clock_one", &[]);
        return true;
    }
    if g.survey.last_click.insert(id, now) == Some(now) || !take_one(p, Kit::Clock) {
        return true;
    }
    let pos = (f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5);
    let until = now + rules::RING_TICKS;
    let owner = Id::from(session);
    let world = p.get_world();
    // The world is shared: the clock is shown to the party's members in this level only.
    let viewers: Vec<Player> = members(g, session, level)
        .into_iter()
        .filter_map(|m| flow::player(server, m.0))
        .collect();
    let prop = g
        .entities
        .spawn(&world, EntityType::ItemDisplay, (pos.0, pos.1 + 0.25, pos.2), owner, now, |entity| {
            entity.set_visible_by_default(false);
            if let Some(display) = ItemDisplayEntity::from_entity(entity) {
                let base = display.get_display();
                base.set_billboard(BillboardMode::Vertical);
                base.set_transformation(host::transformation(
                    [0.0; 3],
                    [0.5; 3],
                    [0.0, 0.0, 0.0, 1.0],
                ));
                display.set_item(Some(ItemStack::new("minecraft:clock", 1)));
            }
        })
        .map(|(prop, _)| prop);
    if let Some(entity) = prop.and_then(|prop| g.entities.get(prop)) {
        for viewer in &viewers {
            viewer.show(entity);
        }
    }
    g.survey.clocks.push(Ringing {
        session,
        level,
        pos,
        until,
        owner: id,
        prop,
    });
    if level == Level::L0 {
        let owners: Vec<Id> = members(g, session, level).into_iter().map(|m| m.0).collect();
        super::stalker::lure(g, server, &owners, pos, until);
    }
    ring(g, server, session, level, pos);
    true
}

fn ring(g: &Game, server: &Server, session: u64, level: Level, pos: (f64, f64, f64)) {
    let pitch = if (g.tick / rules::STRIKE_TICKS) % 2 == 0 { 1.7 } else { 1.55 };
    for (id, ..) in members(g, session, level) {
        if let Some(p) = flow::player(server, id) {
            host::sound_at_pos(&p, pos, Sound::BlockNoteBlockBell, 1.0, pitch);
        }
    }
}

fn ring_tick(g: &mut Game, server: &Server) {
    if g.survey.clocks.is_empty() {
        return;
    }
    let now = g.tick;
    let mut done = Vec::new();
    g.survey.clocks.retain(|c| {
        if now < c.until {
            return true;
        }
        done.extend(c.prop);
        false
    });
    for prop in done {
        g.entities.remove(prop);
    }
    let ringing: Vec<(u64, Level, (f64, f64, f64))> = g
        .survey
        .clocks
        .iter()
        .map(|c| (c.session, c.level, c.pos))
        .collect();
    for (session, level, pos) in ringing {
        ring(g, server, session, level, pos);
    }
}

// ------------------------------------------------------------------ the locks the levels ask about

/// Why the valve `node` of Level 37 does not turn for `id`'s party (a language key), or none.
#[must_use]
pub fn valve_blocked(g: &Game, id: Id, node: &str) -> Option<&'static str> {
    let session = g.parties.session_of(id)?;
    let state = g.survey.state(session)?;
    // A valve pulled already says what valves say.
    let pulled = g.valve_progress(id);
    let number: i32 = node.strip_prefix("valve_")?.parse().ok()?;
    if pulled >= number {
        return None;
    }
    match node {
        "valve_2" if !state.handles[0].fitted => Some("backrooms.survey.handle_needed"),
        "valve_4" if !state.handles[1].fitted => Some("backrooms.survey.handle_needed"),
        scene::GAUGED_VALVE if !state.gauges.level => Some("backrooms.survey.gauges_block"),
        _ => None,
    }
}

/// The party took the dead man's charge: its creatures stop waiting.
pub fn dead_man_taken(g: &mut Game, id: Id) {
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    let owners: Vec<Id> = members(g, session, Level::L0).into_iter().map(|m| m.0).collect();
    super::stalker::rouse(g, &owners);
}

/// A winch pulled with the wrong mark: it snaps back, the windows flare, the mind pays.
pub fn winch_wrong(g: &mut Game, server: &Server, p: &Player, id: Id, session: u64) {
    host::bar_text(p, g.lang(id), "backrooms.survey.winch_wrong", &[]);
    host::say(p, g.lang(id), "backrooms.survey.winch_hint", &[]);
    super::city::take_mind(g, p, id, WRONG_PULL_MIND);
    for (member, ..) in members(g, session, Level::L188) {
        if let Some(mp) = flow::player(server, member) {
            host::sound_at(&mp, Sound::BlockIronDoorClose, 0.9, 0.5);
        }
    }
}

/// Whether the windows of the city cannot see the member `victim` at `pos`: a clock rings beside
/// him, or an umbrella covers him (it wears a point a second).
pub fn covered(g: &mut Game, server: &Server, session: u64, pos: (f64, f64, f64)) -> bool {
    let now = g.tick;
    if g.survey.clocks.iter().any(|c| {
        c.session == session
            && c.level == Level::L188
            && rules::rings_near(c.pos, c.until, now, pos, rules::CLOCK_COVER)
    }) {
        return true;
    }
    let mut holders = Vec::new();
    for (id, at, living) in members(g, session, Level::L188) {
        if living
            && within(at, pos, rules::UMBRELLA_REACH)
            && let Some(p) = flow::player(server, id)
            && held(&p) == Some(Kit::Umbrella)
        {
            holders.push((id, at, p));
        }
    }
    let places: Vec<(f64, f64, f64)> = holders.iter().map(|h| h.1).collect();
    let Some(i) = rules::covered_by(&places, pos) else {
        return false;
    };
    let (holder, _, p) = &holders[i];
    wear(g, p, *holder);
    true
}

fn wear(g: &mut Game, p: &Player, id: Id) {
    let now = g.tick;
    if g.survey.worn_at.insert(id, now) == Some(now) {
        return;
    }
    let used = g.survey.worn.entry(id).or_default();
    *used += 1;
    let used = *used;
    let Some(stack) = p.get_item_in_hand(Hand::Right) else {
        return;
    };
    if used >= UMBRELLA_USES {
        p.set_item_in_hand(Hand::Right, None);
        g.survey.worn.remove(&id);
        host::sound_at(p, Sound::EntityItemBreak, 1.0, 0.8);
        host::bar_text(p, g.lang(id), "backrooms.survey.umbrella_broke", &[]);
        return;
    }
    stack.set_component(DataComponent::Damage, &crate::components::var_int(used));
    p.set_item_in_hand(Hand::Right, Some(stack));
}

/// He left the game's levels: what only lives while he plays goes.
pub fn forget(g: &mut Game, id: Id) {
    g.survey.lamps.remove(&id);
    g.survey.worn.remove(&id);
    g.survey.worn_at.remove(&id);
    g.survey.last_click.remove(&id);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::Online;
    use super::*;
    use crate::build::Template;
    use crate::data::Store;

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

    fn party(g: &mut Game, ids: &[Id], area: Area) -> u64 {
        for id in ids {
            let o = Online::new(
                format!("P{id}"),
                Lang::En,
                i32::try_from(*id).unwrap(),
                area,
            );
            g.online.insert(*id, o);
            // Each call is its own party: a lobby ticket group of its own.
            g.parties.start_group(*id, ids[0], ids, 0);
        }
        g.parties.session_of(ids[0]).unwrap()
    }

    #[test]
    fn each_party_has_locks_of_its_own() {
        let mut g = game();
        let a = party(&mut g, &[1, 2], Area::Level(Level::L0));
        let b = party(&mut g, &[3], Area::Level(Level::L0));
        assert_ne!(a, b);
        ensure_party(&mut g, a);
        ensure_party(&mut g, b);
        assert!(g.survey.state(a).is_some() && g.survey.state(b).is_some());
        assert!(!g.survey.office_powered(a));
        assert!(!g.survey.winch_right(a, 4));
        let mut draws = std::collections::HashSet::new();
        for session in [a, b] {
            let s = g.survey.state(session).unwrap();
            draws.insert((s.locker.code, s.winches.marks, s.office.circled));
        }
        assert_eq!(draws.len(), 2, "two parties, two draws");
    }

    #[test]
    fn a_valve_waits_for_its_handle_or_the_gauges() {
        let mut g = game();
        let session = party(&mut g, &[1], Area::Level(Level::L37));
        ensure_party(&mut g, session);
        assert_eq!(valve_blocked(&g, 1, "valve_1"), None, "the first valve teaches");
        assert_eq!(
            valve_blocked(&g, 1, "valve_2"),
            Some("backrooms.survey.handle_needed")
        );
        assert_eq!(
            valve_blocked(&g, 1, "valve_3"),
            Some("backrooms.survey.gauges_block")
        );
        assert_eq!(valve_blocked(&g, 1, "valve_5"), None, "the dive is as before");
        {
            let state = &mut g.survey.parties.get_mut(&session).unwrap().state;
            state.handles[0] = scene::Handle {
                found: true,
                fitted: true,
            };
            state.gauges.level = true;
        }
        assert_eq!(valve_blocked(&g, 1, "valve_2"), None);
        assert_eq!(valve_blocked(&g, 1, "valve_3"), None);
        assert_eq!(
            valve_blocked(&g, 1, "valve_4"),
            Some("backrooms.survey.handle_needed")
        );
        assert_eq!(valve_blocked(&g, 9, "valve_2"), None, "nobody else's");
    }

    /// A cord of the city works only once its winch's dial shows the front's mark, and
    /// the cord's click asks before it pulls.
    #[test]
    fn a_winch_is_right_only_on_its_fronts_mark() {
        let mut g = game();
        let session = party(&mut g, &[1], Area::Level(Level::L188));
        ensure_party(&mut g, session);
        for front in 0..4 {
            let state = &mut g.survey.parties.get_mut(&session).unwrap().state;
            while !state.winches.right(front) {
                state.winches.turn(front);
            }
            assert!(g.survey.winch_right(session, front), "front {front}");
            let state = &mut g.survey.parties.get_mut(&session).unwrap().state;
            state.winches.turn(front);
            assert!(!g.survey.winch_right(session, front), "front {front}");
        }
        let code = include_str!("city_windows.rs");
        let clicked = code.split("pub fn clicked(").nth(1).unwrap();
        assert!(
            clicked.find("winch_right(session, front)").unwrap()
                < clicked.find("pull(g, id, session, front)").unwrap()
        );
    }

    #[test]
    fn a_party_in_the_city_is_covered_by_a_ringing_clock_only_near_it() {
        let mut g = game();
        let session = party(&mut g, &[1], Area::Level(Level::L188));
        g.tick = 100;
        g.survey.clocks.push(Ringing {
            session,
            level: Level::L188,
            pos: (900.0, 65.0, 100.0),
            until: 200,
            owner: 1,
            prop: None,
        });
        let near = g
            .survey
            .clocks
            .iter()
            .any(|c| rules::rings_near(c.pos, c.until, g.tick, (902.0, 65.0, 100.0), rules::CLOCK_COVER));
        assert!(near);
        g.tick = 200;
        assert!(!g.survey.clocks.iter().any(|c| {
            rules::rings_near(c.pos, c.until, g.tick, (902.0, 65.0, 100.0), rules::CLOCK_COVER)
        }));
    }
}

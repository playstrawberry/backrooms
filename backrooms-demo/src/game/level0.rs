//! Level 0's run-time side: the events of the way to the wind charge, the Manila Room's
//! table (its paper and the key under it) and piano, the dead surveyor's locked door and its server
//! check, the dead man, the hole, and the red zones. The rules are pure in `places`, `manila`,
//! `story` and `red_zone`; this module makes the host calls.
//!
//! - **The events** go through the nodes (`flow::click_node`): the key is a right click on the
//!   Manila Room's table (its paper), the lock is reached on foot with the key, the dead man is a right
//!   click on the figure or any of its Interaction boxes. What the party found counts for each member
//!   (`Game::l0_events`).
//! - **The door** is air in the world. Each party sees, through the fake-block layer, a closed
//!   iron door there from the start (in plain sight) until its lock opens. The server
//!   puts anyone of a party without the key back in front of it, so a client that missed a packet
//!   is still stopped.
//! - **The dead man** is an npc-lite mannequin in the pack's hazmat skin. His charge is an item
//!   display shown to players whose party has yet to take it.
//! - **The hole**: only a party that found the dead man passes; anyone else in its region (a fly,
//!   any cheat) is put back on the floor under it.
//!   It is the level's exit: a member waits in its tunnel until his whole party is
//!   there, and then they all go on (`one_stop`).
//! - **The Old Key**: the key is an item in each member's hands from its find until the
//!   door opens (it stays in the lock); a late member takes his at the table. It cannot be
//!   dropped and leaves Level 0 with him. The door's rule is the party's find, not the item.
//! - **The compass** (`compass`): a player far from the thing his party must get next
//!   finds a compass in his inventory, its needle on that thing: the compass's own lodestone
//!   tracker (a plain compass's needle spun), and `Player::set_compass_target`, his own,
//!   for a Bedrock client; near it, or out of Level 0, dead or watching, it is gone.
//! - The red tint, piano, compass and the dead man's props have their own checks.

use std::collections::{HashMap, HashSet};

use creator_kit::props::EntityId;
use strawberry_plugin_api::display::{BillboardMode, InteractionEntity, ItemDisplayEntity};
use strawberry_plugin_api::events::{EventData, PlayerMoveEvent};
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::wit::strawberry::plugin::common::RgbColor;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::wit::strawberry::plugin::status_effect::StatusEffectType;
use strawberry_plugin_api::{EntityType, Player, PlayerEntityVisibilityExt, Server, World};

use super::host::{self, TAG_FLAVOR};
use super::{Game, flow};
use crate::compass::{self, Step, Target};
use crate::data::Id;
use crate::geom::{FLOOR_Y, Level};
use crate::items::Item;
use crate::places::{self, Event, Hole};
use crate::red_zone::{self, FilterChange, FilterStep, Now, Red};
use crate::spectate::Stop;

/// The plugin that draws the dead man.
pub const NPC_PLUGIN: &str = "npc-lite";
/// His key with npc-lite.
pub const DEAD_MAN_KEY: &str = "dead_man";
/// His skin: the pack's hazmat suit (the pack's skin `entity/hazmat`), the wide model.
pub const DEAD_MAN_SKIN: &str = "backrooms_demo:entity/hazmat";
const DEAD_MAN_RANGE: f64 = 32.0;
const BODY_WIDTH: f32 = 1.06;
const BODY_HEIGHT: f32 = 0.31;
const STANDING_HEIGHT: f32 = 2.05;

/// The tag of Level 0's compass.
pub const TAG_COMPASS: &str = "level0_compass";
/// The custom data key of the Old Key.
pub const TAG_KEY: &str = "level0_key";
/// The radio behind the door every this many ticks.
const CUE_TICKS: u64 = 40;
/// The piano every this many ticks.
const SECOND_TICKS: u64 = 20;
/// How often an idle player can fade or clear a tint.
const RED_TICKS: u64 = 5;
/// After a failed try, the dead man is asked of npc-lite again at most this often, and only when a
/// player comes to his door.
const DEAD_MAN_RETRY_TICKS: u64 = 600;

/// When the dead man is asked of npc-lite (a blocking call): once at the first arrival in Level 0
/// after the plugin's (re)load; after a failure only when a player comes to his door, at most every
/// [`DEAD_MAN_RETRY_TICKS`], and the failure is logged once.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DeadManTries {
    failed: bool,
    said: bool,
    next: u64,
}

impl DeadManTries {
    /// Whether to ask now: `at_door`, a player came to his door.
    #[must_use]
    pub const fn may_try(&self, now: u64, at_door: bool) -> bool {
        now >= self.next && (!self.failed || at_door)
    }

    /// A try's outcome; `true` when its failure is to be logged (the first one).
    pub fn tried(&mut self, now: u64, ok: bool) -> bool {
        if ok {
            self.failed = false;
            return false;
        }
        self.failed = true;
        self.next = now + DEAD_MAN_RETRY_TICKS;
        !std::mem::replace(&mut self.said, true)
    }
}
/// A locked door or hole says so at most every this many ticks.
const SAY_TICKS: u64 = 60;

/// What the dead man's door does for a party at it: open (the key found), or say "It's locked."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtTheDoor {
    Open,
    Locked,
}

/// The door for a party that found `found` (a mask of `places::Event` bits).
#[must_use]
pub const fn at_the_door(found: u8) -> AtTheDoor {
    if may_pass(found) {
        AtTheDoor::Open
    } else {
        AtTheDoor::Locked
    }
}

/// Whether a party that found `found` may stand behind the dead man's door: only with the key
/// (the server's check; the door event opens it there).
#[must_use]
pub const fn may_pass(found: u8) -> bool {
    let needs = Event::Door.needs();
    found & needs == needs
}

struct DeadManProps {
    hitboxes: Vec<(EntityId, i32)>,
    charge: EntityId,
    shown: HashSet<Id>,
}

impl DeadManProps {
    fn entities(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.hitboxes
            .iter()
            .map(|&(prop, _)| prop)
            .chain([self.charge])
    }
}

/// Level 0's run-time state.
#[derive(Default)]
pub struct Level0 {
    pub red: Red,
    /// The dead man's entity id with npc-lite, once made.
    pub dead_man: Option<i32>,
    /// He was made without his lying pose (an npc-lite without `lie`).
    pub dead_man_standing: bool,
    dead_man_props: Option<DeadManProps>,
    last_body_click: HashMap<Id, u64>,
    dead_man_tries: DeadManTries,
    /// A `Job::DeadMan` waits.
    dead_man_queued: bool,
    /// The tick each player was last told a door or the hole is shut.
    said: HashMap<Id, u64>,
    /// Who holds the compass, and what its needle points to.
    compass: HashMap<Id, Target>,
    /// Who was given the Old Key and has not lost it to the lock or a way out of Level 0 (a quit
    /// keeps him here: his arrival gives it back).
    pub(super) keyed: HashSet<Id>,
}

/// The party has found every event in `bits`.
fn has(g: &Game, id: Id, bits: u8) -> bool {
    g.l0_events(id) & bits == bits
}

// ------------------------------------------------------------------ moves

/// What a move in Level 0 did: nothing, or the move was handled (changed or cancelled).
pub enum Moved {
    Nothing,
    Handled,
}

/// A move in Level 0 (the move handler's part for it): the hole, the dead man's door and room,
/// the red zones' middles.
pub fn moved(
    g: &mut Game,
    server: &Server,
    event: &mut EventData<PlayerMoveEvent>,
    id: Id,
    (bx, by, bz): (i32, i32, i32),
) -> Moved {
    if Hole::region(bx, by, bz) {
        if !has(g, id, Event::Body.bit()) {
            put_back(
                g,
                event,
                id,
                Hole::floor_below(),
                Some("backrooms.l0.hole_shut"),
            );
            return Moved::Handled;
        }
        if Hole::entry(bx, by, bz) {
            // The hole is Level 0's exit. He waits in its tunnel until every member who
            // plays in Level 0 reached it; then they all go on into the Dark at once.
            match super::one_stop::reach(g, id, Stop::Level(Level::L0)) {
                super::one_stop::Gate::Go(_) => event.cancelled = true,
                super::one_stop::Gate::Wait { new } => {
                    if new {
                        super::one_stop::waiting_bar(g, &event.player, id);
                    }
                }
            }
            return Moved::Handled;
        }
    }
    // Block tests first: the party's mask (a walk over its members) only in front of the dead man's
    // door or behind it.
    let at = places::at_the_door(bx, by, bz);
    let behind = places::behind_the_door(bx, bz);
    if at || behind {
        let found = g.l0_events(id);
        if found & Event::Door.bit() == 0 && may_pass(found) {
            flow::click_node(g, server, &event.player, id, Level::L0, Event::Door.id());
        }
        if behind && !may_pass(g.l0_events(id)) {
            put_back(
                g,
                event,
                id,
                places::before_the_door(),
                Some("backrooms.l0.door_locked"),
            );
            return Moved::Handled;
        }
        if at
            && g.l0.dead_man.is_none()
            && g.l0.dead_man_tries.may_try(g.tick, true)
            && !std::mem::replace(&mut g.l0.dead_man_queued, true)
        {
            // Never from the move handler: a job on the next tick asks npc-lite.
            g.later(1, super::Job::DeadMan { id });
        }
        if at && at_the_door(found) == AtTheDoor::Locked && say_due(g, id) {
            host::bar_text(&event.player, g.lang(id), "backrooms.l0.door_locked", &[]);
            host::sound_at_pos(
                &event.player,
                places::radio_at(),
                Sound::BlockIronDoorClose,
                0.4,
                0.6,
            );
        }
    }
    update_red(g, server, id, event.to_position);
    Moved::Nothing
}

/// The move's end changed to `spot` (velocity and fall cleared), with a line at most every 3 s.
fn put_back(
    g: &mut Game,
    event: &mut EventData<PlayerMoveEvent>,
    id: Id,
    spot: (f64, f64, f64),
    key: Option<&str>,
) {
    event.player.set_velocity((0.0, 0.0, 0.0));
    event.player.as_entity().set_fall_distance(0.0);
    event.to_position = spot;
    g.set_area(id, super::Area::at(spot.0, spot.1, spot.2));
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = spot;
    }
    if let Some(key) = key
        && say_due(g, id)
    {
        host::bar_text(&event.player, g.lang(id), key, &[]);
    }
}

fn say_due(g: &mut Game, id: Id) -> bool {
    let tick = g.tick;
    let due = g.l0.said.get(&id).is_none_or(|t| tick >= t + SAY_TICKS);
    if due {
        g.l0.said.insert(id, tick);
    }
    due
}

// ------------------------------------------------------------------ the events

/// An event was found by `id`'s party (after the nodes did their part): the key gives each member
/// in Level 0 his Old Key and his almond water; the lock opens the door.
pub fn event_found(g: &mut Game, server: &Server, _p: &Player, id: Id, event: Event) {
    match event {
        Event::ManilaKey => {
            for member in g.session_in_level(id, Level::L0) {
                if let Some(mp) = flow::player(server, member) {
                    // The juice first: it keeps its slot, and the charge later takes the key's.
                    super::survival::give_juice(g, &mp, member, crate::juice::MANILA_CLAIM);
                    give_key(g, &mp, member);
                }
            }
        }
        Event::Door => open_door(g, server, id),
        Event::Body => {}
    }
}

/// A right click on the Manila Room's table (the paper gives the key at once). `true`:
/// the click was the table's and is done.
///
/// - Until his party has the key, the click lifts the paper: the key lies under it, and the
///   party has it at once (`flow::click_node`: the Old Key and the almond water for every member
///   in Level 0, the key's one line). The paper is not read yet.
/// - After that the click is the paper's own (`false`: it opens as its sheet,
///   `notebook::found_at`), and a member who came late takes his key and his almond water with
///   it ([`late_at_table`]).
pub fn table_clicked(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    (x, y, z): (i32, i32, i32),
) -> bool {
    if !g.in_level(id, Level::L0) || !crate::manila::note_at(x, y, z) {
        return false;
    }
    if has(g, id, Event::ManilaKey.bit()) {
        late_at_table(g, p, id);
        return false;
    }
    flow::click_node(g, server, p, id, Level::L0, Event::ManilaKey.id());
    true
}

/// A member at the Manila Room's table once his party has the key (whatever the node said): a
/// late member's Old Key while the party's is out of the lock, and his one almond water of the
/// run, if he has not had it.
pub fn late_at_table(g: &mut Game, p: &Player, id: Id) {
    if g.in_level(id, Level::L0) && has(g, id, Event::ManilaKey.bit()) {
        super::survival::give_juice(g, p, id, crate::juice::MANILA_CLAIM);
        if key_in_hand(g.l0_events(id)) {
            give_key(g, p, id);
        }
    }
}

/// Whether the party's members hold the Old Key: from the key's find until the door
/// opens.
#[must_use]
pub const fn key_in_hand(found: u8) -> bool {
    found & Event::ManilaKey.bit() != 0 && found & Event::Door.bit() == 0
}

/// His Old Key, into his first free slot, unless he holds one. With no free slot he has none (the
/// door is the party's; the table gives it again).
fn give_key(g: &mut Game, p: &Player, id: Id) {
    g.l0.keyed.insert(id);
    if !host::holds_tagged(p, TAG_KEY) {
        let Some(slot) = host::first_empty(&host::main_items(p)) else {
            return;
        };
        let stack = host::described(Item::OldKey, g.lang(id), &[TAG_KEY, TAG_FLAVOR]);
        p.set_inventory_item(slot, Some(stack));
    }
}

/// His Old Key goes (the lock, a way out of Level 0).
pub fn take_key(g: &mut Game, p: Option<&Player>, id: Id) {
    g.l0.keyed.remove(&id);
    if let Some(p) = p {
        host::remove_tagged(p, TAG_KEY);
    }
}

/// On an arrival in Level 0: whether he gets his Old Key back (he had it, and the party's key is
/// out of the lock). Once it is not, he is forgotten as a holder.
pub fn key_back(g: &mut Game, id: Id) -> bool {
    if key_in_hand(g.l0_events(id)) {
        g.l0.keyed.contains(&id)
    } else {
        g.l0.keyed.remove(&id);
        false
    }
}

/// The note's lines, in order.
pub const NOTE: [&str; 6] = [
    "backrooms.l0.note.0",
    "backrooms.l0.note.1",
    "backrooms.l0.note.2",
    "backrooms.l0.note.3",
    "backrooms.l0.note.4",
    "backrooms.l0.note.5",
];

/// The party's door as its members see it: a closed iron door until its lock opened, then nothing
/// (the world's air).
#[must_use]
pub fn door_view(g: &Game, id: Id) -> Vec<(crate::fake_blocks::Pos, Option<u16>)> {
    door_blocks(g.l0_events(id))
        .into_iter()
        .map(|(pos, b)| (pos, b.map(|b| g.states[usize::from(b)])))
        .collect()
}

/// The door's two blocks (palette indices) for a party that found `found`: the iron door, in
/// plain sight from the start, until the lock opened.
#[must_use]
pub fn door_blocks(found: u8) -> [(crate::fake_blocks::Pos, Option<u8>); 2] {
    let (x, z) = places::DEAD_DOOR;
    let (lower, upper) = if found & Event::Door.bit() != 0 {
        (None, None)
    } else {
        (
            Some(crate::palette::IRON_DOOR_LOWER),
            Some(crate::palette::IRON_DOOR_UPPER),
        )
    };
    [((x, FLOOR_Y + 1, z), lower), ((x, FLOOR_Y + 2, z), upper)]
}

/// The lock opened for `id`'s party: its door goes, with the door's sound for each member near;
/// every member's Old Key stays in the lock.
fn open_door(g: &mut Game, server: &Server, id: Id) {
    for member in g.parties.session_members(id) {
        take_key(g, flow::player(server, member).as_ref(), member);
    }
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    let changes = door_view(g, id);
    g.fake_change((session, Stop::Level(Level::L0)), &changes);
    let at = places::radio_at();
    for member in g.session_in_level(id, Level::L0) {
        if let Some(mp) = flow::player(server, member) {
            host::sound_at_pos(&mp, at, Sound::BlockIronDoorOpen, 0.9, 0.7);
        }
    }
}

/// Route the figure and its Interaction entities through a single pickup.
pub fn dead_man_clicked(g: &mut Game, server: &Server, p: &Player, id: Id, entity_id: i32) -> bool {
    let figure = g.l0.dead_man == Some(entity_id);
    let hitbox = g.l0.dead_man_props.as_ref().is_some_and(|props| {
        props.hitboxes.iter().any(|&(_, network)| network == entity_id)
    });
    if !(figure || hitbox) || !g.in_level(id, Level::L0) || p.get_world().get_name() != g.worlds.main
    {
        return false;
    }
    // The packet-only mannequin has no server-side reach check.
    if figure && !near(p.get_position(), places::BODY_AT, 6.0) {
        return false;
    }
    if g.l0.last_body_click.insert(id, g.tick) != Some(g.tick) {
        flow::click_node(g, server, p, id, Level::L0, Event::Body.id());
    }
    true
}

/// A sleeping mannequin without a bed uses its body yaw and rolls 90 degrees to face up.
/// These are the horizontal axes toward its head and its right sleeve.
fn lying_axes(yaw: f64) -> ((f64, f64), (f64, f64)) {
    let (sin, cos) = yaw.to_radians().sin_cos();
    ((-cos, sin), (sin, cos))
}

/// Vanilla Interaction uses the same width on X and Z. Two overlapping boxes span the lying
/// model from boots to hood, including the sleeves of its wide skin.
fn body_boxes(standing: bool) -> Vec<((f64, f64, f64), f32)> {
    let (x, y, z) = places::BODY_AT;
    if standing {
        return vec![((x, y, z), STANDING_HEIGHT)];
    }
    let ((dx, dz), _) = lying_axes(f64::from(places::BODY_YAW));
    [0.48, 1.50]
        .into_iter()
        .map(|along| ((x + dx * along, y, z + dz * along), BODY_HEIGHT))
        .collect()
}

fn charge_pose(standing: bool) -> ((f64, f64, f64), [f32; 4]) {
    let (x, y, z) = places::BODY_AT;
    let yaw = f64::from(places::BODY_YAW);
    let (sin, cos) = yaw.to_radians().sin_cos();
    let (at, tilt) = if standing {
        (
            (x - cos * 0.375 - sin * 0.14, y + 0.73, z - sin * 0.375 + cos * 0.14),
            -15.0_f32,
        )
    } else {
        let ((dx, dz), (rx, rz)) = lying_axes(yaw);
        // The wide arm's centre is six skin pixels off the spine. Set the item against
        // the grey glove at the end of that sleeve, with its face tilted up.
        (
            (x + dx * 0.73 + rx * 0.375, y + 0.16, z + dz * 0.73 + rz * 0.375),
            -70.0_f32,
        )
    };
    let (ry, rw) = (places::BODY_YAW.to_radians() / 2.0).sin_cos();
    let (rx, tw) = (tilt.to_radians() / 2.0).sin_cos();
    (at, [rw * rx, ry * tw, -ry * rx, rw * tw])
}

fn wants_dead_man_charge(g: &Game, id: Id) -> bool {
    g.online.get(&id).is_some_and(|o| {
        o.area == super::Area::Level(Level::L0) && near(o.pos, places::BODY_AT, DEAD_MAN_RANGE)
    }) && !has(g, id, Event::Body.bit())
}

/// Send each player the visibility changes for the hand prop.
pub(super) fn sync_dead_man_charge(g: &mut Game, server: &Server) {
    if g.l0.dead_man_props.is_none() {
        return;
    }
    let want: HashSet<_> = g
        .online
        .keys()
        .copied()
        .filter(|&id| wants_dead_man_charge(g, id))
        .collect();
    let Some(props) = &mut g.l0.dead_man_props else {
        return;
    };
    let Some(entity) = g.entities.get(props.charge) else {
        return;
    };
    props.shown.retain(|id| {
        if want.contains(id) {
            return true;
        }
        if let Some(p) = flow::player(server, *id) {
            p.hide(entity);
        }
        false
    });
    for id in want {
        if !props.shown.contains(&id)
            && let Some(p) = flow::player(server, id)
        {
            p.show(entity);
            props.shown.insert(id);
        }
    }
}

fn ensure_dead_man_props(g: &mut Game, world: &World, id: Id) {
    if g.l0.dead_man.is_none() || world.get_name() != g.worlds.main {
        return;
    }
    let (x, y, z) = places::BODY_AT;
    let (bx, _, bz) = crate::geom::block_of(x, y, z);
    let (cx, cz) = creator_kit::decor::chunk_of(bx, bz);
    if !world.is_chunk_loaded(cx, cz) {
        remove_dead_man_props(g);
        return;
    }
    if let Some(props) = &g.l0.dead_man_props {
        if props
            .entities()
            .all(|prop| world.get_entity(host::uuid_of(prop)).is_some())
        {
            return;
        }
        remove_dead_man_props(g);
    }
    let standing = g.l0.dead_man_standing;
    let mut hitboxes = Vec::new();
    for (at, height) in body_boxes(standing) {
        let spawned = g.entities.spawn(world, EntityType::Interaction, at, id, g.tick, |entity| {
            if let Some(hitbox) = InteractionEntity::from_entity(entity) {
                hitbox.set_width(BODY_WIDTH);
                hitbox.set_height(height);
                hitbox.set_response(true);
            }
        });
        if let Some(hitbox) = spawned {
            hitboxes.push(hitbox);
        } else {
            for (prop, _) in hitboxes {
                g.entities.remove(prop);
            }
            return;
        }
    }
    let (at, rotation) = charge_pose(standing);
    let charge = g.entities.spawn(world, EntityType::ItemDisplay, at, id, g.tick, |entity| {
        entity.set_visible_by_default(false);
        if let Some(charge) = ItemDisplayEntity::from_entity(entity) {
            let display = charge.get_display();
            display.set_billboard(BillboardMode::Fixed);
            display.set_transformation(host::transformation([0.0; 3], [0.26; 3], rotation));
            charge.set_item(Some(ItemStack::new("minecraft:wind_charge", 1)));
        }
    });
    if let Some((charge, _)) = charge {
        g.l0.dead_man_props = Some(DeadManProps {
            hitboxes,
            charge,
            shown: HashSet::new(),
        });
    } else {
        for (prop, _) in hitboxes {
            g.entities.remove(prop);
        }
    }
}

fn remove_dead_man_props(g: &mut Game) {
    if let Some(props) = g.l0.dead_man_props.take() {
        for prop in props.entities() {
            g.entities.remove(prop);
        }
    }
}

// ------------------------------------------------------------------ arrivals and the tick

/// A new run's landing (he comes in three blocks above the first room's carpet): the
/// first room's lights are dark for his party for a second, flicker for two and stay on, through
/// the fake-block layer; no title (his Level 0 entry counts as told); his boss bar ten seconds
/// later. Once for a party while it runs: its members land together.
pub fn landing(g: &mut Game, id: Id) {
    use crate::start::{LANDING_BAR_TICKS, LANDING_FLICKER, landing_lights};
    let now = g.tick;
    if let Some(o) = g.online.get_mut(&id) {
        o.bar_from = now + LANDING_BAR_TICKS;
    }
    g.later(LANDING_BAR_TICKS, super::Job::LandingBar { id });
    g.story(id).first_entry(Level::L0);
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    if g.flicker_until.get(&session).is_some_and(|t| now < *t) {
        return;
    }
    let last = LANDING_FLICKER.last().map_or(0, |s| s.0);
    g.flicker_until.retain(|_, t| now < *t);
    g.flicker_until.insert(session, now + last + 1);
    let view = (session, crate::spectate::Stop::Level(Level::L0));
    let lamp = g.states[usize::from(crate::palette::REDSTONE_LAMP)];
    let lights = landing_lights(&g.light_table);
    let dark: Vec<_> = lights.iter().map(|p| (*p, Some(lamp))).collect();
    let lit: Vec<_> = lights.iter().map(|p| (*p, None)).collect();
    g.fake_change(view, &dark);
    for (delay, on) in LANDING_FLICKER {
        let changes = if on { lit.clone() } else { dark.clone() };
        g.later(delay, super::Job::FakeChange { view, changes });
    }
}

/// A player arrived in Level 0. Update his Old Key, tint and the dead man.
pub fn arrived(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if key_back(g, id) {
        give_key(g, p, id);
    } else {
        host::remove_tagged(p, TAG_KEY);
    }
    let pos = p.get_position();
    update_red(g, server, id, pos);
    ensure_dead_man(g, p, false);
    if near(pos, places::BODY_AT, DEAD_MAN_RANGE) {
        ensure_dead_man_props(g, &p.get_world(), id);
        sync_dead_man_charge(g, server);
    }
}

/// One game tick: red fades four times a second, the piano and compass once a second, and the
/// radio every two seconds. The dead man is asked by [`DeadManTries`].
pub fn tick(g: &mut Game, server: &Server) {
    if g.tick.is_multiple_of(RED_TICKS) {
        red_tick(g, server);
    }
    if g.tick.is_multiple_of(SECOND_TICKS) {
        each_second(g, server);
    }
    if g.tick.is_multiple_of(CUE_TICKS) {
        cues(g, server);
    }
}

/// The players in Level 0, alive, with where they stand.
fn here(g: &Game) -> Vec<(Id, (f64, f64, f64))> {
    g.online
        .iter()
        .filter(|(_, o)| o.area == super::Area::Level(Level::L0) && !o.dead)
        .map(|(id, o)| (*id, o.pos))
        .collect()
}

fn near(pos: (f64, f64, f64), at: (f64, f64, f64), reach: f64) -> bool {
    (pos.0 - at.0).powi(2) + (pos.2 - at.2).powi(2) <= reach * reach
}

/// Once a second: the compass, and the piano's note for players near the Manila Room.
fn each_second(g: &mut Game, server: &Server) {
    compass_tick(g, server);
    let here = here(g);
    if let Some(&(id, _)) = here
        .iter()
        .find(|(_, pos)| near(*pos, places::BODY_AT, DEAD_MAN_RANGE))
        && let Some(world) = server.get_world_by_name(&g.worlds.main)
    {
        ensure_dead_man_props(g, &world, id);
    }
    sync_dead_man_charge(g, server);
    if here.is_empty() {
        return;
    }
    let Some(note) = crate::manila::piano_note(g.tick / SECOND_TICKS) else {
        return;
    };
    let piano = crate::manila::piano_at();
    for (id, pos) in here {
        if !near(pos, piano, crate::manila::PIANO_REACH) {
            continue;
        }
        if let Some(p) = flow::player(server, id) {
            host::sound_at_pos(
                &p,
                piano,
                Sound::BlockNoteBlockHarp,
                crate::manila::PIANO_VOLUME,
                crate::manila::note_pitch(note),
            );
        }
    }
}

/// Every two seconds: the radio's crackle behind the door for every player near it whose party has
/// not opened it.
fn cues(g: &mut Game, server: &Server) {
    let here = here(g);
    if here.is_empty() {
        return;
    }
    let crackle = g.random(3);
    let at = places::radio_at();
    for (id, pos) in here {
        if g.l0_events(id) & Event::Door.bit() != 0 || !near(pos, at, places::RADIO_REACH) {
            continue;
        }
        if let Some(p) = flow::player(server, id) {
            host::sound_at_pos(&p, at, Sound::BlockFireAmbient, 0.35, 1.9);
            if crackle == 0 {
                host::sound_at_pos(&p, at, Sound::BlockNoteBlockBit, 0.12, 0.5);
            }
        }
    }
}

// ------------------------------------------------------------------ the compass

/// Whether he may have the compass now: alive in Level 0, not fallen and not watching.
fn guided(g: &Game, id: Id) -> bool {
    g.online
        .get(&id)
        .is_some_and(|o| o.area == super::Area::Level(Level::L0) && !o.dead)
        && !g.is_fallen(id)
        && !g.spectators.is_spectating(id)
}

/// Once a second: a holder who may no longer have it loses it; each player in Level 0
/// gets it beyond 100 blocks from his party's next thing and loses it under 80; a
/// needle whose thing changed is set again. Nothing for a player whose step is the same.
fn compass_tick(g: &mut Game, server: &Server) {
    let gone: Vec<Id> =
        g.l0.compass
            .keys()
            .copied()
            .filter(|id| !guided(g, *id))
            .collect();
    for id in gone {
        take_compass(g, flow::player(server, id).as_ref(), id);
    }
    for (id, (x, _, z)) in here(g) {
        if !guided(g, id) {
            continue;
        }
        let target = Target::of(g.l0_events(id));
        let held = g.l0.compass.get(&id).copied();
        let step = compass::step(held.is_some(), target.distance(x, z));
        if step == Step::Keep && held.is_none_or(|t| t == target) {
            continue;
        }
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        match step {
            Step::Give => give_compass(g, &p, id, target),
            Step::Take => take_compass(g, Some(&p), id),
            Step::Keep => give_compass(g, &p, id, target),
        }
    }
}

/// His needle on `target`'s place (his own compass target: no other player's changes).
fn point(p: &Player, target: Target) {
    let (x, y, z) = target.place();
    p.set_compass_target((f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5));
}

/// The game's compass, its needle on `target`: its own lodestone tracker names the
/// thing's block in the main world, where Level 0 is.
fn compass_stack(g: &Game, id: Id, target: Target) -> ItemStack {
    let stack = host::described(Item::Compass, g.lang(id), &[TAG_COMPASS, TAG_FLAVOR]);
    host::still_needle(&stack, &g.dimension, target.place());
    stack
}

/// His compass, its needle on `target`: one he holds already (a reload forgot it, or the party's
/// next thing changed) is replaced in its slot; else it goes into the slot [`compass::slot`]
/// picks. With no free slot nothing happens: the next second tries again.
fn give_compass(g: &mut Game, p: &Player, id: Id, target: Target) {
    let stack = compass_stack(g, id, target);
    if let Some(stack) = host::replace_tagged(p, TAG_COMPASS, stack) {
        let empty: Vec<bool> = host::main_items(p).iter().map(Option::is_none).collect();
        let Some(slot) = compass::slot(&empty) else {
            return;
        };
        p.set_inventory_item(slot, Some(stack));
    }
    point(p, target);
    g.l0.compass.insert(id, target);
}

/// His compass goes (near its thing, out of Level 0, dead, watching, a quit or a join).
pub fn take_compass(g: &mut Game, p: Option<&Player>, id: Id) {
    g.l0.compass.remove(&id);
    if let Some(p) = p {
        host::remove_tagged(p, TAG_COMPASS);
    }
}

/// `Job::DeadMan`: a player came to the dead man's door; he is asked of npc-lite now, on the tick.
pub fn dead_man_job(g: &mut Game, server: &Server, id: Id) {
    g.l0.dead_man_queued = false;
    if let Some(p) = flow::player(server, id) {
        ensure_dead_man(g, &p, true);
        ensure_dead_man_props(g, &p.get_world(), id);
        sync_dead_man_charge(g, server);
    }
}

/// The dead man stands once: npc-lite draws him for everyone near his room (`at_door`: a player
/// came to his door; see [`DeadManTries`]).
fn ensure_dead_man(g: &mut Game, p: &Player, at_door: bool) {
    if g.l0.dead_man.is_some() || !g.l0.dead_man_tries.may_try(g.tick, at_door) {
        return;
    }
    let world = p.get_world().get_name();
    if world != g.worlds.main {
        return;
    }
    let (mut lie, mut removed) = (true, false);
    loop {
        let request = dead_man_request(&world, lie);
        let answer = ask_npc_lite(&request);
        match answer {
            Ok(Ok(bytes)) => {
                let text = String::from_utf8_lossy(&bytes);
                g.l0.dead_man = entity_id_of(&text);
                g.l0.dead_man_standing = !lie;
                let ok = g.l0.dead_man.is_some();
                if g.l0.dead_man_tries.tried(g.tick, ok) {
                    log_once(&format!(
                        "npc-lite gave no figure for the dead man: {text:.200}"
                    ));
                }
                if !lie {
                    strawberry_plugin_api::logging::log(
                        strawberry_plugin_api::logging::LogLevel::Warn,
                        "Backrooms Demo: npc-lite has no lying pose; the dead man stands (update npc-lite)",
                    );
                }
                return;
            }
            Ok(Err(reason)) if lie && reason.contains("lie") => lie = false,
            // A figure of his key may be left by a load that never unloaded (a crash);
            // what npc-lite does then is not documented: it goes, and he is asked once more.
            Ok(Err(_)) if !removed => {
                removed = true;
                let _ = ask_npc_lite(&dead_man_remove_request());
            }
            Ok(Err(reason)) => {
                if g.l0.dead_man_tries.tried(g.tick, false) {
                    log_once(&format!("npc-lite refused the dead man: {reason}"));
                }
                return;
            }
            Err(()) => {
                if g.l0.dead_man_tries.tried(g.tick, false) {
                    log_once(
                        "npc-lite is not on this server: Level 0's dead man is missing (asked again when a player comes to his door)",
                    );
                }
                return;
            }
        }
    }
}

fn ask_npc_lite(request: &str) -> Result<Result<Vec<u8>, String>, ()> {
    strawberry_plugin_api::wit::strawberry::plugin::ipc::send_ipc_message(
        NPC_PLUGIN,
        request.as_bytes(),
    )
}

/// npc-lite's request to remove the dead man (his key), as the lobby removes its figures.
#[must_use]
pub fn dead_man_remove_request() -> String {
    format!(r#"{{"op":"remove","key":"{DEAD_MAN_KEY}"}}"#)
}

/// The plugin unloads: the dead man goes (`send`: the request to npc-lite), so the next
/// load makes him anew instead of asking npc-lite for the same key again.
pub fn remove_dead_man(g: &mut Game, send: &mut dyn FnMut(&str)) {
    remove_dead_man_props(g);
    g.l0.last_body_click.clear();
    if g.l0.dead_man.take().is_some() {
        send(&dead_man_remove_request());
    }
}

/// A failure of the dead man, logged once per load (`DeadManTries::tried` says when).
fn log_once(line: &str) {
    strawberry_plugin_api::logging::log(
        strawberry_plugin_api::logging::LogLevel::Warn,
        &format!("Backrooms Demo: {line}"),
    );
}

/// npc-lite's request for the dead man: a player figure with the pack's hazmat skin, lying on the
/// floor of his room (or standing, for an npc-lite without `lie`), never saved, no name.
#[must_use]
pub fn dead_man_request(world: &str, lie: bool) -> String {
    let (x, y, z) = places::BODY_AT;
    let lie = if lie { r#","lie":true"# } else { "" };
    format!(
        r#"{{"op":"create","key":"{DEAD_MAN_KEY}","spec":{{"place":{{"world":"{world}","x":{x},"y":{y},"z":{z},"yaw":{yaw},"pitch":0}},"type":"player","texture":"{DEAD_MAN_SKIN}","model":"wide","persist":false,"range":32{lie}}}}}"#,
        yaw = places::BODY_YAW,
    )
}

/// The entity id in npc-lite's answer to a create.
#[must_use]
pub fn entity_id_of(answer: &str) -> Option<i32> {
    let at = answer.find(r#""entity_id":"#)? + r#""entity_id":"#.len();
    let digits: String = answer[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

// ------------------------------------------------------------------ the red zones

/// Movement selects a strength from this party's patches alone.
fn update_red(g: &mut Game, server: &Server, id: Id, pos: (f64, f64, f64)) {
    if let Some(change) = update_red_state(g, id, pos) {
        red_changed(g, server, change, "reached the middle");
    }
}

pub(super) fn update_red_state(g: &mut Game, id: Id, pos: (f64, f64, f64)) -> Option<FilterChange> {
    let target = if g.l0.red.is_red(id) {
        FilterStep::FULL
    } else {
        g.parties
            .session_of(id)
            .map_or(FilterStep::CLEAR, |session| {
                g.red_light.filter_step(session, pos)
            })
    };
    g.l0.red.update(id, target, g.tick)
}

/// Puts this step of the red tint on this player's screen, the same call for Java and Bedrock.
/// Nothing else is told: no title, no sound, no icon.
fn show_tint(p: &Player, step: FilterStep) {
    if step == FilterStep::CLEAR {
        p.clear_screen_tint();
    } else if let Err(why) = p.set_screen_tint(red_zone::TINT, step.strength()) {
        strawberry_plugin_api::logging::log(
            strawberry_plugin_api::logging::LogLevel::Warn,
            &format!("Backrooms Demo: no red tint for {}: {why}", p.get_name()),
        );
    }
}

/// Keep fading for players who stop moving. Also clear tint after an unexpected level exit.
fn red_tick(g: &mut Game, server: &Server) {
    let players: Vec<Id> = g.l0.red.players().collect();
    for id in players {
        let o = g.online.get(&id);
        let now = Now {
            online: o.is_some(),
            in_level0: o.is_some_and(|o| o.area == super::Area::Level(Level::L0)),
            dead: o.is_some_and(|o| o.dead) || g.fallen.contains_key(&id),
        };
        if let Some(change) = g.l0.red.check(id, now) {
            red_changed(g, server, change, "left Level 0 or died");
        } else if let Some(o) = o {
            let pos = o.pos;
            update_red(g, server, id, pos);
        }
    }
}

/// Death or a move away from Level 0's world clears the tint and restores visibility at once.
pub fn end_red(g: &mut Game, server: &Server, id: Id, why: &str) {
    if let Some(change) = clear_red(g, id) {
        red_changed(g, server, change, why);
    }
}

pub(super) fn clear_red(g: &mut Game, id: Id) -> Option<FilterChange> {
    g.l0.red.end(id)
}

/// He leaves Level 0 by the game's own move. His tint ends now, and the arrival sync restores
/// visibility. Returns true when he had reached the middle. The compass, wind charges and Old
/// Key are taken away on every exit.
pub fn leaves_level0(g: &mut Game, p: Option<&Player>, id: Id) -> bool {
    take_compass(g, p, id);
    take_key(g, p, id);
    if let Some(p) = p {
        host::remove_tagged(p, host::TAG_WIND_CHARGE);
    }
    let changed = clear_red(g, id);
    if let (Some(p), Some(change)) = (p, changed) {
        show_tint(p, change.step);
    }
    if !changed.is_some_and(|change| change.previous == FilterStep::FULL) {
        return false;
    }
    // The hiding is undone on the next tick, whether or not an arrival follows.
    g.later(1, super::Job::Sync { id });
    if let Some(p) = p {
        strawberry_plugin_api::logging::log(
            strawberry_plugin_api::logging::LogLevel::Info,
            &format!(
                "Backrooms Demo: {} is no longer red (left Level 0)",
                p.get_name()
            ),
        );
    }
    true
}

/// Entering or leaving the lock changes visibility in both directions.
fn red_changed(g: &mut Game, server: &Server, change: FilterChange, why: &str) {
    let player = flow::player(server, change.player);
    if let Some(p) = &player {
        show_tint(p, change.step);
    }
    if change.step != FilterStep::FULL && change.previous != FilterStep::FULL {
        return;
    }
    flow::sync_visibility(g, server, change.player);
    if let Some(p) = player {
        strawberry_plugin_api::logging::log(
            strawberry_plugin_api::logging::LogLevel::Info,
            &format!("Backrooms Demo: {}: {why}", p.get_name()),
        );
    }
}

/// He quit: his tint clears. His compass goes, and
/// the stack of his Old Key (he stays a holder: an arrival in Level 0 gives it back).
pub fn left(g: &mut Game, p: Option<&Player>, id: Id) {
    g.l0.said.remove(&id);
    g.l0.last_body_click.remove(&id);
    if let Some(props) = &mut g.l0.dead_man_props
        && props.shown.remove(&id)
        && let (Some(p), Some(entity)) = (p, g.entities.get(props.charge))
    {
        p.hide(entity);
    }
    take_compass(g, p, id);
    if let Some(p) = p {
        host::remove_tagged(p, TAG_KEY);
    }
    // A quit drops the tint by itself; a player who is still here is cleared.
    if let (Some(p), Some(change)) = (p, clear_red(g, id)) {
        show_tint(p, change.step);
    }
}

/// Remove any saved Night Vision from an older script and the items from an earlier game.
/// His compass and Old Key are given back later if he still needs them.
pub fn joined(p: &Player) {
    p.remove_effect(StatusEffectType::NightVision);
    host::remove_tagged(p, TAG_COMPASS);
    host::remove_tagged(p, TAG_KEY);
}

/// The blood red of the text under the hole.
#[must_use]
pub const fn blood() -> RgbColor {
    RgbColor { r: 110, g: 6, b: 6 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tint is the only thing that draws the red, it is put on by one call and taken off by
    /// one, and every change of a player's state reaches it.
    #[test]
    fn the_red_is_the_screen_tint_alone_and_every_change_reaches_it() {
        let runtime = include_str!("level0.rs")
            .split("\n#[cfg(test)]")
            .next()
            .unwrap();
        assert_eq!(runtime.matches(".set_screen_tint(").count(), 1);
        assert_eq!(runtime.matches(".clear_screen_tint()").count(), 1);
        assert_eq!(runtime.matches("show_tint(p, change.step)").count(), 3);
        for other in ["darken_sky", "set_metadata", "lightmap"] {
            assert!(!runtime.contains(other), "{other}");
            assert!(!include_str!("flow.rs").contains(other), "{other}");
        }
    }

    #[test]
    fn the_red_zone_only_clears_legacy_night_vision() {
        let runtime = include_str!("level0.rs")
            .split("\n#[cfg(test)]")
            .next()
            .unwrap();
        let night_vision = runtime
            .lines()
            .filter(|line| line.contains("::NightVision"));
        assert_eq!(
            night_vision.map(str::trim).collect::<Vec<_>>(),
            ["p.remove_effect(StatusEffectType::NightVision);"]
        );
    }

    /// The dead surveyor's door is in plain sight for every party from the start, an iron
    /// door until the key opens it, then nothing; the key alone lets a party through. The bar
    /// counts three: key, door, body.
    #[test]
    fn the_door_is_in_plain_sight_and_opens_with_the_key_alone() {
        use crate::palette::{IRON_DOOR_LOWER, IRON_DOOR_UPPER};
        let key = Event::ManilaKey.bit();
        let shown = |found: u8| door_blocks(found).map(|(_, b)| b);
        let door = [Some(IRON_DOOR_LOWER), Some(IRON_DOOR_UPPER)];
        assert_eq!(shown(0), door, "seen from the start");
        assert_eq!(shown(key), door);
        assert_eq!(shown(key | Event::Door.bit()), [None, None]);
        assert!(!may_pass(0) && may_pass(key));
        assert_eq!(at_the_door(0), AtTheDoor::Locked);
        assert_eq!(at_the_door(key), AtTheDoor::Open);
        assert_eq!(Level::L0.objective_target(), 3);
        assert_eq!(Level::L0.nodes(), &["manila_key", "door", "body"]);
    }

    /// The compass is looked at once a second, never per tick; it goes when he leaves
    /// Level 0 (the game's own move, an arrival in another stop or section), quits or joins; a
    /// holder who dies, falls or watches loses it on the next second; it is never dropped.
    #[test]
    fn the_compass_runs_on_the_slow_clock_and_never_leaves_level0() {
        let me = include_str!("level0.rs");
        let body = |head: &str| {
            me.split(head)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap()
                .to_owned()
        };
        assert!(!body("pub fn tick(g: &mut Game, server: &Server) {").contains("compass"));
        assert!(
            body("fn each_second(g: &mut Game, server: &Server) {")
                .contains("compass_tick(g, server)")
        );
        let sweep = body("fn compass_tick(g: &mut Game, server: &Server) {");
        assert!(sweep.contains(".filter(|id| !guided(g, *id))"));
        let guided = body("fn guided(g: &Game, id: Id) -> bool {");
        for rule in [
            "!o.dead",
            "!g.is_fallen(id)",
            "!g.spectators.is_spectating(id)",
        ] {
            assert!(guided.contains(rule), "{rule}");
        }
        assert!(body("pub fn leaves_level0(").contains("take_compass(g, p, id);"));
        assert!(body("pub fn left(").contains("take_compass(g, p, id);"));
        assert!(body("pub fn joined(p: &Player) {").contains("remove_tagged(p, TAG_COMPASS)"));
        let flow = include_str!("flow.rs");
        assert_eq!(
            flow.matches("super::level0::take_compass(g, Some(&p), id);")
                .count(),
            2,
            "an arrival in another level or a section"
        );
        // Its own needle: the player's own compass target, set only when given or changed.
        let point = body("fn point(p: &Player, target: Target) {");
        assert!(point.contains("p.set_compass_target("));
    }

    /// The needle holds still on its thing: the game's compass carries its own lodestone
    /// tracker (the main world's dimension, the thing's block, not tracked), set when it is given
    /// and again in place when the party's next thing changes; the player's compass target is
    /// still set (a Bedrock client follows it).
    #[test]
    fn the_needle_is_the_compass_own_lodestone_tracker() {
        let me = include_str!("level0.rs");
        let body = |head: &str| {
            me.split(head)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap()
                .to_owned()
        };
        let stack = body("fn compass_stack(");
        assert!(stack.contains("host::still_needle(&stack, &g.dimension, target.place());"));
        assert!(stack.contains("&[TAG_COMPASS, TAG_FLAVOR]"));
        let give = body("fn give_compass(");
        assert!(give.contains("compass_stack(g, id, target)"));
        assert!(give.contains("host::replace_tagged(p, TAG_COMPASS, stack)"));
        assert!(give.contains("point(p, target);"));
        let sweep = body("fn compass_tick(g: &mut Game, server: &Server) {");
        let keep = &sweep[sweep.find("Step::Keep =>").unwrap()..];
        assert!(
            keep.contains("give_compass(g, &p, id, target)"),
            "re-pointed in place"
        );
        let host = include_str!("host.rs");
        let needle = host
            .split("pub fn still_needle(")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(needle.contains(&["DataComponent::Lodestone", "Tracker"].concat()));
        assert!(needle.contains("crate::components::lodestone_tracker(dimension, at)"));
        assert!(needle.contains("crate::components::glint_override(false)"));
    }

    /// The Old Key is in the members' hands from the key's find until the door opens.
    #[test]
    fn the_key_is_in_hand_from_the_find_until_the_door_opens() {
        let (key, door, body) = (Event::ManilaKey.bit(), Event::Door.bit(), Event::Body.bit());
        assert!(!key_in_hand(0));
        assert!(key_in_hand(key));
        assert!(!key_in_hand(key | door), "it stays in the lock");
        assert!(!key_in_hand(key | door | body));
    }

    /// A right click on the paper gives the key at once. A click on any block of the
    /// Manila Room's table is the key's find while the party has no key, and done with that (the
    /// paper is not opened); once the party has it, the click gives a late member his and goes on
    /// to the paper, which opens as its sheet. The click is looked at before the notes, or the
    /// paper would open in the key's place.
    #[test]
    fn a_click_on_the_table_gives_the_key_first_and_reads_the_paper_after() {
        let me = include_str!("level0.rs");
        let table = me
            .split("pub fn table_clicked(")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(table.contains("!crate::manila::note_at(x, y, z)"), "any block of the table");
        let (guard, rest) = table
            .split_once("if has(g, id, Event::ManilaKey.bit()) {")
            .unwrap();
        assert!(rest.contains("late_at_table(g, p, id);\n        return false;"));
        let find = rest.split("return false;").nth(1).unwrap();
        assert!(find.contains("flow::click_node(g, server, p, id, Level::L0, Event::ManilaKey.id());"));
        assert!(find.trim_end().ends_with("true"));
        assert!(!guard.contains("click_node"));
        let events = include_str!("events.rs");
        let click = events.find("super::level0::table_clicked(g, server, p, id, pos)").unwrap();
        let note = events.find("super::notebook::found_at(g, id, area, pos)").unwrap();
        assert!(click < note, "the table before the notes");
        // The key's find is every block of the table and nothing round it.
        let (kx, ky, kz) = crate::manila::KEY_BLOCK;
        for (x, z) in [(kx, kz), (kx + 1, kz), (kx, kz - 1), (kx + 1, kz - 1)] {
            assert_eq!(crate::geom::node_at(x, ky, z), Some((Level::L0, "manila_key")));
        }
        assert_eq!(crate::geom::node_at(kx - 1, ky, kz), None);
        // Its line names no cupboard in any language, and the paper says where the key is.
        use crate::lang::Lang;
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for key in ["backrooms.l0.event.manila_key", "backrooms.l0.note.3"] {
                let line = crate::lang::raw(lang, key).to_lowercase();
                for gone in ["cupboard", "dolap", "placard", "armario"] {
                    assert!(!line.contains(gone), "{key}: {line}");
                }
            }
        }
    }

    /// Where the Old Key comes from and where it goes. Each member in Level 0 gets one at
    /// the find, beside his juice; a late member at the table while the key is out of the lock;
    /// a holder again on an arrival in Level 0 (a rejoin, `/continue`). The door takes every
    /// member's when it opens; it goes when he leaves Level 0 (the game's move, an arrival in
    /// another level or a section), and its stack at a quit and a join; it is never dropped.
    #[test]
    fn the_old_key_is_given_at_the_find_and_taken_by_the_lock() {
        let me = include_str!("level0.rs");
        let body = |head: &str| {
            me.split(head)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap_or_else(|| panic!("{head}"))
                .to_owned()
        };
        let found = body("pub fn event_found(");
        let at_find = &found[..found.find("Event::Door").unwrap()];
        assert!(at_find.contains("give_key(g, &mp, member);"));
        assert!(at_find.contains("give_juice(g, &mp, member, crate::juice::MANILA_CLAIM)"));
        let late = body("pub fn late_at_table(");
        assert!(late.contains("key_in_hand(g.l0_events(id))"));
        assert!(late.contains("give_key(g, p, id);"));
        let give = body("fn give_key(");
        assert!(give.contains("host::described(Item::OldKey, g.lang(id), &[TAG_KEY, TAG_FLAVOR])"));
        assert!(give.contains("!host::holds_tagged(p, TAG_KEY)"));
        let door = body("fn open_door(");
        assert!(door.contains("g.parties.session_members(id)"));
        assert!(door.contains("take_key(g, flow::player(server, member).as_ref(), member);"));
        assert!(body("pub fn leaves_level0(").contains("take_key(g, p, id);"));
        assert!(body("pub fn left(").contains("host::remove_tagged(p, TAG_KEY);"));
        assert!(body("pub fn joined(p: &Player) {").contains("host::remove_tagged(p, TAG_KEY);"));
        let arrived = body("pub fn arrived(");
        assert!(arrived.contains("if key_back(g, id) {"));
        assert!(arrived.contains("give_key(g, p, id);"));
        assert!(arrived.contains("host::remove_tagged(p, TAG_KEY);"));
        let flow = include_str!("flow.rs");
        assert_eq!(
            flow.matches("super::level0::take_key(g, Some(&p), id);")
                .count(),
            2,
            "an arrival in another level or a section"
        );
    }

    /// The party's mask is built in a move only where it matters, in front of or behind the dead
    /// man's door (block tests first, nothing allocated otherwise).
    #[test]
    fn a_move_builds_the_party_mask_only_at_the_door() {
        let me = include_str!("level0.rs");
        let moved = me
            .split("pub fn moved(")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        let guard = moved.find("if at || behind {").expect("the door's guard");
        let first = moved.find("l0_events(").expect("the mask");
        assert!(first > guard, "no party mask before the door's block tests");
        // The rest of a Level 0 move is block tests only.
        assert!(!places::at_the_door(0, FLOOR_Y + 1, 0));
        assert!(!places::behind_the_door(0, 0));
    }

    /// No word of the key halves' glints is left.
    #[test]
    fn no_glint_is_left() {
        let me = include_str!("level0.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(!code.to_lowercase().contains("glint"));
    }

    /// The dead man is asked once at the first arrival; after a failure (npc-lite missing) never
    /// from the tick, only when a player comes to his door, at most every 30 s, and the failure is
    /// logged once. A reload (a new state) asks again.
    #[test]
    fn the_dead_man_backs_off_after_a_failure_and_logs_once() {
        let mut t = DeadManTries::default();
        assert!(t.may_try(0, false), "the first arrival asks");
        assert!(t.tried(10, false), "the first failure is logged");
        assert!(
            !t.may_try(10_000, false),
            "never again from an arrival or the tick"
        );
        assert!(
            !t.may_try(10 + DEAD_MAN_RETRY_TICKS - 1, true),
            "not within 30 s"
        );
        assert!(
            t.may_try(10 + DEAD_MAN_RETRY_TICKS, true),
            "a player at his door"
        );
        assert!(!t.tried(700, false), "logged once");
        assert!(!t.tried(1_400, true));
        assert!(t.may_try(1_400, false));
        assert!(
            DeadManTries::default().may_try(0, false),
            "a reload starts fresh"
        );
        let me = include_str!("level0.rs");
        let tick = me
            .split("pub fn tick(g: &mut Game, server: &Server) {")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(!tick.contains("ensure_dead_man"), "nothing from the tick");
    }

    #[test]
    fn the_dead_man_is_asked_of_npc_lite_lying_with_the_pack_skin() {
        let r = dead_man_request("world", true);
        assert!(
            r.starts_with(r#"{"op":"create","key":"dead_man","spec":{"#),
            "{r}"
        );
        assert!(r.contains(r#""texture":"backrooms_demo:entity/hazmat""#));
        assert!(r.contains(r#""lie":true"#) && r.contains(r#""persist":false"#));
        assert!(!dead_man_request("world", false).contains("lie"));
        assert!(r.contains(r#""world":"world""#));
        assert_eq!(
            entity_id_of(r#"{"key":"dead_man","entity_id":-2147400000,"replaced":false}"#),
            Some(-2_147_400_000)
        );
        assert_eq!(entity_id_of(r#"{"key":"x"}"#), None);
    }

    #[test]
    fn a_click_hits_the_whole_lying_body_and_misses_the_carpet_beside_it() {
        let (x, y, z) = places::BODY_AT;
        let hits = |(px, py, pz): (f64, f64, f64)| {
            body_boxes(false).into_iter().any(|((x, y, z), height)| {
                (px - x).abs() <= f64::from(BODY_WIDTH) / 2.0
                    && (pz - z).abs() <= f64::from(BODY_WIDTH) / 2.0
                    && (y..=y + f64::from(height)).contains(&py)
            })
        };
        for (part, point) in [
            ("boots", (x, y + 0.10, z - 0.06)),
            ("legs", (x - 0.14, y + 0.10, z - 0.41)),
            ("right glove", (x - 0.46, y + 0.10, z - 0.78)),
            ("left sleeve", (x + 0.48, y + 0.10, z - 1.12)),
            ("torso", (x, y + 0.10, z - 1.01)),
            ("hood", (x, y + 0.22, z - 1.93)),
        ] {
            assert!(hits(point), "{part}");
        }
        for point in [
            (x + 0.66, y + 0.10, z - 1.0),
            (x, y + 0.10, z + 0.22),
            (x, y + 0.10, z - 2.20),
            (x, y + 0.44, z - 1.0),
        ] {
            assert!(!hits(point), "{point:?}");
        }
        let (x, y, z) = places::BODY_FLOOR;
        assert_eq!(places::event_at(x, y, z), None);
    }

    fn game_at_the_body() -> Game {
        Game::new(
            std::sync::Arc::new(crate::build::Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            crate::data::Store::default(),
            "data/x".into(),
        )
    }

    #[test]
    fn only_the_party_that_takes_the_charge_sees_an_empty_hand() {
        let mut g = game_at_the_body();
        for (session, members) in [(11, [1, 2]), (22, [3, 4])] {
            for id in members {
                let mut player = crate::game::Online::new(
                    format!("P{id}"),
                    crate::lang::Lang::En,
                    i32::try_from(id).unwrap(),
                    crate::game::Area::Level(Level::L0),
                );
                player.pos = places::BODY_AT;
                g.online.insert(id, player);
                g.parties.start_group(id, session, &members, 0);
            }
        }
        assert!((1..=4).all(|id| wants_dead_man_charge(&g, id)));
        g.story(1).mark_level0_done();
        assert!(!wants_dead_man_charge(&g, 1));
        assert!(!wants_dead_man_charge(&g, 2));
        assert!(wants_dead_man_charge(&g, 3));
        assert!(wants_dead_man_charge(&g, 4));
    }

    #[test]
    fn removing_the_dead_man_also_removes_his_charge_and_hitboxes() {
        let mut g = game_at_the_body();
        g.l0.dead_man = Some(-70);
        g.l0.dead_man_props = Some(DeadManProps {
            hitboxes: vec![(1, 101), (2, 102)],
            charge: 3,
            shown: HashSet::from([9]),
        });
        let mut sent = Vec::new();
        remove_dead_man(&mut g, &mut |request| sent.push(request.to_owned()));
        assert_eq!(sent, [dead_man_remove_request()]);
        assert!(g.l0.dead_man.is_none());
        assert!(g.l0.dead_man_props.is_none());
    }
}

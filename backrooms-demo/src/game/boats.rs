//! Level 37's boats at run time: one boat per player, shown to his session and to nobody else,
//! ridden only by him.
//!
//! The server tells a plugin nothing while a player drives a boat, so the boats are looked at from
//! here: a ridden boat every 2 ticks (the gates, the map, the way out), every boat once a second
//! (who sees it, whether it may stay). Nothing runs for a level without boats.
//!
//! A boat never stays behind to be saved with its chunk: one its owner left out of his view is
//! taken away and put back by his checkpoint when he comes near. What a crash leaves in the world
//! is found by [`scan`].

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::events_wit::VehicleDamageEventData;
use strawberry_plugin_api::wit::strawberry::plugin::common::Hand;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Entity, EntityType, Player, PlayerEntityVisibilityExt, Server, World};

use super::host;
use super::{Area, Game, Job, flow};
use crate::boats::{
    self, DRIVE_PERIOD, GATE_WARN_TICKS, Place, TAG_BOAT, TAG_BOAT_ITEM, UPKEEP_PERIOD,
};
use crate::data::Id;
use crate::fake_blocks::Held;
use crate::geom::{self, Level, Spot};

/// One boat in the world.
pub struct Boat {
    /// Its prop (the kit's handle of the entity).
    pub prop: creator_kit::props::EntityId,
    pub entity_id: i32,
    /// Where it was last seen.
    pub last: (f64, f64, f64),
    /// Its owner sits in it.
    pub ridden: bool,
    /// A water recovery grants a boat visible only to its owner.
    personal: bool,
    /// The players it is shown to.
    pub shown: HashSet<Id>,
    /// The tick the closed-gate warning may come again.
    pub warn_ready_at: u64,
}

/// Every boat, and who put his away as an item.
#[derive(Default)]
pub struct Boats {
    pub by_owner: HashMap<Id, Boat>,
    pub owners: HashMap<i32, Id>,
    pub stored: HashSet<Id>,
    /// Arrived in the level; the boat waits for its chunks to be loaded.
    pub arriving: HashSet<Id>,
}

impl Boats {
    /// Whether he is riding his own boat.
    #[must_use]
    pub fn riding(&self, id: Id) -> bool {
        self.by_owner.get(&id).is_some_and(|b| b.ridden)
    }

    /// The owner of a boat entity, if it is one of the game's.
    #[must_use]
    pub fn owner_of(&self, entity_id: i32) -> Option<Id> {
        self.owners.get(&entity_id).copied()
    }

    fn track(&mut self, owner: Id, boat: Boat) {
        debug_assert!(!self.by_owner.contains_key(&owner));
        self.owners.insert(boat.entity_id, owner);
        self.by_owner.insert(owner, boat);
    }

    fn untrack(&mut self, owner: Id) -> Option<Boat> {
        let boat = self.by_owner.remove(&owner)?;
        self.owners.remove(&boat.entity_id);
        Some(boat)
    }

    /// The owner sits in his boat, or left it (the vehicle events).
    pub fn set_ridden(&mut self, owner: Id, ridden: bool) {
        if let Some(boat) = self.by_owner.get_mut(&owner) {
            boat.ridden = ridden;
        }
    }
}

/// The world's entity handle takes a fresh world handle per teleport.
fn world_of(p: &Player) -> World {
    p.get_world()
}

/// Make a transient, invulnerable boat. Set visibility after its owner is in range.
fn spawn(g: &mut Game, p: &Player, id: Id, at: Spot, personal: bool) -> bool {
    let tick = g.tick;
    let Some((prop, entity_id)) = g.entities.spawn(
        &world_of(p),
        EntityType::BirchBoat,
        (at.x, at.y, at.z),
        id,
        tick,
        |entity| {
            entity.set_visible_by_default(false);
            entity.set_invulnerable(true);
            entity.set_rotation(at.yaw, 0.0);
        },
    ) else {
        return false;
    };
    g.boats.track(
        id,
        Boat {
            prop,
            entity_id,
            last: (at.x, at.y, at.z),
            ridden: false,
            personal,
            shown: HashSet::new(),
            warn_ready_at: 0,
        },
    );
    true
}

/// Only changes are sent, and only the session's members are looked at.
pub fn show_to_session(g: &mut Game, server: &Server, owner: Id) {
    let Some(boat) = g.boats.by_owner.get_mut(&owner) else {
        return;
    };
    let want: HashSet<Id> = if boat.personal {
        [owner]
            .into_iter()
            .filter(|id| g.online.contains_key(id))
            .collect()
    } else {
        g.parties
            .session_members(owner)
            .into_iter()
            .chain([owner])
            .filter(|m| g.online.contains_key(m))
            .collect()
    };
    if boat.shown == want {
        return;
    }
    let Some(entity) = g.entities.get(boat.prop) else {
        return;
    };
    for m in want.difference(&boat.shown) {
        if let Some(viewer) = flow::player(server, *m) {
            viewer.show(entity);
        }
    }
    for m in boat.shown.difference(&want) {
        if let Some(viewer) = flow::player(server, *m) {
            viewer.hide(entity);
        }
    }
    boat.shown = want;
}

/// A player left: he may come back with a new entity; a boat shown to him is shown again then.
pub fn forget_viewer(g: &mut Game, id: Id) {
    for boat in g.boats.by_owner.values_mut() {
        boat.shown.remove(&id);
    }
}

/// The boat comes when he arrives in Level 37, unless he carries it or has left the dirty water
/// behind. A boat is only made where his client holds the chunk and the server has it loaded, so it
/// never goes into a chunk that is not there: until then an arrival stays an arrival, and the
/// upkeep tries again.
pub fn ensure(g: &mut Game, server: &Server, p: &Player, id: Id, arriving: bool) {
    if g.boats.by_owner.contains_key(&id) {
        show_to_session(g, server, id);
        return;
    }
    if g.boats.stored.contains(&id) {
        return;
    }
    if host::holds_tagged(p, TAG_BOAT_ITEM) {
        g.boats.stored.insert(id);
        return;
    }
    let Some((_, held)) = g.held(id) else {
        return;
    };
    if g.online
        .get(&id)
        .is_some_and(|o| geom::is_l37_new_part(o.pos.0, o.pos.2))
    {
        return;
    }
    let arriving = arriving || g.boats.arriving.contains(&id);
    let world = world_of(p);
    let slot = boats::slot_of(&g.parties.dock_order(id), id);
    let spot = boats::places(slot, g.valve_progress(id), arriving)
        .into_iter()
        .find(|at| {
            held.contains(geom::block_of(at.x, at.y, at.z)) && host::may_spawn(&world, at.x, at.z)
        });
    if let Some(at) = spot
        && spawn(g, p, id, at, false)
    {
        g.boats.arriving.remove(&id);
        show_to_session(g, server, id);
    } else if arriving {
        g.boats.arriving.insert(id);
    }
}

fn remove_boat(g: &mut Game, id: Id) {
    if let Some(boat) = g.boats.untrack(id) {
        g.entities.remove(boat.prop);
    }
}

/// Before a group's Level 37 world goes: the boats of players who are not in Level 37 any more
/// go from the table (their entities go with the world).
pub fn forget_left(g: &mut Game) {
    let gone: Vec<Id> = g
        .boats
        .by_owner
        .keys()
        .copied()
        .filter(|id| g.area(*id) != Area::Level(Level::L37) || !g.online.contains_key(id))
        .collect();
    for id in gone {
        remove_boat(g, id);
    }
}

/// `cleanup`: the boat goes, and the item it became.
pub fn cleanup(g: &mut Game, p: Option<&Player>, id: Id) {
    remove_boat(g, id);
    g.boats.arriving.remove(&id);
    if g.boats.stored.remove(&id)
        && let Some(p) = p
    {
        host::remove_tagged(p, TAG_BOAT_ITEM);
    }
}

/// Ready the boat before moving the player. The ticketed return chunks may still be loading
/// after a synchronous world creation. Leave his current boat or item alone while they load.
pub fn prepare_water_recovery(g: &mut Game, p: &Player, id: Id, at: Spot) -> bool {
    if !host::may_spawn(&world_of(p), at.x, at.z) {
        return false;
    }
    remove_boat(g, id);
    if !spawn(g, p, id, at, true) {
        return false;
    }
    host::remove_tagged(p, TAG_BOAT_ITEM);
    g.boats.stored.remove(&id);
    g.boats.arriving.remove(&id);
    true
}

/// Behind a locked gate the boat and its owner go back to his checkpoint. The driver's client moves
/// a ridden boat itself, so he leaves it, both move, and he gets in again on the next tick.
fn recover(g: &mut Game, server: &Server, id: Id, required: i32) {
    let Some(p) = flow::player(server, id) else {
        return;
    };
    let tick = g.tick;
    let mut at = boats::recovery(
        boats::slot_of(&g.parties.dock_order(id), id),
        g.valve_progress(id),
    );
    at.yaw = p.get_yaw();
    at.pitch = p.get_pitch();
    let Some(boat) = g.boats.by_owner.get_mut(&id) else {
        return;
    };
    let warn = tick >= boat.warn_ready_at;
    if warn {
        boat.warn_ready_at = tick + GATE_WARN_TICKS;
    }
    let ridden = boat.ridden;
    if let Some(entity) = g.entities.get(boat.prop) {
        if ridden {
            entity.eject_passengers();
        }
        entity.set_velocity((0.0, 0.0, 0.0));
        entity.teleport((at.x, at.y, at.z), world_of(&p));
    }
    if ridden {
        boat.ridden = false;
    }
    boat.last = (at.x, at.y, at.z);
    if ridden {
        flow::teleport(g, &p, at);
        if let Some(o) = g.online.get_mut(&id) {
            o.pos = (at.x, at.y, at.z);
        }
        g.set_area(id, Area::at(at.x, at.y, at.z));
        flow::fake_arrived(g, id, (at.x, at.y, at.z));
        g.later(1, Job::BoatRemount { id });
    }
    if warn {
        flow::warn_gate(g, &p, id, required);
    }
}

/// He gets back in, after `recover`.
pub fn remount(g: &mut Game, server: &Server, id: Id) {
    let Some(p) = flow::player(server, id) else {
        return;
    };
    mount(g, &p, id);
}

pub(super) fn mount(g: &mut Game, p: &Player, id: Id) {
    if !g.in_level(id, Level::L37) {
        return;
    }
    if let Some(boat) = g.boats.by_owner.get_mut(&id)
        && let Some(entity) = g.entities.get(boat.prop)
    {
        entity.add_passenger(p.as_entity());
        boat.ridden = true;
    }
}

/// One game tick: ridden boats every [`DRIVE_PERIOD`] ticks, every boat each [`UPKEEP_PERIOD`].
pub fn tick(g: &mut Game, server: &Server) {
    if g.tick.is_multiple_of(DRIVE_PERIOD) {
        let riders: Vec<Id> = g
            .boats
            .by_owner
            .iter()
            .filter(|(_, b)| b.ridden)
            .map(|(id, _)| *id)
            .collect();
        for id in riders {
            drive(g, server, id);
        }
    }
    if g.tick.is_multiple_of(UPKEEP_PERIOD) {
        upkeep(g, server);
    }
}

/// A ridden boat moved: what the move handler does for a player on foot.
fn drive(g: &mut Game, server: &Server, id: Id) {
    let Some(boat) = g.boats.by_owner.get_mut(&id) else {
        return;
    };
    let Some(to) = g.entities.get(boat.prop).map(Entity::get_position) else {
        return;
    };
    let from = boat.last;
    if to == from {
        return;
    }
    boat.last = to;
    let blocked = geom::blocked_gate((from.0, from.2), (to.0, to.2), g.valve_progress(id));
    if blocked != 0 {
        recover(g, server, id, blocked);
        return;
    }
    let area = Area::at(to.0, to.1, to.2);
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = to;
    }
    g.set_area(id, area);
    flow::fake_moved(g, id, from, to);
    if area == Area::Level(Level::L37) {
        flow::try_final_transition(g, server, id, to.0, to.2);
        if let Some(p) = flow::player(server, id) {
            flow::l37_hints(g, &p, id, to.0, to.2);
        }
    }
}

/// Once a second (`tick`): the owner left, the boat is out of his view, it stands behind a closed
/// gate; who sees it. And the boat of a player in Level 37 who has none.
fn upkeep(g: &mut Game, server: &Server) {
    let owners: Vec<Id> = g.boats.by_owner.keys().copied().collect();
    for id in owners {
        if !g.in_level(id, Level::L37) || g.spectators.is_spectating(id) {
            remove_boat(g, id);
            continue;
        }
        let Some(boat) = g.boats.by_owner.get_mut(&id) else {
            continue;
        };
        let Some(entity) = g.entities.get(boat.prop) else {
            continue;
        };
        let at = entity.get_position();
        if boat.ridden && entity.get_passengers().is_empty() {
            boat.ridden = false;
        }
        let ridden = boat.ridden;
        boat.last = if ridden { boat.last } else { at };
        let (bx, by, bz) = geom::block_of(at.0, at.1, at.2);
        if !ridden && !g.held(id).is_some_and(|(_, held)| near(held, (bx, by, bz))) {
            remove_boat(g, id);
            continue;
        }
        let blocked = geom::blocked_gate((at.0, at.2), (at.0, at.2), g.valve_progress(id));
        if blocked != 0 {
            recover(g, server, id, blocked);
            continue;
        }
        show_to_session(g, server, id);
    }
    let without: Vec<Id> = g
        .online
        .iter()
        .filter(|(id, o)| {
            o.area == Area::Level(Level::L37)
                && !g.boats.by_owner.contains_key(id)
                && !g.boats.stored.contains(id)
                && !g.spectators.is_spectating(**id)
        })
        .map(|(id, _)| *id)
        .collect();
    for id in without {
        if let Some(p) = flow::player(server, id) {
            ensure(g, server, &p, id, false);
        }
    }
}

const fn near(held: Held, block: (i32, i32, i32)) -> bool {
    held.contains(block)
}

/// Only the owner may enter. `false`: the boat stays empty.
#[must_use]
pub fn may_enter(g: &Game, vehicle_id: i32, entered_id: i32) -> bool {
    boats::may_enter(
        g.boats.owner_of(vehicle_id),
        g.by_entity.get(&entered_id).copied(),
    )
}

/// A hit on a boat is always cancelled; its owner's hit stores it.
pub fn hit(g: &mut Game, server: &Server, event: &VehicleDamageEventData) {
    let Some(owner) = g.boats.owner_of(event.vehicle_id) else {
        return;
    };
    if event.attacker_id.and_then(|a| g.by_entity.get(&a).copied()) != Some(owner) {
        return;
    }
    let Some(p) = flow::player(server, owner) else {
        return;
    };
    store(g, &p, owner);
}

/// The boat becomes an item, unless it floats on dirty water or there is no room.
fn store(g: &mut Game, p: &Player, id: Id) {
    let Some(boat) = g.boats.by_owner.get(&id) else {
        return;
    };
    let Some((x, y, z)) = g.entities.get(boat.prop).map(Entity::get_position) else {
        return;
    };
    let (bx, by, bz) = geom::block_of(x, y, z);
    if !boats::may_store(bx, by, bz) {
        flow::warn_water(g, p, id);
        return;
    }
    let lang = g.lang(id);
    let Some(slot) = host::first_empty(&host::main_items(p)) else {
        host::say(p, lang, "backrooms.l37.boat_inventory_full", &[]);
        return;
    };
    remove_boat(g, id);
    let stack = host::described(crate::items::Item::PoolBoat, lang, &[TAG_BOAT_ITEM]);
    p.set_inventory_item(slot, Some(stack));
    g.boats.stored.insert(id);
    host::sound(p, Sound::EntityItemPickup, 0.7, 1.2);
}

/// A right-click with the stored boat. `false`: the player holds no such item. The click is always
/// the game's when he does: no vanilla boat is placed.
pub fn use_stored(g: &mut Game, server: &Server, p: &Player, id: Id) -> bool {
    let hand = [Hand::Right, Hand::Left].into_iter().find(|hand| {
        p.get_item_in_hand(*hand)
            .is_some_and(|s| host::has_tag(&s, TAG_BOAT_ITEM))
    });
    let Some(hand) = hand else {
        return false;
    };
    let water = p
        .get_target_block_exact(5.0, true)
        .map(|hit| (hit.pos.x, hit.pos.y, hit.pos.z))
        .filter(|&(x, y, z)| g.template.block_at(x, y, z) == crate::palette::WATER);
    let active = g.boats.by_owner.contains_key(&id);
    let lang = g.lang(id);
    match boats::place(g.in_level(id, Level::L37), water, active) {
        Place::Refuse(key) => host::say(p, lang, key, &[]),
        Place::Dirty => flow::warn_water(g, p, id),
        Place::Spawn => {
            if let Some((x, y, z)) = water {
                let at = Spot {
                    yaw: p.get_yaw(),
                    ..Spot::at(f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5)
                };
                if spawn(g, p, id, at, false) {
                    p.set_item_in_hand(hand, None);
                    g.boats.stored.remove(&id);
                    show_to_session(g, server, id);
                    host::sound(p, Sound::EntityBoatPaddleWater, 0.7, 1.1);
                }
            }
        }
    }
    true
}

/// The boats of a sweep (every world of the game): the kit's reconcile removes an older run's
/// boats, this run's untracked ones and an older version's `TAG_BOAT` ones (a crash saved them with
/// their chunk, and a saved entity is visible to everyone); a boat whose entity left the world is
/// forgotten, and comes back through `upkeep`.
pub fn scan(g: &mut Game, boats: Vec<Entity>) -> u32 {
    let alive: HashSet<i32> = boats
        .iter()
        .map(|e| i32::try_from(e.get_id()).unwrap_or(-1))
        .filter(|id| g.boats.owners.contains_key(id))
        .collect();
    let removed = g.entities.reconcile(boats, TAG_BOAT);
    let gone: Vec<Id> = g
        .boats
        .by_owner
        .iter()
        .filter(|(_, b)| !alive.contains(&b.entity_id))
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        if let Some(boat) = g.boats.by_owner.remove(&id) {
            g.boats.owners.remove(&boat.entity_id);
            g.entities.forget(boat.prop);
        }
    }
    removed
}

/// The plugin stops: no boat stays in the world, and no player keeps one as an item.
pub fn shutdown(g: &mut Game, server: &Server) {
    let owners: Vec<Id> = g.boats.by_owner.keys().copied().collect();
    for id in owners {
        remove_boat(g, id);
    }
    for id in std::mem::take(&mut g.boats.stored) {
        if let Some(p) = flow::player(server, id) {
            host::remove_tagged(&p, TAG_BOAT_ITEM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_recovery_boats_keeps_one_live_entity_per_owner() {
        let mut boats = Boats::default();
        let order = [1, 2];
        for entity_ids in [[10, 11], [12, 13]] {
            for (&owner, entity_id) in order.iter().zip(entity_ids) {
                if let Some(old) = boats.untrack(owner) {
                    assert_eq!(boats.owner_of(old.entity_id), None);
                }
                let spot = boats::water_recovery(boats::slot_of(&order, owner), 2);
                boats.track(
                    owner,
                    Boat {
                        prop: entity_id as u128,
                        entity_id,
                        last: (spot.x, spot.y, spot.z),
                        ridden: false,
                        personal: true,
                        shown: HashSet::new(),
                        warn_ready_at: 0,
                    },
                );
                assert_eq!(boats.owner_of(entity_id), Some(owner));
                assert!(boats::may_enter(boats.owner_of(entity_id), Some(owner)));
                assert!(!boats::may_enter(
                    boats.owner_of(entity_id),
                    Some(3 - owner)
                ));
                assert_eq!(boats.by_owner[&owner].last, (spot.x, spot.y, spot.z));
            }
            assert_ne!(boats.by_owner[&1].last, boats.by_owner[&2].last);
            assert_eq!(boats.by_owner.len(), 2);
            assert_eq!(boats.owners.len(), 2);
        }
    }
}

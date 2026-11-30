//! Owned drops at run time. A drop event fires only when a player throws something; the table holds
//! those, and a rescue check looks only at drops thrown in the last seconds in Level 37.

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::events::event_item_entity;
use strawberry_plugin_api::events_wit::PlayerDropItemEventData;
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::wit::strawberry::plugin::common::{NbtTag, NbtTree};
use strawberry_plugin_api::{Entity, Player, PlayerEntityVisibilityExt, Server};

use super::host::{self, NAMESPACE};
use super::{Game, flow};
use crate::data::Id;
use crate::drops::{self, RESCUE_PERIOD, TAG_DROP, WATCH_TICKS};
use crate::geom::{self, Level};

/// One owned drop.
pub struct OwnedDrop {
    pub entity: Entity,
    pub owner: Id,
    /// The tick it left his hand.
    pub born: u64,
    world: String,
    session: Option<u64>,
    shown: HashSet<Id>,
}

/// Every owned drop, by its entity id.
#[derive(Default)]
pub struct Drops {
    pub by_entity: HashMap<i32, OwnedDrop>,
}

impl Drops {
    /// Whether this entity is an owned drop.
    #[must_use]
    pub fn owned(&self, entity_id: i32) -> bool {
        self.by_entity.contains_key(&entity_id)
    }
}

fn own(entity: &Entity) {
    entity.set_visible_by_default(false);
    entity.set_custom_data(
        NAMESPACE,
        TAG_DROP,
        &NbtTree {
            root: 0,
            tags: vec![NbtTag::Byte(1)],
        },
    );
}

/// `true` cancels the drop. The stored boat, Level 0's compass and its Old Key are never dropped
/// (`drops::never_dropped`); in Level 37 a throw into dirty water is refused. Other drops are
/// visible to the owner and members of the same session in that world.
pub fn dropped(g: &mut Game, server: &Server, event: &PlayerDropItemEventData, id: Id) -> bool {
    let entity = event_item_entity();
    let tag = if host::same_item(&event.item_name, crate::compass::ITEM) {
        Some(super::level0::TAG_COMPASS)
    } else if host::same_item(&event.item_name, crate::items::Item::OldKey.base()) {
        Some(super::level0::TAG_KEY)
    } else {
        None
    };
    let kept = tag.is_some_and(|tag| {
        entity
            .as_ref()
            .and_then(Entity::get_item_stack)
            .is_some_and(|s| host::has_tag(&s, tag))
    });
    // The survey's kit stays with him.
    let kit = entity
        .as_ref()
        .and_then(Entity::get_item_stack)
        .is_some_and(|s| {
            crate::survey::KIT
                .iter()
                .any(|k| host::has_tag(&s, k.tag()))
        });
    if drops::never_dropped(&event.item_name, kept || kit) {
        return true;
    }
    let p = &event.player;
    let Some(entity) = entity else {
        return true;
    };
    if g.in_level(id, Level::L37)
        && (drops::dirty_at_or_below(p.get_position())
            || drops::path_hits_dirty(entity.get_position(), entity.get_velocity()))
    {
        flow::warn_water(g, p, id);
        return true;
    }
    track(g, server, p, id, entity);
    false
}

fn may_see(
    parties: &crate::party::Parties,
    owner: Id,
    viewer: Id,
    session: Option<u64>,
    drop_world: &str,
    viewer_world: &str,
) -> bool {
    drop_world == viewer_world
        && parties.session_of(owner) == session
        && (owner == viewer || session.is_some_and(|s| parties.session_of(viewer) == Some(s)))
}

fn show_to(
    parties: &crate::party::Parties,
    drop: &mut OwnedDrop,
    p: &Player,
    viewer: Id,
    world: &str,
) {
    if may_see(
        parties,
        drop.owner,
        viewer,
        drop.session,
        &drop.world,
        world,
    ) {
        if drop.shown.insert(viewer) {
            p.show(&drop.entity);
        }
    } else if drop.shown.remove(&viewer) {
        p.hide(&drop.entity);
    }
}

fn track(g: &mut Game, server: &Server, p: &Player, id: Id, entity: Entity) {
    own(&entity);
    let entity_id = i32::try_from(entity.get_id()).unwrap_or(-1);
    let mut drop = OwnedDrop {
        entity,
        owner: id,
        born: g.tick,
        world: p.get_world().get_name(),
        session: g.parties.session_of(id),
        shown: HashSet::new(),
    };
    p.show(&drop.entity);
    drop.shown.insert(id);
    for viewer in g
        .parties
        .session_members(id)
        .into_iter()
        .filter(|m| *m != id)
    {
        if let Some(member) = flow::player(server, viewer) {
            show_to(
                &g.parties,
                &mut drop,
                &member,
                viewer,
                &member.get_world().get_name(),
            );
        }
    }
    g.drops.by_entity.insert(entity_id, drop);
}

/// Rechecks an arriving viewer's drops and revokes that owner's grants after a session split.
pub fn sync(g: &mut Game, server: &Server, id: Id) {
    if g.drops.by_entity.is_empty() {
        return;
    }
    let Some(p) = flow::player(server, id) else {
        return;
    };
    let world = p.get_world().get_name();
    for drop in g.drops.by_entity.values_mut() {
        show_to(&g.parties, drop, &p, id, &world);
    }
    revoke_departed_owner(g, server, id);
}

pub(super) fn revoke_departed_owner(g: &mut Game, server: &Server, id: Id) {
    for drop in g
        .drops
        .by_entity
        .values_mut()
        .filter(|drop| drop.owner == id)
    {
        drop.shown.retain(|viewer| {
            // The viewer's world is checked on its own world changes.
            if may_see(
                &g.parties,
                id,
                *viewer,
                drop.session,
                &drop.world,
                &drop.world,
            ) {
                return true;
            }
            if let Some(other) = flow::player(server, *viewer) {
                other.hide(&drop.entity);
            }
            false
        });
    }
}

/// A client that reconnects must receive its grants again.
pub fn forget_viewer(g: &mut Game, id: Id) {
    for drop in g.drops.by_entity.values_mut() {
        drop.shown.remove(&id);
    }
}

/// Only an identified owner may pick up a tagged drop. A nested pickup may arrive
/// while the game lock is held, or before the orphan scan after a script reload.
#[must_use]
pub fn pickup_refused(item: Option<&Entity>, picker_entity: i32) -> bool {
    let Some(item) = item else {
        return true;
    };
    let item_id = i32::try_from(item.get_id()).unwrap_or(-1);
    let known_owner = super::with_game(|g| {
        let drop = g.drops.by_entity.get(&item_id)?;
        Some(g.by_entity.get(&picker_entity) == Some(&drop.owner))
    })
    .flatten();
    refuse_unowned_pickup(known_owner, || item.has_custom_data(NAMESPACE, TAG_DROP))
}

fn refuse_unowned_pickup(known_owner: Option<bool>, tagged: impl FnOnce() -> bool) -> bool {
    match known_owner {
        Some(owner) => !owner,
        None => tagged(),
    }
}

/// Every 10 ticks: the drops still falling are saved from dirty water.
pub fn tick(g: &mut Game, server: &Server) {
    if !g.tick.is_multiple_of(RESCUE_PERIOD) || g.drops.by_entity.is_empty() {
        return;
    }
    let now = g.tick;
    let young: Vec<i32> = g
        .drops
        .by_entity
        .iter()
        .filter(|(_, d)| now < d.born + WATCH_TICKS && g.in_level(d.owner, Level::L37))
        .map(|(id, _)| *id)
        .collect();
    for entity_id in young {
        let Some(d) = g.drops.by_entity.get(&entity_id) else {
            continue;
        };
        if !drops::dirty_at_or_below(d.entity.get_position()) {
            continue;
        }
        if let Some(owner) = flow::player(server, d.owner)
            && may_see(
                &g.parties,
                d.owner,
                d.owner,
                d.session,
                &d.world,
                &owner.get_world().get_name(),
            )
            && let Some(drop) = g.drops.by_entity.remove(&entity_id)
        {
            rescue(g, server, &owner, &drop);
        }
    }
}

/// The stack goes back to its owner; with no room, it waits at Level 37's spawn, still his.
fn rescue(g: &mut Game, server: &Server, p: &Player, d: &OwnedDrop) {
    let stack = d.entity.get_item_stack();
    d.entity.remove();
    if let Some(stack) = stack {
        give_back(g, server, p, d.owner, stack);
        flow::warn_water(g, p, d.owner);
    }
}

fn give_back(g: &mut Game, server: &Server, p: &Player, id: Id, stack: ItemStack) {
    if let Some(slot) = host::first_empty(&host::main_items(p)) {
        p.set_inventory_item(slot, Some(stack));
        return;
    }
    let safe = geom::level_spawn(Level::L37);
    let world = p.get_world();
    if let Some(entity) = world.drop_item((safe.x, safe.y, safe.z), &stack, false) {
        track(g, server, p, id, entity);
    }
    host::say(p, g.lang(id), "backrooms.l37.drop_return_full", &[]);
}

/// When he leaves or dies, his drops go.
pub fn cleanup(g: &mut Game, id: Id) {
    let mine: Vec<i32> = g
        .drops
        .by_entity
        .iter()
        .filter(|(_, d)| d.owner == id)
        .map(|(e, _)| *e)
        .collect();
    for entity_id in mine {
        if let Some(d) = g.drops.by_entity.remove(&entity_id) {
            d.entity.remove();
        }
    }
}

/// What a crash saved: a tagged item no state knows goes, and an owned drop that left the world (he
/// picked it up, or its chunk went) is forgotten.
pub fn scan(g: &mut Game, items: &[Entity]) -> u32 {
    let mut removed = 0;
    let mut alive = HashSet::new();
    for entity in items {
        let id = i32::try_from(entity.get_id()).unwrap_or(-1);
        if g.drops.owned(id) {
            alive.insert(id);
        } else if entity.has_custom_data(NAMESPACE, TAG_DROP) {
            entity.remove();
            removed += 1;
        }
    }
    g.drops.by_entity.retain(|id, _| alive.contains(id));
    removed
}

/// The plugin stops: no owned drop stays.
pub fn shutdown(g: &mut Game) {
    for d in std::mem::take(&mut g.drops.by_entity).into_values() {
        d.entity.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::may_see;
    use crate::party::Parties;

    #[test]
    fn party_drops_stay_in_their_session_and_world() {
        let mut parties = Parties::default();
        for id in [1, 2] {
            parties.start_group(id, 0x77, &[1, 2], 0);
        }
        parties.start_group(3, 0x88, &[3], 0);
        let session = parties.session_of(1);
        assert!(may_see(&parties, 1, 1, session, "main", "main"));
        assert!(may_see(&parties, 1, 2, session, "main", "main"));
        assert!(may_see(&parties, 2, 1, session, "br-l37-1", "br-l37-1"));
        assert!(!may_see(&parties, 1, 2, session, "br-l37-1", "br-l37-2"));
        assert!(!may_see(&parties, 1, 3, session, "main", "main"));

        parties.leave_session(2);
        assert!(!may_see(&parties, 1, 2, session, "main", "main"));
        assert!(!may_see(&parties, 2, 1, session, "main", "main"));

        parties.start_group(2, 0x77, &[1, 2], 1);
        assert!(may_see(&parties, 1, 2, session, "main", "main"));

        parties.start_group(1, 0x88, &[1, 3], 2);
        assert!(parties.same_session(1, 3));
        assert!(!may_see(&parties, 1, 1, session, "main", "main"));
        assert!(!may_see(&parties, 1, 3, session, "main", "main"));
    }

    #[test]
    fn regular_and_rescued_drops_are_hidden_before_granting_visibility() {
        let code = include_str!("drops.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(code.contains("entity.set_visible_by_default(false);"));
        assert!(code.contains("track(g, server, p, id, entity);"));
        let track = code.split("fn track(").nth(1).unwrap();
        assert!(
            track.find("own(&entity);").unwrap() < track.find("p.show(&drop.entity);").unwrap()
        );
    }

    /// The survey's kit never leaves its holder.
    #[test]
    fn the_surveys_kit_is_never_dropped() {
        let code = include_str!("drops.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(code.contains("crate::survey::KIT"));
        assert!(code.contains("drops::never_dropped(&event.item_name, kept || kit)"));
        assert!(crate::drops::never_dropped("minecraft:paper", true));
    }

    #[test]
    fn unknown_ownership_refuses_only_tagged_items() {
        use super::refuse_unowned_pickup;
        assert!(refuse_unowned_pickup(None, || true));
        assert!(!refuse_unowned_pickup(None, || false));
        assert!(refuse_unowned_pickup(Some(false), || unreachable!()));
        assert!(!refuse_unowned_pickup(Some(true), || unreachable!()));
    }
}

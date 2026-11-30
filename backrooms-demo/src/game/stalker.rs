//! Level 0's Creaking. Arrival queues a fixed encounter, and the once-a-second pass moves
//! roamers and checks whether they notice their owners. Chasing and watched movement run every
//! two ticks. Only the owner's party in Level 0 can see the Creaking.

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::wit::strawberry::plugin::damage_types::DamageType;
use strawberry_plugin_api::wit::strawberry::plugin::particles::Particle;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::wit::strawberry::plugin::world::Mob;
use strawberry_plugin_api::{
    Attribute, AttributeModifier, Entity, EntityType, PathNodeType, Player,
    PlayerEntityVisibilityExt, Server, World,
};

use super::host;
use super::{Game, flow};
use crate::data::Id;
use crate::geom::{FLOOR_Y, Level};
use crate::stalker::{
    self as rules, ARRIVAL_SPOT, CALM, FAR_D2, FIRST_CALM, HUNT_LENGTH, HUNT_PERIOD, IDLE_PERIOD,
    KILL_D2, LOSE_D2, PARTICLE_D2, PATH_TICKS, PRESSURE_D2, ROAM_PACE, ROAM_TIME, Stalk,
    TAG_STALKER, TOO_CLOSE_D2,
};

/// A movement modifier equivalent to Speed I, with no status effect icon or particles.
const CHASE_BOOST_ID: &str = "backrooms:creak_chase_speed";
const CHASE_BOOST: f64 = 0.20;

/// One stalker in the world.
pub struct Stalker {
    /// Its prop (the kit's handle of the entity).
    pub prop: creator_kit::props::EntityId,
    pub mob: Mob,
    pub entity_id: i32,
    pub stalk: Stalk,
    pub shown: HashSet<Id>,
    /// Its own figure, once made; `figure_failed` after the server refused it.
    pub figure: Option<super::creature::Figure>,
    pub figure_failed: bool,
}

/// Every stalker, by its owner.
#[derive(Default)]
pub struct Stalkers {
    pub by_owner: HashMap<Id, Stalker>,
    pub owners: HashMap<i32, Id>,
    pending_arrivals: HashSet<Id>,
}

impl Stalkers {
    /// A stalker chases this player now (no lights out meanwhile).
    #[must_use]
    pub fn hunting(&self, owner: Id) -> bool {
        self.by_owner.get(&owner).is_some_and(|s| s.stalk.hunting)
    }

    #[must_use]
    pub fn owner_of(&self, entity_id: i32) -> Option<Id> {
        self.owners.get(&entity_id).copied()
    }
}

fn wanted(g: &mut Game, id: Id) -> bool {
    if !g.in_level(id, Level::L0) || g.is_fallen(id) || g.spectators.is_spectating(id) {
        return false;
    }
    let progress = g.progress(id);
    !g.story(id).objective_complete(Level::L0, &progress)
}

/// Whether nothing solid stands between this owner and his stalker, where it was last looked at: a
/// hit of the Creaking itself lands only then, as the catch of `hunt_tick` does. Never
/// into the Manila Room: he is out of its reach there.
#[must_use]
pub fn open_to_owner(g: &Game, owner: Id) -> bool {
    let (Some(s), Some(o)) = (g.stalkers.by_owner.get(&owner), g.online.get(&owner)) else {
        return false;
    };
    !rules::sheltered(o.pos)
        && rules::open_between(&|x, y, z| g.template.block_at(x, y, z), s.stalk.pos, o.pos)
}

/// The eyes of the members of his party who are in Level 0: the ones that can see a stalker.
fn eyes(g: &Game, id: Id) -> Vec<(f64, f64, f64)> {
    g.parties
        .session_members(id)
        .into_iter()
        .filter_map(|m| g.online.get(&m))
        .filter(|o| o.area == super::Area::Level(Level::L0))
        .map(|o| (o.pos.0, o.pos.1 + rules::EYE, o.pos.2))
        .collect()
}

/// Whether a member of his party in Level 0 looks at a stalker standing at `at`. The distance is
/// checked from the game's own positions first: only a member within 48 blocks costs a host call.
fn watched_by_party(g: &Game, server: &Server, id: Id, at: (f64, f64, f64)) -> bool {
    let block = |x: i32, y: i32, z: i32| g.template.block_at(x, y, z);
    let chest = (at.0, at.1 + 1.1, at.2);
    g.parties.session_members(id).into_iter().any(|m| {
        let Some(o) = g
            .online
            .get(&m)
            .filter(|o| o.area == super::Area::Level(Level::L0))
        else {
            return false;
        };
        let eye = (o.pos.0, o.pos.1 + rules::EYE, o.pos.2);
        rules::distance2(eye, chest) <= FAR_D2
            && flow::player(server, m)
                .is_some_and(|p| rules::watching(&block, eye, (p.get_yaw(), p.get_pitch()), at))
    })
}

/// One game tick.
pub fn tick(g: &mut Game, server: &Server) {
    // The creature's own figure.
    if g.tick.is_multiple_of(super::creature::PERIOD) {
        super::creature::tick(g, server);
    }
    if g.tick.is_multiple_of(IDLE_PERIOD) {
        idle_tick(g, server);
    }
    if !g.tick.is_multiple_of(HUNT_PERIOD) {
        return;
    }
    // A chasing stalker, and a roaming one that somebody looks at (it walks on, it does not freeze).
    let active: Vec<(Id, bool)> = g
        .stalkers
        .by_owner
        .iter()
        .filter(|(_, s)| s.stalk.hunting || s.stalk.watched)
        .map(|(id, s)| (*id, s.stalk.hunting))
        .collect();
    for (id, hunting) in active {
        if hunting {
            hunt_tick(g, server, id);
        } else {
            roam_watched_tick(g, server, id);
        }
    }
}

/// Queue the authored encounter on Level 0 arrival. Existing Creakings keep their current roam.
pub fn arrived(g: &mut Game, id: Id) {
    if !g.stalkers.by_owner.contains_key(&id) && wanted(g, id) {
        g.stalkers.pending_arrivals.insert(id);
    }
}

/// Once a second: clear ended encounters, retry pending arrivals, and update roamers.
fn idle_tick(g: &mut Game, server: &Server) {
    let owners: Vec<Id> = g.stalkers.by_owner.keys().copied().collect();
    for id in owners {
        if !wanted(g, id) {
            forget(g, server, id);
        }
    }
    for id in std::mem::take(&mut g.stalkers.pending_arrivals) {
        if wanted(g, id) && !spawn(g, server, id) {
            g.stalkers.pending_arrivals.insert(id);
        }
    }
    let roamers: Vec<Id> = g
        .stalkers
        .by_owner
        .iter()
        .filter(|(_, s)| !s.stalk.hunting)
        .map(|(id, _)| *id)
        .collect();
    for id in roamers {
        roam_tick(g, server, id);
    }
}

/// The game's own world, by name: in one server the server's first world is the lobby's, and the
/// platform documents no order of `get-all-worlds`.
fn world_of(g: &Game, server: &Server) -> Option<World> {
    server.get_world_by_name(&g.worlds.main)
}

/// Spawn at the fixed encounter point when its chunk is loaded.
fn spawn(g: &mut Game, server: &Server, id: Id) -> bool {
    let now = g.tick;
    let Some(world) = world_of(g, server) else {
        return false;
    };
    if !host::may_spawn(&world, ARRIVAL_SPOT.0, ARRIVAL_SPOT.2) {
        return false;
    }
    let Some((prop, entity_id)) = g.entities.spawn(
        &world,
        EntityType::Creaking,
        ARRIVAL_SPOT,
        id,
        now,
        |entity| {
            entity.set_visible_by_default(false);
            entity.set_invulnerable(true);
            entity.set_silent(true);
            entity.set_custom_name_visible(false);
            entity.set_rotation(-90.0, 0.0);
        },
    ) else {
        return false;
    };
    let Some(mob) = g.entities.get(prop).and_then(Entity::as_mob) else {
        g.entities.remove(prop);
        return false;
    };
    // Aware: it must path to its roam spots. It targets nobody (`StalkerTarget` refuses a target
    // outside a chase).
    mob.set_aware(true);
    // No path of it goes through an open door. The Manila Room's four doors are Level
    // 0's only open ones, so it never walks into the room (vanilla reads a negative malus as
    // closed). If one still enters, the refuge check stops it.
    mob.set_pathfinding_malus(PathNodeType::DoorOpen, -1.0);
    let first = FIRST_CALM.0 + g.random(FIRST_CALM.1 - FIRST_CALM.0 + 1);
    g.stalkers.owners.insert(entity_id, id);
    g.stalkers.by_owner.insert(
        id,
        Stalker {
            prop,
            mob,
            entity_id,
            stalk: Stalk::new(now, ARRIVAL_SPOT, first),
            shown: HashSet::new(),
            figure: None,
            figure_failed: false,
        },
    );
    show(g, server, id);
    true
}

/// End the encounter and clear its boost, including a pending arrival.
pub fn forget(g: &mut Game, server: &Server, id: Id) {
    g.stalkers.pending_arrivals.remove(&id);
    if let Some(s) = g.stalkers.by_owner.remove(&id) {
        if s.stalk.hunting
            && let Some(p) = flow::player(server, id)
        {
            clear_boost(&p);
        }
        g.stalkers.owners.remove(&s.entity_id);
        g.entities.remove(s.prop);
    }
}

/// His party (the members in Level 0) sees it, nobody else, the whole time it exists. A member who
/// left the party or Level 0 no longer sees it; nobody is hidden from it and shown again in view.
fn show(g: &mut Game, server: &Server, id: Id) {
    // A member who sees the creature's own figure is not shown the Creaking.
    let figure = g.stalkers.by_owner.get(&id).and_then(|s| s.figure.as_ref());
    let drawn = |m: Id| figure.is_some_and(|f| f.drawn_for(m));
    let want: HashSet<Id> = g
        .parties
        .session_members(id)
        .into_iter()
        .filter(|m| {
            g.online
                .get(m)
                .is_some_and(|o| o.area == super::Area::Level(Level::L0))
                && !drawn(*m)
        })
        .collect();
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    if s.shown == want {
        return;
    }
    let Some(entity) = g.entities.get(s.prop) else {
        return;
    };
    for m in want.difference(&s.shown) {
        if let Some(viewer) = flow::player(server, *m) {
            viewer.show(entity);
        }
    }
    for m in s.shown.difference(&want) {
        if let Some(viewer) = flow::player(server, *m) {
            viewer.hide(entity);
        }
    }
    s.shown = want;
}

/// A player left: a stalker shown to him is shown again when he comes back.
pub fn forget_viewer(g: &mut Game, id: Id) {
    for s in g.stalkers.by_owner.values_mut() {
        s.shown.remove(&id);
    }
}

/// Once a second, check a roamer for notice, a new walking target, and watchers.
fn roam_tick(g: &mut Game, server: &Server, id: Id) {
    let now = g.tick;
    let Some(owner) = g.online.get(&id).map(|o| o.pos) else {
        return;
    };
    let blackout = g
        .parties
        .session_of(id)
        .is_some_and(|session| g.lights.running(session));
    let in_duct = g.crawl.in_duct(id, owner);
    let in_refuge = rules::sheltered(owner);
    show(g, server, id);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    let Some(at) = g.entities.get(s.prop).map(Entity::get_position) else {
        return;
    };
    s.stalk.pos = at;
    // One that stands in the Manila Room (a path that went through a door after all)
    // stops, and is moved out when nobody of his party sees it; seen, it stands and waits.
    if rules::sheltered(at) {
        s.mob.stop_navigation();
        s.stalk.watched = false;
        if return_from_refuge(g, id, at) {
            pick_roam(g, id, owner);
        }
        return;
    }
    let d2 = rules::distance2(at, owner);
    // The sight line is cast last, after the distance, the calm, the lights, the duct and the room.
    let lamp = g.survey.holds_lamp(id);
    if rules::notices(
        &|x, y, z| g.template.block_at(x, y, z),
        now,
        &s.stalk,
        owner,
        blackout,
        in_duct,
        in_refuge,
    ) || (lamp
        && rules::notices_lamp(
            &|x, y, z| g.template.block_at(x, y, z),
            now,
            &s.stalk,
            owner,
            blackout,
            in_duct,
            in_refuge,
        ))
    {
        start_hunt(g, server, id);
        return;
    }
    let stuck = s.stalk.stuck(now, d2);
    if stuck || s.stalk.roam_due(now) {
        pick_roam(g, id, owner);
    }
    let watched = g
        .stalkers
        .by_owner
        .get(&id)
        .is_some_and(|s| watched_by_party(g, server, id, s.stalk.pos));
    if let Some(s) = g.stalkers.by_owner.get_mut(&id) {
        s.stalk.watched = watched;
    }
}

/// Preserve the Manila Room refuge with an unseen return to its fixed approach.
fn return_from_refuge(g: &mut Game, id: Id, at: (f64, f64, f64)) -> bool {
    let seen_from = eyes(g, id);
    let block = |x, y, z| g.template.block_at(x, y, z);
    let Some(to) = rules::refuge_exit(&block, at, &seen_from) else {
        return false;
    };
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return false;
    };
    let Some(entity) = g.entities.get(s.prop) else {
        return false;
    };
    entity.teleport(to, entity.get_world());
    s.stalk.moved(g.tick, to);
    true
}

/// A new roam spot 12 to 32 blocks from its owner, and the way to it: the one navigation call of a
/// pick. No spot, or no way (the call says so): it picks again the next second.
fn pick_roam(g: &mut Game, id: Id, owner: (f64, f64, f64)) {
    let now = g.tick;
    let template = std::sync::Arc::clone(&g.template);
    let block = |x, y, z| template.block_at(x, y, z);
    let mut rng = |n: u64| g.random(n);
    let spot = rules::roam_spot(&block, owner, &mut rng);
    let time = ROAM_TIME.0 + g.random(ROAM_TIME.1 - ROAM_TIME.0 + 1);
    let (Some(spot), Some(s)) = (spot, g.stalkers.by_owner.get_mut(&id)) else {
        return;
    };
    let to = (spot.x, spot.y, spot.z);
    s.stalk.retarget(now, to, time);
    if !s.mob.navigate_to_pos(to, rules::roam_speed()) {
        s.stalk.roam_until = now;
    }
}

/// Every 2 ticks, for a roaming stalker that somebody of the party looks at: the vanilla rule that
/// a Creaking freezes when looked at would stop it, and this one does not stop: it is stepped by
/// hand towards its roam spot, at the pace of its roam.
fn roam_watched_tick(g: &mut Game, server: &Server, id: Id) {
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    let Some(at) = g.entities.get(s.prop).map(Entity::get_position) else {
        return;
    };
    s.stalk.pos = at;
    let to = s.stalk.roam_to;
    if !watched_by_party(g, server, id, at) {
        if let Some(s) = g.stalkers.by_owner.get_mut(&id) {
            s.stalk.watched = false;
        }
        return;
    }
    let template = std::sync::Arc::clone(&g.template);
    let block = |x, y, z| template.block_at(x, y, z);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    if let Some((x, z)) = rules::paced_step(&block, (at.0, at.2), (to.0, to.2), ROAM_PACE) {
        let step = (x, f64::from(FLOOR_Y + 1), z);
        if let Some(entity) = g.entities.get(s.prop) {
            entity.teleport(step, entity.get_world());
            entity.set_rotation(rules::yaw_toward((x, z), (to.0, to.2)), 0.0);
        }
        s.stalk.pos = step;
    }
}

/// A wind-up clock rings at `at` until `until`: each stalker of `owners` within
/// [`crate::survey::LURE_REACH`] of it ends its chase and walks to it.
pub fn lure(g: &mut Game, server: &Server, owners: &[Id], at: (f64, f64, f64), until: u64) {
    let now = g.tick;
    for &id in owners {
        let Some(s) = g.stalkers.by_owner.get(&id) else {
            continue;
        };
        let reach = crate::survey::LURE_REACH;
        if rules::distance2(s.stalk.pos, at) > reach * reach {
            continue;
        }
        if s.stalk.hunting {
            end_hunt(g, server, id);
        }
        if let Some(s) = g.stalkers.by_owner.get_mut(&id) {
            s.stalk.lure(now, at, until);
            s.mob.set_aware(true);
            let _ = s.mob.navigate_to_pos(at, rules::roam_speed() * 1.4);
        }
    }
}

/// The dead man's charge is taken: each stalker of `owners` stops waiting and walks
/// to its owner.
pub fn rouse(g: &mut Game, owners: &[Id]) {
    let now = g.tick;
    for &id in owners {
        let Some(to) = g.online.get(&id).map(|o| o.pos) else {
            continue;
        };
        if let Some(s) = g.stalkers.by_owner.get_mut(&id)
            && !s.stalk.hunting
        {
            s.stalk.rouse(now, to, 200);
            s.mob.set_aware(true);
            let _ = s.mob.navigate_to_pos(to, rules::roam_speed() * 1.2);
        }
    }
}

/// Remove only the modifier this encounter owns. Also called on join after an unclean stop.
pub fn clear_boost(p: &Player) {
    if let Some(body) = p.as_entity().as_living() {
        body.remove_attribute_modifier(Attribute::MovementSpeed, CHASE_BOOST_ID);
    }
}

/// Start the pursuit and add the boost to the pursued player.
fn start_hunt(g: &mut Game, server: &Server, id: Id) {
    let now = g.tick;
    let length = HUNT_LENGTH.0 + g.random(HUNT_LENGTH.1 - HUNT_LENGTH.0 + 1);
    let Some(p) = flow::player(server, id) else {
        return;
    };
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    s.stalk.begin_chase(now, length);
    s.mob.set_aware(true);
    s.mob.creaking_activate(&p.as_entity());
    s.mob.set_target(Some(p.as_entity()));
    if let Some(body) = p.as_entity().as_living() {
        body.add_attribute_modifier(
            Attribute::MovementSpeed,
            &AttributeModifier::multiply_total(CHASE_BOOST_ID, CHASE_BOOST),
        );
    }
    host::sound_at_pos(&p, s.stalk.pos, Sound::EntityCreakingSpawn, 0.42, 0.70);
    host::sound(&p, Sound::EntityCreakingActivate, 0.38, 0.82);
}

/// It lost him. It roams again from where it stands, in view as before, and cannot notice him for
/// 15 to 30 s.
fn end_hunt(g: &mut Game, server: &Server, id: Id) {
    let now = g.tick;
    let calm = CALM.0 + g.random(CALM.1 - CALM.0 + 1);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    s.stalk.end_chase(now, calm);
    s.mob.stop_navigation();
    s.mob.set_target(None);
    s.mob.creaking_deactivate();
    if let Some(p) = flow::player(server, id) {
        clear_boost(&p);
        host::sound(&p, Sound::EntityCreakingDeactivate, 0.20, 0.72);
    }
}

/// One step of a chase.
fn hunt_tick(g: &mut Game, server: &Server, id: Id) {
    let now = g.tick;
    let Some(owner) = g.online.get(&id).map(|o| o.pos) else {
        return;
    };
    let blackout = g
        .parties
        .session_of(id)
        .is_some_and(|session| g.lights.running(session));
    let in_duct = g.crawl.in_duct(id, owner);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    let Some(at) = g.entities.get(s.prop).map(Entity::get_position) else {
        return;
    };
    s.stalk.pos = at;
    // He (or it) is in the Manila Room: it loses him at the door.
    let in_refuge = rules::sheltered(owner) || rules::sheltered(at);
    let d2 = rules::distance2(at, owner);
    // Check sight at the chase's two-tick cadence. Distance and refuge end the chase on their own.
    if d2 <= LOSE_D2 && !blackout && !in_duct && !in_refuge {
        let visible = rules::sees(&|x, y, z| g.template.block_at(x, y, z), at, owner);
        s.stalk.observe_sight(now, visible);
    }
    if rules::loses(now, &s.stalk, d2, blackout, in_duct, in_refuge).is_some() {
        end_hunt(g, server, id);
        return;
    }
    let Some(p) = flow::player(server, id) else {
        return;
    };
    if d2 <= PRESSURE_D2 {
        super::atmosphere::pressure(g, &p, id, d2);
        if d2 <= PARTICLE_D2 && g.random(3) == 0 {
            p.spawn_particles(
                Particle::SculkSoul,
                (at.0, at.1 + 1.0, at.2),
                3,
                (0.25, 0.45, 0.25),
                0.01,
            );
        }
    }
    // A player lying in a duct is not caught; the hunt goes on until its time ends.
    // Nor one with a wall between: it keeps pathing, round the wall, to him.
    let mut walled = false;
    if d2 <= KILL_D2 && !g.crawl.in_duct(id, owner) {
        if rules::may_catch(&|x, y, z| g.template.block_at(x, y, z), at, owner) {
            catch_owner(g, server, &p, id);
            return;
        }
        walled = true;
    }
    steer(g, &p, id, owner, d2, walled);
}

/// The catch: the kill credit and the death message are the Creaking's.
fn catch_owner(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let now = g.tick;
    // He comes back to Level 0: as at his first entry, 31 to 64 s without a notice.
    let calm = FIRST_CALM.0 + g.random(FIRST_CALM.1 - FIRST_CALM.0 + 1);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    s.stalk.end_chase(now, calm);
    clear_boost(p);
    host::sound(p, Sound::EntityCreakingAttack, 0.85, 0.62);
    host::sound(p, Sound::EntityWardenAttackImpact, 0.55, 0.55);
    if let Some(entity) = g.entities.get(s.prop) {
        p.damage_by(1_000.0, DamageType::MobAttack, entity);
    }
    if p.get_health() > 0.0 {
        p.set_health(0.0);
    }
    // The death event of a kill made from here comes back while the game is locked, and passes.
    flow::died(g, server, p, id);
}

/// A path to the owner every 1.25 s, and short steps while he watches it: the vanilla rule that a
/// Creaking freezes when looked at would stop it, and this one does not stop.
fn steer(g: &mut Game, p: &Player, id: Id, owner: (f64, f64, f64), d2: f64, walled: bool) {
    let now = g.tick;
    let template = std::sync::Arc::clone(&g.template);
    let Some(s) = g.stalkers.by_owner.get_mut(&id) else {
        return;
    };
    // Too close to path on, unless a wall stands between: then it must come round.
    if d2 <= TOO_CLOSE_D2 && !walled {
        s.mob.stop_navigation();
        return;
    }
    if now >= s.stalk.next_path {
        s.stalk.next_path = now + PATH_TICKS;
        s.mob.set_aware(true);
        s.mob.look_at_entity(p.as_entity());
        s.mob
            .navigate_to_entity(p.as_entity(), rules::chase_speed(d2));
    }
    let block = |x, y, z| template.block_at(x, y, z);
    let eye = (owner.0, owner.1 + 1.62, owner.2);
    if !rules::watching(&block, eye, (p.get_yaw(), p.get_pitch()), s.stalk.pos) {
        return;
    }
    let from = (s.stalk.pos.0, s.stalk.pos.2);
    if let Some((x, z)) = rules::watched_step(&block, from, (owner.0, owner.2)) {
        let to = (x, f64::from(FLOOR_Y + 1), z);
        if let Some(entity) = g.entities.get(s.prop) {
            // In its own world: never the one its owner happens to stand in (the lobby's).
            entity.teleport(to, entity.get_world());
            entity.set_rotation(rules::yaw_toward((x, z), (owner.0, owner.2)), 0.0);
        }
        s.stalk.pos = to;
    }
}

/// The kit's reconcile removes an older run's stalkers, this run's untracked ones and an older
/// version's `TAG_STALKER` ones (a crash saved them with their chunk); a stalker whose entity left
/// the world is forgotten until the next arrival.
pub fn scan(g: &mut Game, server: &Server, stalkers: Vec<Entity>) -> u32 {
    let alive: HashSet<i32> = stalkers
        .iter()
        .map(|e| i32::try_from(e.get_id()).unwrap_or(-1))
        .filter(|id| g.stalkers.owners.contains_key(id))
        .collect();
    let removed = g.entities.reconcile(stalkers, TAG_STALKER);
    let gone: Vec<Id> = g
        .stalkers
        .by_owner
        .iter()
        .filter(|(_, s)| !alive.contains(&s.entity_id))
        .map(|(id, _)| *id)
        .collect();
    for id in gone {
        if let Some(s) = g.stalkers.by_owner.remove(&id) {
            if s.stalk.hunting
                && let Some(p) = flow::player(server, id)
            {
                clear_boost(&p);
            }
            g.stalkers.owners.remove(&s.entity_id);
            g.entities.forget(s.prop);
        }
    }
    removed
}

/// The plugin stops: no stalker stays in the world.
pub fn shutdown(g: &mut Game, server: &Server) {
    let owners: Vec<Id> = g.stalkers.by_owner.keys().copied().collect();
    for id in owners {
        forget(g, server, id);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_level_zero_arrival_queues_the_fixed_spawn() {
        let source = include_str!("stalker.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let flow = include_str!("flow.rs");
        assert_eq!(source.matches("spawn(g, server, id)").count(), 1);
        assert!(source.contains("for id in std::mem::take(&mut g.stalkers.pending_arrivals)"));
        assert!(source.contains("EntityType::Creaking,\n        ARRIVAL_SPOT,"));
        assert_eq!(flow.matches("super::stalker::arrived(g, id);").count(), 1);
        assert!(flow.contains("super::level0::arrived(g, server, &p, id);\n                super::stalker::arrived(g, id);"));
    }

    #[test]
    fn only_the_pursued_player_gets_the_named_boost_and_it_is_cleared() {
        let source = include_str!("stalker.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let flow = include_str!("flow.rs");
        let start = source
            .split("fn start_hunt(")
            .nth(1)
            .unwrap()
            .split("\n}")
            .next()
            .unwrap();
        assert!(start.contains("let Some(p) = flow::player(server, id)"));
        assert!(start.contains("AttributeModifier::multiply_total(CHASE_BOOST_ID, CHASE_BOOST)"));
        assert_eq!(source.matches(".add_attribute_modifier(").count(), 1);
        assert_eq!(source.matches("clear_boost(&p);").count(), 3); // loss, removal, scan
        assert!(source.contains("s.stalk.end_chase(now, calm);\n    clear_boost(p);")); // catch
        assert!(
            source.contains("remove_attribute_modifier(Attribute::MovementSpeed, CHASE_BOOST_ID)")
        );
        assert!(flow.contains("super::stalker::clear_boost(p);")); // join after an unclean stop
    }

    #[test]
    fn the_stalker_gives_no_vision_effect_and_the_basin_and_ending_still_do() {
        let source = include_str!("stalker.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let atmosphere = include_str!("atmosphere.rs");
        for code in [source, atmosphere] {
            assert!(!code.contains(".add_effect("));
        }
        let flow = include_str!("flow.rs");
        for name in ["fn basin_dark(", "fn celebrate("] {
            let function = flow
                .split(name)
                .nth(1)
                .unwrap()
                .split("\n}")
                .next()
                .unwrap();
            assert!(function.contains("StatusEffectType::Blindness"));
        }
    }

    /// Neither kill of a stalker goes through a wall: its catch of `hunt_tick` and the
    /// hit of the Creaking itself both need an open line to the owner.
    #[test]
    fn both_kills_of_a_stalker_need_an_open_line() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(code.contains(
            "if rules::may_catch(&|x, y, z| g.template.block_at(x, y, z), at, owner) {\n            catch_owner("
        ));
        assert_eq!(code.matches("catch_owner(g, server, &p, id);").count(), 1);
        let events = include_str!("events.rs");
        assert!(events.contains("&& super::stalker::open_to_owner(g, owner)"));
    }

    /// The stalker and the level rebuild take the game's world by its name, never the
    /// server's first world (in one server that is the lobby's).
    #[test]
    fn the_stalker_and_the_rebuild_use_the_games_world() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(
            code.contains("server.get_world_by_name(&g.worlds.main)"),
            "the stalker's world is the game's"
        );
        let rebuild = include_str!("rebuild.rs");
        let rebuild = rebuild.split("#[cfg(test)]").next().unwrap();
        assert!(
            rebuild.contains("server.get_world_by_name(&g.worlds.main)"),
            "the rebuild's world is the game's"
        );
        for (name, src) in [("stalker.rs", code), ("rebuild.rs", rebuild)] {
            assert!(
                !src.contains("get_all_worlds().into_iter().next()"),
                "{name}: not the server's first world"
            );
        }
    }

    /// A stalker that is wanted is never hidden and shown again. `show` takes no
    /// "visible" flag, no call hides a stalker from its own party (the only `hide` is for a member
    /// who left the party or Level 0, inside `show`), the chase ends in the roam and not in a hide,
    /// and no repositioning "behind him" is left.
    #[test]
    fn no_hide_of_a_wanted_stalker_remains_in_the_roam_path() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(code.contains("fn show(g: &mut Game, server: &Server, id: Id) {"));
        assert!(!code.contains("visible: bool"), "no visible flag");
        assert!(!code.contains("show(g, server, id, false)"), "no hide call");
        assert_eq!(
            code.matches("show(g, server, id)").count(),
            2,
            "spawn, roam"
        );
        assert_eq!(code.matches(".hide(").count(), 1, "one hide call");
        let show = code
            .split("fn show(g: &mut Game, server: &Server, id: Id) {")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(
            show.contains("viewer.hide(entity)"),
            "the one hide is in show"
        );
        assert!(!code.contains("set_aware(false)"), "never put to sleep");
        assert!(!code.contains("fn reposition("), "no moving behind him");
        let end = code
            .split("fn end_hunt(")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(end.contains("s.stalk.end_chase(now, calm);"));
        assert!(!end.contains("show("), "the end of a chase hides nothing");
    }

    /// As to whether a stalker can be in the lobby's world: it is made in the game's
    /// world by name (`world_of`), and every teleport of it goes to its own world, never to the
    /// world its owner stands in.
    #[test]
    fn a_stalker_is_never_moved_into_its_owners_world() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("p.get_world()"), "not the player's world");
        assert!(
            !code.contains("player.get_world()"),
            "not the player's world"
        );
        assert_eq!(
            code.matches(".teleport(").count(),
            3,
            "refuge return, the roam step, the chase step"
        );
        assert_eq!(
            code.matches("entity.get_world())").count(),
            3,
            "each to the entity's own world"
        );
    }

    /// The roam costs a second's worth: a stalker that does not chase is looked at in
    /// `idle_tick` (once a second) only, the 2-tick pass takes only chasing and watched ones, a
    /// navigation call to a spot is made when it picks one (`pick_roam`) and, once each, when a
    /// wind-up clock lures it or the dead man's charge is taken, never on a tick, and
    /// the sight line of a chase is cast only after its distance check, on each chase tick.
    #[test]
    fn the_roam_is_looked_at_once_a_second_and_navigates_only_when_it_picks() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert!(code.contains(".filter(|(_, s)| s.stalk.hunting || s.stalk.watched)"));
        assert_eq!(code.matches("roam_tick(g, server, id);").count(), 1);
        let body = |head: &str| {
            code.split(head)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap_or_else(|| panic!("{head}"))
        };
        for head in ["fn pick_roam(", "pub fn lure(", "pub fn rouse("] {
            assert_eq!(body(head).matches(".navigate_to_pos(").count(), 1, "{head}");
        }
        assert_eq!(
            code.matches(".navigate_to_pos(").count(),
            3,
            "no other navigation call, so none on a tick"
        );
        assert!(code.contains("if d2 <= LOSE_D2 && !blackout && !in_duct && !in_refuge"));
        assert!(code.contains("s.stalk.observe_sight(now, visible);"));
        let idle = code
            .split("fn idle_tick(")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .unwrap();
        assert!(idle.contains("roam_tick(g, server, id);"));
    }

    /// A stalker notices its owner only through `rules::notices` (distance, calm,
    /// lights, duct, then the line), and a chase ends only through `rules::loses`.
    #[test]
    fn notice_and_loss_go_through_the_pure_rules() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        assert_eq!(code.matches("start_hunt(g, server, id);").count(), 1);
        assert!(
            code.contains("if rules::notices(\n        &|x, y, z| g.template.block_at(x, y, z),")
        );
        assert!(code.contains(
            "if rules::loses(now, &s.stalk, d2, blackout, in_duct, in_refuge).is_some() {"
        ));
        assert!(!code.contains("now >= ends"), "no time check of its own");
    }

    /// The Manila Room is the stalker's refuge on the host side too. Its paths avoid open
    /// doors from its spawn; a chase and a notice take the room into account (him, and it in a
    /// chase); once a second one found in the room stops and can return to the fixed approach unseen;
    /// the Creaking's own hit never lands into the room.
    #[test]
    fn the_manila_room_is_kept_from_the_stalker_by_the_host() {
        let me = include_str!("stalker.rs");
        let code = me.split("#[cfg(test)]").next().unwrap();
        let spawn = code
            .split("fn spawn(")
            .nth(1)
            .and_then(|s| s.split("\nfn ").next())
            .unwrap();
        assert!(spawn.contains("mob.set_pathfinding_malus(PathNodeType::DoorOpen, -1.0);"));
        let roam = code
            .split("fn roam_tick(")
            .nth(1)
            .and_then(|s| s.split("\nfn ").next())
            .unwrap();
        assert!(roam.contains("let in_refuge = rules::sheltered(owner);"));
        let evict = roam.split("if rules::sheltered(at) {").nth(1).unwrap();
        let evict = evict.split("\n    }\n").next().unwrap();
        assert!(evict.contains("s.mob.stop_navigation();"));
        assert!(evict.contains("if return_from_refuge(g, id, at) {"));
        assert!(evict.contains("return;"));
        assert!(
            !evict.contains(".teleport("),
            "the refuge return waits until unseen"
        );
        let notice = roam.split("if rules::notices(").nth(1).unwrap();
        assert!(notice.split(") {").next().unwrap().contains("in_refuge,"));
        let hunt = code
            .split("fn hunt_tick(")
            .nth(1)
            .and_then(|s| s.split("\nfn ").next())
            .unwrap();
        assert!(hunt.contains("let in_refuge = rules::sheltered(owner) || rules::sheltered(at);"));
        let open = code.split("pub fn open_to_owner(").nth(1).unwrap();
        assert!(
            open.split("\n}\n")
                .next()
                .unwrap()
                .contains("!rules::sheltered(o.pos)")
        );
    }
}

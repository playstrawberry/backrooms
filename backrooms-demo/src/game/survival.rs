//! Juice and hunger, Level 4's sanity look and Level 37's water pressure, at run time. Nothing
//! drinking, nobody in Level 4 and nobody in dirty water means no host call here.
//!
//! **Sanity**: in Level 4 the hunger bar reads as sanity. While a player is there he has the
//! vanilla Hunger effect, with no icon and no particles, endless: the client then draws its food
//! bar with the `food_*_hunger` sprites, which the server pack replaces with sanity icons, so only
//! his bar changes and no pack is reloaded. His drain is held at one rate there
//! (`juice::SANITY_DRAIN`, through the exhaustion event). The effect goes on every way out.
//! The same bar is the mind in Level 188, with the same icons; there it does not drain
//! with time at all (`juice::food_policy`), and only `city::take_mind` empties it.

use strawberry_plugin_api::Player;
use strawberry_plugin_api::Server;
use strawberry_plugin_api::common::{BlockPos, GameMode};
use strawberry_plugin_api::wit::strawberry::plugin::particles::Particle;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::wit::strawberry::plugin::status_effect::{
    StatusEffectInstance, StatusEffectType,
};

use super::host::{self, TAG_FLAVOR};
use super::{Game, flow};
use creator_kit::hunger::Switch;

use crate::data::Id;
use crate::geom::Level;
use crate::juice::{self, Barrel};
use crate::looks;
use crate::survival::{self, PRESSURE_PERIOD, TAG_JUICE};

/// A drink is looked at every 4 ticks.
const DRINK_PERIOD: u64 = 4;
/// The sanity switch is looked at once a second.
const SANITY_PERIOD: u64 = 20;

/// One game tick.
pub fn tick(g: &mut Game, server: &Server) {
    if g.tick.is_multiple_of(DRINK_PERIOD) {
        drink_tick(g, server);
    }
    if g.tick.is_multiple_of(PRESSURE_PERIOD) {
        pressure_tick(g, server);
    }
    if g.tick.is_multiple_of(SANITY_PERIOD) {
        sanity_tick(g, server);
    }
}

/// The switch on (arriving in Level 4, a paid respawn there): the Hunger effect, no icon, no
/// particles, endless. Put on at every such arrival (a paid respawn took it off with the bad
/// effects); the kit's [`Hidden`](creator_kit::hunger::Hidden) knows who has it.
pub fn sanity_on(g: &mut Game, p: &Player, id: Id) {
    p.add_effect(StatusEffectInstance {
        effect_type: StatusEffectType::Hunger,
        duration: u32::MAX,
        amplifier: 0,
        ambient: false,
        show_particles: false,
        show_icon: false,
    });
    g.sanity.step(id, true);
}

/// The switch off (every way out of Level 4): the effect goes, the normal food bar is back. A way
/// out without his handle (a death, a cleanup) leaves the switch on for the once-a-second check,
/// which takes the effect off with a handle: never only forgotten.
pub fn sanity_off(g: &mut Game, p: Option<&Player>, id: Id) {
    let Some(p) = p else { return };
    if g.sanity.step(id, false) == Some(Switch::Off) {
        p.remove_effect(StatusEffectType::Hunger);
    }
}

/// What the once-a-second check does for a player with the switch on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanityStep {
    /// He quit: forgotten (his next join takes the effect off).
    Forget,
    /// Out of Level 4 and the city and alive: the effect goes.
    Off,
    /// In Level 4 and alive, the effect gone (milk, a clear): it is given again.
    Restore,
    /// Nothing (in Level 4 with the effect, or dead until his respawn).
    Keep,
}

/// Whether the bar reads as the mind in `area`: Level 4 and the city (the food policy's
/// hidden effect).
#[must_use]
pub fn mind_here(area: super::Area) -> bool {
    juice::food_policy().hidden_in(area.stop())
}

/// The rule of the once-a-second check: `here` is his area and whether he is dead, none after a
/// quit; `has_effect` is asked only where the bar is the mind ([`mind_here`]).
#[must_use]
pub fn sanity_step(here: Option<(super::Area, bool)>, has_effect: bool) -> SanityStep {
    match here {
        None => SanityStep::Forget,
        Some((_, true)) => SanityStep::Keep,
        Some((area, false)) if !mind_here(area) => SanityStep::Off,
        Some(_) if has_effect => SanityStep::Keep,
        Some(_) => SanityStep::Restore,
    }
}

/// Once a second, for the online players with the switch on (the kit's `Hidden`; a quit forgot
/// him already in the leave handler): [`sanity_step`]. One host call each.
fn sanity_tick(g: &mut Game, server: &Server) {
    let on: Vec<(Id, (super::Area, bool))> = g
        .online
        .iter()
        .filter(|(id, _)| g.sanity.is_on(**id))
        .map(|(id, o)| (*id, (o.area, o.dead)))
        .collect();
    for (id, here) in on {
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        let mind = mind_here(here.0) && !here.1;
        let has = mind && p.has_effect(StatusEffectType::Hunger);
        match sanity_step(Some(here), has) {
            SanityStep::Off => sanity_off(g, Some(&p), id),
            SanityStep::Restore => sanity_on(g, &p, id),
            SanityStep::Forget | SanityStep::Keep => {}
        }
    }
}

/// He joined: nothing of the game gives Hunger but Level 4, and nobody is in Level 4 at a join.
pub fn joined(p: &Player) {
    p.remove_effect(StatusEffectType::Hunger);
}

/// The drinks going on: a juice drunk feeds him.
fn drink_tick(g: &mut Game, server: &Server) {
    let now = g.tick;
    for (id, juices) in g.juice.drinkers(now) {
        if let Some(p) = flow::player(server, id)
            && count_juices(&p) < juices
            && let Some((food, saturation)) = g.juice.drink_done(id)
        {
            p.set_food_level(food);
            p.set_saturation(saturation);
            drank(g, &p, id);
        }
    }
}

fn count_juices(p: &Player) -> u32 {
    let main: u32 = host::main_items(p)
        .iter()
        .flatten()
        .filter(|s| host::has_tag(s, TAG_JUICE))
        .map(|s| u32::from(s.get_count()))
        .sum();
    let off = p
        .get_inventory()
        .get_off_hand()
        .filter(|s| host::has_tag(s, TAG_JUICE))
        .map_or(0, |s| u32::from(s.get_count()));
    main + off
}

/// The first half of a drink: the server fires its consume event when a drink starts. A juice drunk
/// anywhere counts: his food and saturation now are what it adds to.
pub fn drink_started(g: &mut Game, p: &Player, id: Id, item: &str) {
    if !host::same_item(item, survival::JUICE_ITEM) {
        return;
    }
    let (juices, now) = (count_juices(p), g.tick);
    if juices == 0 {
        return;
    }
    g.juice
        .drink_started(id, juices, p.get_food_level(), p.get_saturation(), now);
}

/// The second half of a drink, when his juices went down: the bottle goes, and he is fed.
fn drank(g: &Game, p: &Player, id: Id) {
    for (slot, stack) in host::main_items(p).into_iter().enumerate() {
        if stack.is_some_and(|s| host::same_item(&s.get_registry_key(), survival::BOTTLE_ITEM))
            && let Ok(slot) = u8::try_from(slot)
        {
            p.set_inventory_item(slot, None);
        }
    }
    let inventory = p.get_inventory();
    if inventory
        .get_off_hand()
        .is_some_and(|s| host::same_item(&s.get_registry_key(), survival::BOTTLE_ITEM))
    {
        inventory.set_off_hand(None);
    }
    host::sound(p, Sound::EntityGenericDrink, 0.8, 1.15);
    host::bar_text(p, g.lang(id), "backrooms.l4.juice_used", &[]);
}

/// A right-click on a juice barrel of the stop he is in (every level and section after Level 0). No
/// barrel screen opens. `false`: the barrel is not of his stop, and the click is not handled here.
pub fn station_click(g: &mut Game, p: &Player, id: Id, station: usize) -> bool {
    let here = g.area(id).stop();
    if juice::stations()
        .get(station - 1)
        .is_none_or(|s| Some(s.stop) != here)
    {
        return false;
    }
    if !give_juice(g, p, id, station) {
        host::bar_text(p, g.lang(id), "backrooms.l4.station_empty", &[]);
    }
    true
}

/// One juice for him from the claim `claim` (a barrel's number, or the Manila Room's table,
/// `juice::MANILA_CLAIM`): once per claim per player and run. `false` when he had it already; a
/// full inventory gives nothing and keeps the claim for later.
pub fn give_juice(g: &mut Game, p: &Player, id: Id, claim: usize) -> bool {
    let lang = g.lang(id);
    if g.juice.claim(id, claim) == Barrel::Empty {
        return false;
    }
    let Some(slot) = host::first_empty(&host::main_items(p)) else {
        g.juice.unclaim(id, claim);
        host::say(p, lang, "backrooms.l4.no_space", &[]);
        return true;
    };
    let juice = host::described(crate::items::Item::Juice, lang, &[TAG_JUICE, TAG_FLAVOR]);
    // The juice's picture from the pack, on a honey bottle that is still drunk as one. A Bedrock
    // client sees the honey bottle until the server lists its own items at login.
    if looks::gets_the_look(g.edition(id), g.pack_answers.refused(id)) {
        host::set_look(&juice, looks::JUICE);
    }
    p.set_inventory_item(slot, Some(juice));
    host::sound_at(p, Sound::BlockBarrelOpen, 0.7, 1.25);
    host::bar_text(p, lang, "backrooms.l4.juice_found", &[]);
    true
}

/// A chunk from an older world can have a different biome from the current template.
pub(super) fn has_murky_biome(p: &Player, (x, y, z): (i32, i32, i32)) -> bool {
    let world = p.get_world();
    world.is_chunk_loaded(x >> 4, z >> 4)
        && matches!(
            world.get_biome_name(BlockPos { x, y, z }).as_str(),
            "backrooms:murky_water" | "minecraft:swamp"
        )
}

/// Dirty water takes the air away faster from a player not on his boat. Only the players `o.pos`
/// puts in dirty water cost a host call.
fn pressure_tick(g: &mut Game, server: &Server) {
    let targets: Vec<Id> = g
        .online
        .iter()
        .filter(|(id, o)| {
            o.area == super::Area::Level(Level::L37)
                && survival::in_dirty_water(o.pos)
                && !g.boats.riding(**id)
                && !g.spectators.is_spectating(**id)
        })
        .map(|(id, _)| *id)
        .collect();
    let bubbles = g.tick.is_multiple_of(20);
    for id in targets {
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if matches!(p.get_gamemode(), GameMode::Creative | GameMode::Spectator) {
            continue;
        }
        let (x, y, z) = p.get_position();
        if !has_murky_biome(&p, crate::geom::block_of(x, y, z)) {
            continue;
        }
        let body = p.as_entity();
        body.set_remaining_air(survival::pressed_air(body.get_remaining_air()));
        if bubbles {
            // His bubbles, for his group only.
            let eye = body.get_eye_position();
            for viewer in flow::group_here(g, server, id) {
                viewer.spawn_particles(Particle::Bubble, eye, 8, (0.25, 0.20, 0.25), 0.01);
            }
        }
    }
}

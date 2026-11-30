//! The game's flows: the game, the story and the party service's host side.
//!
//! Every function takes the game state (`&mut Game`) and makes the host calls for one step of
//! the game. The event handlers (`events.rs`) and commands (`commands.rs`) call in here; work that
//! must wait a tick is queued as a [`Job`] and run by [`run_job`]. The file is in sections:
//!
//! - entering and leaving: level teleports, the unlock, the office wall's noclip, the exit;
//! - visibility: who sees whom (the session in the Backrooms, the office in the office);
//! - bar and narration: the objective bar, entry titles;
//! - Level 0 gate charge: the wind charge and the rift launch;
//! - clue nodes and objectives: node clicks, objective completion, Level 4's end;
//! - Level 37 safety: drowning and gate recovery spots;
//! - celebrations: the toast (a stand-in for clients without it) and the firework stand-in;
//! - parties: the dialogs (or the chest) and what the party state machine decided;
//! - jobs: [`run_job`], one arm per [`Job`]; then join and leave.

use std::collections::HashSet;

use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::advancement::FrameType;
use strawberry_plugin_api::wit::strawberry::plugin::boss_bar::{
    BossBar, BossBarColor, BossBarDivision,
};
use strawberry_plugin_api::wit::strawberry::plugin::common::Hand;
use strawberry_plugin_api::wit::strawberry::plugin::particles::Particle;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::wit::strawberry::plugin::status_effect::{
    StatusEffectInstance, StatusEffectType,
};
use strawberry_plugin_api::{EntityType, JavaPlayer, Player, PlayerToastExt, Server};

use super::host::{self, TAG_FLAVOR, TAG_WIND_CHARGE};
use super::one_stop::Gate;
use super::{Area, Entering, Game, Job, JoinEntry, Online, PendingJoin};
use crate::achievements::{self, Achievement};
use crate::data::Id;
use crate::edition::{self, Edition};
use crate::fake_blocks::{Held, Transport, held_distance};
use crate::geom::{self, Level, Spot};
use crate::items::Item;
use crate::lang::Lang;
use crate::party::Action;
use crate::screens::Screen;
use crate::spectate::{Effect, Living, Next, Seen, Stop};
use crate::story::{BarColor, NodeOutcome};
use strawberry_plugin_api::common::GameMode;

/// The Level 0 gate charge comes back after 4 s (`LEVEL0_WIND_CHARGE_RETRY_DELAY_TICKS`).
const WIND_CHARGE_RETRY_TICKS: u64 = 80;
/// The dangerous-water warning at most every 1.5 s.
const WATER_WARN_TICKS: u64 = 30;
/// The Level 37 to Level 4 transition at most every 3 s.
pub(super) const TRANSITION_TICKS: u64 = 60;
/// A second noclip waits 3 s (the move that triggered it may arrive twice).
const NOCLIP_TICKS: u64 = 60;
/// Time for a solo arrival to finish configuring and confirm its spawn.
const JOIN_PLACEMENT_TICKS: u64 = 100;
/// How long a title of ours holds the title slot, so a toast stand-in uses the action bar instead.
const TITLE_SLOT_TICKS: u64 = 60;
/// A dead player is looked at every 2 s until he is back.
const DEATH_WATCH_TICKS: u64 = 40;
/// Level 4's entry flicker starts 1 s after the arrival: a client sees none before it has the chunks.
const FLICKER_DELAY_TICKS: u64 = 20;
/// A spectator's "watching" line is refreshed every 2 s.
const SPECTATE_BAR_TICKS: u64 = 40;

pub fn player(server: &Server, id: Id) -> Option<Player> {
    server.get_player_by_uuid(host::uuid_of(id))
}

/// `player.teleport` to a spot of the game: a Level 37 spot is in the group's own world, every
/// other one in the main world (`worlds::target`). False: a Level 37 spot whose group world is not
/// there, and he was not moved.
pub fn teleport(g: &mut Game, p: &Player, spot: Spot) -> bool {
    // A rider leaves his boat first: a teleport does not take him off it.
    let body = p.as_entity();
    if body.get_vehicle().is_some() {
        body.set_vehicle(None);
    }
    let pos = (spot.x, spot.y, spot.z);
    match super::worlds::target(g, p, pos) {
        super::worlds::Target::To(world) => {
            if let Err(e) = p.change_world(world, pos, Some(spot.yaw), Some(spot.pitch)) {
                strawberry_plugin_api::logging::log(
                    strawberry_plugin_api::logging::LogLevel::Warn,
                    &format!(
                        "Backrooms Demo: {} was not moved into his group's world ({e:?})",
                        p.get_name()
                    ),
                );
            }
        }
        super::worlds::Target::Here => {
            p.teleport(pos, Some(spot.yaw), Some(spot.pitch), p.get_world());
        }
        // Never to Level 37's place in the main world.
        super::worlds::Target::Refused => return false,
    }
    // Into the city the night is his; any other teleport of the game ends it.
    super::city::teleported(g, p, pos);
    true
}

/// Where the game thinks he stands follows his teleport at once: a system that runs before his next
/// move must not judge him by the place he left.
fn stands_at(g: &mut Game, id: Id, spot: Spot) {
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = (spot.x, spot.y, spot.z);
    }
}

fn key_is(stack: &ItemStack, item: &str) -> bool {
    stack.get_registry_key().trim_start_matches("minecraft:") == item
}

fn lang_of(g: &Game, id: Id) -> Lang {
    g.lang(id)
}

// ------------------------------------------------------------------ entering and leaving

/// Refused while the level is rebuilt or before the previous objective.
pub fn teleport_to_level(g: &mut Game, p: &Player, id: Id, level: Level) -> bool {
    let lang = lang_of(g, id);
    if g.unavailable(level) {
        host::say(p, lang, "backrooms.reset.unavailable", &[]);
        return false;
    }
    if !g.progress(id).unlocked {
        return false;
    }
    if !g.can_access(id, level) {
        host::say(p, lang, "backrooms.previous_level_required", &[]);
        host::sound_at(p, Sound::EntityVillagerNo, 1.0, 1.0);
        return false;
    }
    g.parties.ensure_solo(id);
    if level != Level::L0 {
        super::level0::leaves_level0(g, Some(p), id);
    }
    // Level 37 is the group's own world, made off the tick; the move waits for it (a few ticks),
    // and only after `worlds::WAIT_TICKS` is it made on the tick. A world that cannot be
    // made ends the move once, and he is told.
    if level == Level::L37 {
        match super::worlds::way(g, id) {
            super::worlds::Way::Go => {}
            super::worlds::Way::Wait => {
                queue_to_level_in(g, id, level, 5);
                return true;
            }
            super::worlds::Way::Fails => {
                no_level37(g, p, id);
                return false;
            }
        }
    }
    let from = g.area(id);
    let spot = way_in(g, id, level, geom::level_spawn(level));
    if !teleport(g, p, spot) {
        no_level37(g, p, id);
        return false;
    }
    stands_at(g, id, spot);
    g.set_area(id, Area::Level(level));
    if from.level() == Some(Level::L4) && level != Level::L4 {
        end_l4_run(g, id);
    }
    g.later(
        1,
        Job::Arrival {
            id,
            level,
            ambient: true,
        },
    );
    true
}

/// His move into Level 37 failed (its group world cannot be made). He is told; one who
/// fell into a pit of the Dark stands on its rim again, as one who waits for his party does.
fn no_level37(g: &mut Game, p: &Player, id: Id) {
    host::say(p, lang_of(g, id), "backrooms.l37.no_world", &[]);
    if let Some(rim) = back_on_rim(g, id) {
        p.set_velocity((0.0, 0.0, 0.0));
        p.as_entity().set_fall_distance(0.0);
        let spot = Spot {
            x: rim.0,
            y: rim.1,
            z: rim.2,
            yaw: p.get_yaw(),
            pitch: p.get_pitch(),
        };
        teleport(g, p, spot);
    }
}

/// The game's side of [`no_level37`]: one who was going on from the Dark (his fall in is not used
/// up yet, or he still stands in it) is back on the rim of the pit he fell in, and stands there for
/// the game. `None`: he was not in the Dark.
pub(super) fn back_on_rim(g: &mut Game, id: Id) -> Option<(f64, f64, f64)> {
    let o = g.online.get_mut(&id)?;
    let falling = o.entering == Some(Entering::FallIn);
    if falling {
        o.entering = None;
    }
    if !falling && g.area(id) != Area::Section(geom::Section::EchoMaze) {
        return None;
    }
    let pos = g.online.get(&id)?.pos;
    let rim = pit_rim(pos.0, pos.2);
    g.set_area(id, Area::at(rim.0, rim.1, rim.2));
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = rim;
    }
    Some(rim)
}

/// Where he comes into `level`: `usual`, unless his way in says otherwise ([`Online::entering`]):
/// a new run's landing in Level 0, the fall from a pit into Level 37. The way
/// in is used up here.
pub(super) fn way_in(g: &mut Game, id: Id, level: Level, usual: Spot) -> Spot {
    let tick = g.tick;
    let Some(o) = g.online.get_mut(&id) else {
        return usual;
    };
    match (o.entering, level) {
        (Some(Entering::Landing), Level::L0) => {
            o.entering = None;
            super::level0::landing(g, id);
            crate::start::landing_spot()
        }
        (Some(Entering::FallIn), Level::L37) => {
            o.entering = None;
            o.fall_safe_until = tick + crate::start::FALL_SAFE_TICKS;
            crate::start::fall_in_spot()
        }
        (Some(Entering::Checkpoint), _) => {
            o.entering = None;
            let stop = Stop::Level(level);
            match g.checkpoint_index(id, stop) {
                0 => usual,
                index => crate::kit::checkpoint_spot(stop, index),
            }
        }
        _ => usual,
    }
}

/// `unlock`: the paid entry is the unlock; the moment keeps the original game's line and celebration,
/// except at a new run's landing, which has no line and no title.
pub fn unlock(g: &mut Game, p: &Player, id: Id) {
    if g.store.get(id).is_some_and(|entry| entry.unlocked) {
        return;
    }
    g.progress_mut(id).unlocked = true;
    g.mark_players_dirty();
    if g.online
        .get(&id)
        .is_some_and(|o| o.entering == Some(Entering::Landing))
    {
        return;
    }
    host::say(p, lang_of(g, id), "backrooms.unlocked", &[]);
    // Two ticks: after a same-tick Level 0 arrival's title, so the toast's stand-in finds the
    // title slot taken and uses the action bar (in the original game the toast and the title show together).
    g.later(
        2,
        Job::Celebrate {
            id,
            toast: "backrooms.toast_title",
            blind: true,
        },
    );
}

/// `/backrooms` before the first entry unlocks and goes to Level 0.
pub fn enter(g: &mut Game, p: &Player, id: Id) -> bool {
    unlock(g, p, id);
    teleport_to_level(g, p, id, Level::L0)
}

/// The office's wrong wall (the original game: the third suffocation hit): the unlock moment the
/// first time, then the party's consent flow, then Level 0.
pub fn noclip(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let tick = g.tick;
    if g.parties.is_pending(id) || g.area(id) != Area::Office {
        return;
    }
    unlock(g, p, id);
    let available: Vec<Id> = g
        .online
        .iter()
        .filter(|(_, o)| o.area == Area::Office)
        .map(|(k, _)| *k)
        .collect();
    let actions = g
        .parties
        .prompt_entry(id, tick, &|m| available.contains(&m));
    party_actions(g, server, actions);
}

/// A handler saw the wall: the noclip runs on the next tick, at most every 3 s.
pub fn queue_noclip(g: &mut Game, id: Id) {
    let tick = g.tick;
    let Some(o) = g.online.get_mut(&id) else {
        return;
    };
    if tick < o.noclip_ready_at {
        return;
    }
    o.noclip_ready_at = tick + NOCLIP_TICKS;
    g.later(1, Job::Noclip { id });
}

/// Back to "reality", the office, whose yellow wall leads back in. Players are never locked in; a
/// spectator stops watching (his way out).
pub fn exit(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if g.is_fallen(id) {
        super::death::exit(g, server, p, id);
        return;
    }
    if g.spectators.release(id) {
        to_survival(p);
    }
    super::level0::leaves_level0(g, Some(p), id);
    let was_inside = g.area(id).in_backrooms();
    // Out of the Backrooms after the story: the run is over.
    if was_inside && g.progress(id).story_completed {
        g.end_run(id);
    }
    teleport(g, p, reality_spot(g, id));
    host::say(p, lang_of(g, id), "backrooms.exit", &[]);
    if was_inside {
        leave_backrooms(g, server, Some(p), id, true);
    }
    g.set_area(id, Area::Office);
    sync_visibility(g, server, id);
}

/// Where "reality" is for him: the office, before the end of the story and after it (the
/// room only the end led to is gone).
#[must_use]
pub fn reality_spot(_g: &Game, _id: Id) -> Spot {
    geom::office_spawn()
}

/// The story's end reached: the Backrooms finished, once (the Finished tag and achievement). False
/// when he had not finished the story or had finished it before. In Level 188 the end is the circle
/// (`city_end`).
pub fn finish_story(g: &mut Game, id: Id) -> bool {
    let progress = g.progress(id);
    if !progress.story_completed || progress.finished {
        return false;
    }
    g.progress_mut(id).finished = true;
    g.mark_players_dirty();
    let _ = achievements::unlock(id, Achievement::Finished);
    true
}

/// [`finish_story`] for a player on the server: his tag and record follow, and he reads the line.
pub fn story_end(g: &mut Game, p: &Player, id: Id) {
    if finish_story(g, id) {
        super::records::earned(g, p, id);
        host::say(p, lang_of(g, id), "backrooms.finished", &[]);
    }
}

/// The "left the Backrooms world" path (world change, death): the party session ends, the run-time
/// state goes, the bar and the temporary items go.
pub fn leave_backrooms(
    g: &mut Game,
    server: &Server,
    p: Option<&Player>,
    id: Id,
    remove_items: bool,
) {
    g.parties.leave_session(id);
    super::city::left(g, p, id);
    cleanup_runtime(g, server, id);
    if let Some(p) = p {
        leave_items(g, p, id, remove_items);
    }
}

fn end_l4_run(g: &mut Game, id: Id) {
    let story_done = g.progress(id).story_completed;
    if let Some(o) = g.online.get_mut(&id)
        && std::mem::take(&mut o.l4_run)
        && !story_done
    {
        g.story(id).reset_run(Level::L4);
    }
    let held = None;
    super::survival::sanity_off(g, held, id);
}

/// Leaving or dying restarts an unfinished Level 4 run; the services' state and the cooldowns go.
pub fn cleanup_runtime(g: &mut Game, server: &Server, id: Id) {
    end_l4_run(g, id);
    super::atmosphere::forget(g, id);
    super::stalker::forget(g, server, id);
    super::boats::cleanup(g, None, id);
    super::drops::cleanup(g, id);
    if let Some(o) = g.online.get_mut(&id) {
        o.water_warn_ready_at = 0;
        o.transition_ready_at = 0;
        o.last_valve = None;
    }
}

/// The bar and (with `remove`) the temporary items go.
pub fn leave_items(g: &mut Game, p: &Player, id: Id, remove: bool) {
    hide_bar(g, id);
    super::survey::forget(g, id);
    host::remove_tagged(p, crate::boats::TAG_BOAT_ITEM);
    if remove && host::remove_tagged(p, TAG_FLAVOR) > 0 {
        host::say(p, lang_of(g, id), "backrooms.temporary_items_removed", &[]);
    }
}

// ------------------------------------------------------------------ visibility

/// Who must be shown or hidden for `id` against `others`: on the game server a player sees only his
/// own session, everywhere (strangers meet in the lobby), and a red player no other player.
/// `sees(viewer, target)` says whether one may see the other; `hidden` holds the (viewer, target)
/// pairs hidden now and is updated; the result is the changes, `true` to show.
pub fn visibility_changes(
    id: Id,
    others: &[Id],
    hidden: &mut HashSet<(Id, Id)>,
    sees: &dyn Fn(Id, Id) -> bool,
) -> Vec<((Id, Id), bool)> {
    let mut changes = Vec::new();
    for &other in others {
        for pair in [(id, other), (other, id)] {
            let see = sees(pair.0, pair.1);
            let is_hidden = hidden.contains(&pair);
            if see && is_hidden {
                hidden.remove(&pair);
                changes.push((pair, true));
            } else if !see && !is_hidden {
                hidden.insert(pair);
                changes.push((pair, false));
            }
        }
    }
    changes
}

/// Whom `id` is checked against: every player the game knows and every player the server has, once
/// each, sorted, himself left out. A player still joining is on the server before his join handler
/// makes him known to the game (joins run in parallel), and a stranger must be hidden from the
/// first packet on (otherwise one tab entry and one join line leak).
pub fn visibility_others(
    id: Id,
    known: impl IntoIterator<Item = Id>,
    on_server: impl IntoIterator<Item = Id>,
) -> Vec<Id> {
    let mut all: Vec<Id> = known
        .into_iter()
        .chain(on_server)
        .filter(|o| *o != id)
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// His client is gone or new (a quit, a join): the pairs where he is the VIEWER are forgotten,
/// as his client forgets them (the next sync hides again whatever must be hidden from him).
/// The pairs where he is the TARGET stay: as on Paper, the engine keeps a viewer's hide of him by
/// UUID across his quit and rejoin for as long as the viewer is online, so the game keeps them
/// too, and his rejoin's sync sends the show (or keeps the hide) by the game's one rule. A
/// viewer's own pairs go when he quits.
pub fn forget_hidden(hidden: &mut HashSet<(Id, Id)>, id: Id) {
    hidden.retain(|(viewer, _)| *viewer != id);
}

/// Syncs whom `id` sees and who sees him, with the rule of [`visibility_changes`], against
/// [`visibility_others`]. Only changes are sent; the players hidden from `id` by them are counted.
pub fn sync_visibility(g: &mut Game, server: &Server, id: Id) -> usize {
    if !g.online.contains_key(&id) {
        return 0;
    }
    super::drops::sync(g, server, id);
    let (parties, red, online, hidden) = (&g.parties, &g.l0.red, &g.online, &mut g.hidden);
    send_visibility(server, id, online.keys().copied(), hidden, &|a, b| {
        parties.same_session(a, b) && red.sees(a, b)
    })
}

/// The network arrival event follows the join. Until it admits the player, keep both views hidden.
pub(super) fn hide_joining(g: &mut Game, server: &Server, id: Id) {
    forget_hidden(&mut g.hidden, id);
    send_visibility(
        server,
        id,
        g.online.keys().copied(),
        &mut g.hidden,
        &|_, _| false,
    );
}

/// Sends the hides and shows that `sees` asks for between `id` and every player the game knows or
/// the server has ([`visibility_others`]), only the changes; the players hidden from `id` by them
/// are counted.
fn send_visibility(
    server: &Server,
    id: Id,
    known: impl IntoIterator<Item = Id>,
    hidden: &mut HashSet<(Id, Id)>,
    sees: &dyn Fn(Id, Id) -> bool,
) -> usize {
    let viewers: std::collections::HashMap<Id, Player> = server
        .get_all_players()
        .into_iter()
        .map(|pl| (host::id_of(pl.get_id()), pl))
        .collect();
    let others = visibility_others(id, known, viewers.keys().copied());
    let changes = visibility_changes(id, &others, hidden, sees);
    if changes.is_empty() {
        return 0;
    }
    let mut hidden_from_him = 0;
    for ((viewer, target), show) in changes {
        // `hide-player` / `show-player` take the target handle by value: a fresh one per call.
        let (Some(v), Some(t)) = (viewers.get(&viewer), player(server, target)) else {
            // A join can be visible in the script before its player handle is fetchable.
            // Retry this change the next time visibility is reconciled.
            if show {
                hidden.insert((viewer, target));
            } else {
                hidden.remove(&(viewer, target));
            }
            continue;
        };
        if show {
            v.show_player(t);
        } else {
            v.hide_player(t);
            if viewer == id {
                hidden_from_him += 1;
            }
        }
    }
    hidden_from_him
}

// ------------------------------------------------------------------ bar and narration

/// Shows or updates the objective bar.
pub fn show_bar(g: &mut Game, server: &Server, id: Id, level: Level) {
    // A new run's bar waits ten seconds after the landing (`Job::LandingBar`).
    if g.online
        .get(&id)
        .is_some_and(|o| g.tick < o.bar_from || o.entering == Some(Entering::Landing))
    {
        return;
    }
    let progress = g.progress(id);
    let lang = lang_of(g, id);
    let bar = if level == Level::L188 {
        // The party's fronts shut, of four.
        super::city_windows::bar(g, id)
    } else {
        g.story(id).bar(level, &progress)
    };
    let (done, target) = (bar.done.to_string(), bar.target.to_string());
    let title = host::text(lang, bar.title_key, &[("done", &done), ("target", &target)]);
    let color = match bar.color {
        BarColor::Yellow => BossBarColor::Yellow,
        BarColor::Blue => BossBarColor::Blue,
        BarColor::White => BossBarColor::White,
        BarColor::Green => BossBarColor::Green,
        BarColor::Purple => BossBarColor::Purple,
        BarColor::Red => BossBarColor::Red,
    };
    if let Some(existing) = g.bars.get(&id) {
        existing.set_title(title);
        existing.set_color(color);
        existing.set_health(bar.progress());
        if !existing
            .get_players()
            .iter()
            .any(|pl| host::id_of(pl.get_id()) == id)
            && let Some(p) = player(server, id)
        {
            existing.add_player(p);
        }
        return;
    }
    let new = BossBar::new(title, color, BossBarDivision::Notches10);
    new.set_health(bar.progress());
    if let Some(p) = player(server, id) {
        new.add_player(p);
    }
    g.bars.insert(id, new);
}

/// Takes the objective bar away.
pub fn hide_bar(g: &mut Game, id: Id) {
    if let Some(bar) = g.bars.remove(&id) {
        bar.remove_all();
    }
    g.story(id).drop_bar();
}

/// Once per level and session: the level's name as the title, its subtitle.
pub fn narrate_entry(g: &mut Game, p: &Player, id: Id, level: Level) {
    if !g.story(id).first_entry(level) {
        return;
    }
    let lang = lang_of(g, id);
    let subtitle = match level {
        Level::L0 => "backrooms.entry.subtitle.l0",
        Level::L37 => "backrooms.entry.subtitle.l37",
        Level::L4 => "backrooms.entry.subtitle.l4",
        Level::L188 => "backrooms.entry.subtitle.l188",
    };
    show_title(
        g,
        p,
        id,
        host::text(lang, level.title_key(), &[]),
        host::text(lang, subtitle, &[]),
        (200, 2500, 500),
    );
    host::sound_at(p, Sound::BlockNoteBlockBass, 0.55, 0.65);
}

fn show_title(
    g: &mut Game,
    p: &Player,
    id: Id,
    title: TextComponent,
    subtitle: TextComponent,
    ms: (i32, i32, i32),
) {
    host::title(p, title, subtitle, ms);
    let until = g.tick + u64::try_from((ms.0 + ms.1) / 50).unwrap_or(0);
    if let Some(o) = g.online.get_mut(&id) {
        o.title_busy_until = o.title_busy_until.max(until);
    }
}

// ------------------------------------------------------------------ Level 0 gate charge

/// Gives the wind charge. Nothing is said when it is given: at the dead man the one
/// line is [`DEAD_MAN_LINE`], and a charge that comes back after a throw comes back quietly.
pub fn give_gate_charge(g: &mut Game, p: &Player, id: Id) -> bool {
    let lang = lang_of(g, id);
    let Some(slot) = host::first_empty(&host::main_items(p)) else {
        host::say(p, lang, "backrooms.wind_charge.no_space", &[]);
        return false;
    };
    let stack = host::described(Item::WindCharge, lang, &[TAG_FLAVOR, TAG_WIND_CHARGE]);
    p.set_inventory_item(slot, Some(stack));
    true
}

/// Taking the dead man's wind charge is one line in chat ("the dead man is holding a
/// wind charge, this may be of use to us") and nothing else: no sound, no title, no toast, no
/// firework, no second line.
pub const DEAD_MAN_LINE: &str = "backrooms.l0.event.body";

/// Whether finding this node is told by its one chat line alone ([`DEAD_MAN_LINE`]).
#[must_use]
pub fn found_quietly(level: Level, node: &str) -> bool {
    level == Level::L0 && node == "body"
}

/// A use of the wind charge: only the tagged charge, only in Level 0's use area under the hole,
/// only with the Level 0 objective done (the dead man found). No vanilla wind charge is thrown: the
/// plugin sets the velocity, straight at the hole (`places::Hole::launch`).
pub fn wind_charge(g: &mut Game, p: &Player, id: Id, stack: &ItemStack) -> bool {
    if !key_is(stack, "wind_charge") || !host::has_tag(stack, TAG_WIND_CHARGE) {
        return false;
    }
    let lang = lang_of(g, id);
    let area = g.area(id);
    if !area.in_backrooms() {
        host::say(p, lang, "backrooms.wind_charge.backrooms_only", &[]);
        return true;
    }
    if area != Area::Level(Level::L0) {
        host::say(p, lang, "backrooms.wind_charge.level0_only", &[]);
        return true;
    }
    let progress = g.progress(id);
    if !g.story(id).objective_complete(Level::L0, &progress) {
        let done = g
            .story(id)
            .objective_progress(Level::L0, &progress)
            .to_string();
        let target = Level::L0.objective_target().to_string();
        host::say(
            p,
            lang,
            "backrooms.current_level_required",
            &[("done", &done), ("target", &target)],
        );
        return true;
    }
    let (x, y, z) = p.get_position();
    #[allow(clippy::cast_possible_truncation)]
    if !crate::places::Hole::use_area(x.floor() as i32, z.floor() as i32) {
        host::say(p, lang, "backrooms.wind_charge.gate_only", &[]);
        return true;
    }
    if let Some(held) = p.get_item_in_hand(Hand::Right) {
        let count = held.get_count();
        if count <= 1 {
            p.set_item_in_hand(Hand::Right, None);
        } else {
            held.set_count(count - 1);
            p.set_item_in_hand(Hand::Right, Some(held));
        }
    }
    p.set_velocity(crate::places::Hole::launch((x, y, z)));
    host::sound(p, Sound::EntityWindChargeWindBurst, 0.95, 1.05);
    host::bar_text(p, lang, "backrooms.wind_charge.used", &[]);
    g.later(WIND_CHARGE_RETRY_TICKS, Job::WindChargeRetry { id });
    true
}

/// A projectile launched by a player of the game is refused (the game launches none).
#[must_use]
pub fn launch_refused(g: &Game, shooter: Option<i32>) -> bool {
    shooter.is_some_and(|e| g.online.values().any(|o| o.entity_id == e))
}

// ------------------------------------------------------------------ clue nodes and objectives

/// A node counts only for a player whose area is the node's level (the clicked position
/// is the client's word; his area is the server's).
#[must_use]
pub fn may_click_node(g: &Game, id: Id, level: Level) -> bool {
    g.in_level(id, level)
}

/// A node was right-clicked: the clicker and every session member in the level.
pub fn click_node(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    level: Level,
    node: &'static str,
) {
    if !may_click_node(g, id, level) {
        return;
    }
    if !g.can_access(id, level) {
        host::say(p, lang_of(g, id), "backrooms.previous_level_required", &[]);
        host::sound_at(p, Sound::EntityVillagerNo, 1.0, 1.0);
        return;
    }
    if found_quietly(level, node) && g.l0_events(id) & crate::places::Event::Body.needs() != 0 {
        let untouched = g.l0_events(id) & crate::places::Event::Body.bit() == 0;
        visit_dead_man_party(g, id, |g, member, first| {
            let other;
            let recipient = if member == id {
                p
            } else {
                let Some(mp) = player(server, member) else {
                    return;
                };
                other = mp;
                &other
            };
            if !host::holds_tagged(recipient, TAG_WIND_CHARGE)
                && !give_gate_charge(g, recipient, member)
            {
                return;
            }
            if activate_node(g, server, recipient, member, level, node) {
                node_effects(g, recipient, member, level, node);
            }
            if first {
                host::say(recipient, lang_of(g, member), DEAD_MAN_LINE, &[]);
            }
        });
        super::level0::sync_dead_man_charge(g, server);
        // The charge taken, the party's creatures stop waiting.
        if untouched && g.l0_events(id) & crate::places::Event::Body.bit() != 0 {
            super::survey::dead_man_taken(g, id);
        }
        return;
    }
    if activate_node(g, server, p, id, level, node) {
        node_effects(g, p, id, level, node);
        for member in g.session_in_level(id, level) {
            if member == id {
                continue;
            }
            if let Some(mp) = player(server, member)
                && activate_node(g, server, &mp, member, level, node)
            {
                node_effects(g, &mp, member, level, node);
            }
        }
        if level == Level::L37 {
            l37_valve_pulled(g, server, id, node);
        }
        if level == Level::L0
            && let Some(event) = crate::places::Event::of(node)
        {
            super::level0::event_found(g, server, p, id, event);
        }
    }
    // The table gives a late member his almond water too, once per run.
    if (level, node) == (Level::L0, "manila_key") {
        super::level0::late_at_table(g, p, id);
    }
}

/// The same click attempts the grant for everyone, even if the clicker already has his charge.
fn visit_dead_man_party(g: &mut Game, id: Id, mut visit: impl FnMut(&mut Game, Id, bool)) {
    let first = g.l0_events(id) & crate::places::Event::Body.bit() == 0;
    visit(g, id, first);
    for member in g.session_in_level(id, Level::L0) {
        if member != id {
            visit(g, member, first);
        }
    }
}

/// Valve 4 or 5 was pulled by `id`: his party sees the lever stay pulled and the grates that
/// valve count opens lift row by row; after valve 5 the others read that the dry
/// way is open. The world does not change.
fn l37_valve_pulled(g: &mut Game, server: &Server, id: Id, node: &'static str) {
    let Some(valves) = grate_lift(g, id, node) else {
        return;
    };
    let grate = crate::geom::L37_GRATES
        .iter()
        .find(|gr| gr.3 == valves)
        .map(|&(x1, x2, z, _)| {
            let x = f64::from(Level::L37.min_x()) + f64::from(x1 + x2) / 2.0 + 0.5;
            (
                x,
                f64::from(crate::geom::L37_GRATE_Y.0) + 1.0,
                f64::from(z) + 0.5,
            )
        });
    for member in g.session_in_level(id, Level::L37) {
        let Some(mp) = player(server, member) else {
            continue;
        };
        if let Some(at) = grate {
            host::sound_at_pos(&mp, at, Sound::BlockIronDoorOpen, 0.9, 0.7);
            host::sound_at_pos(&mp, at, Sound::BlockChainPlace, 0.8, 0.6);
        }
        if valves == 5 && member != id {
            host::bar_text(&mp, lang_of(g, member), "backrooms.l37.dry_way_open", &[]);
        }
    }
}

/// The fake-block part of [`l37_valve_pulled`]: the lever and the first rows now, the next rows
/// on later ticks, for `id`'s party only. The valve count it showed, or none when `node` was not
/// the valve that made the party's count (valves 1 to 3, a party that had them already).
fn grate_lift(g: &mut Game, id: Id, node: &str) -> Option<i32> {
    let valves = g.valve_progress(id);
    let pulled = matches!((node, valves), ("valve_4", 4) | ("valve_5", 5));
    let session = g.parties.session_of(id)?;
    if !pulled {
        return None;
    }
    let view = (session, Stop::Level(Level::L37));
    for (delay, changes) in crate::grates::opened(valves) {
        let changes: Vec<_> = changes
            .into_iter()
            .map(|(pos, shown)| (pos, shown.map(|b| g.states[usize::from(b)])))
            .collect();
        if delay == 0 {
            g.fake_change(view, &changes);
        } else {
            g.later(delay, Job::FakeChange { view, changes });
        }
    }
    Some(valves)
}

/// Level 4's keepsakes: the one of each of the camp's three cases, in their order (the
/// Office Map, the Old Note, the Stopped Clock). The flashlight left the game.
pub(super) fn keepsake(case: usize, lang: Lang) -> ItemStack {
    let keepsake = match case {
        0 => Item::OfficeMap,
        1 => Item::OldNote,
        _ => Item::StoppedClock,
    };
    host::described(keepsake, lang, &[TAG_FLAVOR])
}

/// `addItem` for a flavour item: onto the same item when it can stack, else the first free slot.
pub(super) fn add_flavour(p: &Player, stack: ItemStack) {
    let items = host::main_items(p);
    let key = stack.get_registry_key();
    let name = stack.get_custom_name().map(|n| n.get_text());
    for (i, slot) in items.iter().enumerate() {
        if let Some(s) = slot
            && s.get_registry_key() == key
            && host::has_tag(s, TAG_FLAVOR)
            && s.get_custom_name().map(|n| n.get_text()) == name
            && s.get_count() < s.get_max_count()
            && let Ok(i) = u8::try_from(i)
        {
            let count = s.get_count() + 1;
            if let Some(s) = p.get_inventory_item(i) {
                s.set_count(count);
                p.set_inventory_item(i, Some(s));
            }
            return;
        }
    }
    if let Some(slot) = host::first_empty(&items) {
        p.set_inventory_item(slot, Some(stack));
    }
}

/// A click on a clue node.
fn activate_node(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    level: Level,
    node: &'static str,
) -> bool {
    super::records::played(g, server, id);
    let progress = g.progress(id);
    let lang = lang_of(g, id);
    let party = if level == Level::L0 {
        g.l0_events(id)
    } else {
        g.story(id).found(level)
    };
    match g.story(id).activate_with(level, node, &progress, party) {
        NodeOutcome::AlreadyComplete => {
            show_bar(g, server, id, level);
            if !found_quietly(level, node) {
                host::say(p, lang, "backrooms.puzzle.already_complete", &[]);
            }
            false
        }
        NodeOutcome::AlreadyFound => {
            host::say(p, lang, "backrooms.puzzle.already_found", &[]);
            host::sound_at(p, Sound::BlockNoteBlockBass, 0.5, 0.5);
            show_bar(g, server, id, level);
            false
        }
        NodeOutcome::OutOfOrder => {
            let key = match (level, node) {
                (Level::L0, "door") => "backrooms.l0.door_locked",
                (Level::L0, _) => "backrooms.l0.body_locked",
                _ => "backrooms.puzzle.out_of_order_l37",
            };
            host::say(p, lang, key, &[]);
            host::sound_at(p, Sound::EntityVillagerNo, 0.65, 0.85);
            false
        }
        NodeOutcome::Activated { completed, .. } if found_quietly(level, node) => {
            // The dead man's pickup sends its line in click_node.
            show_bar(g, server, id, level);
            if completed {
                complete_objective(g, server, p, id, level);
            }
            true
        }
        NodeOutcome::Activated {
            done,
            target,
            completed,
        } => {
            host::sound_at(p, Sound::BlockNoteBlockPling, 0.75, 1.4);
            let line = match (level, node) {
                (Level::L0, "manila_key") => "backrooms.l0.event.manila_key",
                (Level::L0, "door") => "backrooms.l0.event.door",
                (Level::L0, _) => DEAD_MAN_LINE,
                (Level::L37, _) => "backrooms.puzzle.l37",
                // Level 4 has no node; Level 188 has no tasks yet.
                (Level::L4 | Level::L188, _) => "backrooms.objective.done",
            };
            let (d, t) = (done.to_string(), target.to_string());
            host::say(p, lang, line, &[("done", &d), ("target", &t)]);
            show_bar(g, server, id, level);
            if completed {
                complete_objective(g, server, p, id, level);
            } else {
                #[allow(clippy::cast_precision_loss)]
                host::sound_at(
                    p,
                    Sound::BlockNoteBlockPling,
                    0.5,
                    1.2 + 0.08 * done.min(target) as f32,
                );
            }
            level_pulse(g, p, level);
            let beat = g.story(id).next_beat(level);
            let beats = [
                [
                    "backrooms.story.l0_beat1",
                    "backrooms.story.l0_beat2",
                    "backrooms.story.l0_beat3",
                ],
                [
                    "backrooms.story.l37_beat1",
                    "backrooms.story.l37_beat2",
                    "backrooms.story.l37_beat3",
                ],
            ];
            if let Some(keys) = beats.get(level.index()) {
                host::bar_text(p, lang, keys[beat], &[]);
            }
            true
        }
    }
}

/// A random ambient sound of the level.
fn level_pulse(g: &mut Game, p: &Player, level: Level) {
    match level {
        Level::L0 if g.random(5) == 0 => host::sound_at(p, Sound::BlockNoteBlockBass, 0.35, 0.45),
        Level::L37 if g.random(4) == 0 => host::sound_at(p, Sound::EntityPlayerSplash, 0.22, 0.75),
        Level::L4 if g.random(4) == 0 => {
            host::sound(p, Sound::BlockSculkSensorClicking, 0.12, 0.65)
        }
        _ => {}
    }
}

/// A found node's effects and the first-activation claim.
fn node_effects(g: &mut Game, p: &Player, id: Id, level: Level, node: &'static str) {
    let lang = lang_of(g, id);
    if level == Level::L37 && node.starts_with("valve_") {
        if let Some(o) = g.online.get_mut(&id) {
            o.last_valve = Some(node);
        }
        if let Some((x, y, z)) = geom::node_location(level, node) {
            let (fx, fy, fz) = (f64::from(x), f64::from(y), f64::from(z));
            p.spawn_particles(
                Particle::Bubble,
                (fx + 0.5, fy + 0.9, fz + 0.5),
                22,
                (0.35, 0.45, 0.35),
                0.02,
            );
            host::sound_at_pos(p, (fx, fy, fz), Sound::BlockChainPlace, 0.9, 0.55);
        }
        host::sound_at(p, Sound::BlockAnvilLand, 0.28, 0.45);
        let number = node
            .chars()
            .last()
            .and_then(|c| c.to_digit(10))
            .unwrap_or(1);
        match number {
            4 => host::say(p, lang, "backrooms.l37.valve4_opened", &[]),
            5 => host::say(p, lang, "backrooms.l37.valve5_opened", &[]),
            _ => {
                let gate = number.clamp(1, 3).to_string();
                host::say(p, lang, "backrooms.l37.gate_opened", &[("valve", &gate)]);
            }
        }
    }
    let entry = g.progress_mut(id);
    if entry.claim(level, node) {
        let _ = achievements::unlock(id, Achievement::Node(level, node));
        if level == Level::L37 && !entry.pool && entry.all_valves_claimed() {
            entry.pool = true;
            host::say(p, lang, "backrooms.pool.cosmetic_unlocked", &[]);
            let _ = achievements::unlock(id, Achievement::Pool);
            super::records::earned(g, p, id);
        }
        g.mark_players_dirty();
    }
}

/// A level's objective is done. Level 0's credit is recorded quietly at the dead man.
fn complete_objective(g: &mut Game, server: &Server, p: &Player, id: Id, level: Level) {
    let lang = lang_of(g, id);
    let resolve = match level {
        Level::L0 => {
            g.story(id).mark_level0_done();
            complete_story_objective(g, p, id, level);
            show_bar(g, server, id, level);
            return;
        }
        Level::L37 => "backrooms.story.l37_resolve",
        // Level 4 ends through its open exit, never by nodes (`complete_l4_escape`).
        Level::L4 => {
            show_bar(g, server, id, level);
            return;
        }
        // Level 188's objective is the story's end (at the circle, `city_end`).
        Level::L188 => {
            story_end(g, p, id);
            show_bar(g, server, id, level);
            return;
        }
    };
    host::say(p, lang, resolve, &[]);
    complete_story_objective(g, p, id, level);
    show_bar(g, server, id, level);
}

/// The story objective of a level: the saved flag, the hint, the reward place, the celebration
/// (none of the last two in Level 0).
fn complete_story_objective(g: &mut Game, p: &Player, id: Id, level: Level) {
    let lang = lang_of(g, id);
    let entry = g.progress_mut(id);
    if level == Level::L4 && entry.story_completed {
        return;
    }
    match level {
        Level::L0 => {
            entry.l0_done = true;
            let _ = achievements::unlock(id, Achievement::Level0Done);
            g.mark_players_dirty();
            return;
        }
        Level::L37 => {
            entry.l37_done = true;
            host::say(p, lang, "backrooms.objective.l37_hint", &[]);
            let _ = achievements::unlock(id, Achievement::Level37Done);
        }
        Level::L4 => {
            entry.story_completed = true;
            host::say(p, lang, "backrooms.story_complete", &[]);
            let _ = achievements::unlock(id, Achievement::StoryComplete);
        }
        // Its end is `story_end`'s, never this.
        Level::L188 => return,
    }
    g.mark_players_dirty();
    g.later(
        1,
        Job::Celebrate {
            id,
            toast: "backrooms.objective.toast",
            blind: false,
        },
    );
}

/// Level 4 escaped: every session member in Level 4 escapes together, once his party opened its
/// exit.
pub fn complete_l4_escape(g: &mut Game, server: &Server, id: Id) {
    for member in g.session_in_level(id, Level::L4) {
        let progress = g.progress(member);
        if progress.story_completed || !super::level4::exit_open(g, member) {
            continue;
        }
        let Some(p) = player(server, member) else {
            continue;
        };
        if let Some(o) = g.online.get_mut(&member) {
            o.l4_run = false;
        }
        // The mind stays on: he walks on into the city with it.
        complete_story_objective(g, &p, member, Level::L4);
        if g.story(member).first_epilogue() {
            g.later(20, Job::Epilogue { id: member });
        }
        show_bar(g, server, member, Level::L4);
        let lang = lang_of(g, member);
        show_title(
            g,
            &p,
            member,
            host::text(lang, "backrooms.l4.escape_complete_title", &[]),
            host::text(lang, "backrooms.l4.escape_complete_subtitle", &[]),
            (150, 1800, 600),
        );
    }
    // Nobody is moved. Each walks to the line on the skywalk (`city::walked_in`);
    // it holds them until every member who plays here reached it, then they walk on together.
}

/// How long the Last Bath's basin keeps a player in the dark before Level 4's lift (3 s).
pub const BASIN_DARK_TICKS: u64 = 60;

/// The way out of Level 37: with all five valves, a member who steps into the Last Bath's basin
/// reached Level 37's exit: he waits in it until every member who plays in Level 37 is
/// there; then each of them is in the dark for three seconds with a lift's hum, and
/// stands in Level 4's open lift.
pub fn try_final_transition(g: &mut Game, server: &Server, id: Id, x: f64, z: f64) {
    match basin_takes(g, id, x, z) {
        None => {}
        Some(Gate::Go(ids)) => {
            super::one_stop::effects(g, server, Stop::Level(Level::L37), &ids);
        }
        Some(Gate::Wait { new }) => {
            if new && let Some(p) = player(server, id) {
                super::one_stop::waiting_bar(g, &p, id);
            }
        }
    }
}

/// The basin's dark for a member it takes: the level's credit (a member who came after his party
/// pulled the valves was not here to get it, and the way on asks for it), the line, the dark and
/// the lift's hum.
pub(super) fn basin_dark(g: &mut Game, server: &Server, id: Id) {
    let Some(p) = player(server, id) else { return };
    let lang = lang_of(g, id);
    if !g.progress(id).l37_done {
        complete_story_objective(g, &p, id, Level::L37);
    }
    host::bar_text(&p, lang, "backrooms.l37.final_room", &[]);
    p.add_effect(StatusEffectInstance {
        effect_type: StatusEffectType::Blindness,
        // A few ticks past the move, so that the lift is seen only once he stands in it.
        duration: u32::try_from(BASIN_DARK_TICKS + 10).unwrap_or(u32::MAX),
        amplifier: 0,
        ambient: false,
        show_particles: false,
        show_icon: false,
    });
    host::sound(&p, Sound::BlockBeaconAmbient, 1.0, 0.5);
}

/// What the basin does with `id` at `(x, z)` now: nothing (`None`) out of the Last Bath's basin,
/// without all five valves, or already on his way; else his party's gate at Level 37's exit. When
/// it goes, each member's move into Level 4 is queued after the dark ([`BASIN_DARK_TICKS`]), and
/// his moves are not looked at until then.
fn basin_takes(g: &mut Game, id: Id, x: f64, z: f64) -> Option<Gate> {
    let all = i32::try_from(Level::L37.objective_target()).unwrap_or(i32::MAX);
    if !geom::is_l37_final_room(x, z) || g.valve_progress(id) < all {
        return None;
    }
    let tick = g.tick;
    if !g
        .online
        .get(&id)
        .is_some_and(|o| tick >= o.transition_ready_at && !o.teleport_pending)
    {
        return None;
    }
    Some(super::one_stop::reach(g, id, Stop::Level(Level::L37)))
}

/// A full food bar at the start of a stop, on every way in (the kit's `hunger::Fill`); a death
/// screen and spectating are no start. Level 0 has no hunger at all: its bar is filled here and the
/// events keep it full (`events::Exhaustion`, `events::FoodChange`).
pub fn feed_at_start(g: &mut Game, p: &Player, id: Id, stop: Stop) {
    if g.spectators.is_spectating(id) || g.is_fallen(id) {
        return;
    }
    // The kit's fill: once per stop, again after a death or a join; never on a teleport inside it.
    if !g.online.contains_key(&id) || !g.fill.entered(id, stop) {
        return;
    }
    p.set_food_level(crate::juice::FULL_FOOD);
    p.set_saturation(crate::juice::START_SATURATION);
}

/// A level teleport on the next tick, from the move handler.
#[cfg(test)]
pub fn queue_to_level(g: &mut Game, id: Id, level: Level) {
    queue_to_level_in(g, id, level, 1);
}

/// [`queue_to_level`] in `ticks`.
pub(super) fn queue_to_level_in(g: &mut Game, id: Id, level: Level, ticks: u64) {
    if let Some(o) = g.online.get_mut(&id) {
        o.teleport_pending = true;
    }
    g.later(ticks, Job::ToLevel { id, level });
}

/// The new part's one-time line: the dam's culvert is the way on once the party has 4 valves.
pub fn l37_hints(g: &mut Game, p: &Player, id: Id, x: f64, z: f64) {
    if let Some(key) = l37_hint_due(g, id, x, z) {
        host::bar_text(p, lang_of(g, id), key, &[]);
    }
}

/// The line of [`l37_hints`] that is due at `(x, z)` now, marked as shown.
fn l37_hint_due(g: &mut Game, id: Id, x: f64, z: f64) -> Option<&'static str> {
    use crate::story::HINT_CULVERT;
    (geom::is_l37_siphon_south(x, z)
        && g.valve_progress(id) >= 4
        && g.story(id).first_l37_hint(HINT_CULVERT))
    .then_some("backrooms.l37.culvert_hint")
}

// ------------------------------------------------------------------ Level 37 safety

/// `level37DrowningRescueLocation`: the party's checkpoint, as the map has them
/// (`geom::L37_CHECKPOINTS`): the Level 37 spawn before the first valve, then the
/// dry block in front of the last valve the party pulled, with the player's own rotation.
pub fn l37_rescue_spot(g: &Game, id: Id, yaw: f32, pitch: f32) -> Spot {
    let stop = Stop::Level(Level::L37);
    match g.checkpoint_index(id, stop) {
        0 => crate::kit::checkpoint_spot(stop, 0),
        index => Spot {
            yaw,
            pitch,
            ..crate::kit::checkpoint_spot(stop, index)
        },
    }
}

/// Where a move refused by a gate or by dangerous water goes: the rescue spot, always with the
/// player's own rotation, the Level 37 spawn included.
pub fn l37_recovery_spot(g: &Game, id: Id, yaw: f32, pitch: f32) -> Spot {
    Spot {
        yaw,
        pitch,
        ..l37_rescue_spot(g, id, yaw, pitch)
    }
}

/// Warns him of the dirty water, not again for a while.
pub fn warn_water(g: &mut Game, p: &Player, id: Id) {
    let tick = g.tick;
    let Some(o) = g.online.get_mut(&id) else {
        return;
    };
    if tick < o.water_warn_ready_at {
        return;
    }
    o.water_warn_ready_at = tick + WATER_WARN_TICKS;
    host::bar_text(p, o.lang, "backrooms.l37.dangerous_water", &[]);
    host::sound(p, Sound::BlockRespawnAnchorDeplete, 0.45, 0.65);
}

/// Tells him which valve a locked gate needs.
pub fn warn_gate(g: &Game, p: &Player, id: Id, required: i32) {
    let valve = required.clamp(1, 5).to_string();
    host::bar_text(
        p,
        lang_of(g, id),
        "backrooms.l37.gate_locked",
        &[("valve", &valve)],
    );
    host::sound(p, Sound::BlockIronDoorClose, 0.65, 0.7);
}

/// Both the move and damage handlers defer a water return, so the game can finish the interrupted
/// action before moving the player. The pending flag coalesces multiple events for the same player.
pub fn queue_water_recovery(g: &mut Game, id: Id, drowned: bool) {
    if !g.in_level(id, Level::L37)
        || g.is_fallen(id)
        || g.spectators.is_spectating(id)
        || !g.online.get(&id).is_some_and(|o| !o.teleport_pending)
    {
        return;
    }
    if g.later(1, Job::L37WaterRecovery { id, drowned })
        && let Some(o) = g.online.get_mut(&id)
    {
        o.teleport_pending = true;
    }
}

fn water_recovery(g: &mut Game, server: &Server, id: Id, drowned: bool) {
    let Some(o) = g.online.get_mut(&id) else {
        return;
    };
    if !std::mem::take(&mut o.teleport_pending) || o.area != Area::Level(Level::L37) {
        return;
    }
    if g.is_fallen(id) || g.spectators.is_spectating(id) {
        return;
    }
    let Some(p) = player(server, id) else {
        return;
    };
    if !super::worlds::current(g, id, &p.get_world().get_name()) {
        return;
    }
    let slot = crate::boats::slot_of(&g.parties.dock_order(id), id);
    let checkpoint = g.checkpoint_index(id, Stop::Level(Level::L37));
    let target = Spot {
        yaw: p.get_yaw(),
        pitch: p.get_pitch(),
        ..crate::boats::water_recovery(slot, checkpoint)
    };
    if !super::boats::prepare_water_recovery(g, &p, id, target) {
        queue_water_recovery(g, id, drowned);
        return;
    }
    let entity = p.as_entity();
    entity.set_remaining_air(entity.get_max_air());
    entity.set_fire_ticks(0);
    entity.set_fall_distance(0.0);
    p.set_velocity((0.0, 0.0, 0.0));
    if drowned && p.get_health() < 6.0 {
        p.set_health(p.get_max_health().min(6.0));
    }
    if teleport(g, &p, target) {
        fake_arrived(g, id, (target.x, target.y, target.z));
        super::boats::show_to_session(g, server, id);
        super::boats::mount(g, &p, id);
        if drowned {
            host::sound_at(&p, Sound::BlockBubbleColumnUpwardsInside, 0.9, 0.7);
            host::bar_text(&p, lang_of(g, id), "backrooms.l37.drown_rescue", &[]);
        }
    }
}

// ------------------------------------------------------------------ celebrations

/// How a celebration's toast reaches a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastWay {
    /// The advancement toast at the top right (`player.show-toast`, Java players).
    Toast,
    /// A title, for a client without the toast call.
    Title,
    /// The action bar, when one of our titles is still on screen.
    ActionBar,
}

/// The way for a player: Java players get the toast; the others a title, or the action bar
/// while one of our titles holds the title slot, so no title is lost.
#[must_use]
pub const fn toast_way(java: bool, title_busy: bool) -> ToastWay {
    if java {
        ToastWay::Toast
    } else if title_busy {
        ToastWay::ActionBar
    } else {
        ToastWay::Title
    }
}

/// The toast icon, a yellow terracotta block as in the original game.
const TOAST_ICON: &str = "minecraft:yellow_terracotta";
/// The toast's frame: a client plays a fanfare of its own with a challenge's toast
/// and none with a goal's, so the game's toast is a goal's.
pub const TOAST_FRAME: FrameType = FrameType::Goal;

/// The celebration toast: the advancement toast for Java players, with no advancement awarded or
/// saved; the title or action-bar stand-in for others. No sound comes with it.
pub fn toast(g: &mut Game, p: &Player, id: Id, key: &str) {
    let lang = lang_of(g, id);
    let busy = g
        .online
        .get(&id)
        .is_some_and(|o| g.tick < o.title_busy_until);
    let styled = || {
        host::text(lang, key, &[])
            .color_named(strawberry_plugin_api::common::NamedColor::Yellow)
            .bold(true)
    };
    match toast_way(edition::of(p) == Edition::Java, busy) {
        ToastWay::Toast => p.toast(TOAST_ICON, styled(), TOAST_FRAME),
        ToastWay::ActionBar => host::bar_text(p, lang, key, &[]),
        ToastWay::Title => {
            host::title(p, styled(), TextComponent::text(""), (250, 2000, 500));
            if let Some(o) = g.online.get_mut(&id) {
                o.title_busy_until = g.tick + TITLE_SLOT_TICKS;
            }
        }
    }
}

/// The players of `id`'s group who are where he is (his area), himself first: who sees and hears
/// what happens to him. Never anyone of another group.
pub fn group_here(g: &Game, server: &Server, id: Id) -> Vec<Player> {
    let area = g.area(id);
    g.chat_recipients(id)
        .into_iter()
        .filter(|m| *m == id || g.online.get(m).is_some_and(|o| o.area == area))
        .filter_map(|m| player(server, m))
        .collect()
}

/// The firework burst: firework particles at the player's feet, for his group only (a world's
/// particle would reach every group near him). Without a sound.
fn firework(g: &Game, server: &Server, p: &Player, id: Id) {
    let pos = p.get_position();
    for viewer in group_here(g, server, id) {
        viewer.spawn_particles(
            Particle::Firework,
            (pos.0, pos.1 + 1.0, pos.2),
            60,
            (0.6, 0.6, 0.6),
            0.12,
        );
    }
}

/// The unlock's or a level's celebration: the firework's sparks and the toast. It plays no sound
/// (no level-complete sound in any level).
fn celebrate(g: &mut Game, server: &Server, p: &Player, id: Id, toast_key: &str, blind: bool) {
    if blind {
        p.add_effect(StatusEffectInstance {
            effect_type: StatusEffectType::Blindness,
            duration: 20,
            amplifier: 0,
            ambient: false,
            show_particles: false,
            show_icon: false,
        });
    }
    firework(g, server, p, id);
    toast(g, p, id, toast_key);
}

// ------------------------------------------------------------------ parties

/// The party's question as a dialog, on a Java client.
fn choice_dialog(
    g: &Game,
    java: &JavaPlayer,
    id: Id,
    leader_choice: bool,
    leader: Id,
    request: u64,
    body: TextComponent,
) {
    use strawberry_plugin_api::java_dialog::{
        Action as DAction, ActionButton, CustomClickAction, Dialog, DialogBody, DialogType,
    };
    let lang = lang_of(g, id);
    let lines = crate::screens::choice_lines(leader_choice);
    let (yes_id, no_id) = if leader_choice {
        ("backrooms_demo:leader_invite", "backrooms_demo:leader_solo")
    } else {
        (
            "backrooms_demo:invite_accept",
            "backrooms_demo:invite_decline",
        )
    };
    let payload = super::events::choice_payload(leader, request);
    let button = |text: &str, tip: &str, click: &str| ActionButton {
        text: host::text(lang, text, &[]),
        tooltip: Some(host::text(lang, tip, &[])),
        width: None,
        action: DAction::CustomClick(CustomClickAction {
            id: click.to_owned(),
            payload: Some(payload.clone()),
        }),
    };
    java.show_dialog(Dialog {
        title: host::text(lang, lines.title, &[]),
        type_: DialogType::Confirmation,
        body: vec![DialogBody::PlainMessage(body)],
        inputs: Vec::new(),
        buttons: vec![
            button(lines.yes, lines.yes_tooltip, yes_id),
            button(lines.no, lines.no_tooltip, no_id),
        ],
        links: Vec::new(),
        after_action: None,
        can_close_with_escape: true,
        external_title: None,
    });
}

/// The party's question: a dialog on Java, a form on Bedrock.
fn show_choice(
    g: &mut Game,
    p: &Player,
    id: Id,
    leader_choice: bool,
    leader: Id,
    request: u64,
    partners: &str,
) {
    // The window of its own look, when `user_interface` shows it.
    if super::menu::open_choice_window(g, id, leader_choice, leader, request, partners) {
        return;
    }
    let lang = lang_of(g, id);
    let lines = crate::screens::choice_lines(leader_choice);
    let body = if leader_choice {
        host::text(lang, lines.body, &[("partners", partners)])
    } else {
        let name = g
            .online
            .get(&leader)
            .map_or_else(String::new, |o| o.name.clone());
        host::text(lang, lines.body, &[("leader", &name)])
    };
    if let Some(java) = edition::java(p) {
        choice_dialog(g, &java, id, leader_choice, leader, request, body);
        return;
    }
    let screen = Screen::Choice {
        leader_choice,
        leader,
        request,
    };
    super::menu::show_form(g, p, id, screen, body);
    host::sound(p, Sound::UiToastIn, 0.65, 1.15);
}

/// Carries out what the party state machine decided.
pub fn party_actions(g: &mut Game, server: &Server, actions: Vec<Action>) {
    for action in actions {
        match action {
            Action::LeaderPrompt {
                leader,
                request,
                partners,
            } => {
                let names: Vec<String> = partners
                    .iter()
                    .filter_map(|m| g.online.get(m).map(|o| o.name.clone()))
                    .collect();
                if let Some(p) = player(server, leader) {
                    show_choice(g, &p, leader, true, leader, request, &names.join(", "));
                }
            }
            Action::Invite {
                to,
                leader,
                request,
            } => {
                if let Some(p) = player(server, to) {
                    show_choice(g, &p, to, false, leader, request, "");
                }
            }
            Action::Status {
                to,
                accepted,
                invited,
            } => {
                let (a, i) = (accepted.to_string(), invited.to_string());
                for m in to {
                    if let Some(p) = player(server, m) {
                        host::say(
                            &p,
                            lang_of(g, m),
                            "backrooms.party.status",
                            &[("accepted", &a), ("invited", &i)],
                        );
                    }
                }
            }
            Action::Accepted(m) | Action::Declined(m) => {
                let key = if matches!(action, Action::Accepted(_)) {
                    "backrooms.party.accepted"
                } else {
                    "backrooms.party.declined"
                };
                if let Some(p) = player(server, m) {
                    host::say(&p, lang_of(g, m), key, &[]);
                }
            }
            Action::Start(members) => {
                for m in members {
                    start_from_office(g, server, m);
                }
            }
            Action::Enter(m) => start_from_office(g, server, m),
            Action::SeatExpired(m) => {
                g.seat_expired(m);
                super::drops::revoke_departed_owner(g, server, m);
            }
        }
    }
}

fn start_from_office(g: &mut Game, server: &Server, id: Id) {
    if g.online.contains_key(&id) {
        cleanup_runtime(g, server, id);
        g.stories.remove(&id);
        g.fresh_start(id);
        lands_anew(g, id);
    }
}

// ------------------------------------------------------------------ spectating

/// The living members of `id`'s party in `stop` (see [`Game::living_ids`]), without positions.
fn living_now(g: &Game, id: Id, stop: Stop) -> Vec<Living> {
    g.living_ids(id, stop)
        .into_iter()
        .map(|(m, online)| Living {
            id: m,
            online,
            pos: (0.0, 0.0, 0.0),
        })
        .collect()
}

/// A death in a stop of the path: no death screen and no way back to the office. He falls where he
/// died, a spectator with the death bar (`game::death`); his run waits for his choice. The death
/// itself is vanilla's (message, statistics); `keep_inventory` keeps his items.
pub fn died(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if let Some(o) = g.online.get_mut(&id) {
        if std::mem::replace(&mut o.dead, true) {
            return;
        }
        // His next arrival (a respawn at a checkpoint, a paid respawn) fills his food bar.
        g.fill.reset(id);
        // Until he is put on a member, his camera is his own: not a sneak to the next one.
        o.camera_at = None;
        g.later(DEATH_WATCH_TICKS, Job::DeathWatch { id });
    }
    let Some(stop) = g.area(id).stop() else {
        return;
    };
    if g.is_fallen(id) {
        return;
    }
    super::death::fall(g, server, p, id, stop);
}

/// A respawn: a fallen player gets his bar where he died, a spectator goes to his party on the
/// next tick; anyone else died with no run to fall in (outside every stop of the path, or on his
/// way to the lobby), and his death ends in the lobby: he is never reconciled into a
/// new run at Level 0, which only a join begins.
pub fn respawned(g: &mut Game, id: Id) {
    if let Some(o) = g.online.get_mut(&id) {
        o.dead = false;
    }
    let job = if g.fallen.get(&id).is_some_and(|f| !f.watching) {
        Job::Fallen { id }
    } else if g.spectators.is_spectating(id) {
        Job::Spectate { id }
    } else {
        Job::DiedOutside { id }
    };
    g.later(1, job);
    // A death may have thrown a worn piece down; it comes back on, never into a hand.
    g.later(1, Job::Suit { id });
}

/// Where a respawn lands (Paper `PlayerRespawnEvent#setRespawnLocation`): a fallen player where he
/// died, a spectator beside the member he watches, anyone else (a death with no run to fall in)
/// in the office's room, a safe place for the tick or two before [`Job::DiedOutside`]
/// sends him to the lobby. Never Level 0's start: that is where a join begins a run, and a death
/// does not.
#[must_use]
pub fn respawn_spot(g: &Game, id: Id) -> Spot {
    if let Some(f) = g.fallen.get(&id).filter(|f| !f.watching) {
        return f.spot;
    }
    if let Some(o) = g
        .spectators
        .get(id)
        .and_then(|watch| watch.target)
        .and_then(|target| g.online.get(&target))
    {
        return Spot::at(o.pos.0, o.pos.1, o.pos.2);
    }
    geom::office_spawn()
}

/// The last checkpoint of `id`'s party in `stop`, from the map's tables
/// (`kit::checkpoint_spot`): where a paid respawn with nobody beside him, a dead member back by
/// `/continue` and a fall out of the level put him.
#[must_use]
pub fn checkpoint(g: &Game, id: Id, stop: Stop) -> Spot {
    crate::kit::checkpoint_spot(stop, g.checkpoint_index(id, stop))
}

/// He reached checkpoint `index` of `stop` on foot: the furthest of his run there.
pub fn reach_checkpoint(g: &mut Game, id: Id, stop: Stop, index: usize) {
    g.story(id).reach_checkpoint(stop, index);
}

/// A respawned player has a new entity id: the game's table follows it and what changed in his
/// visibility is sent.
pub(super) fn refresh_entity(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let entity = i32::try_from(p.as_entity().get_id()).unwrap_or(-1);
    let Some(o) = g.online.get_mut(&id) else {
        return;
    };
    if o.entity_id == entity {
        return;
    }
    let old = std::mem::replace(&mut o.entity_id, entity);
    g.by_entity.remove(&old);
    g.by_entity.insert(entity, id);
    // Nothing is forgotten: he stayed online, and the engine keeps every hide by UUID across a
    // respawn, his own and the others' of him; the sync sends what changed.
    sync_visibility(g, server, id);
}

fn to_survival(p: &Player) {
    p.set_gamemode(GameMode::Survival);
    p.reset_camera();
}

/// Puts a spectator on his party now; while every living member is away, he waits at the stop's
/// start.
fn watch_now(g: &mut Game, server: &Server, id: Id) {
    let Some(p) = player(server, id) else { return };
    refresh_entity(g, server, &p, id);
    let Some(watch) = g.spectators.get(id) else {
        return;
    };
    let living = living_now(g, id, watch.stop);
    let effect = g.spectators.review(id, &living).or_else(|| {
        g.spectators
            .get(id)
            .and_then(|w| w.target)
            .map(|target| Effect::Watch {
                spectator: id,
                target,
            })
    });
    if let Some(effect) = effect {
        apply_spectating(g, server, effect);
    } else {
        p.set_gamemode(GameMode::Spectator);
        let spot = crate::kit::stop_start(watch.stop);
        teleport(g, &p, spot);
        g.set_area(id, stop_area(watch.stop));
        fake_arrived(g, id, (spot.x, spot.y, spot.z));
    }
}

pub(super) const fn stop_area(stop: Stop) -> Area {
    match stop {
        Stop::Level(level) => Area::Level(level),
        Stop::Section(section) => Area::Section(section),
    }
}

/// Whether the player may be put into `stop` now: a level he may enter, or a section whose next
/// level he may enter (the Echo Maze leads to Level 37, so it needs Level 0 done).
pub(super) fn may_enter(g: &Game, id: Id, stop: Stop) -> bool {
    let level = match stop {
        Stop::Level(level) => level,
        Stop::Section(geom::Section::EchoMaze) => Level::L37,
    };
    g.can_access(id, level) && !g.unavailable(level) && g.progress(id).unlocked
}

/// Carries out one decision of the spectating rules.
pub fn apply_spectating(g: &mut Game, server: &Server, effect: Effect) {
    match effect {
        Effect::Watch { spectator, target } => {
            let (Some(p), Some(t)) = (player(server, spectator), player(server, target)) else {
                return;
            };
            if p.get_gamemode() != GameMode::Spectator {
                p.set_gamemode(GameMode::Spectator);
            }
            let pos = t.get_position();
            p.teleport(pos, Some(t.get_yaw()), Some(t.get_pitch()), t.get_world());
            p.set_camera(Some(t.as_entity()));
            let tick = g.tick;
            if let Some(o) = g.online.get_mut(&spectator) {
                o.camera_at = Some(tick);
            }
            g.set_area(spectator, Area::at(pos.0, pos.1, pos.2));
            fake_arrived(g, spectator, pos);
        }
        Effect::Release(id) => {
            // A fallen member watched his group and nobody of it is left alive there: back where
            // he died, with the bar.
            if super::death::released(g, server, id) {
                return;
            }
            let Some(p) = player(server, id) else {
                // He is away: he is in the office already; his run ends.
                leave_backrooms(g, server, None, id, true);
                return;
            };
            to_survival(&p);
            host::say(&p, lang_of(g, id), "backrooms.spectate.released", &[]);
            exit(g, server, &p, id);
        }
        Effect::Advance {
            spectator,
            stop,
            away,
        } => advance(g, server, spectator, stop, away),
        Effect::Follow {
            spectator,
            from,
            to,
            away,
        } => follow(g, server, spectator, from, to, away),
    }
}

/// The party left `from` forward and a dead watcher goes with it to `to`: the credit of `from` (so
/// the stops after it are open to him once he respawns), his death's stop and spot are `to` and his
/// party's checkpoint there now (a respawn with nobody alive puts him there), and he
/// watches his party there once one of them is in it. He stays dead: only a paid respawn brings him
/// back.
fn follow(g: &mut Game, server: &Server, id: Id, from: Stop, to: Stop, away: bool) {
    let p = player(server, id).filter(|_| !away);
    if let Some(level) = from.level() {
        match &p {
            Some(p) => complete_story_objective(g, p, id, level),
            None => credit_away(g, id, level),
        }
    }
    let spot = checkpoint(g, id, to);
    if let Some(f) = g.fallen.get_mut(&id) {
        f.stop = to;
        f.spot = spot;
    }
    if let Some(p) = p {
        let price = crate::death::PRICE_BERRY_POINTS.to_string();
        host::say(
            &p,
            lang_of(g, id),
            "backrooms.death.follow",
            &[("price", &price)],
        );
    }
}

/// Whether a living member of `id`'s party is on his way between stops (his teleport queued): a
/// spectator whose stop is empty waits for him instead of being released.
fn party_on_the_way(g: &Game, id: Id) -> bool {
    g.parties.session_members(id).into_iter().any(|m| {
        m != id
            && !g.fallen.contains_key(&m)
            && !g.spectators.is_spectating(m)
            && g.online.get(&m).is_some_and(|o| o.teleport_pending)
    })
}

/// The party left `stop` forward: the spectator counts as having finished it with them (the flag,
/// the achievement, the celebration) and goes on in survival at the next stop. Only one who waits
/// alive (back after a drop) comes here, or a dead one at the story's end, whose door leads out to
/// the office (his run is over); a dead one in the path follows instead (`follow`).
fn advance(g: &mut Game, server: &Server, id: Id, stop: Stop, away: bool) {
    debug_assert!(
        !g.fallen.contains_key(&id) || stop.next() == Next::Office,
        "a dead watcher follows; he is never revived here"
    );
    // The story's end takes a dead watcher out with the party: the run is over, nothing is left to
    // play, so it is no life; he leaves clean, as a respawn does.
    let was_dead = g.fallen.remove(&id).is_some();
    let p = player(server, id).filter(|_| !away);
    if was_dead && let Some(p) = &p {
        super::death::clear_bad(p);
    }
    if let Some(level) = stop.level() {
        match &p {
            Some(p) => complete_story_objective(g, p, id, level),
            None => credit_away(g, id, level),
        }
    }
    let Some(p) = p else { return };
    to_survival(&p);
    host::say(&p, lang_of(g, id), "backrooms.spectate.credit", &[]);
    match stop.next() {
        Next::Stop(Stop::Level(level)) => {
            teleport_to_level(g, &p, id, level);
        }
        Next::Stop(Stop::Section(section)) => teleport_to_section(g, &p, id, section),
        // The party fell out of the city; he finished with it and goes to the lobby.
        Next::Office => super::city_end::finished_watching(g, server, &p, id),
    }
}

/// The saved part of a level's completion, for a member who is away.
fn credit_away(g: &mut Game, id: Id, level: Level) {
    let entry = g.progress_mut(id);
    let achievement = match level {
        Level::L0 => {
            entry.l0_done = true;
            Achievement::Level0Done
        }
        Level::L37 => {
            entry.l37_done = true;
            Achievement::Level37Done
        }
        Level::L4 => {
            entry.story_completed = true;
            Achievement::StoryComplete
        }
        Level::L188 => {
            if !entry.story_completed {
                return;
            }
            entry.finished = true;
            Achievement::Finished
        }
    };
    let _ = achievements::unlock(id, achievement);
    g.mark_players_dirty();
}

/// The living members of `id`'s party left `stop` forward together: its spectators there go on
/// with them, on the next tick.
pub fn party_leaves_forward(g: &mut Game, id: Id, stop: Stop) {
    let members = g.parties.session_members(id);
    for effect in g.spectators.party_left_forward(&members, stop) {
        g.later(1, Job::Spectator(effect));
    }
}

/// Every tick, for each spectator: nobody left alive releases him, a target who is gone gives
/// way to the next, and his camera stays on his party (sneaking: the next member).
pub fn spectators_tick(g: &mut Game, server: &Server) {
    for id in g.spectators.all() {
        let Some(watch) = g.spectators.get(id) else {
            continue;
        };
        let living = living_now(g, id, watch.stop);
        if living.is_empty() && party_on_the_way(g, id) {
            continue;
        }
        if let Some(effect) = g.spectators.review(id, &living) {
            apply_spectating(g, server, effect);
            continue;
        }
        if watch.away {
            continue;
        }
        if g.spectators.get(id).and_then(|w| w.target).is_none() {
            continue;
        }
        let Some(o) = g.online.get(&id) else { continue };
        if !o.camera_due(g.tick) {
            continue;
        }
        let own = o.entity_id;
        let Some(p) = player(server, id) else {
            continue;
        };
        let camera = i32::try_from(p.get_camera_entity_id()).unwrap_or(-1);
        let seen = if camera == own {
            Seen::Own
        } else {
            g.by_entity
                .get(&camera)
                .map_or(Seen::Other, |m| Seen::Member(*m))
        };
        if let Some(effect) = g.spectators.camera(id, seen, &living) {
            apply_spectating(g, server, effect);
        } else if g.tick.is_multiple_of(SPECTATE_BAR_TICKS) {
            watching_bar(g, &p, id);
        }
    }
}

/// `/backrooms next`: a spectator goes on to the next living member of his party.
pub fn spectate_next(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let lang = lang_of(g, id);
    let Some(watch) = g.spectators.get(id) else {
        host::say(p, lang, "backrooms.spectate.not_watching", &[]);
        return;
    };
    let living = living_now(g, id, watch.stop);
    let Some(effect) = g.spectators.next(id, &living) else {
        host::say(p, lang, "backrooms.spectate.nobody_else", &[]);
        return;
    };
    apply_spectating(g, server, effect);
    watching_bar(g, p, id);
}

/// The action bar a spectator reads: who he watches, and how he gets out. A client that cannot
/// follow a camera switches by command, not by sneaking.
fn watching_bar(g: &Game, p: &Player, id: Id) {
    let Some(target) = g.spectators.get(id).and_then(|w| w.target) else {
        return;
    };
    let name = g
        .online
        .get(&target)
        .map(|o| o.name.clone())
        .unwrap_or_default();
    let key = if g.edition(id) == Edition::Java {
        "backrooms.spectate.watching"
    } else {
        "backrooms.spectate.watching_by_command"
    };
    host::bar_text(p, lang_of(g, id), key, &[("player", &name)]);
}

/// A spectator who quits: survival in the office while his handle still answers, so the game
/// mode saved with him is a normal one; his state waits for a rejoin within his seat.
pub fn spectator_quit(g: &mut Game, p: &Player, id: Id) {
    if !g.spectators.is_spectating(id) {
        return;
    }
    to_survival(p);
    teleport(g, p, geom::office_spawn());
    g.spectators.quit(id);
}

// ------------------------------------------------------------------ jobs

/// The stop of the first alive member of `id`'s session (ticket order): online, not dead and not
/// spectating. A dead or spectating member's area is no party stop.
pub(super) fn alive_stop(g: &Game, id: Id) -> Option<Stop> {
    let stop = g
        .parties
        .ticket_order(id)
        .into_iter()
        .filter(|m| *m != id && !g.fallen.contains_key(m) && !g.spectators.is_spectating(*m))
        .find_map(|m| g.online.get(&m).and_then(|o| o.area.stop()))?;
    // Once a member passed the line on the skywalk, the party's stop is the city.
    let story = g.progress(id).story_completed;
    Some(g.city.onward(g.parties.session_of(id), id, stop, story))
}

pub fn run_job(g: &mut Game, server: &Server, job: Job) {
    match job {
        Job::Arrival { id, level, ambient } => {
            let Some(p) = player(server, id) else { return };
            if !g.in_level(id, level) {
                return;
            }
            // His seat for `/continue` is kept at each stop (a crash costs at most it).
            g.keep_run(id);
            super::records::reached(g, server, id, level);
            feed_at_start(g, &p, id, Stop::Level(level));
            if ambient {
                let sound = super::atmosphere::sound_of(crate::atmosphere::arrival(level));
                host::sound_at(&p, sound, 1.0, 0.7);
                let _ = achievements::unlock(id, Achievement::Entered);
            }
            if level == Level::L4 {
                g.later(FLICKER_DELAY_TICKS, Job::Flicker { id });
            }
            sync_visibility(g, server, id);
            // The WIT has no client-options event (Paper's `PlayerClientOptionsChangeEvent`):
            // a render distance changed since the join is read again on each arrival.
            fake_client(g, server, &p, id);
            fake_arrived(g, id, p.get_position());
            narrate_entry(g, &p, id, level);
            show_bar(g, server, id, level);
            if level == Level::L0 {
                // A red player's sight, the dead man.
                super::level0::arrived(g, server, &p, id);
                super::stalker::arrived(g, id);
            } else {
                super::stalker::forget(g, server, id);
                // The compass belongs to Level 0; so does the Old Key.
                super::level0::take_compass(g, Some(&p), id);
                super::level0::take_key(g, Some(&p), id);
            }
            if level == Level::L37 {
                super::boats::ensure(g, server, &p, id, true);
            } else {
                super::boats::cleanup(g, Some(&p), id);
            }
            if level == Level::L4
                && !g.progress(id).story_completed
                && let Some(o) = g.online.get_mut(&id)
            {
                o.l4_run = true;
            }
            if level == Level::L188 {
                // The night, and the party's stop.
                super::city::arrived(g, &p, id);
            }
            // The survey's kit goes with him, and what the level says of it.
            super::survey::arrived(g, &p, id, level);
            // Hunger with its sanity look in Level 4 and the mind in the city
            // (`game::survival`).
            if crate::juice::food_policy().hidden_in(Some(Stop::Level(level))) {
                super::survival::sanity_on(g, &p, id);
            } else {
                super::survival::sanity_off(g, Some(&p), id);
            }
        }
        Job::Noclip { id } => {
            if let Some(p) = player(server, id) {
                noclip(g, server, &p, id);
            }
        }
        Job::ToLevel { id, level } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.teleport_pending = false;
            }
            if let Some(p) = player(server, id) {
                teleport_to_level(g, &p, id, level);
            }
        }
        Job::Exit { id } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.teleport_pending = false;
            }
            if let Some(p) = player(server, id) {
                exit(g, server, &p, id);
            }
        }
        Job::Suit { id } => {
            // Only while he is the game's: in one server the lobby's world takes the suit off.
            if g.online.contains_key(&id)
                && let Some(p) = player(server, id)
            {
                super::suit::keep(&p, lang_of(g, id));
            }
        }
        Job::Celebrate { id, toast, blind } => {
            if let Some(p) = player(server, id) {
                celebrate(g, server, &p, id, toast, blind);
            }
        }
        Job::Epilogue { id } => {
            if let Some(p) = player(server, id) {
                host::say(&p, lang_of(g, id), "backrooms.micro_story.epilogue", &[]);
                host::sound_at(&p, Sound::AmbientCave, 0.7, 0.5);
            }
        }
        Job::WindChargeRetry { id } => {
            let progress = g.progress(id);
            if g.in_level(id, Level::L0)
                && g.story(id).objective_complete(Level::L0, &progress)
                && let Some(p) = player(server, id)
                && !host::holds_tagged(&p, TAG_WIND_CHARGE)
            {
                give_gate_charge(g, &p, id);
            }
        }
        Job::Teleport {
            id,
            spot,
            stop,
            then,
        } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.teleport_pending = false;
            }
            let Some(p) = player(server, id) else { return };
            if stop {
                p.set_velocity((0.0, 0.0, 0.0));
                p.as_entity().set_fall_distance(0.0);
            }
            teleport(g, &p, spot);
            g.set_area(id, Area::at(spot.x, spot.y, spot.z));
            fake_arrived(g, id, (spot.x, spot.y, spot.z));
            if let Some(next) = then {
                run_job(g, server, *next);
            }
        }
        Job::L37WaterRecovery { id, drowned } => water_recovery(g, server, id, drowned),
        Job::Sync { id } => {
            sync_visibility(g, server, id);
        }
        Job::DeadMan { id } => super::level0::dead_man_job(g, server, id),
        Job::Spectate { id } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.teleport_pending = false;
            }
            watch_now(g, server, id);
        }
        Job::Spectator(effect) => apply_spectating(g, server, effect),
        Job::FakeRing { id, old, new } => {
            if g.fake_here(id) {
                g.fake.resend(id, |p| new.newly(old, p));
            }
        }
        Job::FakeResend { id, pos } => {
            if g.fake_here(id) {
                g.fake.resend(id, |p| p == pos);
            }
        }
        Job::FakeChange { view, changes } => g.fake_change(view, &changes),
        Job::BoatRemount { id } => super::boats::remount(g, server, id),
        Job::DeathWatch { id } => {
            if g.online.get(&id).is_some_and(|o| o.dead) {
                if player(server, id).is_some_and(|p| p.get_health() > 0.0) {
                    respawned(g, id);
                } else {
                    g.later(DEATH_WATCH_TICKS, Job::DeathWatch { id });
                }
            }
        }
        Job::Flicker { id } => {
            if g.in_level(id, Level::L4) {
                super::atmosphere::level4_flicker(g, id);
            }
        }
        Job::LandingBar { id } => {
            if g.in_level(id, Level::L0) {
                show_bar(g, server, id, Level::L0);
            }
        }
        Job::ToSection { id, section } => {
            if let Some(o) = g.online.get_mut(&id) {
                o.teleport_pending = false;
            }
            if let Some(p) = player(server, id) {
                teleport_to_section(g, &p, id, section);
            }
        }
        Job::SectionArrival { id, section } => {
            super::records::played(g, server, id);
            section_arrival(g, server, id, section);
        }
        Job::Fallen { id } => super::death::arrived(g, server, id),
        Job::DiedOutside { id } => super::death::outside(g, server, id),
        Job::Ui(event) => super::death::ui_event(g, server, event),
        Job::BarRefresh { id, force } => super::death::refresh(g, server, id, force),
        Job::GroupWorldCheck { name } => super::worlds::check(g, server, &name),
        Job::GroupWorldTickets { name } => super::worlds::drop_tickets(server, &name),
        Job::Vulnerable { id, token } => super::death::vulnerable(g, server, id, token),
    }
}

/// A /continue arrival takes up a saved seat when there is no running party to return to.
pub(super) fn takes_up_kept_run(g: &Game, id: Id, returning: bool) -> bool {
    returning && !g.dropped.contains_key(&id) && g.has_seat(id)
}

/// Start a new run with the launch group, or go back to a run on a /continue arrival.
pub fn joined_with(
    g: &mut Game,
    p: &Player,
    group: Option<crate::settings::Group>,
    returning: bool,
) -> Id {
    let id = host::id_of(p.get_id());
    let name = p.get_name();
    let lang = Lang::of_locale(&p.get_locale());
    let entity_id = i32::try_from(p.as_entity().get_id()).unwrap_or(-1);
    g.by_entity.insert(entity_id, id);
    super::stalker::clear_boost(p);
    super::level0::joined(p);
    super::survival::joined(p);
    super::city::joined(p);
    // The hazmat suit, on for as long as he plays, and only worn.
    super::suit::keep(p, lang);
    // What he had hidden is forgotten (his client is new): this join hides again what must be;
    // the others' hides of him are kept, and the sync shows or keeps them by the rule.
    forget_hidden(&mut g.hidden, id);
    let mut online = Online::new(name.clone(), lang, entity_id, Area::Elsewhere);
    online.edition = edition::of(p);
    // A join: his next arrival fills his food bar.
    g.fill.reset(id);
    g.online.insert(id, online);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // The players file only, and `last_seen` at most once a minute.
    g.seen(id, &name, now);
    // Back after a drop from his party's game, which still runs, only by the lobby's
    // /continue. A platform launch or standalone join starts a new game.
    if !returning {
        g.continuing.remove(&id);
    }
    if super::runs::joined_back(g, p, id, returning && group.is_none()) {
        super::records::joined_back(g, p, id);
        queue_join(g, id, JoinEntry::Back, Vec::new());
        return id;
    }
    // A fresh join enters the launch group or starts alone. A saved seat waits for /continue.
    let expected = group
        .as_ref()
        .map_or_else(Vec::new, |group| group.members.clone());
    begin_run(g, id, group);
    // A new run begins with the landing; a run taken up by `/continue` does not.
    // And without the things of the last one (Level 4's keepsakes, the juice); a run
    // taken up by `/continue` keeps them.
    if g.continuing.contains(&id) {
        queue_join(g, id, JoinEntry::Continue, expected);
    } else {
        lands_anew_with(g, id, expected);
    }
    // His new game, his levels and his tag on Play Strawberry.
    super::records::joined(g, p, id);
    id
}

/// A new run's state for `id`: out of every session and with nothing of the last run (his kept seat
/// waits for `/continue`), then in the session of the lobby group, if there is one (the
/// old party's session is never the one he lands in).
pub(super) fn begin_run(g: &mut Game, id: Id, group: Option<crate::settings::Group>) {
    g.parties.leave_session(id);
    g.away_area.remove(&id);
    g.stories.remove(&id);
    g.spectators.forget(id);
    g.fallen.remove(&id);
    g.died_alone.remove(&id);
    g.fresh_start(id);
    if let Some(group) = group {
        let tick = g.tick;
        g.parties.start_group(id, group.id, &group.members, tick);
    }
}

/// Fresh arrivals stay outside the game's stops until Level 0 placement is confirmed.
pub(super) fn lands_anew(g: &mut Game, id: Id) {
    lands_anew_with(g, id, Vec::new());
}

pub(super) fn lands_anew_with(g: &mut Game, id: Id, expected: Vec<Id>) {
    g.set_area(id, Area::Elsewhere);
    queue_join(g, id, JoinEntry::Fresh, expected);
    if let Some(o) = g.online.get_mut(&id) {
        o.entering = Some(Entering::Landing);
    }
}

fn queue_join(g: &mut Game, id: Id, entry: JoinEntry, expected: Vec<Id>) {
    if let Some(o) = g.online.get_mut(&id) {
        o.teleport_pending = true;
        let wait = if expected.len() > 1 {
            crate::party::GROUP_WINDOW_TICKS
        } else {
            JOIN_PLACEMENT_TICKS
        };
        g.pending_joins.insert(
            id,
            PendingJoin {
                entry,
                until: g.tick + wait,
                expected,
            },
        );
    }
}

/// The spawn hook puts a fresh join here before the first chunks. Reloads and in-world starts
/// also use this check. A falling player may already be on the carpet when the tick finds him.
pub(super) fn fresh_landing_confirmed(main: &str, world: &str, pos: (f64, f64, f64)) -> bool {
    let spot = crate::start::landing_spot();
    main == world
        && (pos.0 - spot.x).abs() <= 0.5
        && (pos.2 - spot.z).abs() <= 0.5
        && (spot.y - crate::start::LANDING_DROP..=spot.y + 0.5).contains(&pos.1)
}

pub(super) fn waiting_for_fresh_party(
    g: &Game,
    id: Id,
    expected: &[Id],
    ready: &HashSet<Id>,
) -> bool {
    expected.iter().any(|m| {
        *m != id
            && (!g.parties.same_session(id, *m)
                || (!ready.contains(m) && g.online.get(m).is_none_or(|o| o.teleport_pending)))
    })
}

pub(super) fn settle_joins(g: &mut Game, server: &Server) {
    if g.pending_joins.is_empty() {
        return;
    }
    let tick = g.tick;
    let ids: Vec<_> = g.pending_joins.keys().copied().collect();
    let mut placed = Vec::new();
    for id in ids {
        let Some(p) = player(server, id) else {
            if tick == g.pending_joins[&id].until {
                host::log_error(
                    "Backrooms Demo: a joining player is still unavailable to the game",
                );
            }
            continue;
        };
        let Some(join) = g.pending_joins.remove(&id) else {
            continue;
        };
        if join.entry == JoinEntry::Back {
            finish_join(g, server, &p, id);
            super::runs::back(g, server, id);
            continue;
        }
        if g.unavailable(Level::L0) {
            g.continuing.remove(&id);
            refuse_landing(g, &p, id);
            continue;
        }
        if !fresh_landing_confirmed(&g.worlds.main, &p.get_world().get_name(), p.get_position()) {
            if tick <= join.until {
                teleport(g, &p, crate::start::landing_spot());
                g.pending_joins.insert(id, join);
            } else {
                host::log_error(
                    "Backrooms Demo: a joining player could not be placed in the first room",
                );
                g.continuing.remove(&id);
                refuse_landing(g, &p, id);
            }
            continue;
        }
        placed.push((id, p, join));
    }
    let ready: HashSet<_> = placed.iter().map(|(id, _, _)| *id).collect();
    for (id, p, join) in placed {
        if tick < join.until && waiting_for_fresh_party(g, id, &join.expected, &ready) {
            g.pending_joins.insert(id, join);
            continue;
        }
        if join.entry == JoinEntry::Fresh {
            super::runs::join_hint(g, &p, id);
            finish_fresh_join(g, server, &p, id);
            continue;
        }
        if !g.continuing.contains(&id) {
            continue; // Another member already resumed this group.
        }
        if tick < join.until
            && g.parties
                .session_members(id)
                .iter()
                .any(|m| g.pending_joins.contains_key(m))
        {
            g.pending_joins.insert(id, join);
            continue;
        }
        finish_join(g, server, &p, id);
        g.set_area(id, Area::Level(Level::L0));
        if !super::runs::continue_arrived(g, server, &p, id) {
            finish_fresh_join(g, server, &p, id);
        }
    }
}

fn finish_fresh_join(g: &mut Game, server: &Server, p: &Player, id: Id) {
    finish_join(g, server, p, id);
    g.set_area(id, Area::Level(Level::L0));
    host::remove_tagged(p, TAG_FLAVOR);
    if !matches!(p.get_gamemode(), GameMode::Survival | GameMode::Adventure) {
        to_survival(p);
    }
    unlock(g, p, id);
    g.parties.ensure_solo(id);
    if let Some(o) = g.online.get_mut(&id) {
        o.entering = None;
    }
    super::level0::landing(g, id);
    g.later(
        1,
        Job::Arrival {
            id,
            level: Level::L0,
            ambient: true,
        },
    );
}

pub(super) fn finish_join(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if let Some(o) = g.online.get_mut(&id) {
        o.teleport_pending = false;
        o.pos = p.get_position();
    }
    if !g.is_fallen(id)
        && crate::spectate::stray(
            p.get_gamemode() == GameMode::Spectator,
            p.has_permission(super::commands::ADMIN_NODE),
            g.spectators.is_spectating(id),
        )
    {
        to_survival(p);
    }
    refresh_entity(g, server, p, id);
    fake_client(g, server, p, id);
    sync_visibility(g, server, id);
}

fn refuse_landing(g: &Game, p: &Player, id: Id) {
    crate::edition::kick(p, g.lang(id), "backrooms.reset.unavailable");
}

/// The player's run-time state, created if a join was missed. None (one server): he stands in the
/// lobby's world and is not the game's.
pub fn ensure_online(g: &mut Game, p: &Player) -> Option<Id> {
    let id = host::id_of(p.get_id());
    if !g.online.contains_key(&id) {
        if super::one_server::one_server()
            && !super::one_server::is_game_world(g, &p.get_world().get_name())
        {
            return None;
        }
        if g.lobby.is_some() {
            return None; // The sub-server arrival event admits this connection.
        }
        joined_with(g, p, None, false);
    }
    Some(id)
}

/// A player left: his prompts and run-time state go; his seat in the session and his story stay for
/// [`crate::party::SEAT_TICKS`], so his valves still count for the party.
pub fn left(g: &mut Game, server: &Server, id: Id) {
    let available: Vec<Id> = g
        .online
        .iter()
        .filter(|(k, o)| **k != id && o.area == Area::Office)
        .map(|(k, _)| *k)
        .collect();
    let tick = g.tick;
    let actions = g.parties.on_quit(id, tick, &|m| available.contains(&m));
    let held = player(server, id);
    super::level0::left(g, held.as_ref(), id);
    cleanup_runtime(g, server, id);
    hide_bar(g, id);
    g.fake.quit(id);
    g.playing.forget(id);
    super::drops::forget_viewer(g, id);
    super::boats::forget_viewer(g, id);
    super::stalker::forget_viewer(g, id);
    g.pack_answers.forget(id);
    if g.parties.is_away(id) {
        let area = g.area(id);
        g.away_area.insert(id, area);
    } else {
        g.stories.remove(&id);
        g.spectators.forget(id);
    }
    g.fill.reset(id);
    g.sanity.quit(id);
    super::city::quit(g, id);
    if let Some(o) = g.online.remove(&id) {
        g.by_entity.remove(&o.entity_id);
    }
    // His own hides go with his client; the others' hides of him stay while they are online (the
    // engine keeps them), so his rejoin's sync shows him again or keeps him hidden.
    forget_hidden(&mut g.hidden, id);
    super::death::others_changed(g, id);
    party_actions(g, server, actions);
    g.runs.retain_live(&|s| g.parties.has_session(s));
    g.quit_continue(id);
    // A drop record lasts while its session does.
    let parties = &g.parties;
    g.dropped.retain(|_, s| parties.has_session(*s));
    // One server: the last player out, so the next launch's arrival is warmed again.
    super::one_server::warm(g, server);
}

// ------------------------------------------------------------------ fake blocks

/// The player landed at `pos` after a teleport, a join or a respawn: his client may have
/// dropped or kept any chunk, so his party's fake blocks around him, and whatever he may still
/// show fake there, are sent again.
pub fn fake_arrived(g: &mut Game, id: Id, pos: (f64, f64, f64)) {
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = pos;
    }
    let view = g.fake_view(id);
    if let Some(v) = view
        && v.1 == Stop::Level(Level::L37)
    {
        // The party's grates and pulled valves, from its valve count now: right after the
        // first member's arrival, a rejoin, or a member who left the party with the valves.
        let changes: Vec<_> = crate::grates::view(g.valve_progress(id))
            .into_iter()
            .map(|(pos, shown)| (pos, shown.map(|b| g.states[usize::from(b)])))
            .collect();
        g.fake_change(v, &changes);
    }
    if let Some(v) = view
        && v.1 == Stop::Level(Level::L4)
    {
        // The party's lit sign, its open door, its blinds. The signs
        // are dark until the panel powers them.
        if g.survey.office_powered(v.0) {
            let _ = super::level4::begin(g, v.0);
        }
        let changes = super::level4::view(g, v.0);
        g.fake_change(v, &changes);
    }
    if let Some(v) = view
        && v.1 == Stop::Level(Level::L0)
    {
        // The dead man's door, closed for the party until its lock opened.
        let changes = super::level0::door_view(g, id);
        g.fake_change(v, &changes);
    }
    if let Some((at, held)) = g.held(id)
        && g.fake_here(id)
    {
        g.fake.attach(id, view);
        g.fake.attach_overlay(id, None);
        g.fake.teleported(id, at);
        // The chunks of a far teleport reach the client only after this tick and would show the
        // world over the fake blocks: send them again once they came, as after a crossing.
        if view.is_some_and(|v| g.fake.has_blocks(&v)) {
            for delay in [10, 40] {
                g.later(
                    delay,
                    Job::FakeRing {
                        id,
                        old: Held::NONE,
                        new: held,
                    },
                );
            }
        }
    }
}

/// What the joining player's client holds and how it is told: the smaller of his and the
/// server's view distance; a client without the list call gets one block per call.
fn fake_client(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let server_distance = server.get_view_distance();
    let java = edition::java(p);
    let client = java.as_ref().map(|j| j.get_settings().view_distance);
    let distance = held_distance(client, server_distance);
    let before = g.online.get(&id).map(|o| o.view_distance);
    if let Some(o) = g.online.get_mut(&id) {
        o.view_distance = distance;
    }
    if java.is_none()
        && let Some((at, _)) = g.held(id)
    {
        g.fake.joined(id, at, distance, Transport::OneByOne);
    }
    if before == Some(distance) {
        return;
    }
    strawberry_plugin_api::logging::log(
        strawberry_plugin_api::logging::LogLevel::Info,
        &format!(
            "Backrooms Demo: {} holds chunks at view distance {distance} (client {client:?}, server {server_distance})",
            p.get_name()
        ),
    );
}

/// One tick of the fake-block layer: what [`Game::fake_plan`] decided goes out through the kit
/// (`send-block-changes` for a Java client, `send-block-change` per block otherwise). When a
/// burst of work ends, one log line says what it cost.
pub fn fake_tick(g: &mut Game, server: &Server) {
    let started = std::time::Instant::now();
    let calls = g.fake_plan();
    if calls.is_empty() {
        let stats = std::mem::take(&mut g.fake_stats);
        if stats.calls > 0 {
            strawberry_plugin_api::logging::log(
                strawberry_plugin_api::logging::LogLevel::Info,
                &format!(
                    "Backrooms Demo: fake blocks: {} calls, {} changes over {} ticks; script time per tick with work: longest {} us, mean {} us",
                    stats.calls,
                    stats.changes,
                    stats.ticks,
                    stats.longest_micros,
                    stats.total_micros / stats.ticks.max(1)
                ),
            );
        }
        return;
    }
    creator_kit::views::sdk::send(server, &calls);
    let changes: usize = calls.iter().map(|c| c.changes.len()).sum();
    let micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
    let s = &mut g.fake_stats;
    s.calls += calls.len() as u64;
    s.changes += changes as u64;
    s.ticks += 1;
    s.longest_micros = s.longest_micros.max(micros);
    s.total_micros += micros;
}

/// The player clicked or tried to break a block his party sees fake: the server sends him the
/// real block back after the cancelled action, so his fake one is sent again on the next tick.
pub fn fake_touched(g: &mut Game, id: Id, pos: (i32, i32, i32)) {
    if g.fake_view(id).is_some_and(|v| {
        g.fake.get(&v, pos).is_some()
            || g.fake
                .overlay_of(id)
                .is_some_and(|o| g.fake.get_overlay(o, pos).is_some())
    }) {
        g.later(1, Job::FakeResend { id, pos });
    }
}

/// A move from `from` to `to`: when it crosses into another chunk while the player's party has
/// fake blocks, the chunks newly in his view get them 10 and 40 ticks later (the server sends
/// the new chunks meanwhile; a chunk that comes later shows the world until the next change).
pub fn fake_moved(g: &mut Game, id: Id, from: (f64, f64, f64), to: (f64, f64, f64)) {
    let (a, b) = (
        geom::block_of(from.0, from.1, from.2),
        geom::block_of(to.0, to.1, to.2),
    );
    if (a.0 >> 4, a.2 >> 4) == (b.0 >> 4, b.2 >> 4) {
        return;
    }
    if !g.fake_view(id).is_some_and(|v| g.fake.has_blocks(&v)) {
        return;
    }
    let distance = g
        .online
        .get(&id)
        .map_or(super::VIEW_DISTANCE, |o| o.view_distance);
    let (old, new) = (Held::around(a, distance), Held::around(b, distance));
    for delay in [10, 40] {
        g.later(delay, Job::FakeRing { id, old, new });
    }
}

// ------------------------------------------------------------------ sections

/// Into a section of the main path: a teleport to its entry, as Level 0's rift is,
/// and on the next tick the section's packet state.
pub fn teleport_to_section(g: &mut Game, p: &Player, id: Id, section: geom::Section) {
    g.parties.ensure_solo(id);
    super::level0::leaves_level0(g, Some(p), id);
    let spot = section.entry();
    teleport(g, p, spot);
    stands_at(g, id, spot);
    g.set_area(id, Area::Section(section));
    g.later(1, Job::SectionArrival { id, section });
}

/// [`teleport_to_section`] on the next tick, from the move handler.
pub fn queue_to_section(g: &mut Game, id: Id, section: geom::Section) {
    if let Some(o) = g.online.get_mut(&id) {
        o.teleport_pending = true;
    }
    g.later(1, Job::ToSection { id, section });
}

fn section_arrival(g: &mut Game, server: &Server, id: Id, section: geom::Section) {
    let Some(p) = player(server, id) else { return };
    if g.area(id) != Area::Section(section) {
        return;
    }
    // His seat for `/continue` is kept at each stop (a crash costs at most it).
    g.keep_run(id);
    feed_at_start(g, &p, id, Stop::Section(section));
    sync_visibility(g, server, id);
    fake_client(g, server, &p, id);
    // The Echo Maze is the way into Level 37: the group's own world is made now, off the tick.
    if section == geom::Section::EchoMaze {
        super::worlds::prepare(g, id);
    }
    // What belonged to the level he left goes, as on arriving in another level.
    super::boats::cleanup(g, Some(&p), id);
    super::level0::take_compass(g, Some(&p), id);
    super::level0::take_key(g, Some(&p), id);
    super::stalker::forget(g, server, id);
    super::survival::sanity_off(g, Some(&p), id);
    // The section's own state first, so the fake blocks it sets are among those sent again once
    // the new chunks reached the client.
    fake_arrived(g, id, p.get_position());
    hide_bar(g, id);
    match section {
        geom::Section::EchoMaze => {
            host::bar_text(&p, lang_of(g, id), "backrooms.maze.enter", &[]);
        }
    }
}

/// One tick of the Echo Maze: four times a second the guiding lights, and every 2 s
/// the water dripping in the pit room.
pub fn maze_tick(g: &mut Game, server: &Server) {
    use crate::echo_maze::{DRIP_TICKS, GUIDE_TICKS, drip_at};
    let tick = g.tick;
    let maze = Area::Section(geom::Section::EchoMaze);
    if !tick.is_multiple_of(GUIDE_TICKS) {
        return;
    }
    let here: Vec<(Id, (f64, f64, f64))> = g
        .online
        .iter()
        .filter(|(id, o)| o.area == maze && !g.spectators.is_spectating(**id))
        .map(|(id, o)| (*id, o.pos))
        .collect();
    maze_guide(g, &here);
    if here.is_empty() || !tick.is_multiple_of(DRIP_TICKS) {
        return;
    }
    // Now and then a second drop, a little lower.
    let pitch = if tick.is_multiple_of(3 * DRIP_TICKS) {
        0.85
    } else {
        1.0
    };
    for &(id, _) in &here {
        let Some(p) = player(server, id) else {
            continue;
        };
        host::sound_at_pos(
            &p,
            drip_at(),
            Sound::BlockPointedDripstoneDripWater,
            1.0,
            pitch,
        );
    }
}

/// The guiding light of the Dark: each member who walks it has one invisible light
/// block ahead of him on his way to the pit room (`echo_maze::Guide::light`), shown to his party
/// through the fake-block layer. Only what changed since the last look is sent: as a member
/// walks, one block change takes the light away where it stood and one puts it a block further;
/// a member who stands still costs nothing. A party none of whose members is in the Dark any
/// more has its lights taken away.
pub(super) fn maze_guide(g: &mut Game, here: &[(Id, (f64, f64, f64))]) {
    use std::collections::{BTreeMap, BTreeSet};
    let guide = crate::echo_maze::guide();
    let mut want: BTreeMap<u64, BTreeSet<crate::fake_blocks::Pos>> = BTreeMap::new();
    for &(id, pos) in here {
        let Some(session) = g.parties.session_of(id) else {
            continue;
        };
        let (x, _, z) = geom::block_of(pos.0, pos.1, pos.2);
        let lights = want.entry(session).or_default();
        if let Some(at) = guide.light(x, z) {
            lights.insert(at);
        }
    }
    if want.is_empty() && g.maze_lights.is_empty() {
        return;
    }
    let light = g.states[usize::from(crate::palette::LIGHT_11)];
    let sessions: BTreeSet<u64> = want
        .keys()
        .chain(g.maze_lights.keys())
        .copied()
        .collect();
    for session in sessions {
        let new = want.remove(&session).unwrap_or_default();
        let old = g.maze_lights.remove(&session).unwrap_or_default();
        let changes: Vec<_> = old
            .difference(&new)
            .map(|at| (*at, None))
            .chain(new.difference(&old).map(|at| (*at, Some(light))))
            .collect();
        if !changes.is_empty() {
            g.fake_change((session, Stop::Section(geom::Section::EchoMaze)), &changes);
        }
        if !new.is_empty() {
            g.maze_lights.insert(session, new);
        }
    }
}

/// Ticks a member falls in a pit's black before he is over Level 37's first hole.
pub(super) const PIT_FALL_TICKS: u64 = 6;

/// What a move in the Echo Maze did with a pit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pit {
    /// Not into a pit (or he may not go on yet): the move is the move handler's.
    No,
    /// His party goes on to Level 37: the fall rescue leaves him alone.
    Goes,
    /// He reached the exit before his party: back on the pit's rim, where he waits;
    /// `new` the first time.
    Waits { rim: (f64, f64, f64), new: bool },
}

/// A move in the Echo Maze: a member whose feet went under the carpet in a pit's
/// column reached the Dark's exit (which still needs Level 0 done, and Level 37 not being rebuilt;
/// without it the fall rescue brings him back to the Dark's entry). Once every member who
/// plays in the Dark has, they all go on to Level 37 at once, falling in through its first hole
/// into the round pool, and the session's spectators go on with them; until then he waits on the
/// pit's rim.
pub fn maze_moved(g: &mut Game, id: Id, x: f64, y: f64, z: f64) -> Pit {
    if !crate::echo_maze::in_pit(x, y, z)
        || !g.can_access(id, Level::L37)
        || g.unavailable(Level::L37)
    {
        return Pit::No;
    }
    match super::one_stop::reach(g, id, Stop::Section(geom::Section::EchoMaze)) {
        Gate::Go(_) => Pit::Goes,
        Gate::Wait { new } => Pit::Waits {
            rim: pit_rim(x, z),
            new,
        },
    }
}

/// The carpet beside the pit at `(x, z)`: the column west of it, between its two rows, on the
/// floor (the pits' table is `echo_maze::PITS`).
#[must_use]
pub fn pit_rim(x: f64, z: f64) -> (f64, f64, f64) {
    let (bx, _, bz) = geom::block_of(x, 0.0, z);
    let (px, pz) = crate::echo_maze::PITS
        .into_iter()
        .find(|(px, pz)| (*px..=*px + 1).contains(&bx) && (*pz..=*pz + 1).contains(&bz))
        .unwrap_or(crate::echo_maze::PITS[0]);
    (
        f64::from(px) - 0.5,
        f64::from(geom::FLOOR_Y + 1),
        f64::from(pz) + 1.0,
    )
}

// ------------------------------------------------------------------ the sound loops

/// Each player hears his stop's loop (a spectator the one of the stop he watches): once a second
/// it is started or changed when he arrived or left, and on the very tick its length has passed it
/// plays again (a bed with no gap). In Level 0 near the Manila Room the hum is heard
/// from the edge of the room's quiet instead of the bed (`manila::hum_from`).
pub fn ambience_tick(g: &mut Game, server: &Server) {
    let tick = g.tick;
    if !host::SOUNDS || !(tick.is_multiple_of(20) || g.playing.due(tick)) {
        return;
    }
    let ids: Vec<Id> = g.online.keys().copied().collect();
    for id in ids {
        let stop = g.fake_view(id).map(|view| view.1);
        let want = match (crate::ambience::loop_of(stop), stop, g.online.get(&id)) {
            (Some(bed), Some(Stop::Level(Level::L0)), Some(o)) => {
                let edge = g.playing.place(id).map(|at| (at.0, at.2));
                Some(match crate::manila::hum_from(o.pos.0, o.pos.2, edge) {
                    None => crate::ambience::Want::bed(bed),
                    Some(e) => crate::ambience::Want::at(
                        crate::ambience::LEVEL0_EDGE,
                        crate::manila::edge_at(e),
                    ),
                })
            }
            (bed, ..) => bed.map(crate::ambience::Want::bed),
        };
        if let Some(step) = g.playing.step(id, want, tick)
            && let Some(p) = player(server, id)
        {
            super::atmosphere::play_loop(&p, g.pack_answers.refused(id), step);
        }
    }
}

// ------------------------------------------------------------------ decorations

/// Once a second, while chunks are left: where a player stands in a room with decorations, the
/// chunks of that room are due, once for the world (a marker in the chunk's data); round the
/// players in Level 0, the nearest chunks of props are due, a few a second (the kit's pass). Every
/// tick, the due chunks spawn, at most `decor::SPAWN_PER_TICK` decorations in all.
pub fn decor_tick(g: &mut Game, server: &Server) {
    decor_work(g, server);
    if g.decor.chunks_left() == 0 || !g.tick.is_multiple_of(20) {
        return;
    }
    let in_level0: Vec<(Id, (i32, i32))> = g
        .online
        .iter()
        .filter(|(_, o)| decorated(o.area))
        .map(|(id, o)| (*id, crate::decor::chunk_of(o.pos)))
        .collect();
    if let Some(world) = in_level0
        .iter()
        .find_map(|(id, _)| player(server, *id))
        .map(|p| p.get_world())
    {
        let points: Vec<(i32, i32)> = in_level0.iter().map(|p| p.1).collect();
        g.decor.pass(&points, |c| world.is_chunk_loaded(c.0, c.1));
    }
}

/// The levels with decorations: Level 0, Level 188's things on the tables and Level
/// 4's.
const fn decorated(area: Area) -> bool {
    matches!(area, Area::Level(Level::L0 | Level::L4 | Level::L188))
}

/// The world the decorations are spawned in: the world of a player in Level 0 or Level 188 (the
/// main world), where they stand.
fn decor_world(g: &Game, server: &Server) -> Option<strawberry_plugin_api::World> {
    let near = g.online.iter().find(|(_, o)| decorated(o.area));
    near.and_then(|(id, _)| player(server, *id))
        .map(|p| p.get_world())
}

/// Every tick while chunks are due: their decorations, at most `decor::SPAWN_PER_TICK` in all, in
/// the world of a player in Level 0, where decorations stand. A chunk no longer loaded leaves the queue and keeps its progress; the
/// next pass brings it back.
fn decor_work(g: &mut Game, server: &Server) {
    use crate::decor::Decor;
    use creator_kit::decor::sdk::WorldGround;
    if !g.decor.has_work() {
        return;
    }
    let Some(world) = decor_world(g, server) else {
        return;
    };
    let states = &g.states;
    let mut ground = WorldGround {
        world: &world,
        tag: host::DECOR_TAG,
        make: |world: &strawberry_plugin_api::World, d: &Decor| {
            Some(host::decor_entity(world, states, d))
        },
    };
    let _ = g.decor.work(&mut ground);
}

// ------------------------------------------------------------------ lights out

/// One tick of every party's lights out in Level 0: the schedule decides, the fake-block layer
/// shows it, everyone who sees the party's Level 0 (its members there and its spectators
/// watching there) reads the line.
/// How often the world's entities are looked over while someone plays in a level with entities of
/// the game: every 5 s.
const ENTITY_SCAN_PERIOD: u64 = 100;

/// Finds what a crash saved in a chunk, and what left the world without telling (see
/// [`super::boats::scan`]). Nothing runs while nobody is in a level with such entities.
/// The worlds the entity scan reads: the game's main world and every group's Level 37 world (a
/// boat lives there; read only the main world, a boat there looked gone every 5 s and a new one
/// was made each time).
#[must_use]
pub fn scanned_world(name: &str, main: &str) -> bool {
    name == main || crate::instances::is_group_world(name)
}

pub fn entity_scan(g: &mut Game, server: &Server) {
    if !g.tick.is_multiple_of(ENTITY_SCAN_PERIOD) {
        return;
    }
    let playing = g
        .online
        .values()
        .any(|o| matches!(o.area, Area::Level(Level::L0 | Level::L37)));
    if !playing && g.boats.by_owner.is_empty() && g.drops.by_entity.is_empty() {
        return;
    }
    let (mut boats, mut stalkers, mut items) = (Vec::new(), Vec::new(), Vec::new());
    for world in server
        .get_all_worlds()
        .into_iter()
        .filter(|w| scanned_world(&w.get_name(), &g.worlds.main))
    {
        for entity in world.get_entities() {
            match entity.get_type() {
                EntityType::BirchBoat => boats.push(entity),
                EntityType::Creaking => stalkers.push(entity),
                EntityType::Item => items.push(entity),
                _ => {}
            }
        }
    }
    let removed = super::boats::scan(g, boats)
        + super::stalker::scan(g, server, stalkers)
        + super::drops::scan(g, &items);
    if removed > 0 {
        strawberry_plugin_api::logging::log(
            strawberry_plugin_api::logging::LogLevel::Info,
            &format!("Backrooms Demo: removed {removed} entities no game state knows"),
        );
    }
}

pub fn lights_tick(g: &mut Game, server: &Server) {
    use crate::lights_out::Party;
    let mut by_session: std::collections::BTreeMap<u64, Vec<(Id, crate::fake_blocks::Pos)>> =
        std::collections::BTreeMap::new();
    for (id, o) in &g.online {
        if o.area == Area::Level(Level::L0)
            && !g.spectators.is_spectating(*id)
            && let Some(session) = g.parties.session_of(*id)
        {
            let at = geom::block_of(o.pos.0, o.pos.1, o.pos.2);
            by_session.entry(session).or_default().push((*id, at));
        }
    }
    let rebuilding = g.unavailable(Level::L0);
    let parties: Vec<Party> = by_session
        .into_iter()
        .map(|(session, mut members)| {
            members.sort_unstable();
            let hunted = members.iter().any(|m| g.stalkers.hunting(m.0));
            Party {
                session,
                members,
                blocked: rebuilding || hunted,
            }
        })
        .collect();
    let mut lights = std::mem::take(&mut g.lights);
    let table = std::mem::take(&mut g.light_table);
    let tick = g.tick;
    let steps = lights.tick(tick, &parties, &table, &mut |n| g.random(n));
    if tick.is_multiple_of(200) {
        lights.retain(|s| g.parties.has_session(s));
    }
    g.lights = lights;
    for step in steps {
        apply_lights(g, server, &step, &table);
    }
    g.light_table = table;
}

/// What a session's clients are told a ceiling light is: an unlit lamp while the session
/// is `dark`, a lit redstone lamp inside one of its red patches (the same lamp, lit: a redstone
/// light; the red of its light is the light map's, `red_light`), else nothing (the real light).
pub(super) fn light_view(
    g: &Game,
    session: u64,
    light: crate::fake_blocks::Pos,
    dark: bool,
) -> Option<crate::fake_blocks::State> {
    if dark {
        Some(g.states[usize::from(crate::palette::REDSTONE_LAMP)])
    } else if g.red_light.is_red(session, light) {
        Some(g.states[usize::from(crate::palette::REDSTONE_LAMP_LIT)])
    } else {
        None
    }
}

/// The members of each session in Level 0 and where they stand.
fn level0_parties(g: &Game) -> Vec<(u64, Vec<crate::fake_blocks::Pos>)> {
    let mut by_session: std::collections::BTreeMap<u64, Vec<crate::fake_blocks::Pos>> =
        std::collections::BTreeMap::new();
    for (id, o) in &g.online {
        if o.area == Area::Level(Level::L0)
            && !g.spectators.is_spectating(*id)
            && let Some(session) = g.parties.session_of(*id)
        {
            by_session
                .entry(session)
                .or_default()
                .push(geom::block_of(o.pos.0, o.pos.1, o.pos.2));
        }
    }
    by_session.into_iter().collect()
}

/// The red patches of Level 0's light look at their time (`red_light`), and each clients'
/// ceiling lights that came into or went out of a patch are told.
pub fn red_light_tick(g: &mut Game, _server: &Server) {
    let tick = g.tick;
    if !tick.is_multiple_of(crate::red_light::EVERY) {
        return;
    }
    let parties = level0_parties(g);
    let mut red = std::mem::take(&mut g.red_light);
    let candidates = std::mem::take(&mut g.red_candidates);
    let moves = red.tick(tick, &parties, &candidates, &mut |n| g.random(n));
    if tick.is_multiple_of(200) {
        red.retain(|s| g.parties.has_session(s));
    }
    g.red_light = red;
    g.red_candidates = candidates;
    for m in moves {
        let dark = g.lights.is_dark(m.session);
        let changes: Vec<_> = g
            .light_table
            .iter()
            .filter(|p| {
                crate::red_light::in_patch(m.on, **p)
                    || m.off.is_some_and(|o| crate::red_light::in_patch(o, **p))
            })
            .map(|p| (*p, light_view(g, m.session, *p, dark)))
            .collect();
        g.fake_change((m.session, Stop::Level(Level::L0)), &changes);
    }
}

fn apply_lights(
    g: &mut Game,
    server: &Server,
    step: &crate::lights_out::Step,
    table: &[(i32, i32, i32)],
) {
    use crate::lights_out::Step;
    let lamp = g.states[usize::from(crate::palette::REDSTONE_LAMP)];
    // A light that comes back is red again inside a red patch.
    let back = |g: &Game, session: u64, lights: &[crate::fake_blocks::Pos]| -> Vec<_> {
        lights
            .iter()
            .map(|p| (*p, light_view(g, session, *p, false)))
            .collect()
    };
    let (session, changes, key): (u64, Vec<_>, Option<&str>) = match step {
        Step::FlickerOff { session, lights } => (
            *session,
            lights.iter().map(|p| (*p, Some(lamp))).collect(),
            Some("backrooms.l0.lights_out.warn"),
        ),
        Step::FlickerOn { session, lights } => (*session, back(g, *session, lights), None),
        Step::Dark { session } => (
            *session,
            table.iter().map(|p| (*p, Some(lamp))).collect(),
            Some("backrooms.l0.lights_out.dark"),
        ),
        Step::Lit { session } => (
            *session,
            back(g, *session, table),
            Some("backrooms.l0.lights_out.back"),
        ),
    };
    let view = (session, Stop::Level(Level::L0));
    g.fake_change(view, &changes);
    let Some(key) = key else { return };
    let viewers: Vec<Id> = g
        .online
        .keys()
        .copied()
        .filter(|id| g.fake_view(*id) == Some(view))
        .collect();
    for id in viewers {
        let Some(p) = player(server, id) else {
            continue;
        };
        host::bar_text(&p, g.lang(id), key, &[]);
        // A light is heard where it hangs, as a lamp's own click; no beacon's sound.
        let Some((sound, pitch)) = crate::lights_out::click(step) else {
            continue;
        };
        let lights: &[crate::fake_blocks::Pos] = match step {
            Step::FlickerOff { lights, .. } | Step::FlickerOn { lights, .. } => lights,
            Step::Dark { .. } | Step::Lit { .. } => table,
        };
        let at = g.held(id).map_or((0, 0, 0), |h| h.0);
        if let Some(&(x, y, z)) = crate::lights_out::nearest(lights, at, 1).first() {
            let pos = (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5);
            let sound = match sound {
                crate::lights_out::Click::Off => Sound::BlockCopperBulbTurnOff,
                crate::lights_out::Click::On => Sound::BlockCopperBulbTurnOn,
            };
            host::sound_at_pos(&p, pos, sound, 1.0, pitch);
        }
    }
}

/// `/backrooms lightsout`, an operator's test: his party's next blackout begins now. Answers
/// the line to show him.
pub fn lights_out_now(g: &mut Game, id: Id) -> &'static str {
    match g.parties.session_of(id) {
        Some(session) if g.in_level(id, Level::L0) => {
            let tick = g.tick;
            g.lights.begin_now(session, tick);
            "backrooms.lights_out.started"
        }
        _ => "backrooms.lights_out.not_in_level0",
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::build::Template;
    use crate::data::Store;
    use crate::story::Story;

    /// Level 4's things on its tables spawn with their chunks, as Level 0's
    /// props and Level 188's things do; Level 37 has none.
    #[test]
    fn level_4_is_decorated() {
        assert!(decorated(Area::Level(Level::L0)));
        assert!(decorated(Area::Level(Level::L4)));
        assert!(decorated(Area::Level(Level::L188)));
        assert!(!decorated(Area::Level(Level::L37)));
    }

    /// Two strangers join at the same moment (joins run in parallel): the first's join handler runs
    /// while the second is already on the server but not yet known to the game. He is hidden all
    /// the same: the players to hide against are every player the server has, not only those the
    /// game knows.
    #[test]
    fn a_stranger_still_joining_is_hidden_too() {
        let known = [1, 2];
        let on_server = [2, 3, 1, 4];
        assert_eq!(visibility_others(1, known, on_server), vec![2, 3, 4]);
        assert_eq!(visibility_others(5, known, []), vec![1, 2]);
        let parties = crate::party::Parties::default();
        let mut hidden = HashSet::new();
        let changes = visibility_changes(
            1,
            &visibility_others(1, [1], [1, 3]),
            &mut hidden,
            &|a, b| parties.same_session(a, b),
        );
        assert_eq!(changes, vec![((1, 3), false), ((3, 1), false)]);
    }

    /// A rejoin forgets what HE had hidden (his new client knows nothing; one that left during
    /// its login has no leave event): his join hides again whatever must be hidden from him. What
    /// others hide of him stays: the engine keeps it while they are online.
    #[test]
    fn a_rejoin_forgets_what_was_hidden_for_him() {
        let mut hidden: HashSet<(Id, Id)> = [(1, 3), (3, 1), (2, 4)].into_iter().collect();
        forget_hidden(&mut hidden, 3);
        assert_eq!(hidden, [(1, 3), (2, 4)].into_iter().collect());
        let parties = crate::party::Parties::default();
        let changes = visibility_changes(3, &[1], &mut hidden, &|a, b| parties.same_session(a, b));
        assert_eq!(
            changes,
            vec![((3, 1), false)],
            "1 still hides 3: nothing to send"
        );
    }

    /// A hide that survives a rejoin: a TARGET quits and rejoins while his viewer stays online. The
    /// server keeps the viewer's hide of him (by UUID, as Paper), so the game keeps the pair too,
    /// and his rejoin's sync decides by the game's rule: a show when they may see each other now,
    /// nothing when he must still be hidden.
    #[test]
    fn a_target_who_quits_and_rejoins_is_shown_to_a_viewer_who_stayed() {
        let mut hidden: HashSet<(Id, Id)> = [(1, 3), (3, 1)].into_iter().collect();
        // 3 quits; 1 stays online.
        forget_hidden(&mut hidden, 3);
        assert!(
            hidden.contains(&(1, 3)),
            "1's hide of 3 is still the engine's"
        );
        // 3 rejoins; they may see each other now.
        let mut shown = hidden.clone();
        let changes = visibility_changes(3, &[1], &mut shown, &|_, _| true);
        assert_eq!(changes, vec![((1, 3), true)], "1 is shown 3 again");
        assert!(shown.is_empty());
        // ... or he must still be hidden from 1: 1's hide stays, only 3's own is sent.
        let changes = visibility_changes(3, &[1], &mut hidden, &|_, _| false);
        assert_eq!(changes, vec![((3, 1), false)]);
        assert!(hidden.contains(&(1, 3)) && hidden.contains(&(3, 1)));
    }

    /// A red player (hidden from everyone, everyone hidden from him) quits, which ends his red
    /// state, and rejoins outside Level 0: everyone sees him again and he sees them, both ways.
    #[test]
    fn a_red_player_who_quits_and_rejoins_outside_level0_is_seen_both_ways() {
        let mut parties = crate::party::Parties::default();
        parties.start_group(1, 0x10, &[1, 2, 3], 0);
        parties.start_group(2, 0x10, &[1, 2, 3], 0);
        parties.start_group(3, 0x10, &[1, 2, 3], 0);
        let mut red = crate::red_zone::Red::default();
        red.lock(3);
        let mut hidden = HashSet::new();
        let sees = |red: &crate::red_zone::Red| {
            let (parties, red) = (&parties, red.clone());
            move |a: Id, b: Id| parties.same_session(a, b) && red.sees(a, b)
        };
        let hide = visibility_changes(3, &[1, 2], &mut hidden, &sees(&red));
        assert_eq!(hide.len(), 4, "red: hidden both ways from both");
        // He quits: no longer red; only his own hides go with his client.
        assert!(red.end(3).is_some());
        forget_hidden(&mut hidden, 3);
        // He rejoins (outside Level 0, not red): the sync shows him to both.
        let mut changes = visibility_changes(3, &[1, 2], &mut hidden, &sees(&red));
        changes.sort_unstable();
        assert_eq!(changes, vec![((1, 3), true), ((2, 3), true)]);
        assert!(hidden.is_empty(), "nobody hidden, either way");
    }

    /// A VIEWER who quits takes his hides with his client: his pairs are dropped; the pairs where
    /// he is the target stay while their viewers are online.
    #[test]
    fn a_viewer_who_quits_drops_his_own_pairs() {
        let mut hidden: HashSet<(Id, Id)> = [(1, 3), (1, 4), (3, 1), (4, 1), (2, 4)]
            .into_iter()
            .collect();
        forget_hidden(&mut hidden, 1);
        assert_eq!(hidden, [(3, 1), (4, 1), (2, 4)].into_iter().collect());
    }

    /// On the game server a player sees only his own session, the office included: strangers
    /// meet in the lobby. Only the changes are returned.
    #[test]
    fn only_the_own_session_is_seen_everywhere() {
        let mut parties = crate::party::Parties::default();
        parties.start_group(1, 0x10, &[1, 2], 0);
        parties.start_group(2, 0x10, &[1, 2], 0);
        // 3 is solo (no ticket); 4 has no session at all yet.
        parties.ensure_solo(3);
        let mut hidden = std::collections::HashSet::new();
        let changes = visibility_changes(1, &[2, 3, 4], &mut hidden, &|a, b| {
            parties.same_session(a, b)
        });
        assert_eq!(
            changes,
            vec![
                ((1, 3), false),
                ((3, 1), false),
                ((1, 4), false),
                ((4, 1), false)
            ],
            "the office as well: party 1 hides 3 and 4, and they hide 1"
        );
        assert!(
            visibility_changes(1, &[2, 3, 4], &mut hidden, &|a, b| parties
                .same_session(a, b))
            .is_empty(),
            "nothing changed"
        );
        // 3 joins the party: he and 1 see each other again.
        let changes = visibility_changes(1, &[3], &mut hidden, &|_, _| true);
        assert_eq!(changes, vec![((1, 3), true), ((3, 1), true)]);
    }

    /// A red player and the others, his own party included, stop seeing each other both ways; one
    /// arriving later is hidden both ways too. When he is red no more, all see each other again.
    #[test]
    fn a_red_player_and_the_others_do_not_see_each_other_both_ways() {
        let mut parties = crate::party::Parties::default();
        for id in [1, 2, 3] {
            parties.start_group(id, 0x10, &[1, 2, 3], 0);
        }
        let mut red = crate::red_zone::Red::default();
        let mut hidden = HashSet::new();
        let sees = |red: &crate::red_zone::Red| {
            let red = red.clone();
            let parties = &parties;
            move |a: Id, b: Id| parties.same_session(a, b) && red.sees(a, b)
        };
        assert!(visibility_changes(1, &[2], &mut hidden, &sees(&red)).is_empty());
        red.lock(1);
        assert_eq!(
            visibility_changes(1, &[2], &mut hidden, &sees(&red)),
            vec![((1, 2), false), ((2, 1), false)],
            "he no longer sees his partner, nor the partner him"
        );
        // 3 arrives while he is red: 3's own sync hides both ways.
        assert_eq!(
            visibility_changes(3, &[1, 2], &mut hidden, &sees(&red)),
            vec![((3, 1), false), ((1, 3), false)],
            "a new arrival and the red player do not see each other"
        );
        let ended = red.check(
            1,
            crate::red_zone::Now {
                online: true,
                in_level0: false,
                dead: false,
            },
        );
        assert!(ended.is_some());
        assert_eq!(
            visibility_changes(1, &[2, 3], &mut hidden, &sees(&red)),
            vec![
                ((1, 2), true),
                ((2, 1), true),
                ((1, 3), true),
                ((3, 1), true)
            ]
        );
        assert!(hidden.is_empty());
    }

    /// The chunks a client holds: the smaller view distance of the client and the server; a
    /// client that reports none (below vanilla's 2) holds the server's.
    #[test]
    fn the_held_view_distance_is_the_smaller_known_one() {
        assert_eq!(held_distance(Some(12), 4), 4);
        assert_eq!(held_distance(Some(3), 4), 3);
        assert_eq!(held_distance(Some(0), 4), 4, "unknown: the server's");
        assert_eq!(held_distance(None, 6), 6, "not a Java client");
        assert_eq!(held_distance(Some(8), 0), 2, "vanilla's least");
    }

    #[test]
    fn a_java_player_gets_the_toast_and_others_the_stand_in() {
        // Java: the real toast, also while one of our titles is on screen (the toast has its
        // own place at the top right).
        assert_eq!(toast_way(true, false), ToastWay::Toast);
        assert_eq!(toast_way(true, true), ToastWay::Toast);
        // Others: the title stand-in, or the action bar while the title slot is taken.
        assert_eq!(toast_way(false, false), ToastWay::Title);
        assert_eq!(toast_way(false, true), ToastWay::ActionBar);
    }

    /// The rescue spot is the map's checkpoint of the party's progress, with the
    /// player's own rotation; before the first valve the Level 37 spawn.
    #[test]
    fn drowning_rescue_stands_at_the_checkpoint() {
        let mut g = Game::new(
            Arc::new(Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        );
        assert_eq!(
            l37_rescue_spot(&g, 1, 0.0, 0.0),
            geom::level_spawn(Level::L37),
            "no valve yet: the Level 37 spawn"
        );
        g.online.insert(
            1,
            Online::new("a".into(), Lang::En, 7, Area::Level(Level::L37)),
        );
        let mut story = Story::default();
        for (n, valve) in Level::L37.nodes().iter().enumerate() {
            story.activate(Level::L37, valve, &g.progress(1));
            g.stories.insert(1, story.clone());
            let (x, z) = geom::L37_CHECKPOINTS[n + 1];
            let spot = l37_rescue_spot(&g, 1, 12.0, 3.0);
            assert_eq!(
                (spot.x, spot.y, spot.z),
                (f64::from(256 + x) + 0.5, 65.0, f64::from(z) + 0.5),
                "{valve}"
            );
            assert_eq!((spot.yaw, spot.pitch), (12.0, 3.0));
        }
        let spot = l37_rescue_spot(&g, 1, 0.0, 0.0);
        assert_eq!((spot.x, spot.z), (318.5 + 174.0, 58.5), "by valve 5");
    }

    #[test]
    fn movement_recovery_keeps_the_players_rotation_even_at_the_spawn() {
        let g = Game::new(
            Arc::new(Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        );
        let spawn = geom::level_spawn(Level::L37);
        let spot = l37_recovery_spot(&g, 1, 12.0, 3.0);
        assert_eq!((spot.x, spot.y, spot.z), (spawn.x, spawn.y, spawn.z));
        assert_eq!((spot.yaw, spot.pitch), (12.0, 3.0));
    }

    #[test]
    fn water_recovery_queues_once_per_player_and_again_after_return() {
        let mut g = game_with_states();
        for id in [1, 2] {
            g.online.insert(
                id,
                Online::new(
                    id.to_string(),
                    Lang::En,
                    i32::try_from(id).unwrap(),
                    Area::Level(Level::L37),
                ),
            );
        }
        queue_water_recovery(&mut g, 1, false);
        queue_water_recovery(&mut g, 1, true);
        queue_water_recovery(&mut g, 2, true);
        let due = g.timers.due(g.tick + 1);
        assert_eq!(due.len(), 2);
        assert!(matches!(
            due[0].what,
            Job::L37WaterRecovery {
                id: 1,
                drowned: false
            }
        ));
        assert!(matches!(
            due[1].what,
            Job::L37WaterRecovery {
                id: 2,
                drowned: true
            }
        ));

        g.online.get_mut(&1).unwrap().teleport_pending = false;
        queue_water_recovery(&mut g, 1, true);
        let due = g.timers.due(g.tick + 1);
        assert_eq!(due.len(), 1);
        assert!(matches!(
            due[0].what,
            Job::L37WaterRecovery {
                id: 1,
                drowned: true
            }
        ));
    }

    fn game_with_states() -> Game {
        let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
        Game::new(
            Arc::new(Template::build()),
            states,
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        )
    }

    fn pull(g: &mut Game, id: Id, valves: &[&str]) {
        let progress = g.progress(id);
        for v in valves {
            g.story(id).activate(Level::L37, v, &progress);
        }
    }

    /// Design 4.3: valve 4 lifts grate D4 for the puller's party only, bottom row now and the
    /// next rows 3 and 6 ticks later; another party still has its bars.
    #[test]
    fn each_party_sees_its_own_grates() {
        use crate::palette::{AIR, IRON_BARS_EW, LEVER_ON_N};
        let mut g = game_with_states();
        g.parties.ensure_solo(1);
        g.parties.ensure_solo(2);
        let near_d4 = (256.0 + 229.5, 65.0, 150.5);
        for id in [1, 2] {
            g.online.insert(
                id,
                Online::new("p".into(), Lang::En, 7, Area::Level(Level::L37)),
            );
            fake_arrived(&mut g, id, near_d4);
        }
        let (v1, v2) = (g.fake_view(1).unwrap(), g.fake_view(2).unwrap());
        assert_ne!(v1, v2);
        let bars = u16::from(IRON_BARS_EW);
        let (low, high) = ((485, 65, 146), (485, 67, 146));
        for v in [v1, v2] {
            assert_eq!(g.fake.get(&v, low), Some(bars));
            assert_eq!(g.fake.get(&v, (466, 66, 82)), Some(bars), "D5");
        }
        assert_eq!(grate_lift(&mut g, 1, "valve_4"), None, "no 4 valves yet");
        pull(&mut g, 1, &["valve_1", "valve_2", "valve_3", "valve_4"]);
        assert_eq!(grate_lift(&mut g, 1, "valve_4"), Some(4));
        assert_eq!(g.fake.get(&v1, low), None, "the bottom row lifted");
        assert_eq!(g.fake.get(&v1, high), Some(bars), "the top row still down");
        assert_eq!(
            g.fake.get(&v1, (485, 66, 174)),
            Some(u16::from(LEVER_ON_N)),
            "valve 4 pulled"
        );
        assert_eq!(g.fake.get(&v2, low), Some(bars), "the other party");
        assert_eq!(g.fake.get(&v2, (485, 66, 174)), None);
        g.tick += 6;
        for job in g.due() {
            if let Job::FakeChange { view, changes } = job {
                g.fake_change(view, &changes);
            }
        }
        assert_eq!(g.fake.get(&v1, high), None, "the whole grate lifted");
        assert_eq!(g.fake.get(&v1, (466, 66, 82)), Some(bars), "D5 needs 5");
        assert_eq!(g.fake.get(&v2, high), Some(bars));
        // A member who comes back later gets the party's state at once.
        fake_arrived(&mut g, 1, near_d4);
        assert_eq!(g.fake.get(&v1, high), None);
        assert_eq!(usize::from(AIR), 0);
    }

    /// A teleport lands the player among chunks his client gets only after it (a member teleported
    /// beside grate D4 never saw its bars). His party's fake blocks are sent again 10 and 40 ticks
    /// later for every chunk he holds, as after a chunk crossing.
    #[test]
    fn a_teleport_sends_the_fake_blocks_again_once_the_chunks_came() {
        use crate::fake_blocks::Held;
        let mut g = game_with_states();
        g.parties.ensure_solo(1);
        g.online.insert(
            1,
            Online::new("p".into(), Lang::En, 7, Area::Level(Level::L37)),
        );
        let t0 = g.tick;
        fake_arrived(&mut g, 1, (256.0 + 229.5, 65.0, 150.5));
        let mut rings = Vec::new();
        for dt in 1..=40 {
            g.tick = t0 + dt;
            for job in g.due() {
                if let Job::FakeRing { old, new, .. } = job {
                    rings.push((dt, old, new));
                }
            }
        }
        assert_eq!(rings.iter().map(|r| r.0).collect::<Vec<_>>(), vec![10, 40]);
        for (_, old, new) in rings {
            assert!(new.newly(old, (485, 65, 146)), "D4 counts as new");
            assert_eq!(old, Held::NONE);
        }
    }

    /// Design 4.3: the culvert's line in the Siphon Room's south half once the party has 4
    /// valves, once per run. The marble room says nothing, with any number of valves.
    #[test]
    fn the_level37_lines_come_once_with_their_valves() {
        let mut g = game_with_states();
        g.parties.ensure_solo(1);
        g.online.insert(
            1,
            Online::new("p".into(), Lang::En, 7, Area::Level(Level::L37)),
        );
        let marble = (256.0 + 190.0, 196.0);
        let siphon = (256.0 + 215.0, 98.0);
        pull(&mut g, 1, &["valve_1", "valve_2", "valve_3"]);
        assert_eq!(l37_hint_due(&mut g, 1, siphon.0, siphon.1), None);
        assert_eq!(l37_hint_due(&mut g, 1, marble.0, marble.1), None);
        pull(&mut g, 1, &["valve_4"]);
        assert_eq!(l37_hint_due(&mut g, 1, marble.0, marble.1), None);
        assert_eq!(
            l37_hint_due(&mut g, 1, siphon.0, siphon.1),
            Some("backrooms.l37.culvert_hint")
        );
        assert_eq!(l37_hint_due(&mut g, 1, siphon.0, siphon.1), None, "once");
        assert_eq!(
            l37_hint_due(&mut g, 1, 256.0 + 228.0, 79.0),
            None,
            "the culvert"
        );
    }

    /// With five valves the basin takes a player once; his move into Level 4 comes
    /// after the three dark seconds, not before. Without them, or out of the basin, nothing.
    #[test]
    fn the_basin_takes_him_into_level_4_after_the_dark() {
        let mut g = game_with_states();
        g.parties.ensure_solo(1);
        g.online.insert(
            1,
            Online::new("p".into(), Lang::En, 7, Area::Level(Level::L37)),
        );
        let [x1, z1, ..] = geom::L37_BASIN;
        let basin = (f64::from(256 + x1) + 2.5, f64::from(z1) + 2.5);
        pull(&mut g, 1, &["valve_1", "valve_2", "valve_3", "valve_4"]);
        assert_eq!(
            basin_takes(&mut g, 1, basin.0, basin.1),
            None,
            "four valves"
        );
        pull(&mut g, 1, &["valve_5"]);
        assert_eq!(
            basin_takes(&mut g, 1, 256.0 + 220.5, 22.5),
            None,
            "beside the basin"
        );
        assert_eq!(
            basin_takes(&mut g, 1, basin.0, basin.1),
            Some(Gate::Go(vec![1])),
            "alone, at once"
        );
        assert_eq!(basin_takes(&mut g, 1, basin.0, basin.1), None, "once");
        let start = g.tick;
        let mut moved = None;
        while g.tick < start + BASIN_DARK_TICKS + 5 {
            g.tick += 1;
            let due = g.due();
            if due.iter().any(|j| {
                matches!(
                    j,
                    Job::ToLevel {
                        id: 1,
                        level: Level::L4
                    }
                )
            }) {
                moved = Some(g.tick - start);
            }
        }
        assert_eq!(moved, Some(BASIN_DARK_TICKS));
    }

    /// A member whose feet go under the carpet in a pit's column goes on to Level 37,
    /// falling in over its first hole; on the carpet between the pits, or before Level 0 is done,
    /// nobody goes. The first of a party waits on the rim; the second's drop takes both.
    #[test]
    fn a_drop_into_a_pit_goes_on_to_level_37() {
        let maze = Area::Section(geom::Section::EchoMaze);
        let mut g = game_with_states();
        for id in [1, 2, 3] {
            g.online
                .insert(id, Online::new("p".into(), Lang::En, 7, maze));
        }
        for id in [1, 2] {
            g.parties.start_group(id, 0x13, &[1, 2], 0);
        }
        g.parties.ensure_solo(3);
        for id in [1, 2] {
            g.progress_mut(id).l0_done = true;
        }
        let to_l37 = |g: &mut Game| {
            g.tick += PIT_FALL_TICKS;
            g.due()
                .into_iter()
                .filter_map(|j| match j {
                    Job::ToLevel {
                        id,
                        level: Level::L37,
                    } => Some(id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let (pit_x, pit_z) = (230.5, 118.5);
        let under = f64::from(geom::FLOOR_Y) - 0.5;
        assert_eq!(
            maze_moved(&mut g, 1, 229.5, under, 117.5),
            Pit::No,
            "the carpet"
        );
        assert_eq!(
            maze_moved(&mut g, 1, pit_x, 64.5, pit_z),
            Pit::No,
            "not under it yet"
        );
        assert_eq!(
            maze_moved(&mut g, 3, pit_x, under, pit_z),
            Pit::No,
            "Level 0 not done"
        );
        assert!(to_l37(&mut g).is_empty());
        let rim = pit_rim(pit_x, pit_z);
        assert_eq!(
            maze_moved(&mut g, 1, pit_x, under, pit_z),
            Pit::Waits { rim, new: true },
            "2 is not there yet"
        );
        assert_eq!(rim, (229.5, f64::from(geom::FLOOR_Y + 1), 119.0));
        g.online.get_mut(&1).unwrap().pos = rim;
        assert!(to_l37(&mut g).is_empty(), "he does not go alone");
        assert_eq!(maze_moved(&mut g, 2, 236.5, 40.5, 124.5), Pit::Goes);
        for id in [1, 2] {
            assert_eq!(g.online[&id].entering, Some(Entering::FallIn));
            assert!(
                g.online[&id].teleport_pending,
                "his moves wait, so no rescue"
            );
        }
        let mut both = to_l37(&mut g);
        both.sort_unstable();
        assert_eq!(both, vec![1, 2], "together");
    }

    /// A Level 37 world that is on its way is waited for once, from the first ask:
    /// asking again does not start the wait over.
    #[test]
    fn the_wait_for_a_level_37_world_expires_once() {
        use super::super::worlds::{self, WAIT_TICKS, Way};
        let mut g = game_with_states();
        g.online.insert(
            1,
            Online::new(
                "p".into(),
                Lang::En,
                7,
                Area::Section(geom::Section::EchoMaze),
            ),
        );
        g.parties.ensure_solo(1);
        // A player alone is a party of one: his world is his session's.
        let owner = crate::instances::Owner::Session(g.parties.session_of(1).unwrap());
        let asked = g.tick;
        g.worlds.pending.insert(owner, asked);
        assert_eq!(worlds::way(&mut g, 1), Way::Wait);
        g.tick += WAIT_TICKS - 1;
        assert_eq!(worlds::way(&mut g, 1), Way::Wait);
        assert_eq!(g.worlds.pending.get(&owner), Some(&asked), "the first ask stands");
        g.tick += 1;
        assert_ne!(worlds::way(&mut g, 1), Way::Wait, "the wait is over");
    }

    /// A party's Level 37 world that cannot be made ends the pit's move at once for
    /// every member, with no new ask (and no new warning) before `RETRY_TICKS`; each one is back on
    /// the rim of his pit, his fall in used up.
    #[test]
    fn a_level_37_world_that_cannot_be_made_puts_them_back_on_the_rim() {
        use super::super::worlds::{self, RETRY_TICKS, Way};
        let maze = Area::Section(geom::Section::EchoMaze);
        let mut g = game_with_states();
        for id in [1, 2, 3] {
            g.online
                .insert(id, Online::new("p".into(), Lang::En, 7, maze));
        }
        for id in [1, 2] {
            g.parties.start_group(id, 0x13, &[1, 2], 0);
            g.progress_mut(id).l0_done = true;
        }
        g.parties.ensure_solo(3);
        g.set_area(3, Area::Level(Level::L0));
        let (pit_x, pit_z) = (230.5, 118.5);
        let under = f64::from(geom::FLOOR_Y) - 0.5;
        let rim = pit_rim(pit_x, pit_z);
        assert!(matches!(
            maze_moved(&mut g, 1, pit_x, under, pit_z),
            Pit::Waits { .. }
        ));
        g.online.get_mut(&1).unwrap().pos = rim;
        let fell = (236.5, 40.5, 124.5);
        g.online.get_mut(&2).unwrap().pos = fell;
        assert_eq!(maze_moved(&mut g, 2, fell.0, fell.1, fell.2), Pit::Goes);
        // The ask the Dark made, answered by the engine with a refusal.
        let owner = crate::instances::Owner::Session(g.parties.session_of(1).unwrap());
        g.worlds.pending.insert(owner, g.tick);
        worlds::list_made(
            &mut g,
            vec![(
                owner,
                "br-l37-1".into(),
                Err("this call needs the plugin permission worlds.manage".into()),
            )],
        );
        assert!(g.worlds.pending.is_empty());
        let failed_at = g.tick;
        g.tick += PIT_FALL_TICKS;
        for id in [1, 2] {
            assert_eq!(worlds::way(&mut g, id), Way::Fails, "no wait for {id}");
        }
        assert_eq!(g.worlds.failed.get(&owner), Some(&failed_at), "no new ask");
        assert!(g.worlds.pending.is_empty());
        let rim2 = pit_rim(fell.0, fell.2);
        assert_eq!(back_on_rim(&mut g, 2), Some(rim2));
        assert!(back_on_rim(&mut g, 1).is_some());
        assert_eq!(g.online[&2].pos, rim2);
        assert_eq!(g.area(2), Area::at(rim2.0, rim2.1, rim2.2));
        for id in [1, 2] {
            assert_eq!(g.online[&id].entering, None, "his fall in is used up");
        }
        assert_eq!(back_on_rim(&mut g, 3), None, "not in the Dark");
        g.tick = failed_at + RETRY_TICKS;
        worlds::prepare(&mut g, 1);
        assert!(g.worlds.failed.is_empty(), "asked again after RETRY_TICKS");
    }

    /// The fall in lands him over the hole, and a fall hurts him for five seconds no
    /// more; the next arrival in Level 37 is at its spawn again.
    #[test]
    fn the_fall_in_is_used_up_by_its_arrival() {
        let mut g = game_with_states();
        let mut o = Online::new("p".into(), Lang::En, 7, Area::Level(Level::L37));
        o.entering = Some(Entering::FallIn);
        g.online.insert(1, o);
        g.tick = 1000;
        let spawn = geom::level_spawn(Level::L37);
        assert_eq!(
            way_in(&mut g, 1, Level::L0, geom::level_spawn(Level::L0)),
            geom::level_spawn(Level::L0),
            "not his way into Level 0"
        );
        assert_eq!(
            way_in(&mut g, 1, Level::L37, spawn),
            crate::start::fall_in_spot()
        );
        assert_eq!(g.online[&1].entering, None);
        assert_eq!(g.online[&1].fall_safe_until, 1100);
        assert_eq!(way_in(&mut g, 1, Level::L37, spawn), spawn);
    }

    /// The party leaves a stop together, and its spectators there follow it on the next
    /// tick, still dead.
    #[test]
    fn spectators_go_on_when_the_party_left_the_stop() {
        use crate::spectate::Living;
        let stop = Stop::Section(geom::Section::EchoMaze);
        let area = Area::Section(geom::Section::EchoMaze);
        let mut g = game_with_states();
        for id in [1, 2, 3] {
            g.online
                .insert(id, Online::new("p".into(), Lang::En, 7, area));
            g.parties.start_group(id, 0x31, &[1, 2, 3], 0);
        }
        let living = |id| Living {
            id,
            online: true,
            pos: (0.0, 0.0, 0.0),
        };
        assert!(
            g.spectators
                .died(3, stop, (0.0, 0.0, 0.0), &[living(1), living(2)])
        );
        let advances = |g: &mut Game| {
            g.tick += 1;
            g.due()
                .into_iter()
                .filter(|j| matches!(j, Job::Spectator(Effect::Follow { .. })))
                .count()
        };
        assert_eq!(advances(&mut g), 0);
        queue_to_level(&mut g, 1, Level::L37);
        queue_to_level(&mut g, 2, Level::L37);
        party_leaves_forward(&mut g, 1, stop);
        assert_eq!(advances(&mut g), 1, "with the party");
        assert_eq!(
            g.spectators.get(3).map(|w| (w.stop, w.dead)),
            Some((Stop::Level(Level::L37), true)),
            "he follows them into Level 37, still dead"
        );
    }

    /// Where a respawn lands: a death never begins a run, so never Level 0's start, whatever
    /// his flags say, and never his party's stop: the office's room for the tick before the lobby takes
    /// him; and a spectator beside the member he watches.
    #[test]
    fn a_respawn_lands_in_the_office_or_beside_the_watched_member() {
        use crate::spectate::Living;
        let stop = Stop::Level(Level::L0);
        let mut g = game_with_states();
        for id in [1, 2] {
            let mut o = Online::new("p".into(), Lang::En, 7, Area::Level(Level::L0));
            o.pos = (40.5, 65.0, 41.5);
            g.online.insert(id, o);
            g.parties.start_group(id, 0x32, &[1, 2], 0);
        }
        let spot = |s: Spot| (s.x, s.y, s.z);
        let level0 = geom::level_spawn(Level::L0);
        let office = geom::office_spawn();
        assert_eq!(spot(respawn_spot(&g, 1)), spot(office), "a new player");
        assert_ne!(spot(respawn_spot(&g, 1)), spot(level0), "no new run");
        g.store.entry(1).unlocked = true;
        g.store.entry(1).l0_done = true;
        g.store.entry(1).l37_done = true;
        g.store.entry(1).story_completed = true;
        g.parties.leave_session(1);
        assert_eq!(
            spot(respawn_spot(&g, 1)),
            spot(office),
            "the flags play no part"
        );
        g.spectators.died(
            2,
            stop,
            (0.0, 0.0, 0.0),
            &[Living {
                id: 1,
                online: true,
                pos: (40.5, 65.0, 41.5),
            }],
        );
        let beside = respawn_spot(&g, 2);
        assert_eq!((beside.x, beside.y, beside.z), (40.5, 65.0, 41.5));
    }

    /// One function of this file, from its `fn` line to the line that closes it.
    fn body_of(name: &str) -> &'static str {
        let flow = include_str!("flow.rs");
        let from = flow
            .find(&format!("fn {name}("))
            .unwrap_or_else(|| panic!("no fn {name}"));
        let rest = &flow[from..];
        &rest[..rest.find("\n}\n").unwrap()]
    }

    /// No level-complete sound in any level. The celebration (a level's end and the
    /// unlock) plays nothing: no fanfare, no firework's bang, no toast sound of the game's; and the
    /// toast is a goal's, with which a client plays no fanfare of its own (a challenge's toast has
    /// one).
    #[test]
    fn a_levels_end_plays_no_sound() {
        for name in ["celebrate", "firework", "toast"] {
            let body = body_of(name);
            assert!(!body.contains("host::sound"), "{name} plays a sound");
            assert!(!body.contains("Sound::"), "{name} names a sound");
        }
        assert!(matches!(TOAST_FRAME, FrameType::Goal));
        assert!(body_of("toast").contains("TOAST_FRAME"));
        assert!(!body_of("complete_story_objective").contains("host::sound"));
        assert!(!body_of("complete_objective").contains("host::sound"));
        assert!(!body_of("complete_l4_escape").contains("host::sound"));
    }

    #[test]
    fn one_body_click_grants_the_charge_to_the_party_in_the_same_call() {
        let mut g = game_with_states();
        for (session, members) in [(7, [1, 2]), (8, [3, 4])] {
            for id in members {
                g.online.insert(
                    id,
                    Online::new(
                        format!("P{id}"),
                        Lang::En,
                        i32::try_from(id).unwrap(),
                        Area::Level(Level::L0),
                    ),
                );
                g.parties.start_group(id, session, &members, 0);
            }
        }

        let tick = g.tick;
        let mut inventory = HashSet::new();
        visit_dead_man_party(&mut g, 1, |g, member, first| {
            assert_eq!(g.tick, tick);
            assert!(first, "a single pickup even after the first member is credited");
            assert!(inventory.insert(member));
            g.story(member).mark_level0_done();
        });
        assert_eq!(inventory, HashSet::from([1, 2]));

        // A completed clicker already holds his charge. A returning teammate needs a copy.
        inventory.remove(&2);
        visit_dead_man_party(&mut g, 1, |g, member, first| {
            assert_eq!(g.tick, tick);
            assert!(!first, "the hand has already been emptied");
            inventory.insert(member);
        });
        assert_eq!(inventory, HashSet::from([1, 2]));
    }

    /// Taking the dead man's wind charge is one line in chat and nothing else: no
    /// completion sound, no title. The line has no count and no tag in any language, and the lines
    /// that came with it before are gone.
    #[test]
    fn the_dead_mans_wind_charge_is_one_line_in_chat() {
        use crate::lang::Lang;
        assert!(found_quietly(Level::L0, "body"));
        assert!(!found_quietly(Level::L0, "manila_key"));
        assert!(!found_quietly(Level::L0, "door"));
        assert!(!found_quietly(Level::L37, "body"));
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            let line = crate::lang::raw(lang, DEAD_MAN_LINE);
            assert!(line.contains("Wind Charge"), "{line}");
            assert!(!line.contains('%') && !line.contains('['), "{line}");
            assert_eq!(line.matches('.').count(), 2, "two short sentences: {line}");
            for gone in [
                "backrooms.wind_charge.given",
                "backrooms.story.l0_resolve",
                "backrooms.objective.l0_hint",
                "backrooms.objective.l0_exit_title",
                "backrooms.objective.l0_exit_subtitle",
            ] {
                assert_eq!(crate::lang::raw(lang, gone), gone, "{gone} is still a line");
            }
        }
        // The quiet find: its line, the bar and the level's credit; no sound, title or beat.
        let activate = body_of("activate_node");
        let from = activate.find("if found_quietly(level, node) =>").unwrap();
        let quiet = &activate[from..];
        let quiet = &quiet[..quiet.find("NodeOutcome::Activated {\n").unwrap()];
        let pickup = body_of("click_node");
        assert!(pickup.contains("host::say(recipient, lang_of(g, member), DEAD_MAN_LINE, &[])"));
        for loud in ["host::sound", "show_title", "bar_text", "level_pulse"] {
            assert!(!quiet.contains(loud), "{loud}");
        }
        // Level 0's credit has no title, line or celebration of its own.
        let end = body_of("complete_objective");
        let level0 = &end[end.find("Level::L0 => {").unwrap()..end.find("Level::L37 =>").unwrap()];
        for loud in ["show_title", "host::say", "host::sound", "Celebrate"] {
            assert!(!level0.contains(loud), "{loud}");
        }
        assert!(pickup.contains("give_gate_charge(g, recipient, member)"));
        assert!(!body_of("give_gate_charge").contains("wind_charge.given"));
        let credit = body_of("complete_story_objective");
        let level0 = &credit[credit.find("Level::L0 => {").unwrap()..credit.find("Level::L37 =>").unwrap()];
        assert!(level0.contains("return;") && !level0.contains("host::say"));
    }
}

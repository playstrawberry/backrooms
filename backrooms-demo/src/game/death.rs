//! The death bar at run time: no death screen, a spectator where he died, two buttons near
//! the bottom of his screen (the `user_interface` plugin's page), and what each button does.
//!
//! - **The death** is vanilla's: the death event, its message, the statistics. The world's
//!   `immediate_respawn` rule skips the "You Died!" screen (the client gets game event 11), and
//!   `keep_inventory` keeps his items: a paid respawn goes on with the juices and the
//!   story's items he carried, and nothing of his lies in the shared world for other groups.
//! - **The respawn** (Paper `PlayerRespawnEvent#setRespawnLocation`) puts him where he died; on the
//!   next tick he is a spectator there and the bar opens (a page closes on a death, so it opens
//!   after the respawn).
//! - **The buttons** come back as plugin messages; each is handled on the next tick, never inside
//!   `user_interface`'s own call.
//! - **The paid respawn** (`game::shop`) uses a saved respawn or asks the platform; the paid order
//!   respawns him ([`respawn_paid`]), in survival, invulnerable for 20 s (one job ends it). It is
//!   the only way back alive. It puts him beside an alive party member, else where he died if that
//!   is safe, else at his last checkpoint (`crate::death::place`); his inventory stays
//!   (`keep_inventory`, nothing of his is taken), every bad effect goes, fire and freeze are reset,
//!   and Level 4's sanity switch is set again by his arrival.
//! - **His death ends his red state**: normal light, and the hiding undone both ways.
//! - **A death always ends in the lobby, never in Level 0**: the bar's "Return to hub",
//!   and a death that has no bar (outside every stop of the path, or again on the way to the lobby)
//!   by [`outside`]. A respawn never starts a run; only a join does.
//!
//! Nothing here runs per tick: everything follows an event, a click or one delayed job.

use strawberry_plugin_api::common::GameMode;
use strawberry_plugin_api::wit::strawberry::plugin::ipc;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Server};

use super::flow::{self, player};
use super::host;
use super::{Area, Game, Job, shop};
use crate::data::{Id, id_to_string, parse_id};
use crate::death::{self as bar, Friend, Ground, Second, UiEvent};
use crate::geom::Spot;
use crate::spectate::{Effect, Living, Stop};
use creator_kit::respawn::Recovery;
use creator_kit::sdk::respawn::{end_protection, restore};

/// A bar the plugin did not close is opened again, at most this often.
const REOPEN_TICKS: u64 = 40;

/// He died in a stop of the path: he falls there (see the module text), and his red state ends.
pub fn fall(g: &mut Game, server: &Server, p: &Player, id: Id, stop: Stop) {
    let (x, y, z) = p.get_position();
    let spot = Spot {
        x,
        y,
        z,
        yaw: p.get_yaw(),
        pitch: p.get_pitch(),
    };
    g.fall(id, stop, spot);
    flow::cleanup_runtime(g, server, id);
    flow::hide_bar(g, id);
    super::level0::end_red(g, server, id, "died");
    others_changed(g, id);
}

/// After his respawn: a spectator where he died, and the bar.
pub fn arrived(g: &mut Game, server: &Server, id: Id) {
    let (Some(p), Some(f)) = (player(server, id), g.fallen.get(&id).copied()) else {
        return;
    };
    flow::refresh_entity(g, server, &p, id);
    p.set_gamemode(GameMode::Spectator);
    // The respawn handler put him at his death spot already; a teleport only when the engine did
    // not (his group's world was missing).
    if at_spot(&p, f.spot) {
        landed(g, id, f.spot);
    } else {
        stand(g, &p, id, f.spot);
    }
    open(g, &p, id);
}

/// `Job::DiedOutside`: he respawned with no run to fall in: he died outside every stop
/// of the path, or again after the bar's "Return to hub" while the transfer had not taken him yet.
/// There is no bar for him, and his death must not begin a new run at Level 0 (only a join does):
/// his run ends and he goes to the lobby, as "Return to hub" does (two servers: the transfer to the
/// lobby; one server: the lobby's world). Nothing waits on him: it is one job per respawn.
pub fn outside(g: &mut Game, server: &Server, id: Id) {
    let Some(p) = player(server, id) else { return };
    // Raced by a state that has a place for him (a bar, or a watched member): that one's job.
    if g.fallen.contains_key(&id) || g.spectators.is_spectating(id) {
        return;
    }
    died_to_lobby(g, server, &p, id);
}

/// Whether he stands at `spot` (within a block): the respawn put him there.
fn at_spot(p: &Player, spot: Spot) -> bool {
    let (x, y, z) = p.get_position();
    (x - spot.x).powi(2) + (y - spot.y).powi(2) + (z - spot.z).powi(2) <= 1.0
}

/// The game's view of where he is follows a spot he stands at already.
fn landed(g: &mut Game, id: Id, spot: Spot) {
    let pos = (spot.x, spot.y, spot.z);
    g.set_area(id, Area::at(pos.0, pos.1, pos.2));
    flow::fake_arrived(g, id, pos);
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = pos;
    }
}

/// Puts him at his death spot (a teleport of the game's own: the teleport handler lets it pass).
fn stand(g: &mut Game, p: &Player, id: Id, spot: Spot) {
    flow::teleport(g, p, spot);
    landed(g, id, spot);
}

/// Opens (or opens again) his bar with the second button his group's state gives now. Without
/// `user_interface` (or when it refuses) he reads the same choices as commands.
pub fn open(g: &mut Game, p: &Player, id: Id) {
    let second = g.second_button(id);
    let lang = g.lang(id);
    let saved = g.paid.respawns(id);
    let request = bar::open_request(&id_to_string(id), lang, second, saved, g.may_respawn(id));
    let answer = match ipc::send_ipc_message(bar::UI_PLUGIN, request.as_bytes()) {
        Ok(Ok(answer)) => bar::opened(&answer),
        Ok(Err(e)) => Err(e),
        Err(()) => Err(format!("{} is not loaded", bar::UI_PLUGIN)),
    };
    let tick = g.tick;
    let Some(f) = g.fallen.get_mut(&id) else {
        return;
    };
    f.shown = Some(second);
    f.opened_at = tick;
    match answer {
        Ok(generation) => f.generation = Some(generation),
        Err(e) => {
            f.generation = None;
            strawberry_plugin_api::logging::log(
                strawberry_plugin_api::logging::LogLevel::Warn,
                &format!(
                    "Backrooms Demo: the death bar could not be shown ({e}); its commands are"
                ),
            );
            let key = match second {
                Second::Lobby => "backrooms.death.no_bar_lobby",
                Second::Spectate => "backrooms.death.no_bar_spectate",
            };
            let price = bar::PRICE_BERRY_POINTS.to_string();
            host::say(p, lang, key, &[("price", &price)]);
        }
    }
}

/// Takes the bar off his screen (the plugin's own close: its close event is not ours to answer).
fn close(g: &mut Game, id: Id) {
    let shown = g.fallen.get_mut(&id).and_then(|f| {
        f.shown = None;
        f.generation.take()
    });
    if shown.is_some() {
        let _ = ipc::send_ipc_message(
            bar::UI_PLUGIN,
            bar::close_request(&id_to_string(id)).as_bytes(),
        );
    }
}

/// Something changed for `id`'s group (a death, a quit, a respawn, a member who left the stop):
/// the bars of its fallen members are looked at again on the next tick.
pub fn others_changed(g: &mut Game, id: Id) {
    let fallen: Vec<Id> = g
        .parties
        .session_members(id)
        .into_iter()
        .filter(|m| *m != id && g.fallen.get(m).is_some_and(|f| f.shown.is_some()))
        .collect();
    for m in fallen {
        g.later(
            1,
            Job::BarRefresh {
                id: m,
                force: false,
            },
        );
    }
}

/// `Job::BarRefresh`: the bar shows the second button his group's state gives now (`force`: open
/// it again even if it did, after a close he did not ask for).
pub fn refresh(g: &mut Game, server: &Server, id: Id, force: bool) {
    let Some(f) = g.fallen.get(&id).copied() else {
        return;
    };
    if f.watching || f.shown.is_none() && !force {
        return;
    }
    if !force && f.shown == Some(g.second_button(id)) {
        return;
    }
    if force && g.tick < f.opened_at + REOPEN_TICKS {
        g.later(
            f.opened_at + REOPEN_TICKS - g.tick,
            Job::BarRefresh { id, force },
        );
        return;
    }
    if let Some(p) = player(server, id) {
        open(g, &p, id);
    }
}

/// An event from `user_interface`, on the tick after it came.
pub fn ui_event(g: &mut Game, server: &Server, event: UiEvent) {
    match event {
        UiEvent::Click {
            player: who,
            element,
            generation,
        } => {
            let Some(id) = parse_id(&who) else { return };
            let Some(f) = g.fallen.get(&id).copied() else {
                return;
            };
            if f.watching || f.generation.is_some_and(|g0| g0 != generation) {
                return;
            }
            let Some(p) = player(server, id) else { return };
            choose(g, server, &p, id, &element);
        }
        UiEvent::Close {
            player: who,
            reason,
        } => {
            let Some(id) = parse_id(&who) else { return };
            // Closed by something else than the game (a screen replaced it, a request of staff):
            // he has not chosen yet, so it comes back.
            if g.fallen
                .get(&id)
                .is_some_and(|f| !f.watching && f.generation.is_some())
                && reason != "quit"
            {
                if let Some(f) = g.fallen.get_mut(&id) {
                    f.generation = None;
                }
                g.later(1, Job::BarRefresh { id, force: true });
            }
        }
    }
}

/// A choice on the bar (a button, or its command): `respawn`, `lobby` or `spectate`. A button the
/// bar does not show now does nothing. While he watches his party (no bar on his screen) only
/// `/backrooms respawn` works (the paid respawn is his way back, from wherever he watches).
pub fn choose(g: &mut Game, server: &Server, p: &Player, id: Id, element: &str) {
    let Some(f) = g.fallen.get(&id).copied() else {
        host::say(p, g.lang(id), "backrooms.death.not_dead", &[]);
        return;
    };
    // The move to the lobby is on its way: the bar stays up, but nothing on it counts now.
    if super::server_move::leaving(g, id) {
        return;
    }
    // No paid respawn once he went back to the lobby dead.
    if element == bar::RESPAWN && !g.may_respawn(id) {
        host::say(p, g.lang(id), "backrooms.death.no_respawn_after_lobby", &[]);
        return;
    }
    if f.watching {
        if element == bar::RESPAWN {
            respawn(g, server, p, id);
        }
        return;
    }
    let second = g.second_button(id);
    match element {
        bar::RESPAWN => respawn(g, server, p, id),
        bar::LOBBY if second == Second::Lobby => died_to_lobby(g, server, p, id),
        bar::SPECTATE if second == Second::Spectate => spectate(g, server, p, id),
        _ => refresh(g, server, id, false),
    }
}

/// "Respawn (39 Berry Points)", at the last checkpoint: a saved respawn, or the platform is asked;
/// its paid order respawns him (`game::shop`).
fn respawn(g: &mut Game, server: &Server, p: &Player, id: Id) {
    shop::press(g, server, p, id);
}

/// Alive again: beside an alive party member, else where he died if safe, else at his last
/// checkpoint; in survival, invulnerable for 20 s, with an angel-like sound. His inventory is as it
/// was; every bad effect goes, fire and freeze are reset; his arrival sets the level's own switches
/// again (Level 4's sanity).
pub(super) fn respawn_paid(g: &mut Game, server: &Server, p: &Player, id: Id) {
    close(g, id);
    let Some(f) = g.fallen.remove(&id) else {
        return;
    };
    // A watcher stops watching: he plays again.
    g.spectators.forget(id);
    // The kit's paid-life restoration: survival and his own camera, then every bad effect, fire
    // and freeze cleared, then the protection (after the game mode: a change of game mode sets
    // the abilities again). His inventory and good effects are not touched.
    let recovery = Recovery::default();
    restore(p, &recovery);
    let spot = respawn_place(g, server, id, f.stop, f.spot);
    flow::teleport(g, p, spot);
    super::level0::end_red(g, server, id, "respawned");
    g.set_area(id, flow::stop_area(f.stop));
    flow::fake_arrived(g, id, (spot.x, spot.y, spot.z));
    if !protect(g, id, recovery.invulnerable_ticks) {
        end_protection(p);
    }
    angel(p);
    let key = if (spot.x, spot.y, spot.z) == {
        let c = flow::checkpoint(g, id, f.stop);
        (c.x, c.y, c.z)
    } {
        "backrooms.death.respawned"
    } else {
        "backrooms.death.respawned_here"
    };
    host::say(p, g.lang(id), key, &[]);
    let job = match f.stop {
        Stop::Level(level) => Job::Arrival {
            id,
            level,
            ambient: false,
        },
        Stop::Section(section) => Job::SectionArrival { id, section },
    };
    g.later(1, job);
    flow::sync_visibility(g, server, id);
    others_changed(g, id);
}

/// Where a paid respawn puts him (`crate::death::place`): beside the first alive, online member of
/// his party in `stop` (ticket order) with a safe block beside him, else `died` if it is safe, else
/// his party's last checkpoint in `stop`.
fn respawn_place(g: &Game, server: &Server, id: Id, stop: Stop, died: Spot) -> Spot {
    let friends: Vec<Friend> = g
        .living_ids(id, stop)
        .into_iter()
        .filter(|(m, online)| *m != id && *online)
        .filter_map(|(m, _)| {
            let mp = player(server, m)?;
            Some(Friend {
                id: m,
                pos: mp.get_position(),
                yaw: mp.get_yaw(),
            })
        })
        .collect();
    bar::choose_place(
        &friends,
        died.into(),
        flow::checkpoint(g, id, stop).into(),
        &|x, y, z| safe_at(g, stop, x, y, z),
    )
    .spot()
    .into()
}

/// A safe block beside the member `m` (`crate::death::beside`), facing the way he faces.
pub(super) fn beside_member(g: &Game, server: &Server, stop: Stop, m: Id) -> Option<Spot> {
    let mp = player(server, m)?;
    let (x, y, z) = mp.get_position();
    let (bx, by, bz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    bar::beside()
        .into_iter()
        .map(|(dx, dy, dz)| (bx + dx, by + dy, bz + dz))
        .find(|&(sx, sy, sz)| safe_at(g, stop, sx, sy, sz))
        .map(|(sx, sy, sz)| Spot {
            x: f64::from(sx) + 0.5,
            y: f64::from(sy),
            z: f64::from(sz) + 0.5,
            yaw: mp.get_yaw(),
            pitch: 0.0,
        })
}

/// Whether a respawn may put him at the block `(x, y, z)` of `stop` (`crate::death::safe`): the
/// world's own blocks there (the generated world: it is protected), and the hunting stalkers.
pub(super) fn safe_at(g: &Game, stop: Stop, x: i32, y: i32, z: i32) -> bool {
    let block = |y| g.template.block_at(x, y, z);
    let center = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
    let hunter_d2 = g
        .stalkers
        .by_owner
        .values()
        .filter(|s| s.stalk.hunting)
        .map(|s| {
            let (sx, sy, sz) = s.stalk.pos;
            (sx - center.0).powi(2) + (sy - center.1).powi(2) + (sz - center.2).powi(2)
        })
        .reduce(f64::min);
    bar::safe(Ground {
        floor: block(y - 1),
        feet: block(y),
        head: block(y + 1),
        inside: Area::at(center.0, center.1, center.2).stop() == Some(stop),
        hunter_d2,
        red_middle: g.red_light.near_any_middle(x, z),
    })
}

/// The respawn's clean slate without a respawn (the story's end for a dead watcher): every bad
/// effect active now goes (the kit's list), and fire and freeze are reset. A paid respawn clears
/// the same through the kit's `restore`.
pub(super) fn clear_bad(p: &Player) {
    for effect in p.get_active_effects() {
        if creator_kit::sdk::respawn::BAD_EFFECTS.contains(&effect.effect_type) {
            p.remove_effect(effect.effect_type);
        }
    }
    p.as_entity().set_fire_ticks(0);
    p.set_freeze_ticks(0);
}

/// An angel-like moment out of vanilla sounds, for him alone: the allay's airy voice (a soft "ah"),
/// the beacon's rising hum (the swell of a choir) and an amethyst resonance (a bell's shimmer),
/// each pitched up. No new asset.
pub const ANGEL: [(Sound, f32, f32); 3] = [
    (Sound::EntityAllayAmbientWithoutItem, 0.7, 1.3),
    (Sound::BlockBeaconActivate, 0.6, 1.6),
    (Sound::BlockAmethystBlockResonate, 1.0, 1.2),
];

fn angel(p: &Player) {
    for (sound, volume, pitch) in ANGEL {
        host::sound_at(p, sound, volume, pitch);
    }
}

/// A paid life's protection for `ticks` game ticks, with a token per grant (an older respawn's
/// expiry never ends a newer one's). False when its end could not be queued: the protection is
/// taken off at once, never left on for good; the caller ends it on the player.
pub(super) fn protect(g: &mut Game, id: Id, ticks: u64) -> bool {
    let tick = g.tick;
    let grant = g.invulnerable.grant(id, tick, ticks);
    let queued = g.later(
        grant.until - tick,
        Job::Vulnerable {
            id,
            token: grant.token,
        },
    );
    if !queued {
        g.invulnerable.cancel(id);
    }
    queued
}

/// `Job::Vulnerable`: the 20 s are over (only the job of this respawn; a creative or spectator
/// player keeps his game mode's own invulnerability).
pub fn vulnerable(g: &mut Game, server: &Server, id: Id, token: u64) {
    if !g.invulnerable.expire(id, token) {
        return;
    }
    if let Some(p) = player(server, id) {
        end_protection(&p);
    }
}

/// A quit or a world change ends a paid respawn's invulnerability at once.
pub fn drop_invulnerability(g: &mut Game, p: &Player, id: Id) {
    if g.invulnerable.cancel(id) {
        end_protection(p);
    }
}

/// The death bar's "Return to hub": a run that ends in death while he played alone is
/// over for good, and he reads it; then the lobby, as [`to_lobby`].
fn died_to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id) {
    return_to_lobby(g, server, p, id, true);
}

/// "Return to hub", a completed run or an early exit.
pub(super) fn to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id) {
    return_to_lobby(g, server, p, id, false);
}

fn return_to_lobby(g: &mut Game, server: &Server, p: &Player, id: Id, died: bool) {
    match lobby_at(g) {
        LobbyAt::World => {
            finish_lobby_departure(g, Some(p), id, died);
            super::one_server::to_lobby(g, server, p, id);
        }
        LobbyAt::Server(target) => super::server_move::return_to_lobby(g, p, id, &target, died),
        LobbyAt::Office => {
            finish_lobby_departure(g, Some(p), id, died);
            flow::exit(g, server, p, id);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum LobbyAt {
    Server(String),
    World,
    Office,
}

pub(super) fn lobby_at(g: &Game) -> LobbyAt {
    if g.one_server.is_some() {
        LobbyAt::World
    } else if let Some(target) = &g.lobby {
        LobbyAt::Server(target.clone())
    } else {
        LobbyAt::Office
    }
}

/// The run and death bar stay as they were until Strawberry sends the move.
pub(super) fn finish_lobby_departure(g: &mut Game, p: Option<&Player>, id: Id, died: bool) {
    if died
        && g.end_dead_run(id)
        && let Some(p) = p
    {
        let lang = g.lang(id);
        host::say(p, lang, "backrooms.death.alone_over", &[]);
        host::title(
            p,
            host::text(lang, "backrooms.death.alone_title", &[]),
            host::text(lang, "backrooms.death.alone_over", &[]),
            (200, 4000, 800),
        );
    }
    leave_for_lobby(g, id);
    if let Some(p) = p {
        p.reset_camera();
        p.set_gamemode(GameMode::Survival);
    }
}

pub(super) fn leave_for_lobby(g: &mut Game, id: Id) -> LobbyAt {
    g.end_run(id);
    close(g, id);
    g.fallen.remove(&id);
    g.spectators.forget(id);
    g.set_area(id, Area::Office);
    g.dropped.remove(&id);
    lobby_at(g)
}

/// "Spectate": the game's spectating, his own group only, from where he died.
pub(super) fn spectate(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let Some(f) = g.fallen.get(&id).copied() else {
        return;
    };
    let at = (f.spot.x, f.spot.y, f.spot.z);
    let living: Vec<Living> = g
        .living_ids(id, f.stop)
        .into_iter()
        .filter(|(m, _)| *m != id)
        .map(|(m, online)| Living {
            id: m,
            online,
            pos: player(server, m)
                .filter(|_| online)
                .map_or(at, |mp| mp.get_position()),
        })
        .collect();
    if !living.iter().any(|l| l.online) || !g.spectators.died(id, f.stop, at, &living) {
        refresh(g, server, id, true);
        return;
    }
    close(g, id);
    if let Some(f) = g.fallen.get_mut(&id) {
        f.watching = true;
    }
    if let Some(target) = g.spectators.get(id).and_then(|w| w.target) {
        flow::apply_spectating(
            g,
            server,
            Effect::Watch {
                spectator: id,
                target,
            },
        );
    }
    let _ = p;
}

/// Nobody of his group is left alive in the stop he watches: back where he died, with the bar
/// (whose second button is "Return to hub" now).
pub fn released(g: &mut Game, server: &Server, id: Id) -> bool {
    let Some(f) = g.fallen.get_mut(&id) else {
        return false;
    };
    f.watching = false;
    let spot = f.spot;
    if let Some(p) = player(server, id) {
        p.reset_camera();
        p.set_gamemode(GameMode::Spectator);
        stand(g, &p, id, spot);
        open(g, &p, id);
    }
    true
}

/// `/backrooms exit` while fallen: a watcher stops watching and gets his bar back; on the bar, the
/// buttons are the way.
pub fn exit(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if g.fallen.get(&id).is_some_and(|f| f.watching) && g.spectators.release(id) {
        released(g, server, id);
        return;
    }
    host::say(p, g.lang(id), "backrooms.death.use_bar", &[]);
}

/// He quits while fallen: still dead (no free life). His kept-run seat ends (taking up a kept run
/// never brings him back alive); his death waits with his party's seat, so coming back to his
/// party's game (`game::runs::back`) he is dead and spectating. A fresh game on a later join is a
/// new run from Level 0. A normal game mode is saved with him.
pub fn quit(g: &mut Game, p: &Player, id: Id) {
    let Some(f) = g.fallen.get_mut(&id) else {
        return;
    };
    f.shown = None;
    f.generation = None;
    f.watching = false;
    // Alone, his run is over for good (`/continue` tells him so); in a party he may come
    // back only to watch it, without the paid respawn.
    g.end_dead_run(id);
    g.left_dead(id);
    p.reset_camera();
    p.set_gamemode(GameMode::Survival);
    flow::teleport(g, p, crate::geom::level_spawn(crate::geom::Level::L0));
}

#[cfg(test)]
mod tests {
    use creator_kit::respawn::Recovery;
    use creator_kit::sdk::respawn::{BAD_EFFECTS, Clearing, clearing};
    use strawberry_plugin_api::wit::strawberry::plugin::status_effect::StatusEffectType;

    /// The respawn takes off every harmful effect and the omens, never a good one.
    #[test]
    fn a_respawn_clears_every_bad_effect_and_no_good_one() {
        use StatusEffectType as E;
        for bad in [
            E::Darkness,
            E::Blindness,
            E::Slowness,
            E::Nausea,
            E::Poison,
            E::Wither,
            E::Weakness,
            E::MiningFatigue,
            E::Levitation,
            E::Hunger,
        ] {
            assert!(BAD_EFFECTS.contains(&bad), "{bad:?}");
        }
        for good in [
            E::Speed,
            E::Regeneration,
            E::Resistance,
            E::FireResistance,
            E::NightVision,
            E::Absorption,
            E::Saturation,
        ] {
            assert!(!BAD_EFFECTS.contains(&good), "{good:?}");
        }
    }

    /// A death and a paid respawn take nothing from his inventory (the world keeps it,
    /// `keep_inventory`): neither the fall nor the respawn removes an item, tagged ones included.
    #[test]
    fn a_death_and_a_respawn_keep_the_whole_inventory() {
        let me = include_str!("death.rs").replace("\r\n", "\n");
        let code = me.split("#[cfg(test)]").next().unwrap_or_default();
        for f in ["pub fn fall(", "pub(super) fn respawn_paid("] {
            let body = code
                .split(f)
                .nth(1)
                .and_then(|r| r.split("\n}\n").next())
                .unwrap();
            for taking in [
                "remove_tagged",
                "clear_inventory",
                "set_item",
                "leave_items",
            ] {
                assert!(!body.contains(taking), "{f} {taking}");
            }
        }
        // The kit's restoration, which a paid respawn goes through, takes what `clearing` names and nothing
        // else: the harmful effects, fire and freeze. Nothing of the inventory is part of it.
        let Clearing { effects, fire, freeze } = clearing(
            &[StatusEffectType::Poison, StatusEffectType::Speed, StatusEffectType::Darkness],
            &Recovery::default(),
        );
        assert_eq!(effects, [StatusEffectType::Poison, StatusEffectType::Darkness], "the good effects stay");
        assert!(fire && freeze);
        assert!(code.contains("restore(p, &recovery);"), "the paid respawn restores through the kit");
        let rules = include_str!("../lib.rs");
        assert!(rules.contains("(GameRule::KeepInventory, GameRuleValue::Bool(true))"));
    }
}

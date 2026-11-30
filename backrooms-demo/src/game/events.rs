//! The event handlers (the game's, the party and menu listeners and the original game's protection
//! rules for the Backrooms world). Every handler is short on its common path: the move handler, the
//! hottest one, makes one host call (the player's id) and integer region tests.

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, PoisonError};

use strawberry_plugin_api::events::{
    BedrockFormResponseEvent, BlockBreakEvent, BlockFromToEvent, BlockPlaceEvent,
    DialogClickActionEvent, EntityCombustEvent, EntityDamageByEntityEvent, EntityDamageEvent,
    EntityDeathEvent, EntityExhaustionEvent, EntityPickupItemEvent, EntityTargetLivingEntityEvent,
    EventData, EventHandler, ExtensionEvent, FailureVerdict, FoodLevelChangeEvent, HandlerOptions,
    HandlerPriority, InteractAction, InventoryClickEvent, InventoryCloseEvent, InventoryDragEvent,
    InventoryOpenEvent, InventoryPickupItemEvent, ItemMergeEvent, ItemSpawnEvent,
    PlayerBucketEmptyEvent, PlayerBucketFillEvent, PlayerChangedWorldEvent, PlayerChatEvent,
    PlayerCommandSendEvent, PlayerDeathEvent, PlayerDropItemEvent, PlayerInteractEntityEvent,
    PlayerInteractEvent, PlayerInteractUnknownEntityEvent, PlayerItemConsumeEvent, PlayerJoinEvent,
    PlayerLeaveEvent, PlayerLoginEvent, PlayerMoveEvent, PlayerResourcePackStatusEvent,
    PlayerRespawnEvent, PlayerSpawnLocationEvent, PlayerSwapHandsEvent, PlayerTeleportEvent,
    PlayerToggleSneakEvent, ProjectileLaunchEvent, SEND_COMMANDS, ServerListPingEvent,
    VehicleDamageEvent, VehicleDestroyEvent, VehicleEnterEvent, VehicleExitEvent,
    event_item_entity,
};
use strawberry_plugin_api::events::{ListedPlayer, listed_players, set_listed_players};
use strawberry_plugin_api::events_wit::EntityInteractionAction;
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::common::Hand;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Context, DamageType, Player, Result, Server};

use super::host::{self, id_of};
use super::{Area, Game, Job, Menu, flow, menu, with_game};
use crate::data::Id;
use crate::edition;
use crate::geom::{self, Level, Spot};
use crate::spectate::Stop;

/// Who may change the world (as in the original game: its operators and admins).
pub const BUILD_NODE: &str = "backrooms-demo:build";
/// How far a spectator may drift from the member he watches before he is put back.
const SPECTATOR_REACH: f64 = 12.0;

const fn options(
    priority: HandlerPriority,
    blocking: bool,
    on_failure: FailureVerdict,
) -> HandlerOptions {
    HandlerOptions {
        priority,
        blocking,
        ignore_cancelled: false,
        on_failure,
    }
}

/// NBT tag type of a byte array.
const TAG_BYTE_ARRAY: u8 = 7;
/// The leader's id (16 bytes) and the request (8 bytes).
const PAYLOAD_BYTES: usize = 24;

/// The dialog payload: one NBT tag in network form, a byte array (type 7, a big-endian `i32`
/// length, the bytes) holding the leader's id (16 bytes) and the request (8 bytes), big-endian.
/// The client keeps a button's payload as an NBT tag and sends that tag back with the click, and
/// the server refuses to show a dialog whose payload is not NBT, so raw bytes would not work.
#[must_use]
pub fn choice_payload(leader: Id, request: u64) -> Vec<u8> {
    let mut out = vec![TAG_BYTE_ARRAY];
    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    out.extend_from_slice(&(PAYLOAD_BYTES as i32).to_be_bytes());
    out.extend_from_slice(&leader.to_be_bytes());
    out.extend_from_slice(&request.to_be_bytes());
    out
}

/// Reads a payload back; anything but that exact tag is refused.
#[must_use]
pub fn parse_payload(payload: &[u8]) -> Option<(Id, u64)> {
    let (&tag, rest) = payload.split_first()?;
    let (length, bytes) = rest.split_at_checked(4)?;
    if tag != TAG_BYTE_ARRAY
        || usize::try_from(i32::from_be_bytes(length.try_into().ok()?)).ok()? != PAYLOAD_BYTES
        || bytes.len() != PAYLOAD_BYTES
    {
        return None;
    }
    let (leader, request) = bytes.split_at(16);
    Some((
        Id::from_be_bytes(leader.try_into().ok()?),
        u64::from_be_bytes(request.try_into().ok()?),
    ))
}

/// A choice from the dialog or the chest.
pub fn answer(
    g: &mut Game,
    server: &Server,
    id: Id,
    leader_choice: bool,
    leader: Id,
    request: u64,
    yes: bool,
) {
    let available: Vec<Id> = g
        .online
        .iter()
        .filter(|(_, o)| o.area == Area::Office)
        .map(|(k, _)| *k)
        .collect();
    let actions = if leader_choice {
        if leader != id {
            return;
        }
        let tick = g.tick;
        g.parties
            .leader_choice(id, request, yes, tick, &|m| available.contains(&m))
    } else {
        let online = g.online.contains_key(&id);
        g.parties.respond(id, leader, request, yes, online, &|m| {
            available.contains(&m)
        })
    };
    flow::party_actions(g, server, actions);
}

/// No unverified Bedrock session gets in. It runs before anything else of the
/// game, and a handler that fails refuses: a name alone proves nothing on Bedrock.
struct LoginRule;
impl EventHandler<PlayerLoginEvent> for LoginRule {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerLoginEvent>,
    ) -> EventData<PlayerLoginEvent> {
        let p = &event.player;
        if let Some(key) = edition::login_refusal(edition::of(p), edition::session(p)) {
            let lang = crate::lang::Lang::of_locale(&p.get_locale());
            event.kick_message = host::text(lang, key, &[]);
            event.cancelled = true;
        }
        event
    }
}

/// How the login rule is registered: blocking, and a failure denies.
pub const LOGIN_RULE_OPTIONS: HandlerOptions = HandlerOptions {
    priority: HandlerPriority::Lowest,
    blocking: true,
    ignore_cancelled: true,
    on_failure: FailureVerdict::Deny,
};

/// Puts the login rule in front of the logins.
///
/// # Errors
/// The server refused the registration.
pub fn register_login_rule(context: &Context) -> Result<()> {
    context.register_event_handler_with_options::<PlayerLoginEvent, _>(
        LoginRule,
        LOGIN_RULE_OPTIONS,
    )?;
    Ok(())
}

/// Select the first room before a two-server arrival receives its first chunks. Only the
/// authenticated join handler may choose to resume a run after this spawn.
struct SpawnLocation;
impl EventHandler<PlayerSpawnLocationEvent> for SpawnLocation {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerSpawnLocationEvent>,
    ) -> EventData<PlayerSpawnLocationEvent> {
        if super::one_server::one_server() {
            return event;
        }
        let spot = crate::start::landing_spot();
        event.spawn_pos = (spot.x, spot.y, spot.z);
        if let Some(main) = with_game(|g| g.worlds.main.clone())
            && let Some(world) = server.get_world_by_name(&main)
            && let Err(reason) = event.player.set_spawn_world(&world)
        {
            host::log_error(&format!(
                "Backrooms Demo: could not select the game spawn world ({reason:?})"
            ));
        }
        event
    }
}

/// A join whose handler overlapped game work. The tick retries the same join work.
static LATE_JOINS: LazyLock<Mutex<HashSet<Id>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub(super) fn take_late_joins(g: &mut Game, server: &Server) {
    let ids: Vec<_> = LATE_JOINS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .copied()
        .collect();
    for id in ids {
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if LATE_JOINS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id)
        {
            admitted_join(g, server, &p, id);
        }
    }
}

fn admitted_join(
    g: &mut Game,
    server: &Server,
    p: &strawberry_plugin_api::Player,
    id: Id,
) {
    // Remove an old connection before admitting a replacement with the same UUID.
    if let Some(old) = g.online.get(&id)
        && i32::try_from(p.as_entity().get_id()).ok() != Some(old.entity_id)
    {
        g.keep_run(id);
        flow::left(g, server, id);
    }
    if g.lobby.is_some() {
        flow::hide_joining(g, server, id);
        super::server_move::await_arrival(g, p);
    } else if flow::ensure_online(g, p).is_some() {
        flow::sync_visibility(g, server, id);
    }
}

struct Join;
impl EventHandler<PlayerJoinEvent> for Join {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerJoinEvent>,
    ) -> EventData<PlayerJoinEvent> {
        // No join shows "<name> joined the game" to anyone, the lobby's world in one
        // server included. First, so that no early return below brings the line back. An empty text
        // is the only way the contract offers; that it sends nothing is not documented.
        event.join_message = TextComponent::text("");
        let handled = with_game(|g| {
            // In one server a join lands in the lobby's world (its script places joiners): not the
            // game's until the lobby hands him over.
            if super::one_server::one_server()
                && !super::one_server::is_game_world(g, &event.player.get_world().get_name())
            {
                return;
            }
            // Hide strangers before either client sees the other. A network arrival waits for
            // the signed move's data, which Strawberry delivers after this blocking event.
            admitted_join(g, &server, &event.player, id_of(event.player.get_id()));
        });
        if handled.is_none() && !super::one_server::one_server() {
            LATE_JOINS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id_of(event.player.get_id()));
        }
        event
    }
}

/// Nobody reads "<name> left the game", the twin of the join's line: emptied
/// for every leave, the lobby's world in one server included. Its own handler, blocking (a
/// non-blocking handler's answer is ignored) and doing nothing else, so the leave's work stays in
/// the non-blocking [`Leave`]. That an empty text sends nothing is not documented.
struct NoLeaveLine;
impl EventHandler<PlayerLeaveEvent> for NoLeaveLine {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerLeaveEvent>,
    ) -> EventData<PlayerLeaveEvent> {
        event.leave_message = TextComponent::text("");
        event
    }
}

/// The server list tells nobody who plays. Whoever pings is nobody's partner, so the
/// game's players are taken out of the entry as hidden players are on Paper: out of the names
/// (`set_listed_players`) and out of the count. On the game server of a lobby every player is the
/// game's: no names and a count of none. In one server the entry is the lobby's: only the game's
/// players go (a lobby player's own list never shows them either, their world groups are apart);
/// with the game not loaded nobody is the game's, and the names go all the same.
struct Ping;
impl EventHandler<ServerListPingEvent> for Ping {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<ServerListPingEvent>,
    ) -> EventData<ServerListPingEvent> {
        let (listed, count) = if super::one_server::one_server() {
            let listed = listed_players();
            let count = event.num_players;
            with_game(|g| {
                let games = |id: Id| g.online.contains_key(&id);
                ping_entry(listed, count, &games, g.online.len())
            })
            // Not loaded: nobody is the game's, but the names go all the same (fails closed).
            .unwrap_or((Vec::new(), count))
        } else {
            (Vec::new(), 0)
        };
        set_listed_players(&listed);
        event.num_players = count;
        event
    }
}

/// The server list's names and count without the game's players (`games`: how many are online).
#[must_use]
pub fn ping_entry(
    mut listed: Vec<ListedPlayer>,
    count: u32,
    is_games: &dyn Fn(Id) -> bool,
    games: usize,
) -> (Vec<ListedPlayer>, u32) {
    listed.retain(|l| !is_games(id_of(l.id)));
    let games = u32::try_from(games).unwrap_or(u32::MAX);
    (listed, count.saturating_sub(games))
}

struct Leave;
impl EventHandler<PlayerLeaveEvent> for Leave {
    fn handle(
        &self,
        server: Server,
        event: EventData<PlayerLeaveEvent>,
    ) -> EventData<PlayerLeaveEvent> {
        let id = id_of(event.player.get_id());
        LATE_JOINS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&id);
        with_game(|g| {
            // A player in the lobby's world (one server) is not the game's.
            if super::one_server::one_server() && !g.online.contains_key(&id) {
                g.pack_answers.forget(id);
                return;
            }
            super::server_move::left(g, &event.player, id);
            if g.online.contains_key(&id) {
                leave_game(g, &server, &event.player, id);
            }
        });
        event
    }
}

/// His part of the game ends: a leave of the server, and in one server also his way back to the
/// lobby's world. First, while his state is whole: his run is kept (alive) or over (fallen).
pub fn leave_game(g: &mut super::Game, server: &Server, p: &strawberry_plugin_api::Player, id: Id) {
    super::runs::quit(g, p, id);
    super::worlds::left(g, p);
    super::records::left(g, p, id);
    flow::spectator_quit(g, p, id);
    flow::left(g, server, id);
    // The suit is the game's; the next join puts it on again.
    super::suit::take_off(p);
    // So is the end's white screen.
    super::city_end::white_screen_off(p);
    // And the map on Tab; it goes with his kept seat.
    super::tab_map::left(g, p, id);
}

/// A world change out of the game's worlds ends a paid respawn's invulnerability (another plugin's
/// teleport could take him out of them). The game's own moves between its main world and a group's
/// Level 37 world keep it. Any change away from the main world ends a red state.
struct ChangedWorld;
impl EventHandler<PlayerChangedWorldEvent> for ChangedWorld {
    fn handle(
        &self,
        server: Server,
        event: EventData<PlayerChangedWorldEvent>,
    ) -> EventData<PlayerChangedWorldEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        let to = event.to_world.get_name();
        with_game(|g| {
            if to != g.worlds.main && !crate::instances::is_group_world(&to) {
                super::death::drop_invulnerability(g, &event.player, id);
            }
            // Level 0 is only in the main world: out of it, he is red no more, whatever his new
            // coordinates read as.
            if to != g.worlds.main {
                super::level0::end_red(g, &server, id, "changed world");
            }
            super::drops::sync(g, &server, id);
        });
        event
    }
}

/// Moves, and the office's wrong wall.
struct Move;
impl EventHandler<PlayerMoveEvent> for Move {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerMoveEvent>,
    ) -> EventData<PlayerMoveEvent> {
        let id = id_of(event.player.get_id());
        with_game(|g| {
            if g.pending_joins.contains_key(&id) {
                event.cancelled = true;
                return;
            }
            if event.cancelled || g.online.get(&id).is_none_or(|o| o.teleport_pending) {
                return;
            }
            let ((fx, _, fz), (tx, ty, tz)) = (event.from_position, event.to_position);
            let area = Area::at(tx, ty, tz);
            let before = g.area(id);
            g.set_area(id, area);
            if let Some(o) = g.online.get_mut(&id) {
                o.pos = (tx, ty, tz);
            }
            flow::fake_moved(g, id, event.from_position, event.to_position);
            if g.is_fallen(id) && !g.spectators.is_spectating(id) {
                // A fallen player on his bar sets off nothing of the game.
                return;
            }
            if let Some(watch) = g.spectators.get(id) {
                // A spectator sets off nothing of the game. A move that ends outside his stop, or
                // more than 12 blocks from the member he watches, puts him back on the next tick.
                let near = |t: &Player| {
                    let (px, py, pz) = t.get_position();
                    (tx - px).powi(2) + (ty - py).powi(2) + (tz - pz).powi(2)
                        <= SPECTATOR_REACH * SPECTATOR_REACH
                };
                let target = watch.target.and_then(|t| flow::player(&server, t));
                if area.stop() != Some(watch.stop) || target.is_some_and(|t| !near(&t)) {
                    if let Some(o) = g.online.get_mut(&id) {
                        o.teleport_pending = true;
                    }
                    g.later(1, Job::Spectate { id });
                }
                return;
            }
            // The map on Tab, drawn again only when a cell opens or the level changes.
            let (cx, _, cz) = geom::block_of(tx, ty, tz);
            super::tab_map::moved(g, &event.player, id, area, (cx, cz));
            // On a vent's cover, in its duct, or out of it.
            super::crawl::moved(g, &event.player, id, (tx, ty, tz));
            if area == Area::Office {
                if geom::is_office_noclip(tx, ty, tz) {
                    flow::queue_noclip(g, id);
                }
                return;
            }
            if let Some(level) = area.level()
                && g.unavailable(level)
            {
                // A level being rebuilt takes nobody in: he is moved out.
                event.cancelled = true;
                if let Some(o) = g.online.get_mut(&id) {
                    o.teleport_pending = true;
                }
                g.story(id).reset_level_session(level);
                g.later(1, Job::Exit { id });
                return;
            }
            let (bx, by, bz) = geom::block_of(tx, ty, tz);
            match area.level() {
                Some(Level::L4) => {
                    // Through his party's open exit, into its dark lobby, he is at the
                    // stair's foot, facing the same way.
                    if super::level4::exit_open(g, id) {
                        let look = (event.player.get_yaw(), event.player.get_pitch());
                        if let Some(spot) =
                            super::level4::through_the_door(g, id, (tx, ty, tz), look)
                        {
                            // The stair's foot is his checkpoint now.
                            flow::reach_checkpoint(g, id, Stop::Level(Level::L4), 1);
                            defer(g, id, spot, false, None);
                            return;
                        }
                        if geom::is_l4_completion_room(tx, ty, tz) {
                            // The skywalk lobby is his checkpoint now.
                            flow::reach_checkpoint(g, id, Stop::Level(Level::L4), 2);
                            flow::complete_l4_escape(g, &server, id);
                            return;
                        }
                    }
                }
                Some(Level::L37) => {
                    if !g.boats.riding(id) {
                        let blocked = geom::blocked_gate((fx, fz), (tx, tz), g.valve_progress(id));
                        if blocked != 0 {
                            if geom::blocked_gate((fx, fz), (fx, fz), g.valve_progress(id)) == 0 {
                                cancel_l37_move(g, &mut event, id, before);
                            } else {
                                recover_l37_gate(g, &mut event, id);
                            }
                            flow::warn_gate(g, &event.player, id, blocked);
                            return;
                        }
                        if geom::is_l37_dangerous_water(bx, by, bz)
                            && super::survival::has_murky_biome(&event.player, (bx, by, bz))
                        {
                            cancel_l37_move(g, &mut event, id, before);
                            flow::queue_water_recovery(g, id, false);
                            flow::warn_water(g, &event.player, id);
                            return;
                        }
                    }
                    flow::try_final_transition(g, &server, id, tx, tz);
                    flow::l37_hints(g, &event.player, id, tx, tz);
                }
                Some(Level::L0) => {
                    // The hole and its check, the dead man's door and room, the red zones.
                    if let super::level0::Moved::Handled =
                        super::level0::moved(g, &server, &mut event, id, (bx, by, bz))
                    {
                        return;
                    }
                }
                Some(Level::L188) => {
                    // On foot over the line on the skywalk, Level 4 into Level 188.
                    if super::city::crossing(before, area)
                        && !super::city::walked_in(g, &event.player, id)
                    {
                        event.cancelled = true;
                        g.set_area(id, before);
                        if let Some(o) = g.online.get_mut(&id) {
                            o.pos = event.from_position;
                        }
                        return;
                    }
                    // The city's checkpoints are reached on foot.
                    let stop = Stop::Level(Level::L188);
                    if let Some(index) = crate::kit::checkpoint_at(stop, (bx, by, bz)) {
                        flow::reach_checkpoint(g, id, stop, index);
                    }
                    // The circle, the fall and the end.
                    if super::city_end::moved(g, &server, &mut event, id) {
                        return;
                    }
                }
                _ => {}
            }
            // A drop into a pit of the Dark is the way on, never a fall to be rescued;
            // Until his whole party reached the pits, he waits on the rim.
            if area == Area::Section(geom::Section::EchoMaze) {
                match flow::maze_moved(g, id, tx, ty, tz) {
                    flow::Pit::No => {}
                    flow::Pit::Goes => return,
                    flow::Pit::Waits { rim, new } => {
                        event.player.set_velocity((0.0, 0.0, 0.0));
                        event.player.as_entity().set_fall_distance(0.0);
                        event.to_position = rim;
                        g.set_area(id, Area::at(rim.0, rim.1, rim.2));
                        if let Some(o) = g.online.get_mut(&id) {
                            o.pos = rim;
                        }
                        if new {
                            super::one_stop::waiting_bar(g, &event.player, id);
                        }
                        return;
                    }
                }
            }
            if ty < geom::fall_rescue_y(tx) {
                let spot = if let Area::Section(section) = area {
                    section.entry()
                } else if area == Area::Elsewhere && tz < 0.0 {
                    geom::office_spawn()
                } else {
                    // Out of his own level, back at his party's last checkpoint there.
                    match geom::level_for_fall_rescue(tx) {
                        Some(level) if area.level() == Some(level) => {
                            flow::checkpoint(g, id, Stop::Level(level))
                        }
                        level => geom::level_spawn(level.unwrap_or(Level::L0)),
                    }
                };
                defer(g, id, spot, true, None);
            }
        });
        event
    }
}

/// Shift on a vent's cover lays him down, shift again there stands him up; anywhere
/// else it is the normal sneak. It runs after the sneak (non-blocking): the pose is set then.
struct Sneak;
impl EventHandler<PlayerToggleSneakEvent> for Sneak {
    fn handle(
        &self,
        _server: Server,
        event: EventData<PlayerToggleSneakEvent>,
    ) -> EventData<PlayerToggleSneakEvent> {
        if event.cancelled || !event.is_sneaking {
            return event;
        }
        let id = id_of(event.player.get_id());
        with_game(|g| super::crawl::sneaked(g, &event.player, id, event.is_sneaking));
        event
    }
}

fn cancel_l37_move(g: &mut Game, event: &mut EventData<PlayerMoveEvent>, id: Id, before: Area) {
    event.cancelled = true;
    g.set_area(id, before);
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = event.from_position;
    }
}

/// Return a player already beyond a closed gate by changing the move's destination, as in
/// Paper's `PlayerMoveEvent#setTo`. Clear momentum and keep his rotation.
fn recover_l37_gate(g: &mut Game, event: &mut EventData<PlayerMoveEvent>, id: Id) {
    let spot = flow::l37_recovery_spot(g, id, event.player.get_yaw(), event.player.get_pitch());
    event.player.set_velocity((0.0, 0.0, 0.0));
    event.player.as_entity().set_fall_distance(0.0);
    event.to_position = (spot.x, spot.y, spot.z);
    g.set_area(id, Area::at(spot.x, spot.y, spot.z));
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = event.to_position;
    }
}

/// A teleport asked for by a move handler that must face a fixed way (the Level 4 corridor) or that
/// the original game made asynchronously (the fall rescue) runs on the next tick: a changed
/// destination of the move event keeps the client's rotation, as the event carries none. Until then
/// the player's moves are not looked at.
fn defer(g: &mut Game, id: Id, spot: Spot, stop: bool, then: Option<Job>) {
    if let Some(o) = g.online.get_mut(&id) {
        o.teleport_pending = true;
    }
    g.later(
        1,
        Job::Teleport {
            id,
            spot,
            stop,
            then: then.map(Box::new),
        },
    );
}

/// Teleports and the arrival handlers.
struct Teleport;
impl EventHandler<PlayerTeleportEvent> for Teleport {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerTeleportEvent>,
    ) -> EventData<PlayerTeleportEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        with_game(|g| {
            // The game's own teleports arrive nested (the game is locked) and pass; any other
            // teleport of a spectator (the spectator menu's "teleport to player") is cancelled.
            if g.pending_joins.contains_key(&id) || g.spectators.is_spectating(id) {
                event.cancelled = true;
                return;
            }
            // A fallen player on his bar: the bar's own seat may move him; no arrival follows.
            if g.is_fallen(id) {
                return;
            }
            let (tx, ty, tz) = event.to_position;
            let Some(level) = Area::at(tx, ty, tz).level() else {
                return;
            };
            if g.unavailable(level) {
                event.cancelled = true;
                host::say(
                    &event.player,
                    g.lang(id),
                    "backrooms.reset.unavailable",
                    &[],
                );
                return;
            }
            // Level 0 is open to everyone: a new player's join puts him at its spawn.
            if !crate::start::may_enter_level(&g.progress(id), level) {
                event.cancelled = true;
                host::say(
                    &event.player,
                    g.lang(id),
                    "backrooms.previous_level_required",
                    &[],
                );
                return;
            }
            g.set_area(id, Area::Level(level));
            g.later(
                1,
                Job::Arrival {
                    id,
                    level,
                    ambient: false,
                },
            );
        });
        event
    }
}

/// Interactions: the gate charge, the nodes.
struct Interact;
impl EventHandler<PlayerInteractEvent> for Interact {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerInteractEvent>,
    ) -> EventData<PlayerInteractEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let right = matches!(
            event.action,
            InteractAction::RightClickAir | InteractAction::RightClickBlock
        );
        if !right {
            return event;
        }
        let p = &event.player;
        let id = id_of(p.get_id());
        let clicked = event.clicked_pos.map(|b| (b.x, b.y, b.z));
        let cancel = with_game(|g| {
            flow::ensure_online(g, p);
            let tick = g.tick;
            // One click fires once per hand, as in Paper, and the plugin API's event carries no
            // hand (Paper `getHand`): the second hand's copy in the same tick gets the first's answer.
            if let Some((t, pos, cancelled)) = g.online.get(&id).and_then(|o| o.last_click)
                && t == tick
                && pos == clicked
            {
                return cancelled;
            }
            let cancelled = interact(g, &server, p, id, event.action, clicked);
            if let Some(o) = g.online.get_mut(&id) {
                o.last_click = Some((tick, clicked, cancelled));
            }
            if cancelled && let Some(pos) = clicked {
                flow::fake_touched(g, id, pos);
            }
            cancelled
        });
        if cancel == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

fn interact(
    g: &mut Game,
    server: &Server,
    p: &Player,
    id: Id,
    action: InteractAction,
    clicked: Option<(i32, i32, i32)>,
) -> bool {
    if g.spectators.is_spectating(id) {
        return true;
    }
    // A thing on a table of the city (its desk, or the thing in his sight).
    if super::city_end::touched(g, p, id, clicked) {
        return true;
    }
    if let Some(pos) = clicked {
        let area = g.area(id);
        // The Manila Room's table. The first click lifts the paper and the key under
        // it is the party's; a click after that reads the paper (below).
        if super::level0::table_clicked(g, server, p, id, pos) {
            return true;
        }
        // A note read is found by his party; it opens as its sheet of paper
        // (the Manila Room's table; the camp's three notes; the survey's notice).
        if let Some(note) = super::notebook::found_at(g, id, area, pos) {
            super::notebook::show_note(g, p, id, note, false);
            return true;
        }
        // The city's doors, and the cases in the rooms behind them.
        if super::city_doors::clicked(g, server, p, id, pos) {
            return true;
        }
        // The survey's cases in the city.
        if super::city::clicked(g, p, id, pos) {
            return true;
        }
        // The cords of the Central Courtyard's fronts.
        if super::city_windows::clicked(g, server, p, id, pos) {
            return true;
        }
        // Level 4's notes, cases, cords and doors.
        if super::level4::interact(g, server, p, id, pos) {
            return true;
        }
    }
    // A wind-up clock in the hand is set down on the floor.
    if super::survey::use_item(g, server, p, id, clicked) {
        return true;
    }
    let node = clicked.and_then(|(x, y, z)| geom::node_at(x, y, z));
    // A valve a lock holds does not turn.
    if let Some((Level::L37, node)) = node
        && let Some(why) = super::survey::valve_blocked(g, id, node)
    {
        host::bar_text(p, g.lang(id), why, &[]);
        host::sound_at(p, Sound::BlockNoteBlockBass, 0.6, 0.6);
        return true;
    }
    if node.is_none() && super::boats::use_stored(g, server, p, id) {
        return true;
    }
    let held = p.get_item_in_hand(Hand::Right);
    if let Some(stack) = &held
        && flow::wind_charge(g, p, id, stack)
    {
        return true;
    }
    if action == InteractAction::RightClickAir {
        return false;
    }
    let Some((x, y, z)) = clicked else {
        return false;
    };
    if let Some(station) = crate::juice::station_at(x, y, z)
        && super::survival::station_click(g, p, id, station)
    {
        return true;
    }
    // A barrel, lever or desk of the levels that is not one of the game's own: opening or flipping
    // it would change the world every group shares.
    if node.is_none()
        && crate::palette::changes_the_world(g.template.block_at(x, y, z))
        && !may_build(p)
    {
        return true;
    }
    let Some((level, node)) = node else {
        return false;
    };
    flow::click_node(g, server, p, id, level, node);
    true
}

/// A spectator opens nothing and uses no entity (vanilla spectators can look into chests). A
/// nested event (the game's own menu, opened while the game is locked) is not a spectator's.
fn spectating(id: Id) -> bool {
    with_game(|g| g.spectators.is_spectating(id) || g.is_fallen(id)).unwrap_or(false)
}

/// The game's wind charge is used from the main hand only (the interact event names no
/// hand): it never goes to the off hand by the swap key, nor anything to the off hand while one is
/// held.
struct SwapHands;
impl EventHandler<PlayerSwapHandsEvent> for SwapHands {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerSwapHandsEvent>,
    ) -> EventData<PlayerSwapHandsEvent> {
        let p = &event.player;
        if !super::one_server::ours(id_of(p.get_id())) {
            return event;
        }
        let main = p.get_item_in_hand(Hand::Right);
        let off = p.get_inventory().get_off_hand();
        if [main, off]
            .iter()
            .flatten()
            .any(|s| host::has_tag(s, host::TAG_WIND_CHARGE))
        {
            event.cancelled = true;
        }
        event
    }
}

/// The game launches no projectile (the charge sets the player's velocity), so any a
/// player of the game launches is a vanilla throw (a wind charge from the off hand), which would
/// push players and flip doors: refused.
struct Launch;
impl EventHandler<ProjectileLaunchEvent> for Launch {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<ProjectileLaunchEvent>,
    ) -> EventData<ProjectileLaunchEvent> {
        if with_game(|g| flow::launch_refused(g, event.shooter_id)) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

/// Only a boat's owner may enter it, even with a client that sends the entity's id unseen.
struct BoatEnter;
impl EventHandler<VehicleEnterEvent> for BoatEnter {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<VehicleEnterEvent>,
    ) -> EventData<VehicleEnterEvent> {
        with_game(|g| {
            if !super::boats::may_enter(g, event.vehicle_id, event.entered_id) {
                event.cancelled = true;
            } else if let Some(owner) = g.boats.owner_of(event.vehicle_id) {
                g.boats.set_ridden(owner, true);
            }
        });
        event
    }
}

struct BoatExit;
impl EventHandler<VehicleExitEvent> for BoatExit {
    fn handle(
        &self,
        _server: Server,
        event: EventData<VehicleExitEvent>,
    ) -> EventData<VehicleExitEvent> {
        with_game(|g| {
            if let Some(owner) = g.boats.owner_of(event.vehicle_id) {
                g.boats.set_ridden(owner, false);
            }
        });
        event
    }
}

/// A boat takes no damage (a hit or its destruction); its owner's hit stores it.
struct BoatHit;
impl EventHandler<VehicleDamageEvent> for BoatHit {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<VehicleDamageEvent>,
    ) -> EventData<VehicleDamageEvent> {
        with_game(|g| {
            if g.boats.owner_of(event.vehicle_id).is_some() {
                event.cancelled = true;
                super::boats::hit(g, &server, &event);
            }
        });
        event
    }
}

struct BoatDestroy;
impl EventHandler<VehicleDestroyEvent> for BoatDestroy {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<VehicleDestroyEvent>,
    ) -> EventData<VehicleDestroyEvent> {
        if with_game(|g| g.boats.owner_of(event.vehicle_id).is_some()) != Some(false) {
            event.cancelled = true;
        }
        event
    }
}

/// Level 0 and Level 37 have no hunger: nothing tires a player there (no exhaustion), so his bar
/// never drains. Nothing runs per tick for it.
struct Exhaustion;
impl EventHandler<EntityExhaustionEvent> for Exhaustion {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityExhaustionEvent>,
    ) -> EventData<EntityExhaustionEvent> {
        let stop = with_game(|g| {
            g.by_entity
                .get(&event.entity_id)
                .map(|id| g.area(*id).stop())
        })
        .flatten();
        // A player of the game: none in the quiet levels, the sanity rate in Level 4.
        if let Some(stop) = stop {
            match crate::juice::exhaustion_in(stop, event.exhaustion) {
                None => event.cancelled = true,
                Some(e) => event.exhaustion = e,
            }
        }
        event
    }
}

/// ... and no food change lowers his bar there (any other way down).
struct FoodChange;
impl EventHandler<FoodLevelChangeEvent> for FoodChange {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<FoodLevelChangeEvent>,
    ) -> EventData<FoodLevelChangeEvent> {
        // The kit's food policy: in a stop with no hunger the bar never goes below full.
        let proposed = event.food_level;
        if proposed < crate::juice::FULL_FOOD
            && with_game(|g| {
                g.by_entity.get(&event.entity_id).is_some_and(|id| {
                    !crate::juice::food_policy().food_change(g.area(*id).stop(), proposed)
                })
            })
            .unwrap_or(false)
        {
            event.cancelled = true;
        }
        event
    }
}

/// The server fires its consume event when a drink starts (Paper: when it ends), for every
/// right-click with any item. Only the juice matters; nothing is cancelled.
struct Consume;
impl EventHandler<PlayerItemConsumeEvent> for Consume {
    fn handle(
        &self,
        _server: Server,
        event: EventData<PlayerItemConsumeEvent>,
    ) -> EventData<PlayerItemConsumeEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if host::same_item(&event.item_name, crate::survival::JUICE_ITEM) {
            let id = id_of(event.player.get_id());
            with_game(|g| super::survival::drink_started(g, &event.player, id, &event.item_name));
        }
        event
    }
}

/// A stalker's hit lands only on its hunted owner, and then it is deadly.
struct StalkerHit;
impl EventHandler<EntityDamageByEntityEvent> for StalkerHit {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityDamageByEntityEvent>,
    ) -> EventData<EntityDamageByEntityEvent> {
        with_game(|g| {
            let Some(owner) = g.stalkers.owner_of(event.damager_id) else {
                return;
            };
            let target = g.by_entity.get(&event.entity_id).copied();
            // Not through a wall.
            if crate::stalker::may_strike(owner, g.stalkers.hunting(owner), target)
                && super::stalker::open_to_owner(g, owner)
            {
                event.cancelled = false;
                event.damage = 1_000.0;
                super::creature::strike(g, owner);
            } else {
                event.cancelled = true;
            }
        });
        event
    }
}

/// A stalker targets only its hunted owner.
struct StalkerTarget;
impl EventHandler<EntityTargetLivingEntityEvent> for StalkerTarget {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityTargetLivingEntityEvent>,
    ) -> EventData<EntityTargetLivingEntityEvent> {
        with_game(|g| {
            let Some(owner) = g.stalkers.owner_of(event.entity_id) else {
                return;
            };
            let target = event.target_id.and_then(|t| g.by_entity.get(&t).copied());
            if !crate::stalker::may_strike(owner, g.stalkers.hunting(owner), target) {
                event.cancelled = true;
            }
        });
        event
    }
}

/// A stalker does not burn.
struct StalkerFire;
impl EventHandler<EntityCombustEvent> for StalkerFire {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityCombustEvent>,
    ) -> EventData<EntityCombustEvent> {
        if with_game(|g| g.stalkers.owner_of(event.entity_id).is_some()) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

/// A stalker's death: its state goes.
struct StalkerDeath;
impl EventHandler<EntityDeathEvent> for StalkerDeath {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityDeathEvent>,
    ) -> EventData<EntityDeathEvent> {
        with_game(|g| {
            if let Some(owner) = g.stalkers.owner_of(event.entity_id) {
                event.dropped_exp = 0;
                if let Some(s) = g.stalkers.by_owner.remove(&owner) {
                    g.stalkers.owners.remove(&s.entity_id);
                }
            }
        });
        event
    }
}

/// Drops: the game's items, the stored boat included.
struct Drop;
impl EventHandler<PlayerDropItemEvent> for Drop {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerDropItemEvent>,
    ) -> EventData<PlayerDropItemEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        // A stray piece of the suit is not thrown; the tick after, it is taken away.
        if super::suit::loose(event_item_entity().as_ref()) {
            event.cancelled = true;
            with_game(|g| g.later(1, Job::Suit { id }));
            return event;
        }
        if with_game(|g| {
            g.pending_joins.contains_key(&id) || super::drops::dropped(g, &server, &event, id)
        })
        .unwrap_or(true)
        {
            event.cancelled = true;
        }
        event
    }
}

/// Pickups of owned drops.
struct Pickup;
impl EventHandler<EntityPickupItemEvent> for Pickup {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<EntityPickupItemEvent>,
    ) -> EventData<EntityPickupItemEvent> {
        // A piece of the suit lying loose is nobody's to pick up; it goes.
        let item = event_item_entity();
        if super::suit::loose(item.as_ref()) {
            event.cancelled = true;
            if let Some(item) = item {
                item.remove();
            }
            return event;
        }
        if super::drops::pickup_refused(item.as_ref(), event.entity_id) {
            event.cancelled = true;
        }
        event
    }
}

/// No piece of the suit is ever spawned as an item (a death that throws a worn piece
/// down, or anything else): it is only ever worn.
struct SuitSpawn;
impl EventHandler<ItemSpawnEvent> for SuitSpawn {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<ItemSpawnEvent>,
    ) -> EventData<ItemSpawnEvent> {
        if super::suit::loose(event_item_entity().as_ref()) {
            event.cancelled = true;
        }
        event
    }
}

/// No hopper takes an owned drop.
struct HopperPickup;
impl EventHandler<InventoryPickupItemEvent> for HopperPickup {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<InventoryPickupItemEvent>,
    ) -> EventData<InventoryPickupItemEvent> {
        if with_game(|g| g.drops.owned(event.item_entity_id)) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

/// An owned drop keeps to itself.
struct Merge;
impl EventHandler<ItemMergeEvent> for Merge {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<ItemMergeEvent>,
    ) -> EventData<ItemMergeEvent> {
        let (a, b) = (event.entity_id, event.target_id);
        if with_game(|g| g.drops.owned(a) || g.drops.owned(b)) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

/// A right click on an entity the server does not have: npc-lite's figures. Level 0's dead man is
/// the game's; npc-lite answers for its others itself.
struct InteractUnknown;
impl EventHandler<PlayerInteractUnknownEntityEvent> for InteractUnknown {
    fn handle(
        &self,
        server: Server,
        event: EventData<PlayerInteractUnknownEntityEvent>,
    ) -> EventData<PlayerInteractUnknownEntityEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if event.cancelled || matches!(event.action, EntityInteractionAction::Attack) {
            return event;
        }
        let p = &event.player;
        let id = id_of(p.get_id());
        with_game(|g| {
            if g.spectators.is_spectating(id) || g.is_fallen(id) {
                return;
            }
            super::level0::dead_man_clicked(g, &server, p, id, event.entity_id);
        });
        event
    }
}

struct InteractEntity;
impl EventHandler<PlayerInteractEntityEvent> for InteractEntity {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerInteractEntityEvent>,
    ) -> EventData<PlayerInteractEntityEvent> {
        let p = &event.player;
        let id = id_of(p.get_id());
        if event.cancelled || !super::one_server::ours(id) {
            return event;
        }
        let cancel = with_game(|g| {
            g.spectators.is_spectating(id) || g.is_fallen(id)
                || (!matches!(event.action, EntityInteractionAction::Attack)
                    && (super::level0::dead_man_clicked(g, &server, p, id, event.entity_id)
                        || super::survey::clicked_entity(g, &server, p, id, event.entity_id)))
        });
        if cancel == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

struct InventoryOpen;
impl EventHandler<InventoryOpenEvent> for InventoryOpen {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<InventoryOpenEvent>,
    ) -> EventData<InventoryOpenEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if spectating(id_of(event.player.get_id())) {
            event.cancelled = true;
        }
        event
    }
}

/// Drowning in Level 37, the office wall (a suffocation hit inside it), and a fall into a pit of
/// the Dark and on into Level 37's pool.
struct Damage;
impl EventHandler<EntityDamageEvent> for Damage {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<EntityDamageEvent>,
    ) -> EventData<EntityDamageEvent> {
        with_game(|g| {
            // A boat or a stalker takes no damage.
            if g.stalkers.owner_of(event.entity_id).is_some()
                || g.boats.owner_of(event.entity_id).is_some()
            {
                event.cancelled = true;
                return;
            }
            if !matches!(
                event.damage_type,
                DamageType::InWall | DamageType::Drown | DamageType::Fall
            ) {
                return;
            }
            let Some(&id) = g.by_entity.get(&event.entity_id) else {
                return;
            };
            let area = g.area(id);
            if matches!(event.damage_type, DamageType::Fall) {
                // The drop into a pit and the fall into Level 37's pool hurt nobody.
                let falling_in = g
                    .online
                    .get(&id)
                    .is_some_and(|o| g.tick < o.fall_safe_until);
                if area == Area::Section(geom::Section::EchoMaze) || falling_in {
                    event.cancelled = true;
                }
                return;
            }
            let Some(p) = flow::player(&server, id) else {
                return;
            };
            match (event.damage_type, area) {
                (DamageType::InWall, Area::Office) => {
                    event.cancelled = true;
                    flow::queue_noclip(g, id);
                }
                (DamageType::Drown, Area::Level(Level::L37)) => {
                    if p.get_health() - event.damage > 0.0 {
                        event.cancelled = false;
                    } else {
                        // Swimming in clean water or waiting at the exit cannot end a run.
                        event.cancelled = true;
                        let pos = p.get_position();
                        if crate::survival::in_dirty_water(pos)
                            && super::survival::has_murky_biome(
                                &p,
                                geom::block_of(pos.0, pos.1, pos.2),
                            )
                        {
                            flow::queue_water_recovery(g, id, true);
                        }
                    }
                }
                _ => {}
            }
        });
        event
    }
}

fn may_build(p: &Player) -> bool {
    p.has_permission(BUILD_NODE)
}

struct Break;
impl EventHandler<BlockBreakEvent> for Break {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<BlockBreakEvent>,
    ) -> EventData<BlockBreakEvent> {
        if let Some(p) = &event.player
            && !super::one_server::ours(id_of(p.get_id()))
        {
            return event;
        }
        if let Some(p) = &event.player
            && !may_build(p)
        {
            event.cancelled = true;
            let b = event.block_pos;
            with_game(|g| flow::fake_touched(g, id_of(p.get_id()), (b.x, b.y, b.z)));
        }
        event
    }
}

struct Place;
impl EventHandler<BlockPlaceEvent> for Place {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<BlockPlaceEvent>,
    ) -> EventData<BlockPlaceEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if !may_build(&event.player) {
            event.cancelled = true;
        }
        event
    }
}

struct BucketEmpty;
impl EventHandler<PlayerBucketEmptyEvent> for BucketEmpty {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerBucketEmptyEvent>,
    ) -> EventData<PlayerBucketEmptyEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if !may_build(&event.player) {
            event.cancelled = true;
        }
        event
    }
}

struct BucketFill;
impl EventHandler<PlayerBucketFillEvent> for BucketFill {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerBucketFillEvent>,
    ) -> EventData<PlayerBucketFillEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if !may_build(&event.player) {
            event.cancelled = true;
        }
        event
    }
}

/// Liquids do not flow, except water between two cells of Level 37's designed water.
struct Flow;
impl EventHandler<BlockFromToEvent> for Flow {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<BlockFromToEvent>,
    ) -> EventData<BlockFromToEvent> {
        let (f, t) = (event.from_pos, event.to_pos);
        if !(geom::is_l37_designed_water(f.x, f.z) && geom::is_l37_designed_water(t.x, t.z)) {
            event.cancelled = true;
        }
        event
    }
}

/// Party chat: a line reaches only the sender's session (Paper's `AsyncChatEvent#viewers()`);
/// the console still logs every line. With the game not loaded the line reaches the sender
/// alone, so it never goes to strangers.
struct PartyChat;
impl EventHandler<PlayerChatEvent> for PartyChat {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerChatEvent>,
    ) -> EventData<PlayerChatEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if event.cancelled {
            return event;
        }
        let id = id_of(event.player.get_id());
        let members = with_game(|g| g.chat_recipients(id)).unwrap_or_else(|| vec![id]);
        event.recipients = members
            .into_iter()
            .filter_map(|m| flow::player(&server, m))
            .collect();
        event
    }
}

/// Vanilla commands off for players: only the game's commands run; anything else gets vanilla's
/// unknown-command answer. Staff (`backrooms-demo:admin`) keep every command.
struct Commands;
impl EventHandler<PlayerCommandSendEvent> for Commands {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<PlayerCommandSendEvent>,
    ) -> EventData<PlayerCommandSendEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        if event.cancelled
            || crate::rules::command_allowed(&event.command, false)
            || event.player.has_permission(super::commands::ADMIN_NODE)
        {
            return event;
        }
        event.cancelled = true;
        event
            .player
            .send_system_message(host::unknown_command(&event.command), false);
        event
    }
}

/// The command tree a player gets holds only the commands he may run, so tab completion offers
/// no vanilla command (Paper's `PlayerCommandSendEvent`). Called with the game's lock released.
fn command_tree(_server: Server, event: &ExtensionEvent) {
    let Some(p) = event.player() else { return };
    if p.has_permission(super::commands::ADMIN_NODE) {
        return;
    }
    // The lobby's `/continue` only in the lobby's world (one server); the tree is sent
    // again when he moves between the two (`one_server`).
    let in_lobby = !super::one_server::ours(id_of(p.get_id()));
    let keep: Vec<String> = event
        .commands()
        .into_iter()
        .filter(|c| crate::rules::in_tree(c, in_lobby))
        .collect();
    event.set_commands(&keep);
}

/// A death: with a living partner in the stop the player spectates; otherwise dying in the
/// Backrooms leaves them, the temporary items first.
struct Death;
impl EventHandler<PlayerDeathEvent> for Death {
    fn handle(
        &self,
        server: Server,
        event: EventData<PlayerDeathEvent>,
    ) -> EventData<PlayerDeathEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        with_game(|g| flow::died(g, &server, &event.player, id));
        event
    }
}

/// A respawn: never on top of the world spawn's column (its roof), and never Level 0's start (a
/// death begins no run): a fallen player where he died (his bar follows), a spectator
/// beside his party, anyone else (no run to fall in) in the office's room, for the tick before the
/// lobby takes him (`Job::DiedOutside`).
struct Respawn;
impl EventHandler<PlayerRespawnEvent> for Respawn {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<PlayerRespawnEvent>,
    ) -> EventData<PlayerRespawnEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        // The game is held only for the lookup; the world handle is asked of the server after.
        let found = with_game(|g| {
            flow::respawned(g, id);
            let spot = flow::respawn_spot(g, id);
            let world = super::worlds::respawn_world(g, id, (spot.x, spot.y, spot.z));
            (spot, world)
        });
        // Blocking: the engine puts him at this spot itself, so no other client sees him at the
        // world spawn for a tick.
        if let Some((spot, Some(name))) = found
            && let Some(world) = server.get_world_by_name(&name)
        {
            event.respawned_world = world;
            event.position = (spot.x, spot.y, spot.z);
            event.yaw = spot.yaw;
            event.pitch = spot.pitch;
        }
        event
    }
}

struct Click;
impl EventHandler<InventoryClickEvent> for Click {
    fn handle(
        &self,
        server: Server,
        mut event: EventData<InventoryClickEvent>,
    ) -> EventData<InventoryClickEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        // A click on a piece of the suit, or with one on the cursor: Curse of Binding
        // keeps the worn one in its slot; the tick after, any piece elsewhere is taken away.
        if [&event.clicked_item, &event.cursor]
            .into_iter()
            .flatten()
            .any(super::suit::is_piece)
        {
            with_game(|g| g.later(1, Job::Suit { id }));
        }
        let raw = event.raw_slot;
        if with_game(|g| menu::click(g, &server, &event.player, id, raw)) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

struct Drag;
impl EventHandler<InventoryDragEvent> for Drag {
    fn handle(
        &self,
        _server: Server,
        mut event: EventData<InventoryDragEvent>,
    ) -> EventData<InventoryDragEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        if with_game(|g| g.online.get(&id).is_some_and(|o| o.menu == Menu::Travel)) == Some(true) {
            event.cancelled = true;
        }
        event
    }
}

struct Close;
impl EventHandler<InventoryCloseEvent> for Close {
    fn handle(
        &self,
        _server: Server,
        event: EventData<InventoryCloseEvent>,
    ) -> EventData<InventoryCloseEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        with_game(|g| {
            if let Some(o) = g.online.get_mut(&id)
                && o.menu == Menu::Travel
            {
                o.menu = Menu::None;
            }
        });
        event
    }
}

/// A Bedrock client's answer to a form.
struct FormAnswer;
impl EventHandler<BedrockFormResponseEvent> for FormAnswer {
    fn handle(
        &self,
        server: Server,
        event: EventData<BedrockFormResponseEvent>,
    ) -> EventData<BedrockFormResponseEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let id = id_of(event.player.get_id());
        let data = event.response_data.as_deref();
        with_game(|g| menu::form_answer(g, &server, &event.player, id, event.form_id, data));
        event
    }
}

/// A client's answer about a resource pack: one that will not have the server's pack gets no
/// custom sound. The server's own required-pack check is the real proof.
struct PackStatus;
impl EventHandler<PlayerResourcePackStatusEvent> for PackStatus {
    fn handle(
        &self,
        _server: Server,
        event: EventData<PlayerResourcePackStatusEvent>,
    ) -> EventData<PlayerResourcePackStatusEvent> {
        let id = id_of(event.player.get_id());
        with_game(|g| g.pack_answers.answer(id, &event.pack_id, &event.status));
        event
    }
}

struct DialogClick;
impl EventHandler<DialogClickActionEvent> for DialogClick {
    fn handle(
        &self,
        server: Server,
        event: EventData<DialogClickActionEvent>,
    ) -> EventData<DialogClickActionEvent> {
        if !super::one_server::ours(id_of(event.player.get_id())) {
            return event;
        }
        let (leader_choice, yes) = match event.id.as_str() {
            "backrooms_demo:leader_invite" => (true, true),
            "backrooms_demo:leader_solo" => (true, false),
            "backrooms_demo:invite_accept" => (false, true),
            "backrooms_demo:invite_decline" => (false, false),
            _ => return event,
        };
        let Some((leader, request)) = event.payload.as_deref().and_then(parse_payload) else {
            return event;
        };
        let id = id_of(event.player.get_id());
        with_game(|g| answer(g, &server, id, leader_choice, leader, request, yes));
        event
    }
}

/// Registers every handler with its priority.
///
/// # Errors
/// A registration the server refused.
pub fn register(context: &Context) -> Result<()> {
    use FailureVerdict::{Allow, Deny};
    use HandlerPriority::{Highest, Lowest, Monitor, Normal};
    context.register_event_handler_with_options::<PlayerSpawnLocationEvent, _>(
        SpawnLocation,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerJoinEvent, _>(
        Join,
        options(Monitor, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerLeaveEvent, _>(
        Leave,
        options(Normal, false, Allow),
    )?;
    // Last, so no other plugin's line is left; it only empties the line.
    context.register_event_handler_with_options::<PlayerLeaveEvent, _>(
        NoLeaveLine,
        options(Monitor, true, Allow),
    )?;
    // Last too, so the entry sent is the one without the game's players.
    context.register_event_handler_with_options::<ServerListPingEvent, _>(
        Ping,
        options(Monitor, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerMoveEvent, _>(
        Move,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerTeleportEvent, _>(
        Teleport,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerToggleSneakEvent, _>(
        Sneak,
        options(Monitor, false, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerInteractEvent, _>(
        Interact,
        options(Lowest, true, Allow),
    )?;
    context.register_event_handler_with_options::<EntityDamageByEntityEvent, _>(
        StalkerHit,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<EntityTargetLivingEntityEvent, _>(
        StalkerTarget,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<EntityCombustEvent, _>(
        StalkerFire,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<EntityDeathEvent, _>(
        StalkerDeath,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerDropItemEvent, _>(
        Drop,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<EntityPickupItemEvent, _>(
        Pickup,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<ItemSpawnEvent, _>(
        SuitSpawn,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<InventoryPickupItemEvent, _>(
        HopperPickup,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<ItemMergeEvent, _>(
        Merge,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<PlayerItemConsumeEvent, _>(
        Consume,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<VehicleEnterEvent, _>(
        BoatEnter,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<VehicleExitEvent, _>(
        BoatExit,
        options(Monitor, true, Allow),
    )?;
    context.register_event_handler_with_options::<VehicleDamageEvent, _>(
        BoatHit,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<VehicleDestroyEvent, _>(
        BoatDestroy,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<PlayerSwapHandsEvent, _>(
        SwapHands,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<ProjectileLaunchEvent, _>(
        Launch,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<EntityExhaustionEvent, _>(
        Exhaustion,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<FoodLevelChangeEvent, _>(
        FoodChange,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerInteractUnknownEntityEvent, _>(
        InteractUnknown,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerInteractEntityEvent, _>(
        InteractEntity,
        options(Lowest, true, Deny),
    )?;
    context.register_event_handler_with_options::<InventoryOpenEvent, _>(
        InventoryOpen,
        options(Lowest, true, Deny),
    )?;
    context.register_event_handler_with_options::<EntityDamageEvent, _>(
        Damage,
        options(Highest, true, Allow),
    )?;
    context.register_event_handler_with_options::<BlockBreakEvent, _>(
        Break,
        options(Lowest, true, Deny),
    )?;
    context.register_event_handler_with_options::<BlockPlaceEvent, _>(
        Place,
        options(Highest, true, Deny),
    )?;
    context.register_event_handler_with_options::<PlayerBucketEmptyEvent, _>(
        BucketEmpty,
        options(Normal, true, Deny),
    )?;
    context.register_event_handler_with_options::<PlayerBucketFillEvent, _>(
        BucketFill,
        options(Normal, true, Deny),
    )?;
    context.register_event_handler_with_options::<BlockFromToEvent, _>(
        Flow,
        options(Normal, true, Deny),
    )?;
    // Party chat and the command rules fail closed: a broken handler sends a line to nobody
    // and refuses the command.
    context.register_event_handler_with_options::<PlayerChatEvent, _>(
        PartyChat,
        options(Normal, true, Deny),
    )?;
    context.register_event_handler_with_options::<PlayerCommandSendEvent, _>(
        Commands,
        options(Lowest, true, Deny),
    )?;
    context.register_extension_event_handler(
        SEND_COMMANDS,
        command_tree,
        options(Normal, true, Deny),
    )?;
    // The player's data is ready to be written (an observer).
    context.register_extension_event_handler(
        strawberry_plugin_api::events::extension::PLAYER_DATA_READY,
        super::records::on_ready,
        options(Monitor, false, Allow),
    )?;
    // A paid order of the respawn, applied once (it cannot be cancelled).
    context.register_extension_event_handler(
        strawberry_plugin_api::events::extension::PURCHASE_PAID,
        super::shop::on_paid,
        options(Normal, false, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerDeathEvent, _>(
        Death,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerResourcePackStatusEvent, _>(
        PackStatus,
        options(Monitor, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerRespawnEvent, _>(
        Respawn,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<PlayerChangedWorldEvent, _>(
        ChangedWorld,
        options(Monitor, false, Allow),
    )?;
    context.register_event_handler_with_options::<InventoryClickEvent, _>(
        Click,
        options(Normal, true, Deny),
    )?;
    context.register_event_handler_with_options::<InventoryDragEvent, _>(
        Drag,
        options(Normal, true, Deny),
    )?;
    context.register_event_handler_with_options::<InventoryCloseEvent, _>(
        Close,
        options(Monitor, false, Allow),
    )?;
    context.register_event_handler_with_options::<DialogClickActionEvent, _>(
        DialogClick,
        options(Normal, true, Allow),
    )?;
    context.register_event_handler_with_options::<BedrockFormResponseEvent, _>(
        FormAnswer,
        options(Normal, true, Allow),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The login rule is asked first, waits for its answer, and a failure refuses.
    #[test]
    fn a_failing_login_rule_denies() {
        const { assert!(LOGIN_RULE_OPTIONS.blocking) };
        assert!(matches!(
            LOGIN_RULE_OPTIONS.on_failure,
            FailureVerdict::Deny
        ));
        assert!(matches!(
            LOGIN_RULE_OPTIONS.priority,
            HandlerPriority::Lowest
        ));
    }

    /// What a handler's source is: the text from its `impl` line to the closing brace of the impl.
    fn handler_source(head: &str) -> String {
        let code = include_str!("events.rs").replace("\r\n", "\n");
        let code = code.split("#[cfg(test)]").next().unwrap_or_default();
        let from = code
            .find(head)
            .unwrap_or_else(|| panic!("no handler `{head}`"));
        let rest = &code[from..];
        let to = rest.find("\n}\n").unwrap_or(rest.len());
        rest[..to].to_string()
    }

    /// Nobody on the game server reads "<name> joined the game". The join event's
    /// `join_message` is shown to everyone, so the handler empties it for every join, strangers and
    /// party members alike, before any of its early returns (a join in the lobby's world in one
    /// server), and it is registered blocking: a non-blocking handler's answer is ignored.
    #[test]
    fn no_join_carries_a_line() {
        let join = handler_source("impl EventHandler<PlayerJoinEvent> for Join {");
        assert!(
            join.contains("mut event: EventData<PlayerJoinEvent>"),
            "the handler changes the event"
        );
        let emptied = join
            .find("event.join_message = TextComponent::text(\"\")")
            .expect("the join message is emptied");
        let first_return = join.find("return;").expect("an early return");
        let game = join.find("with_game(").expect("the game's part");
        assert!(
            emptied < first_return && emptied < game,
            "emptied before any early return, whatever the game decides"
        );
        let code = include_str!("events.rs").replace("\r\n", "\n");
        let registration = code
            .split("register_event_handler_with_options::<PlayerJoinEvent, _>(")
            .nth(1)
            .and_then(|r| r.split(")?;").next())
            .expect("the join handler is registered");
        let blocking = registration
            .split("options(")
            .nth(1)
            .and_then(|o| o.split(',').nth(1))
            .map(str::trim);
        assert_eq!(blocking, Some("true"), "{registration}");
    }

    /// The `blocking` argument of the registration of `handler` for `event` (`true` or `false`).
    fn blocking_of(event: &str, handler: &str) -> String {
        let code = include_str!("events.rs").replace("\r\n", "\n");
        let head =
            format!("register_event_handler_with_options::<{event}, _>(\n        {handler},");
        let registration = code
            .split(head.as_str())
            .nth(1)
            .and_then(|r| r.split(")?;").next())
            .unwrap_or_else(|| panic!("{handler} is not registered for {event}"));
        registration
            .split("options(")
            .nth(1)
            .and_then(|o| o.split(',').nth(1))
            .map(str::trim)
            .unwrap_or_default()
            .to_owned()
    }

    /// Nobody reads "<name> left the game" either. A handler of its own empties the line
    /// for every leave, with no early return, and it is blocking (a non-blocking handler's answer
    /// is ignored); the leave's work stays non-blocking.
    #[test]
    fn no_leave_carries_a_line() {
        let line = handler_source("impl EventHandler<PlayerLeaveEvent> for NoLeaveLine {");
        assert!(
            line.contains("event.leave_message = TextComponent::text(\"\")"),
            "{line}"
        );
        assert!(!line.contains("return"), "no way around it: {line}");
        assert_eq!(blocking_of("PlayerLeaveEvent", "NoLeaveLine"), "true");
        assert_eq!(blocking_of("PlayerLeaveEvent", "Leave"), "false");
    }

    #[test]
    fn the_join_hides_players_while_waiting_for_a_network_arrival() {
        let join = handler_source("impl EventHandler<PlayerJoinEvent> for Join {");
        assert!(join.contains("admitted_join(g, &server, &event.player,"));
        assert_eq!(blocking_of("PlayerJoinEvent", "Join"), "true");
        let code = include_str!("events.rs");
        let admit =
            &code[code.find("fn admitted_join(").unwrap()..code.find("struct Join;").unwrap()];
        assert!(
            admit.find("flow::hide_joining(").unwrap()
                < admit.find("server_move::await_arrival(").unwrap()
        );
        assert!(admit.contains("flow::ensure_online(g, p)"));
    }

    /// The server list names none of the game's players and does not count them; the
    /// lobby's own players (one server) and a script's own lines stay.
    #[test]
    fn the_server_list_leaves_the_games_players_out() {
        let listed = |id: Id, name: &str| ListedPlayer {
            name: name.to_owned(),
            id: host::uuid_of(id),
        };
        let entry = vec![
            listed(1, "Ada"),
            listed(2, "Ben"),
            listed(3, "Cy"),
            listed(99, "line"),
        ];
        let games = |id: Id| [1, 3].contains(&id);
        let (left, count) = ping_entry(entry, 5, &games, 2);
        let names: Vec<&str> = left.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Ben", "line"]);
        assert_eq!(count, 3);
        let (_, none) = ping_entry(Vec::new(), 1, &|_| true, 4);
        assert_eq!(none, 0, "never below none");
        // The game server of a lobby: every player is the game's, so no names and no count,
        // without asking the game (nothing to fail).
        let ping = handler_source("impl EventHandler<ServerListPingEvent> for Ping {");
        assert!(ping.contains("(Vec::new(), 0)"), "{ping}");
        assert!(ping.contains(".unwrap_or((Vec::new(), count))"), "{ping}");
        assert!(ping.contains("set_listed_players(&listed);"), "{ping}");
        assert!(ping.contains("event.num_players = count;"), "{ping}");
        assert_eq!(blocking_of("ServerListPingEvent", "Ping"), "true");
    }

    #[test]
    fn payloads_round_trip_and_bad_ones_are_refused() {
        let leader: Id = 0x0123_4567_89ab_cdef_0011_2233_4455_6677;
        assert_eq!(
            parse_payload(&choice_payload(leader, 42)),
            Some((leader, 42))
        );
        assert_eq!(parse_payload(&[0; 23]), None);
        assert_eq!(parse_payload(&[0; 25]), None);
        assert_eq!(parse_payload(&[]), None);
    }

    /// The client keeps a click's payload as an NBT tag and sends that tag back (vanilla
    /// `ClickEvent.Custom`, Paper's `BinaryTagHolder`); the server turns a payload that is not
    /// NBT into no dialog at all. So the payload is one tag in network NBT: a byte array (tag
    /// type 7), its length as a big-endian `i32`, then the 24 bytes.
    #[test]
    fn the_payload_is_one_network_nbt_byte_array() {
        let leader: Id = 0x0123_4567_89ab_cdef_0011_2233_4455_6677;
        let payload = choice_payload(leader, 42);
        assert_eq!(payload.len(), 29);
        assert_eq!(payload[0], 7, "TAG_Byte_Array");
        assert_eq!(payload[1..5], 24_i32.to_be_bytes());
        assert_eq!(payload[5..21], leader.to_be_bytes());
        assert_eq!(payload[21..], 42_u64.to_be_bytes());
        // The bare 24 bytes, another tag type or another length are refused.
        assert_eq!(parse_payload(&payload[5..]), None);
        let mut other = payload.clone();
        other[0] = 9;
        assert_eq!(parse_payload(&other), None);
        let mut longer = payload;
        longer[4] = 25;
        longer.push(0);
        assert_eq!(parse_payload(&longer), None);
    }
}

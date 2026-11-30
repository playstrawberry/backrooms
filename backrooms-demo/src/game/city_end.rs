//! Level 188's strange things and its end at run time: the things on the
//! tables, the figures at the ends of corridors, the circle, the fall and the end of the story. The
//! rules are pure in `crate::city_end`; this module makes the host calls.
//!
//! - **The things** are decorations (`decor::level188`): the map's display entities, saved with
//!   their chunk, the same for everyone; a photograph's stack wears its look of the pack. A right
//!   click on one ([`touched`], from the interact handler) takes six points off the mind
//!   (`city::take_mind`) and gives five seconds of nausea; no message.
//! - **The alarm clock** ticks for whoever stands near it, twice a second.
//! - **The figures** are npc-lite's (a market plugin, as Level 0's dead man): five player figures in
//!   the pack's watcher skin, made once a load when the city first has a player, sent by npc-lite
//!   as packets to whoever is near, and shown or hidden for each player of the city as his party's
//!   figure stands or is gone (npc-lite is told only a change). Without npc-lite the city has no
//!   figures and the log says so once.
//! - **The circle**: each party's view of the city has the circle's 37 blocks as wood until it gave
//!   way; the move handler ([`moved`]) puts back on top anyone who sinks into it before his party
//!   shut the four fronts ([`set_fronts_shut`], from the cords), opens it for the party
//!   under the party once every member who plays in the city stands on it (see
//!   `one_stop`), and below the city ends the story for each.
//! - **The end** ([`fell`]): a Java player with the pack wears the white screen on his head (an
//!   item that shows nothing, tagged, cursed so it never leaves the slot nor outlives a death, and
//!   taken off whenever he leaves: [`white_screen_off`]), his line in his language as a title
//!   (dark grey on the white, white without it), the achievement and the tag
//!   once, the dead members of his party finish with him (`flow::party_leaves_forward`, whose
//!   watchers go to the lobby: [`finished_watching`]), and after three seconds the game's own
//!   return to the lobby (`death::to_lobby`: a transfer, or in one server the lobby script).

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::enchantment::Enchantment;
use strawberry_plugin_api::events::{EventData, PlayerMoveEvent};
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::wit::strawberry::plugin::status_effect::{
    StatusEffectInstance, StatusEffectType,
};
use strawberry_plugin_api::{EntityType, Equippable, EquippableSlot, Player, Server, World};

use super::{Area, Game, flow, host};
use crate::build::level188::{FIGURES, STREET_Y, WHITE_SCREEN};
use crate::city_end::{self as rules, CircleMove, Ends, Figure, Touches};
use crate::data::Id;
use crate::fake_blocks::{Pos, State};
use crate::geom::Level;
use crate::spectate::Stop;

/// The city, the stop.
const CITY: Stop = Stop::Level(Level::L188);
/// The circle's views and the parties' state are looked at once a second.
const PERIOD: u64 = 20;
/// The clock ticks every this many ticks.
const CLOCK_PERIOD: u64 = 10;
/// The fallen player reads his line this long before the lobby takes him (three seconds).
pub const END_HOLD_TICKS: u64 = 60;
/// The line of the end, in his language.
pub const FELL_OUT: &str = "backrooms.l188.fell_out";
/// The tag a world scan would know an older version's figures by (none was ever written): the
/// sweep of the stand-ins (block displays) an older version of this script left in a loaded world.
const FIGURE_TAG: &str = "city_figure";
/// The tag of the white screen's item.
pub const TAG_WHITE_SCREEN: &str = "white_screen";
/// After npc-lite failed to make the figures, it is asked again at most this often (30 s).
const FIGURES_RETRY_TICKS: u64 = 600;

/// npc-lite's figures in this load of the script.
#[derive(Debug, Default)]
struct Figures {
    /// All five were made.
    made: bool,
    /// Not before this tick (after a failure).
    next_try: u64,
    /// A failure was logged.
    said: bool,
    /// What npc-lite was told of each figure for each player: shown (`true`) or hidden.
    told: HashMap<(usize, Id), bool>,
}

/// Level 188's things, figures, circle and end, for every party and player.
#[derive(Debug, Default)]
pub struct CityEnd {
    touches: Touches,
    /// Each party's figures that are gone (one standing is not here).
    gone: HashSet<(u64, usize)>,
    /// How long each member has looked at each figure.
    looked: HashMap<(Id, usize), u64>,
    /// npc-lite's figures.
    npc: Figures,
    /// This run of the script swept the world of an older version's stand-in figures.
    swept: bool,
    /// How many fronts each party has shut.
    fronts: HashMap<u64, u8>,
    /// The parties for whom the circle gave way.
    open: HashSet<u64>,
    /// The parties whose view has the circle's wood.
    sent: HashSet<u64>,
    ends: Ends,
    /// Who goes to the lobby at which tick.
    leaving: Vec<(Id, u64)>,
}

impl CityEnd {
    /// Figure `i` for `session`.
    #[must_use]
    pub fn figure(&self, session: u64, i: usize) -> Figure {
        if self.gone.contains(&(session, i)) {
            Figure::Gone
        } else {
            Figure::Standing
        }
    }

    /// Whether the circle gave way for `session`.
    #[must_use]
    pub fn is_open(&self, session: u64) -> bool {
        self.open.contains(&session)
    }

    /// Whether `id`'s story ended in this fall (he goes back from the lobby's sky).
    #[must_use]
    pub fn story_ended(&self, id: Id) -> bool {
        self.ends.ended(id)
    }

    /// How many fronts `session` has shut.
    #[must_use]
    pub fn fronts(&self, session: u64) -> u8 {
        self.fronts.get(&session).copied().unwrap_or(0)
    }
}

// ------------------------------------------------------------------ the things

/// A right click in the city: if it is on a thing (its table, or the thing in his sight within
/// reach), six points off his mind and five seconds of nausea, again only after two seconds. True
/// when it was a thing: the click is cancelled (a desk never opens).
pub fn touched(g: &mut Game, p: &Player, id: Id, clicked: Option<(i32, i32, i32)>) -> bool {
    if !g.in_level(id, Level::L188) {
        return false;
    }
    let eye = p.as_entity().get_eye_position();
    let dir = rules::look_dir(p.get_yaw(), p.get_pitch());
    if rules::touched(&g.template, clicked, eye, dir).is_none() {
        return false;
    }
    let now = g.tick;
    if g.city_end.touches.touch(id, now) {
        let _ = super::city::take_mind(g, p, id, rules::THING_POINTS);
        p.add_effect(StatusEffectInstance {
            effect_type: StatusEffectType::Nausea,
            duration: rules::NAUSEA_TICKS,
            amplifier: 0,
            ambient: false,
            show_particles: false,
            show_icon: false,
        });
    }
    true
}

/// Twice a second the alarm clock ticks for each living player within earshot of its table.
fn clock(g: &Game, server: &Server) {
    let at = rules::clock_at();
    let reach = rules::CLOCK_HEARD * rules::CLOCK_HEARD;
    let pitch = if g.tick.is_multiple_of(2 * CLOCK_PERIOD) {
        2.0
    } else {
        1.7
    };
    for (id, o) in &g.online {
        if o.area != Area::Level(Level::L188) || o.dead {
            continue;
        }
        if d2(o.pos, at) > reach {
            continue;
        }
        if let Some(p) = flow::player(server, *id) {
            host::sound_at_pos(&p, at, Sound::BlockComparatorClick, 0.3, pitch);
        }
    }
}

fn d2(a: (f64, f64, f64), b: (f64, f64, f64)) -> f64 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)
}

// ------------------------------------------------------------------ the figures

/// A player of the city: his id, his party, where he is, whether he may look (alive, not
/// watching).
struct InCity {
    id: Id,
    session: u64,
    pos: (f64, f64, f64),
    looks: bool,
}

fn in_city(g: &Game) -> Vec<InCity> {
    g.online
        .iter()
        .filter(|(_, o)| o.area == Area::Level(Level::L188))
        .filter_map(|(id, o)| {
            Some(InCity {
                id: *id,
                session: g.parties.session_of(*id)?,
                pos: o.pos,
                looks: !o.dead && !g.is_fallen(*id) && !g.spectators.is_spectating(*id),
            })
        })
        .collect()
}

/// Every [`rules::LOOK_PERIOD`] ticks: each party's figures go and come back by its members'
/// distance and looks, and npc-lite is told who of the city sees each figure (exactly the players
/// of the parties for whom it stands).
fn figures(g: &mut Game, server: &Server) {
    let players = in_city(g);
    if players.is_empty() {
        return;
    }
    let sessions: HashSet<u64> = players.iter().map(|m| m.session).collect();
    let far = rules::SEEN_FAR * rules::SEEN_FAR;
    // Each member's look, asked of the server once a pass and only for one near a figure.
    let mut dirs: HashMap<Id, Option<(f64, f64, f64)>> = HashMap::new();
    let mut dir_of = |id: Id| {
        *dirs.entry(id).or_insert_with(|| {
            flow::player(server, id).map(|p| rules::look_dir(p.get_yaw(), p.get_pitch()))
        })
    };
    for i in 0..FIGURES.len() {
        let middle = rules::figure_middle(i);
        for &s in &sessions {
            let members: Vec<&InCity> = players.iter().filter(|m| m.session == s).collect();
            let nearest = members
                .iter()
                .map(|m| d2(m.pos, middle).sqrt())
                .min_by(f64::total_cmp);
            let state = g.city_end.figure(s, i);
            let mut looked = false;
            for m in &members {
                let key = (m.id, i);
                let looking = state == Figure::Standing
                    && m.looks
                    && d2(m.pos, middle) <= far
                    && dir_of(m.id).is_some_and(|dir| {
                        let eye = (m.pos.0, m.pos.1 + 1.62, m.pos.2);
                        rules::looks_at(&g.template, eye, dir, i)
                    });
                if looking {
                    let t = g.city_end.looked.entry(key).or_insert(0);
                    *t += rules::LOOK_PERIOD;
                    looked |= *t >= rules::LOOK_TICKS;
                } else {
                    g.city_end.looked.remove(&key);
                }
            }
            let next = rules::figure_next(state, nearest, looked);
            if next != state {
                if next == Figure::Gone {
                    g.city_end.gone.insert((s, i));
                } else {
                    g.city_end.gone.remove(&(s, i));
                }
                for m in &members {
                    g.city_end.looked.remove(&(m.id, i));
                }
            }
        }
    }
    if !make_figures(g, server) {
        return;
    }
    // Everyone in the city, a player of no party too (he sees none).
    let wants: Vec<(usize, Id, bool)> = g
        .online
        .iter()
        .filter(|(_, o)| o.area == Area::Level(Level::L188))
        .flat_map(|(id, _)| {
            let session = g.parties.session_of(*id);
            (0..FIGURES.len()).map(move |i| (i, *id, session))
        })
        .map(|(i, id, s)| {
            let show = s.is_some_and(|s| g.city_end.figure(s, i) == Figure::Standing);
            (i, id, show)
        })
        .collect();
    for (i, id, show) in rules::figure_views(&g.city_end.npc.told, &wants) {
        let request = rules::figure_view_request(i, &crate::data::id_to_string(id), show);
        match ask_npc_lite(&request) {
            Ok(Ok(_)) => {
                g.city_end.npc.told.insert((i, id), show);
            }
            // npc-lite lost the figure (it was reloaded: they are kept in its memory only) or went
            // away: they are made again, at most every 30 s; said once.
            answer => {
                if let Ok(Err(reason)) = answer
                    && !std::mem::replace(&mut g.city_end.npc.said, true)
                {
                    log_warn(&format!("npc-lite refused to {request}: {reason:.200}"));
                }
                let npc = &mut g.city_end.npc;
                npc.made = false;
                npc.told.clear();
                npc.next_try = g.tick + FIGURES_RETRY_TICKS;
                return;
            }
        }
    }
}

/// npc-lite makes the five figures, once a load (the first time in this run the world is also
/// swept of an older version's stand-ins). After a failure it is asked again at most every
/// [`FIGURES_RETRY_TICKS`]; the failure is logged once. Whether they stand.
fn make_figures(g: &mut Game, server: &Server) -> bool {
    if g.city_end.npc.made {
        return true;
    }
    if g.tick < g.city_end.npc.next_try {
        return false;
    }
    let Some(world) = main_world(g, server) else {
        return false;
    };
    if !std::mem::replace(&mut g.city_end.swept, true) {
        let displays: Vec<_> = world
            .get_entities()
            .into_iter()
            .filter(|e| e.get_type() == EntityType::BlockDisplay)
            .collect();
        let _ = g.entities.reconcile(displays, FIGURE_TAG);
    }
    let name = world.get_name();
    for i in 0..FIGURES.len() {
        let failed = match ask_npc_lite(&rules::figure_request(&name, i)) {
            Ok(Ok(_)) => None,
            Ok(Err(reason)) => Some(format!(
                "npc-lite refused Level 188's figures: {reason:.200}"
            )),
            Err(()) => Some(
                "npc-lite is not on this server: Level 188 has no figures (asked again in 30 s)"
                    .to_owned(),
            ),
        };
        if let Some(line) = failed {
            g.city_end.npc.next_try = g.tick + FIGURES_RETRY_TICKS;
            if !std::mem::replace(&mut g.city_end.npc.said, true) {
                log_warn(&line);
            }
            return false;
        }
    }
    g.city_end.npc.made = true;
    g.city_end.npc.told.clear();
    true
}

/// The game's main world, where the city is.
fn main_world(g: &Game, server: &Server) -> Option<World> {
    server.get_world_by_name(&g.worlds.main)
}

/// One request to npc-lite: its answer, its refusal, or `Err` when it is not loaded.
fn ask_npc_lite(request: &str) -> Result<Result<Vec<u8>, String>, ()> {
    strawberry_plugin_api::wit::strawberry::plugin::ipc::send_ipc_message(
        rules::NPC_PLUGIN,
        request.as_bytes(),
    )
}

fn log_warn(line: &str) {
    strawberry_plugin_api::logging::log(
        strawberry_plugin_api::logging::LogLevel::Warn,
        &format!("Backrooms Demo: {line}"),
    );
}

/// The plugin unloads: npc-lite takes the figures away (`send`: the request to it), as the dead
/// man goes; the next load makes them anew.
pub fn remove_figures(g: &mut Game, send: &mut dyn FnMut(&str)) {
    if std::mem::take(&mut g.city_end.npc.made) {
        for i in 0..FIGURES.len() {
            send(&rules::figure_remove_request(i));
        }
    }
    g.city_end.npc.told.clear();
}

// ------------------------------------------------------------------ the circle

/// The cords: `id`'s party has `shut` fronts shut now. With the fourth the circle gives way
/// under the first member who stands on it.
pub fn set_fronts_shut(g: &mut Game, id: Id, shut: u8) {
    if let Some(s) = g.parties.session_of(id) {
        g.city_end.fronts.insert(s, shut);
    }
}

/// The circle's blocks as wood (or `None`: the world's air).
fn circle_changes(g: &Game, wood: bool) -> Vec<(Pos, Option<State>)> {
    let state = g.states[usize::from(crate::palette::STRIPPED_BIRCH_WOOD)];
    rules::circle_blocks()
        .into_iter()
        .map(|p| (p, wood.then_some(state)))
        .collect()
}

/// `session`'s view of the city has the circle's wood, unless it gave way for it.
fn ensure_circle(g: &mut Game, session: u64) {
    if g.city_end.open.contains(&session) || !g.city_end.sent.insert(session) {
        return;
    }
    let changes = circle_changes(g, true);
    g.fake_change((session, CITY), &changes);
}

/// The circle gives way for `session`, for good: its members see the hole (once its
/// whole party stands on it, `one_stop::go_on`).
pub(super) fn open_circle(g: &mut Game, session: u64) {
    if !g.city_end.open.insert(session) {
        return;
    }
    let changes = circle_changes(g, false);
    g.fake_change((session, CITY), &changes);
}

/// A move of a living player in the city (the move handler's part for it): true when it was the
/// circle's or the fall's and nothing else of the move is looked at.
pub fn moved(
    g: &mut Game,
    server: &Server,
    event: &mut EventData<PlayerMoveEvent>,
    id: Id,
) -> bool {
    if g.city_end.ends.ended(id) {
        // His story ended: he falls on until the lobby takes him.
        return true;
    }
    let session = g.parties.session_of(id);
    let (shut, open) = session.map_or((0, false), |s| {
        (g.city_end.fronts(s), g.city_end.is_open(s))
    });
    match rules::circle_move(event.to_position, rules::gives_way(shut), open) {
        CircleMove::Nothing => false,
        CircleMove::Opens => {
            // The circle is the city's exit; it gives way only once every member who
            // plays in the city stands on it (`one_stop::go_on` opens it), and holds him till then.
            if let super::one_stop::Gate::Wait { new } = super::one_stop::reach(g, id, CITY) {
                if rules::circle_move(event.to_position, false, false) == CircleMove::Hold {
                    hold(g, event, id, session);
                }
                if new {
                    super::one_stop::waiting_bar(g, &event.player, id);
                }
            }
            true
        }
        CircleMove::Hold => {
            hold(g, event, id, session);
            true
        }
        CircleMove::Falls => true,
        CircleMove::End => {
            fell(g, server, &event.player, id);
            true
        }
    }
}

/// He sank into a circle that holds his party: back on top, and its wood sent to him again.
fn hold(g: &mut Game, event: &mut EventData<PlayerMoveEvent>, id: Id, session: Option<u64>) {
    let spot = rules::on_top(event.to_position);
    event.player.set_velocity((0.0, 0.0, 0.0));
    event.player.as_entity().set_fall_distance(0.0);
    event.to_position = spot;
    g.set_area(id, Area::at(spot.0, spot.1, spot.2));
    if let Some(o) = g.online.get_mut(&id) {
        o.pos = spot;
    }
    if let Some(s) = session {
        ensure_circle(g, s);
    }
    if g.fake_here(id) {
        g.fake.resend(id, |(x, y, z)| {
            y == STREET_Y && crate::build::level188::circle(x, z)
        });
    }
}

// ------------------------------------------------------------------ the end

/// He fell out of the city, below it: his line on a white screen, the Backrooms finished (the
/// achievement and the tag, once), the dead members of his party finish with him, and after
/// [`END_HOLD_TICKS`] he is in the lobby. Once per player and run.
pub fn fell(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if !g.city_end.ends.end(id) {
        return;
    }
    let lang = g.lang(id);
    let white =
        rules::white_screen(g.edition(id), g.pack_answers.refused(id)) && white_screen_on(p);
    let line = format!(
        "{}{}",
        rules::fell_out_colour(white),
        crate::lang::text(lang, FELL_OUT, &[])
    );
    host::title(
        p,
        TextComponent::from_legacy_string_with_code(&line, '&'),
        TextComponent::text(""),
        (250, 2750, 500),
    );
    // Slowly, unhurt, until the lobby takes him: nothing is under him for a long way.
    p.set_velocity((0.0, 0.0, 0.0));
    p.as_entity().set_fall_distance(0.0);
    p.add_effect(StatusEffectInstance {
        effect_type: StatusEffectType::SlowFalling,
        duration: u32::try_from(END_HOLD_TICKS + 40).unwrap_or(u32::MAX),
        amplifier: 0,
        ambient: false,
        show_particles: false,
        show_icon: false,
    });
    if flow::finish_story(g, id) {
        super::records::earned(g, p, id);
    }
    // The run counts on his record, and the log's last page is his.
    super::survey::finished(g, p, id);
    // The first member who falls takes the dead members of the party out with him: they have
    // finished too (their watch's `advance`, then `finished_watching`).
    flow::party_leaves_forward(g, id, CITY);
    let _ = server;
    let due = g.tick + END_HOLD_TICKS;
    g.city_end.leaving.push((id, due));
}

/// The white screen's item: it shows nothing (`item_model` `minecraft:air`, no tooltip), worn on
/// the head it lays the pack's white picture over his screen; it cannot be swapped, dispensed or
/// taken off (Curse of Binding), and goes with a death (Curse of Vanishing). Tagged, so that it is
/// found anywhere.
fn white_screen() -> ItemStack {
    let stack = ItemStack::new(WHITE_SCREEN_BASE, 1);
    host::set_look(&stack, "minecraft:air");
    if let Err(reason) = stack.set_equippable(&white_screen_equippable()) {
        host::log_error(&format!("Backrooms Demo: the white screen: {reason}"));
    }
    stack.set_tooltip_display(true, &[]);
    stack.add_enchantment(Enchantment::BindingCurse, 1);
    stack.add_enchantment(Enchantment::VanishingCurse, 1);
    stack.set_glint_override(false);
    host::tag(&stack, TAG_WHITE_SCREEN);
    stack
}

/// The base item of the white screen (any item: it shows nothing).
const WHITE_SCREEN_BASE: &str = "minecraft:paper";

/// Where and how the white screen is worn: on the head, drawn on nobody, its overlay the pack's
/// white picture; nothing puts it on or takes it off but the game.
fn white_screen_equippable() -> Equippable {
    Equippable {
        slot: EquippableSlot::Head,
        asset_id: None,
        camera_overlay: Some(WHITE_SCREEN.to_owned()),
        dispensable: false,
        swappable: false,
        damage_on_hurt: false,
        equip_on_interact: false,
        can_be_sheared: false,
    }
}

/// He wears the white screen, if his head is free (the suit leaves it free and the game gives no
/// other helmet; a head that holds anything is never taken from him). Whether he wears it.
fn white_screen_on(p: &Player) -> bool {
    let inventory = p.get_inventory();
    if let Some(head) = inventory.get_helmet() {
        return host::has_tag(&head, TAG_WHITE_SCREEN);
    }
    inventory.set_helmet(Some(white_screen()));
    true
}

/// The white screen comes off, wherever it is (his head, his inventory, his off hand): whenever he
/// leaves the fall (the lobby, the city, a quit) and at a join.
pub fn white_screen_off(p: &Player) {
    let inventory = p.get_inventory();
    if inventory
        .get_helmet()
        .is_some_and(|s| host::has_tag(&s, TAG_WHITE_SCREEN))
    {
        inventory.set_helmet(None);
    }
    host::remove_tagged(p, TAG_WHITE_SCREEN);
}

/// A dead member of a party that fell finished with it (`flow::advance`): the Backrooms finished,
/// and the lobby, never the office.
pub fn finished_watching(g: &mut Game, server: &Server, p: &Player, id: Id) {
    flow::story_end(g, p, id);
    super::survey::finished(g, p, id);
    g.city_end.ends.end(id);
    super::death::to_lobby(g, server, p, id);
}

/// Each tick: whoever fell long enough ago goes to the lobby by the game's own return.
fn leave_due(g: &mut Game, server: &Server) {
    if g.city_end.leaving.is_empty() {
        return;
    }
    let now = g.tick;
    let due: Vec<Id> = g
        .city_end
        .leaving
        .iter()
        .filter(|(_, t)| *t <= now)
        .map(|(id, _)| *id)
        .collect();
    g.city_end.leaving.retain(|(_, t)| *t > now);
    for id in due {
        if let Some(p) = flow::player(server, id) {
            white_screen_off(&p);
            super::death::to_lobby(g, server, &p, id);
        }
    }
}

// ------------------------------------------------------------------ the hooks

/// Every tick (from `city::tick`): the lobby for whoever fell; every five ticks the figures; once
/// a second the circle's wood for each party in the city and the ended parties go; the clock.
pub fn tick(g: &mut Game, server: &Server) {
    leave_due(g, server);
    if g.tick.is_multiple_of(rules::LOOK_PERIOD) {
        figures(g, server);
    }
    if g.tick.is_multiple_of(CLOCK_PERIOD) {
        clock(g, server);
    }
    if !g.tick.is_multiple_of(PERIOD) {
        return;
    }
    let sessions: HashSet<u64> = in_city(g).into_iter().map(|m| m.session).collect();
    for s in sessions {
        ensure_circle(g, s);
    }
    let parties = &g.parties;
    let e = &mut g.city_end;
    e.gone.retain(|(s, _)| parties.has_session(*s));
    e.fronts.retain(|s, _| parties.has_session(*s));
    e.open.retain(|s| parties.has_session(*s));
    e.sent.retain(|s| parties.has_session(*s));
}

/// He left the city by the game (`city::left`): his touches and looks go, his run's end too, and
/// what npc-lite was told of him (the next time in the city it is told again).
pub fn left(g: &mut Game, id: Id) {
    let e = &mut g.city_end;
    e.touches.forget(id);
    e.looked.retain(|(m, _), _| *m != id);
    e.ends.forget(id);
    e.npc.told.retain(|(_, m), _| *m != id);
}

/// He quit (`city::quit`): as [`left`], and a fall that waited for the lobby is over.
pub fn quit(g: &mut Game, id: Id) {
    left(g, id);
    g.city_end.leaving.retain(|(m, _)| *m != id);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::build::Template;
    use crate::data::Store;
    use crate::lang::Lang;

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

    fn in_the_city(g: &mut Game, ids: &[Id], pos: (f64, f64, f64)) {
        for id in ids {
            let mut o = super::super::Online::new(
                format!("P{id}"),
                Lang::En,
                i32::try_from(*id).unwrap(),
                Area::Level(Level::L188),
            );
            o.pos = pos;
            g.online.insert(*id, o);
            g.parties.start_group(*id, 0x88, ids, 0);
        }
    }

    /// Each party's view has the circle's wood until it opens; the fourth front lets it
    /// give way, for that party alone, and it stays open.
    #[test]
    fn each_party_sees_its_own_circle() {
        use crate::palette::STRIPPED_BIRCH_WOOD;
        let mut g = game();
        g.parties.ensure_solo(1);
        g.parties.ensure_solo(2);
        let near = (976.5, 23.0, 120.5);
        for id in [1, 2] {
            g.online.insert(
                id,
                super::super::Online::new("p".into(), Lang::En, 7, Area::Level(Level::L188)),
            );
            flow::fake_arrived(&mut g, id, near);
        }
        let (s1, s2) = (
            g.parties.session_of(1).unwrap(),
            g.parties.session_of(2).unwrap(),
        );
        assert_ne!(s1, s2);
        ensure_circle(&mut g, s1);
        ensure_circle(&mut g, s2);
        let middle = rules::circle_blocks()[18];
        let wood = u16::from(STRIPPED_BIRCH_WOOD);
        assert_eq!(g.fake.get(&(s1, CITY), middle), Some(wood));
        assert_eq!(g.fake.get(&(s2, CITY), middle), Some(wood));
        set_fronts_shut(&mut g, 1, 3);
        assert_eq!(g.city_end.fronts(s1), 3);
        assert!(!rules::gives_way(g.city_end.fronts(s1)));
        set_fronts_shut(&mut g, 1, 4);
        assert!(rules::gives_way(g.city_end.fronts(s1)));
        assert_eq!(g.city_end.fronts(s2), 0, "the other party");
        open_circle(&mut g, s1);
        assert_eq!(g.fake.get(&(s1, CITY), middle), None, "the hole");
        assert_eq!(g.fake.get(&(s2, CITY), middle), Some(wood));
        ensure_circle(&mut g, s1);
        assert_eq!(g.fake.get(&(s1, CITY), middle), None, "it stays open");
        assert!(g.city_end.is_open(s1) && !g.city_end.is_open(s2));
    }

    /// The parties' state goes with their session.
    #[test]
    fn an_ended_party_leaves_nothing_behind() {
        let mut g = game();
        in_the_city(&mut g, &[1], (900.5, 23.0, 100.5));
        let s = g.parties.session_of(1).unwrap();
        set_fronts_shut(&mut g, 1, 4);
        g.city_end.gone.insert((s, 0));
        g.city_end.open.insert(s);
        g.parties.leave_session(1);
        g.tick = PERIOD - 1;
        let e = &mut g.city_end;
        let parties = &g.parties;
        e.gone.retain(|(s, _)| parties.has_session(*s));
        e.fronts.retain(|s, _| parties.has_session(*s));
        e.open.retain(|s| parties.has_session(*s));
        assert!(e.gone.is_empty() && e.fronts.is_empty() && e.open.is_empty());
    }

    /// A figure is per party: one party's member near it takes it away for his party only.
    #[test]
    fn a_figure_is_gone_for_one_party_only() {
        let mut g = game();
        g.city_end.gone.insert((7, 2));
        assert_eq!(g.city_end.figure(7, 2), Figure::Gone);
        assert_eq!(g.city_end.figure(8, 2), Figure::Standing);
        assert_eq!(g.city_end.figure(7, 1), Figure::Standing);
    }

    /// Leaving the city forgets his touches, his end and what npc-lite was told of him (the next
    /// time it is told again); a quit also ends a fall that waited for the lobby.
    #[test]
    fn leaving_forgets_his_touches_and_his_end() {
        let mut g = game();
        assert!(g.city_end.touches.touch(1, 10));
        assert!(g.city_end.ends.end(1));
        g.city_end.leaving.push((1, 70));
        g.city_end.npc.told.insert((0, 1), true);
        g.city_end.npc.told.insert((0, 2), false);
        left(&mut g, 1);
        assert!(g.city_end.touches.touch(1, 11), "a new visit");
        assert!(!g.city_end.ends.ended(1));
        assert_eq!(g.city_end.leaving.len(), 1, "a way out keeps the lobby's");
        assert_eq!(
            g.city_end.npc.told.keys().copied().collect::<Vec<_>>(),
            vec![(0, 2)]
        );
        quit(&mut g, 1);
        assert!(g.city_end.leaving.is_empty());
    }

    /// The unload takes npc-lite's figures away, once, and only when they were made.
    #[test]
    fn the_unload_takes_the_figures_away() {
        let mut g = game();
        let mut sent = Vec::new();
        remove_figures(&mut g, &mut |r| sent.push(r.to_owned()));
        assert!(sent.is_empty(), "never made");
        g.city_end.npc.made = true;
        g.city_end.npc.told.insert((1, 1), true);
        remove_figures(&mut g, &mut |r| sent.push(r.to_owned()));
        assert_eq!(sent.len(), FIGURES.len());
        assert_eq!(sent[3], rules::figure_remove_request(3));
        assert!(!g.city_end.npc.made && g.city_end.npc.told.is_empty());
    }

    /// The white screen is worn on the head, drawn on nobody, its overlay the pack's
    /// white picture; nothing but the game puts it on or takes it off. The suit leaves the head
    /// free, so the two never meet.
    #[test]
    fn the_white_screen_is_worn_on_the_free_head() {
        let e = white_screen_equippable();
        assert!(matches!(e.slot, EquippableSlot::Head));
        assert_eq!(e.asset_id, None);
        assert_eq!(
            e.camera_overlay.as_deref(),
            Some("backrooms_demo:entity/white_screen")
        );
        assert!(!e.dispensable && !e.swappable && !e.damage_on_hurt);
        assert!(!e.equip_on_interact && !e.can_be_sheared);
        for piece in crate::suit::PIECES {
            assert!(
                matches!(
                    piece.slot,
                    crate::suit::Slot::Chest | crate::suit::Slot::Legs | crate::suit::Slot::Feet
                ),
                "the suit leaves the head free"
            );
        }
    }

    /// The white screen never stays: it comes off at the lobby (the fall's own way out,
    /// and every way out of the city), at a quit and at a join.
    #[test]
    fn the_white_screen_comes_off_at_every_way_out() {
        let src = |file: &str| {
            std::fs::read_to_string(format!("{}/src/game/{file}", env!("CARGO_MANIFEST_DIR")))
                .unwrap()
        };
        let body = |text: &str, head: &str| {
            let at = text.find(head).unwrap_or_else(|| panic!("{head}"));
            let rest = &text[at..];
            rest[..rest.find("\n}\n").unwrap()].to_owned()
        };
        let own = src("city_end.rs");
        assert!(body(&own, "fn leave_due(").contains("white_screen_off(&p);"));
        let city = src("city.rs");
        assert!(body(&city, "pub fn left(").contains("city_end::white_screen_off(p)"));
        assert!(body(&city, "pub fn joined(").contains("city_end::white_screen_off(p)"));
        let events = src("events.rs");
        assert!(body(&events, "pub fn leave_game(").contains("city_end::white_screen_off(p)"));
    }
}

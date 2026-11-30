//! The game at run time: the state of every online player, the timers, and the game's flows that
//! touch the server. Everything pure lives in the modules above; this module reads the event, asks
//! them, and makes the host calls.
//!
//! Locking: the whole game is one `Mutex`. Every entry point takes it with `try_lock`: the plugin
//! runs one call at a time, so a busy lock can only mean that one of our own host calls (a
//! teleport, a block write) fired an event back into this plugin. Such a nested event is let
//! through unchanged; the flow that made the call does the follow-up work itself.

pub mod atmosphere;
pub mod boats;
pub mod city;
pub mod city_doors;
pub mod city_end;
pub mod city_windows;
pub mod commands;
mod crawl;
pub mod creature;
mod death;
pub mod drops;
pub mod events;
mod flow;
pub mod host;
pub mod level0;
pub mod level4;
mod menu;
mod notebook;
pub mod one_server;
pub mod one_stop;
mod pack_sounds;
mod rebuild;
pub mod records;
mod runs;
pub(crate) mod server_move;
pub mod shop;
pub mod stalker;
mod suit;
pub mod survey;
pub mod survival;
mod tab_map;
pub mod worlds;
pub mod writes;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use strawberry_plugin_api::Server;
use strawberry_plugin_api::wit::strawberry::plugin::boss_bar::BossBar;

use crate::build::Template;
use crate::data::{Id, Progress, Store};
use crate::edition::Edition;
use crate::fake_blocks::{Batch, FakeBlocks, Held, Pos, State, View};
use crate::geom::{self, Level, Section, Spot};
use crate::lang::Lang;
use crate::lights_out::LightsOut;
use crate::party::Parties;
use crate::screens::Screen;
use crate::spectate::{Spectators, Stop};
use crate::story::Story;

/// Where a player is: the office ("reality"), one of the levels, or somewhere else in the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Office,
    Level(Level),
    Section(Section),
    Elsewhere,
}

impl Area {
    /// The area of a player's feet. A level is its whole column; the office is only its room, so a
    /// player on its roof (where a new player spawns: the top of the world spawn's column) or below
    /// its floor is elsewhere and gets moved inside.
    #[must_use]
    pub fn at(x: f64, y: f64, z: f64) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let (bx, by, bz) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
        if let Some(level) = geom::level_at(bx, bz) {
            Self::Level(level)
        } else if let Some(section) = geom::section_at(bx, bz) {
            Self::Section(section)
        } else if geom::in_office_room(bx, by, bz) {
            Self::Office
        } else {
            Self::Elsewhere
        }
    }

    /// In the Backrooms: a level or a section.
    #[must_use]
    pub const fn in_backrooms(self) -> bool {
        matches!(self, Self::Level(_) | Self::Section(_))
    }

    #[must_use]
    pub const fn level(self) -> Option<Level> {
        match self {
            Self::Level(l) => Some(l),
            _ => None,
        }
    }

    /// The stop of the main path this area is, if any (the office is none).
    #[must_use]
    pub const fn stop(self) -> Option<Stop> {
        match self {
            Self::Level(l) => Some(Stop::Level(l)),
            Self::Section(s) => Some(Stop::Section(s)),
            _ => None,
        }
    }
}

/// The view distance the game assumes until it has read the player's and the server's: the game
/// server's own setting, 11 chunks (176 blocks: the longest straight sight line, Level 0's 174, is
/// on the client whole). The world's only setting for it: the server's own config says the same.
pub const VIEW_DISTANCE: i32 = 11;

/// The kept runs' file, beside `players.tsv` (whose format does not change).
pub const RUNS_FILE: &str = "data/runs.tsv";
/// A join writes a player's `last_seen` at most this often (seconds).
pub const SEEN_PERIOD_SECS: u64 = 60;
/// A save that takes longer than this (milliseconds) is said in the log.
pub const SLOW_SAVE_MS: u64 = 5;
/// The paid respawns' file: each player's saved respawns and the applied orders, together.
pub const PAID_FILE: &str = "data/paid.tsv";

/// The menu the player has open from this plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    None,
    /// The travel chest.
    Travel,
    /// A Bedrock form: the id its answer comes back with, and what it shows.
    Form {
        id: u32,
        screen: Screen,
    },
    /// A window of `user_interface` the game sent (its clicks come back by button).
    Window(Screen),
    /// A note's window (its sheet, or its notice); `again`: from Read the notes again.
    Note {
        note: crate::notebook::Note,
        again: bool,
    },
}

/// A right-click seen: the tick, the clicked block, and whether it was cancelled.
pub type Click = (u64, Option<(i32, i32, i32)>, bool);

/// One online player's run-time state.
#[derive(Debug, Clone)]
pub struct Online {
    pub name: String,
    pub lang: Lang,
    /// His client.
    pub edition: Edition,
    pub entity_id: i32,
    pub area: Area,
    pub menu: Menu,
    /// A Level 4 run is open: leaving Level 4 before its end resets its story run.
    pub l4_run: bool,
    /// The last right-click (tick, block, cancelled), to drop the second hand's copy.
    pub last_click: Option<Click>,
    pub teleport_pending: bool,
    pub noclip_ready_at: u64,
    pub transition_ready_at: u64,
    pub water_warn_ready_at: u64,
    pub title_busy_until: u64,
    pub last_valve: Option<&'static str>,
    /// The tick a spectator's camera was last put on a member, so the check after it sees the new
    /// camera. None after his death, his respawn and his join: his camera is his own until then.
    pub camera_at: Option<u64>,
    /// Where he was last seen (a move, a teleport of the game, an arrival).
    pub pos: (f64, f64, f64),
    /// The chunks his client holds around him: the smaller of his and the server's view distance.
    pub view_distance: i32,
    /// He died and has not respawned yet.
    pub dead: bool,
    /// How his next arrival in a level happens, when not at its spawn: a new run's landing in
    /// Level 0, the fall from a pit of the Dark into Level 37. Used up by
    /// that arrival; a rejoin, a respawn and `/continue` start without one.
    pub entering: Option<Entering>,
    /// His boss bar waits until this tick (a new run's landing shows it ten seconds late).
    pub bar_from: u64,
    /// A fall hurts him not before this tick: he fell from a pit into Level 37's pool.
    pub fall_safe_until: u64,
}

/// A way into a level other than its spawn (see [`Online::entering`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entering {
    /// A new run: three blocks above Level 0's first room, its lights dark, then flickering on.
    Landing,
    /// From a pit of the Dark: high over Level 37's first hole, over the round pool.
    FallIn,
    /// A run taken up by `/continue`: at his party's last checkpoint of the level, its
    /// usual way in at the first.
    Checkpoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinEntry {
    Fresh,
    Continue,
    Back,
}

pub struct PendingJoin {
    entry: JoinEntry,
    until: u64,
    expected: Vec<Id>,
}

impl Online {
    /// Whether a spectator's camera may be read now: two ticks after it was put on a member.
    #[must_use]
    pub fn camera_due(&self, tick: u64) -> bool {
        self.camera_at.is_some_and(|at| tick >= at + 2)
    }

    #[must_use]
    pub fn new(name: String, lang: Lang, entity_id: i32, area: Area) -> Self {
        Self {
            name,
            lang,
            edition: Edition::Java,
            entity_id,
            area,
            menu: Menu::None,
            l4_run: false,
            last_click: None,
            teleport_pending: false,
            noclip_ready_at: 0,
            transition_ready_at: 0,
            water_warn_ready_at: 0,
            title_busy_until: 0,
            last_valve: None,
            camera_at: None,
            pos: (0.0, 0.0, 0.0),
            view_distance: VIEW_DISTANCE,
            dead: false,
            entering: None,
            bar_from: 0,
            fall_safe_until: 0,
        }
    }
}

/// Work that runs on a later tick.
#[derive(Debug, Clone)]
pub enum Job {
    /// After a teleport into a level (or the walk into the city): sound, narration,
    /// bar, visibility.
    Arrival {
        id: Id,
        level: Level,
        ambient: bool,
    },
    /// The suit is kept on him and only on him (`suit::keep`): the tick after a
    /// respawn, a click on a piece or a throw of one.
    Suit {
        id: Id,
    },
    /// The unlock or objective celebration: blindness (unlock only), firework, toast; no
    /// sound.
    Celebrate {
        id: Id,
        toast: &'static str,
        blind: bool,
    },
    Epilogue {
        id: Id,
    },
    WindChargeRetry {
        id: Id,
    },
    /// Back to the office ("return to reality"), from a handler that must not teleport itself.
    Exit {
        id: Id,
    },
    /// The office wall's noclip, from the move or damage handler.
    Noclip {
        id: Id,
    },
    /// A level teleport for one player, from the move handler (the rift, the marble room): a
    /// teleport inside the move handler would be undone by the move the handler lets through.
    ToLevel {
        id: Id,
        level: Level,
    },
    /// A teleport a move handler asked for (velocity and fall distance cleared with `stop`).
    Teleport {
        id: Id,
        spot: Spot,
        stop: bool,
        then: Option<Box<Self>>,
    },
    L37WaterRecovery {
        id: Id,
        drowned: bool,
    },
    /// A spectator after his respawn or rejoin: spectator mode, his target, the camera.
    Spectate {
        id: Id,
    },
    /// His visibility, synced again (his red state ended on a move out of Level 0).
    Sync {
        id: Id,
    },
    /// Level 0's dead man is asked of npc-lite (a blocking call), never from the move handler.
    DeadMan {
        id: Id,
    },
    /// What the spectating rules decided, on the next tick (not inside a move handler).
    Spectator(crate::spectate::Effect),
    /// After a chunk crossing: the chunks newly in the client's view (inside `new`, outside
    /// `old`) get his party's fake blocks again.
    FakeRing {
        id: Id,
        old: Held,
        new: Held,
    },
    /// The server sent the real block at `pos` again (a cancelled break or click): his fake
    /// block there is sent again.
    FakeResend {
        id: Id,
        pos: Pos,
    },
    /// A dead player is looked at until he is back, in case his respawn event never reached the
    /// game.
    DeathWatch {
        id: Id,
    },
    /// A player respawned who had no run to fall in (he died outside every stop of the
    /// path, or after the bar's "Return to hub" before the transfer took him): his death ends in
    /// the lobby, never in a new run at Level 0.
    DiedOutside {
        id: Id,
    },
    /// Level 4's entry flicker, once the chunks around him have reached his client.
    Flicker {
        id: Id,
    },
    /// A new run's boss bar, ten seconds after the landing.
    LandingBar {
        id: Id,
    },
    /// A player gets back into his boat after a recovery.
    BoatRemount {
        id: Id,
    },
    /// A later step of a fake-block change of one party (a grate lifting row by row).
    FakeChange {
        view: View,
        changes: Vec<(Pos, Option<State>)>,
    },
    /// Into a section, from the move handler (as [`Job::ToLevel`]).
    ToSection {
        id: Id,
        section: Section,
    },
    /// A fallen player after his respawn: spectator mode where he died, and the death bar.
    Fallen {
        id: Id,
    },
    /// An event of the death bar from `user_interface`, handled on the next tick.
    Ui(crate::death::UiEvent),
    /// A fallen player's bar is looked at again (`force`: opened again after a close he did not ask
    /// for).
    BarRefresh {
        id: Id,
        force: bool,
    },
    /// A player left the group's Level 37 world `name`: it goes when nobody is in it.
    GroupWorldCheck {
        name: String,
    },
    /// The warming chunk tickets of the group world `name` go.
    GroupWorldTickets {
        name: String,
    },
    /// The end of a paid respawn's 20 s of invulnerability (`token`: that respawn).
    Vulnerable {
        id: Id,
        token: u64,
    },
    /// After a teleport into a section: visibility, the party's fake blocks, the first line.
    SectionArrival {
        id: Id,
        section: Section,
    },
}

/// The state of a level: open, being rebuilt, or fenced after a failed rebuild .
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelState {
    Ready,
    Resetting,
    Failed,
}

/// Everything the game holds.
pub struct Game {
    pub template: Arc<Template>,
    pub states: Vec<u16>,
    pub dimension: String,
    pub store: Store,
    /// The players file changed since the last save.
    pub dirty: bool,
    /// The runs file changed since the last save (a join alone does not change it).
    pub runs_dirty: bool,
    pub save_blocked: bool,
    pub data_file: String,
    pub stories: HashMap<Id, Story>,
    pub online: HashMap<Id, Online>,
    pub by_entity: HashMap<i32, Id>,
    pub parties: Parties,
    pub tick: u64,
    /// The later jobs: the kit's timetable of one-shots, in tick then schedule order.
    timers: creator_kit::timed::Timeline<(), Job>,
    /// Each level's state, in `Level::index` order (the city's is always ready: never rebuilt).
    pub levels: [LevelState; 4],
    pub rebuild: Option<rebuild::Rebuild>,
    pub hidden: HashSet<(Id, Id)>,
    pub bars: HashMap<Id, BossBar>,
    pub rng: u64,
    /// Dead members watching their party.
    pub spectators: Spectators,
    /// Where each member who quit with his seat kept was.
    pub away_area: HashMap<Id, Area>,
    /// What each party's clients see differently from the world (lights out, grates, levers).
    pub fake: FakeBlocks,
    /// The fake-block pump's work, for the log: calls, changes, ticks with work, the longest tick.
    pub fake_stats: FakeStats,
    /// Every party's lights-out schedule in Level 0.
    pub lights: LightsOut,
    /// Level 0's ceiling lights.
    pub light_table: Vec<Pos>,
    /// Every session's patches of red ceiling light in Level 0.
    pub red_light: crate::red_light::RedLight,
    /// The lights a patch can stand on (`red_light::candidates`).
    pub red_candidates: Vec<Pos>,
    /// The guiding lights each session is shown in the Dark (`flow::maze_guide`).
    pub maze_lights: std::collections::BTreeMap<u64, std::collections::BTreeSet<Pos>>,
    /// The sound loop each player hears.
    pub playing: crate::ambience::Playing,
    /// Level 37's running water, per player.
    pub currents: crate::ambience::Currents,
    /// What each client reported about the server's packs.
    pub pack_answers: crate::ambience::PackAnswers,
    /// The decorations still to stand, by chunk, and the job's progress (the kit's job: the
    /// chunks due, a part each tick, `decor::SPAWN_PER_TICK` over all of them).
    pub decor: creator_kit::decor::ChunkDecor<crate::decor::Decor, u32>,
    /// Level 0's decorations when the game was made (for the load line).
    pub decor_props: usize,
    /// Level 37's boats.
    pub boats: boats::Boats,
    /// The lobby in this same server (none: the lobby is another server).
    pub one_server: Option<one_server::OneServer>,
    /// One server: the arrival chunks this script keeps warm (ticketed) while nobody is in the game.
    pub warm: one_server::Warm,
    /// Players going back to the lobby, handed to its script once the game's lock is released.
    pub to_lobby: Vec<(Id, bool)>,
    /// The transient props' entities (boats, stalkers): the kit's props and handles.
    pub entities: crate::kit::Entities,
    /// Level 4's sanity switch: the kit's hidden Hunger effect.
    pub sanity: creator_kit::hunger::Hidden,
    /// The stop each player's food bar was last filled in (the kit's fill): none after a death or
    /// at a join, so his next arrival fills it.
    pub fill: creator_kit::hunger::Fill<Stop>,
    /// Who dropped out of a party game that still ran, with its session: his next join by the
    /// lobby's `/continue` takes him back to it (`game::runs::back`); any other join is
    /// a new game and ends the record. Not saved: a script restart forgets it.
    pub dropped: HashMap<Id, u64>,
    /// Whose `continue_group` key goes back to 0 once his data is ready (`game::records`), with
    /// whether this join already settled his return (came back, or was told the game ended).
    pub continue_clear: HashMap<Id, bool>,
    /// Who typed `/continue` in the lobby and waits for the rest of his run's group.
    pub continue_waits: crate::runs::Waits,
    /// Who goes in from the lobby's `/continue`: his join takes up his run, no fresh start.
    pub continuing: HashSet<Id>,
    /// Arrivals that have yet to be placed, with a deadline for retrying placement.
    pub pending_joins: HashMap<Id, PendingJoin>,
    /// Whose last run ended in death while he played alone (said by `/continue`, until
    /// his next game).
    pub died_alone: HashSet<Id>,
    /// Level 0's stalkers.
    pub stalkers: stalker::Stalkers,
    /// The cells each player has stood in, and the level his Tab header shows.
    pub tab_maps: crate::tab_map::Maps,
    /// The mood of each player: Darkness and stings.
    pub moods: crate::atmosphere::Moods,
    /// When each session's Level 4 flicker ends.
    pub flicker_until: HashMap<u64, u64>,
    /// The drops that belong to the player who threw them.
    pub drops: drops::Drops,
    /// What each system of the tick cost.
    pub times: SystemTimes,
    /// The runs left alive, for `/continue` (saved in `runs_file`).
    pub runs: crate::runs::Runs,
    pub runs_file: String,
    /// The players who died in a run and have not respawned alive: where, and their bar.
    pub fallen: HashMap<Id, Fallen>,
    /// A paid respawn's invulnerability: the token of the one job that ends it.
    pub invulnerable: creator_kit::respawn::Invulnerability,
    /// The configured lobby sub-server, or standalone play when absent.
    pub lobby: Option<String>,
    lobby_moves: server_move::Moves,
    /// The paid respawn's product and open purchases.
    pub shop: shop::GameShop,
    /// The task that polls the shop's jobs, while one is open.
    pub shop_task: Option<u32>,
    /// Level 37 in a world per group, and the main world.
    pub worlds: worlds::GroupWorlds,
    /// What players paid for: saved respawns and applied orders (`paid.tsv`, written at once).
    pub paid: crate::data::Paid,
    /// Each online player's record for Play Strawberry: what is owed, his tag.
    pub records: crate::stats::Records,
    /// Level 188's things, figures, circle and end.
    pub city_end: city_end::CityEnd,
    /// Level 0's run-time state: red players, the dead man.
    pub l0: level0::Level0,
    /// The juice barrels taken in each run and the drinks going on.
    pub juice: crate::juice::Juice,
    /// Level 188's run-time state: the night, who reached the city, its parties.
    pub city: city::City,
    /// Level 4's exit and blinds of each party in it.
    pub l4: crate::level4::Office,
    /// Who lies in a vent and who stands on a vent's cover.
    pub crawl: crate::crawl::Crawl,
    /// The notes each party has found in its run.
    pub notes: crate::notebook::Found,
    /// The survey's kit, locks and log, party by party.
    pub survey: survey::Survey,
    /// The notebook's values each player was last sent.
    pub notebook: crate::notebook::Pushed,
    /// `user_interface` did not take the values: none is sent before this tick.
    pub ui_quiet_until: u64,
    /// The windows' clicks and closes, handled on the tick after they came.
    pub window_events: Vec<crate::windows::Event>,
    /// The members of each party waiting at their stop's exit.
    pub exits: one_stop::Exits,
}

/// A player who died in a run and has not respawned alive: a spectator where he died, with the bar,
/// or watching a living member of his group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fallen {
    /// The stop he died in: its start is the checkpoint of a paid respawn.
    pub stop: Stop,
    /// Where he died, rotation and all.
    pub spot: Spot,
    /// The bar's second button as last shown; `None` while no bar is shown (before the respawn,
    /// while watching).
    pub shown: Option<crate::death::Second>,
    /// The page's generation, once `user_interface` showed it.
    pub generation: Option<u64>,
    /// The tick the bar was last opened.
    pub opened_at: u64,
    /// He watches a member (the bar's "Spectate").
    pub watching: bool,
    /// He went back to the lobby dead: no paid respawn any more.
    pub left: bool,
}

/// What each of the tick's systems cost since the last report, measured around its whole work, host
/// calls included. Reported to the log once a minute while someone plays.
#[derive(Debug, Default)]
pub struct SystemTimes {
    total: [u64; SystemTimes::NAMES.len()],
    longest: [u64; SystemTimes::NAMES.len()],
    ticks: u64,
}

impl SystemTimes {
    const NAMES: [&'static str; 22] = [
        "jobs",
        "spectators",
        "lights",
        "red",
        "maze",
        "decor",
        "boats",
        "survival",
        "stalker",
        "mood",
        "drops",
        "scan",
        "sound",
        "fake",
        "level0",
        "city",
        "level4",
        "crawl",
        "notebook",
        "exits",
        "survey",
        // The save (its async task), not one of the tick's systems.
        "save",
    ];
    const SAVE: usize = 21;
    const REPORT_TICKS: u64 = 1_200;

    fn add(&mut self, system: usize, micros: u64) {
        self.total[system] += micros;
        self.longest[system] = self.longest[system].max(micros);
    }

    /// One more tick was measured. The report's text, when one is due: microseconds per tick and the
    /// longest single tick, for the systems that did anything.
    fn tick(&mut self) -> Option<String> {
        self.ticks += 1;
        if self.ticks < Self::REPORT_TICKS {
            return None;
        }
        let parts: Vec<String> = Self::NAMES
            .iter()
            .zip(self.total.iter().zip(&self.longest))
            .filter(|(_, (total, _))| **total > 0)
            .map(|(name, (total, longest))| {
                format!("{name} {} us (max {longest})", total / self.ticks)
            })
            .collect();
        let line = format!("script time per tick: {}", parts.join(", "));
        *self = Self::default();
        Some(line)
    }
}

/// What the fake-block pump did since its queue was last empty.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FakeStats {
    pub calls: u64,
    pub changes: u64,
    pub ticks: u64,
    pub longest_micros: u64,
    pub total_micros: u64,
}

/// The game, once loaded.
pub static GAME: Mutex<Option<Game>> = Mutex::new(None);

/// Runs `f` on the game; `None` when it is not loaded or when this is a nested call (see above).
pub fn with_game<R>(f: impl FnOnce(&mut Game) -> R) -> Option<R> {
    let mut guard = match GAME.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return None,
    };
    guard.as_mut().map(f)
}

/// Takes in a player who was online before the game loaded, as if he had just joined.
pub fn take_in(player: &strawberry_plugin_api::Player) {
    with_game(|g| {
        let id = host::id_of(player.get_id());
        if g.lobby.is_none() {
            flow::ensure_online(g, player);
        } else if !g.online.contains_key(&id) {
            // His sub-server arrival went to the instance before this one and no second one comes:
            // waiting for it would end in a kick. A new run, never a `/continue`.
            flow::joined_with(g, player, None, false);
        }
        crawl::taken_in(g, player, id);
    });
}

/// A plugin message to this plugin: an event of the death bar or of a window from
/// `user_interface` is handled on the next tick (never inside that plugin's own call). Anything
/// else is ignored.
pub fn plugin_message(from: &str, message: &[u8]) {
    if from != crate::death::UI_PLUGIN {
        return;
    }
    if let Some(event) = crate::death::ui_event(message) {
        with_game(|g| g.later(1, Job::Ui(event)));
    } else if let Some(event) = crate::windows::event(message) {
        with_game(|g| notebook::window_event(g, event));
    }
}

impl Game {
    /// The server stops: every player alive in a stop keeps his run.
    pub fn keep_all(&mut self) {
        runs::keep_all(self);
    }
}

/// Installs a freshly loaded game.
pub fn install(game: Game) {
    *GAME.lock().unwrap_or_else(PoisonError::into_inner) = Some(game);
}

/// Takes the game out (on unload).
pub fn take() -> Option<Game> {
    GAME.lock().unwrap_or_else(PoisonError::into_inner).take()
}

impl Game {
    #[must_use]
    pub fn new(
        template: Arc<Template>,
        states: Vec<u16>,
        dimension: String,
        store: Store,
        data_file: String,
    ) -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |d| {
                u64::try_from(d.as_nanos() & u128::from(u64::MAX)).unwrap_or(1)
            });
        let decor = crate::decor::every_chunk(&template);
        let light_table = crate::lights_out::lights(&template);
        // A red patch stands on a light with a floor open to walk into under it.
        let open = |x, z| {
            template.block_at(x, geom::FLOOR_Y + 1, z) == crate::palette::AIR
                && template.block_at(x, geom::FLOOR_Y + 2, z) == crate::palette::AIR
        };
        let red_candidates = crate::red_light::candidates(&light_table, &open);
        let decor_props = decor
            .values()
            .flatten()
            .filter(|d| d.place == crate::decor::Place::Level0)
            .count();
        Self {
            states,
            dimension,
            store,
            dirty: false,
            runs_dirty: false,
            save_blocked: false,
            data_file,
            stories: HashMap::new(),
            online: HashMap::new(),
            by_entity: HashMap::new(),
            parties: Parties::default(),
            tick: 0,
            timers: creator_kit::timed::Timeline::new(0),
            levels: [LevelState::Ready; 4],
            rebuild: None,
            hidden: HashSet::new(),
            bars: HashMap::new(),
            rng: seed | 1,
            spectators: Spectators::default(),
            away_area: HashMap::new(),
            fake: FakeBlocks::default(),
            fake_stats: FakeStats::default(),
            lights: LightsOut::default(),
            light_table,
            red_light: crate::red_light::RedLight::default(),
            red_candidates,
            maze_lights: std::collections::BTreeMap::new(),
            playing: crate::ambience::Playing::default(),
            currents: crate::ambience::Currents::default(),
            pack_answers: crate::ambience::PackAnswers::default(),
            decor: crate::decor::chunk_decor(decor),
            decor_props,
            boats: boats::Boats::default(),
            one_server: None,
            warm: one_server::Warm::default(),
            to_lobby: Vec::new(),
            entities: crate::kit::Entities::new(creator_kit::props::run_id(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
                0,
            )),
            sanity: creator_kit::hunger::Hidden::default(),
            fill: creator_kit::hunger::Fill::default(),
            dropped: HashMap::new(),
            continue_clear: HashMap::new(),
            continue_waits: crate::runs::Waits::default(),
            continuing: HashSet::new(),
            pending_joins: HashMap::new(),
            died_alone: HashSet::new(),
            stalkers: stalker::Stalkers::default(),
            tab_maps: crate::tab_map::Maps::default(),
            moods: crate::atmosphere::Moods::default(),
            flicker_until: HashMap::new(),
            drops: drops::Drops::default(),
            times: SystemTimes::default(),
            runs: crate::runs::empty(),
            runs_file: RUNS_FILE.into(),
            fallen: HashMap::new(),
            invulnerable: creator_kit::respawn::Invulnerability::default(),
            lobby: None,
            lobby_moves: server_move::Moves::default(),
            shop: shop::GameShop::default(),
            shop_task: None,
            worlds: worlds::GroupWorlds::default(),
            paid: crate::data::Paid::default(),
            records: crate::stats::Records::default(),
            city_end: city_end::CityEnd::default(),
            l0: level0::Level0::default(),
            juice: crate::juice::Juice::default(),
            city: city::City::default(),
            l4: crate::level4::Office::default(),
            crawl: crate::crawl::Crawl::default(),
            notes: crate::notebook::Found::default(),
            survey: survey::Survey::default(),
            notebook: crate::notebook::Pushed::default(),
            ui_quiet_until: 0,
            window_events: Vec::new(),
            exits: one_stop::Exits::default(),
            template,
        }
    }

    /// Schedules `job` in `delay` ticks (at least 1).
    /// Whether it was queued: at the kit's cap (`timed::MAX_EVENTS` waiting) a job is refused, said
    /// loud once; a caller whose job must never be lost acts on the answer.
    pub fn later(&mut self, delay: u64, job: Job) -> bool {
        static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let at = self.tick + delay.max(1);
        // The cap is checked first, so the job is formatted only when it is dropped; `add` takes
        // it.
        if self.timers.len() < creator_kit::timed::MAX_EVENTS {
            return self
                .timers
                .add((), job, creator_kit::timed::When::Once(at))
                .is_some();
        }
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let what = format!("{job:?}");
            host::log_error(&format!(
                "Backrooms Demo: {} jobs wait, the most the game's timetable holds; a job is DROPPED ({what:.120}); later drops are not said again",
                creator_kit::timed::MAX_EVENTS
            ));
        }
        false
    }

    /// The jobs due now, in the order they were scheduled.
    fn due(&mut self) -> Vec<Job> {
        if self.timers.next_due().is_none_or(|at| at > self.tick) {
            return Vec::new();
        }
        self.timers
            .due(self.tick)
            .into_iter()
            .map(|d| d.what)
            .collect()
    }

    /// A random number below `n` (xorshift).
    pub fn random(&mut self, n: u64) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x % n.max(1)
    }

    pub fn story(&mut self, id: Id) -> &mut Story {
        self.stories.entry(id).or_default()
    }

    /// The player's saved progress (an empty one if none was saved).
    #[must_use]
    pub fn progress(&self, id: Id) -> crate::data::Progress {
        self.store.get(id).cloned().unwrap_or_default()
    }

    #[must_use]
    pub fn lang(&self, id: Id) -> Lang {
        self.online.get(&id).map_or(Lang::En, |o| o.lang)
    }

    /// The player's client.
    #[must_use]
    pub fn edition(&self, id: Id) -> Edition {
        self.online.get(&id).map_or(Edition::Java, |o| o.edition)
    }

    #[must_use]
    pub fn area(&self, id: Id) -> Area {
        self.online.get(&id).map_or(Area::Elsewhere, |o| o.area)
    }

    /// Whether his area is `level`.
    #[must_use]
    pub fn in_level(&self, id: Id, level: Level) -> bool {
        self.area(id) == Area::Level(level)
    }

    /// Whether he may enter `level`: the previous level's objective is done.
    #[must_use]
    pub fn can_access(&self, id: Id, level: Level) -> bool {
        let p = self.progress(id);
        match level {
            Level::L0 => true,
            Level::L37 => p.l0_done,
            Level::L4 => p.l37_done,
            Level::L188 => p.story_completed,
        }
    }

    /// The online session members in `level` who are not spectating, the player first.
    #[must_use]
    pub fn session_in_level(&self, id: Id, level: Level) -> Vec<Id> {
        self.parties
            .session_members(id)
            .into_iter()
            .filter(|m| {
                self.in_level(*m, level)
                    && !self.spectators.is_spectating(*m)
                    && !self.fallen.contains_key(m)
            })
            .collect()
    }

    // ------------------------------------------------------------ runs

    /// A join starts the Backrooms from the beginning: the run's level flags go. What is his for
    /// good stays: the unlock (he noclipped once), the Pool tag, the story finished, the nodes'
    /// first clicks.
    pub fn fresh_start(&mut self, id: Id) {
        // His juice barrels are full again in this run.
        self.juice.new_run(id);
        // And nothing of the map on Tab is open.
        self.tab_maps.start(id);
        // Nor a note found, when he plays alone (a party's list is its session's).
        self.notes.forget(crate::notebook::Owner::Alone(id));
        let p = self.progress(id);
        if p.l0_done || p.l37_done || p.story_completed {
            let p = self.progress_mut(id);
            p.l0_done = false;
            p.l37_done = false;
            p.story_completed = false;
            self.mark_players_dirty();
        }
    }

    /// His place in his run now: his flags and his stop. None outside a stop of the path.
    #[must_use]
    pub fn seat_of(&self, id: Id) -> Option<crate::runs::Seat> {
        let p = self.progress(id);
        // Back on Level 4's side of the skywalk, a run of the city is still the city's.
        let here = self.area(id).stop()?;
        let session = self.parties.session_of(id);
        let stop = self.city.onward(session, id, here, p.story_completed);
        Some(crate::runs::Seat {
            l0_done: p.l0_done,
            l37_done: p.l37_done,
            story_completed: p.story_completed,
            stop,
            checkpoint: u8::try_from(self.checkpoint_index(id, stop)).unwrap_or(u8::MAX),
        })
    }

    /// The group of his run now: the members of his session alive (online, or away after leaving
    /// it alive), not fallen or spectating, himself first.
    #[must_use]
    pub fn run_group(&self, id: Id) -> Vec<Id> {
        self.parties
            .session_members(id)
            .into_iter()
            .filter(|m| {
                *m == id
                    || ((self.online.contains_key(m) || self.parties.is_away(*m))
                        && !self.fallen.contains_key(m)
                        && !self.spectators.is_spectating(*m))
            })
            .collect()
    }

    /// He leaves his run alive (a quit, the server stopping): his seat is kept for `/continue`.
    /// Nothing for a fallen or spectating player (his death ended it), or outside a stop.
    pub fn keep_run(&mut self, id: Id) -> Option<u64> {
        if self.fallen.contains_key(&id)
            || self.spectators.is_spectating(id)
            || self.online.get(&id).is_some_and(|o| o.dead)
        {
            return None;
        }
        let seat = self.seat_of(id)?;
        let group = self.run_group(id);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let session = self.parties.session_of(id);
        let before = self.runs.clone();
        let run = self.runs.keep(session, id, &group, seat, now);
        if self.runs != before {
            self.mark_runs_dirty();
        }
        run
    }

    /// His part of the run his session plays ends: a death not paid for, the lobby, the story's end.
    pub fn end_run(&mut self, id: Id) {
        self.juice.new_run(id);
        if self.runs.end(id, self.parties.session_of(id)) {
            self.mark_runs_dirty();
        }
    }

    /// Whether he plays alone: nobody else in his session (online, or away with a kept seat).
    #[must_use]
    pub fn alone(&self, id: Id) -> bool {
        self.parties.session_members(id).len() == 1
    }

    /// His run ends in death (the bar's "Return to lobby", or a leave while dead and not
    /// paid for). Played alone, it is over for good: no seat stays (none is kept while he is
    /// dead), and `/continue` tells him so. `true` when he played alone.
    pub fn end_dead_run(&mut self, id: Id) -> bool {
        self.end_run(id);
        let alone = self.alone(id);
        if alone {
            self.died_alone.insert(id);
        }
        alone
    }

    /// The line `/continue` says when he has nothing to go on with.
    #[must_use]
    pub fn nothing_key(&self, id: Id) -> &'static str {
        if self.died_alone.contains(&id) {
            "backrooms.death.alone_over"
        } else {
            "backrooms.run.nothing"
        }
    }

    /// His kept seat in his session ran out: what the game held for him while he was away goes
    /// (his story, spectating, death, juice claims), unless he is back online.
    pub fn seat_expired(&mut self, id: Id) {
        self.away_area.remove(&id);
        if !self.online.contains_key(&id) {
            self.stories.remove(&id);
            self.spectators.forget(id);
            // His death stays with his drop record (it lives while his session does), so a late
            // `/continue` brings him back dead: no life without Berry Points.
            if !self.dropped.contains_key(&id) {
                self.fallen.remove(&id);
            }
            self.juice.new_run(id);
            self.continue_clear.remove(&id);
        }
    }

    /// He quit: his `continue_group` key no longer waits to be cleared (his next join asks again).
    pub fn quit_continue(&mut self, id: Id) {
        self.pending_joins.remove(&id);
        self.continue_clear.remove(&id);
        self.continuing.remove(&id);
    }

    /// Takes up a kept seat: his flags as they were; the stop to go to.
    pub fn take_up(&mut self, id: Id, seat: crate::runs::Seat) -> Stop {
        let p = self.progress_mut(id);
        p.l0_done = seat.l0_done;
        p.l37_done = seat.l37_done;
        p.story_completed = seat.story_completed;
        if seat.l0_done || seat.l37_done || seat.story_completed {
            p.unlocked = true;
        }
        self.mark_players_dirty();
        // His party's last checkpoint there; in Level 37 that is its valve count, which
        // comes back with it (the valves in order, as the party pulled them: the gates and grates
        // follow the count, and the claims of first pulls are saved apart, so nothing is paid
        // twice).
        let index = usize::from(seat.checkpoint).min(crate::kit::checkpoint_count(seat.stop) - 1);
        if seat.stop == Stop::Level(Level::L37) {
            let progress = self.progress(id);
            let story = self.story(id);
            for node in Level::L37.nodes().iter().take(index) {
                story.activate(Level::L37, node, &progress);
            }
        }
        self.story(id).reach_checkpoint(seat.stop, index);
        seat.stop
    }

    /// What `/continue` does for him: his party is the online members of his session (or he alone).
    #[must_use]
    pub fn continue_check(&self, id: Id) -> crate::runs::Continue {
        let party: Vec<Id> = self
            .parties
            .session_members(id)
            .into_iter()
            .filter(|m| *m == id || (self.online.contains_key(m) && !self.parties.is_away(*m)))
            .collect();
        let run = self.runs.of(id);
        let playing = |session: u64| {
            let members = self.runs.get(run.unwrap_or(0)).map(|r| &r.members);
            self.parties.members_of(session).iter().any(|m| {
                *m != id
                    && self.online.contains_key(m)
                    && !self.parties.is_away(*m)
                    && members.is_some_and(|g| g.contains(m))
            })
        };
        self.runs.check(id, &party, &playing)
    }

    /// Whether he has a seat in a kept run.
    #[must_use]
    pub fn has_seat(&self, id: Id) -> bool {
        self.runs
            .of(id)
            .and_then(|run| self.runs.get(run))
            .is_some_and(|r| r.seats.contains_key(&id))
    }

    /// `/continue` is the lobby's when the game has a lobby in its server; on a server
    /// without one (a dev server, or the two-server game, whose lobby cannot send a group back
    /// together) the game's own `/continue` takes up the run.
    #[must_use]
    pub const fn continue_in_lobby(&self) -> bool {
        self.one_server.is_some()
    }

    /// The lobby's `/continue` of `id` (`here`: a member still in the lobby). Those who go
    /// are marked [`Game::continuing`].
    pub fn lobby_continue(&mut self, id: Id, here: &dyn Fn(Id) -> bool) -> crate::runs::FromLobby {
        use crate::runs::FromLobby;
        let run = self.runs.of(id);
        let members = run
            .and_then(|r| self.runs.get(r))
            .map(|r| r.members.clone());
        let playing = |session: u64| {
            self.parties.members_of(session).iter().any(|m| {
                *m != id
                    && self.online.contains_key(m)
                    && !self.parties.is_away(*m)
                    && members.as_ref().is_some_and(|g| g.contains(m))
            })
        };
        let mut waits = std::mem::take(&mut self.continue_waits);
        let decided =
            crate::runs::from_lobby(&self.runs, &mut waits, id, self.tick, here, &playing);
        self.continue_waits = waits;
        match &decided {
            FromLobby::Rejoin => {
                self.continuing.insert(id);
            }
            FromLobby::Go { members, .. } => self.continuing.extend(members.iter().copied()),
            FromLobby::Nothing | FromLobby::Wait(_) => {}
        }
        decided
    }

    /// The names of `ids`, for a line he reads.
    #[must_use]
    pub fn run_names(&self, ids: &[Id]) -> String {
        ids.iter()
            .filter_map(|m| self.name_of(*m))
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    // ------------------------------------------------------------ the death bar

    /// He died in `stop` at `spot`: a spectator there until he chooses on the bar. His
    /// kept seat goes at once (seats are kept at each stop; a crash while he is dead must not
    /// bring him back alive there); a paid respawn's arrival keeps it again.
    pub fn fall(&mut self, id: Id, stop: Stop, spot: Spot) {
        let session = self.parties.session_of(id);
        let ended = self.runs.end(id, session)
            || self
                .runs
                .of(id)
                .is_some_and(|run| self.runs.take_seat(run, id).is_some());
        if ended {
            self.mark_runs_dirty();
        }
        self.fallen.insert(
            id,
            Fallen {
                stop,
                spot,
                shown: None,
                generation: None,
                opened_at: 0,
                watching: false,
                left: false,
            },
        );
    }

    #[must_use]
    pub fn is_fallen(&self, id: Id) -> bool {
        self.fallen.contains_key(&id)
    }

    /// The paid respawn is his only while he is dead and has not gone back to the lobby.
    #[must_use]
    pub fn may_respawn(&self, id: Id) -> bool {
        self.fallen.get(&id).is_some_and(|f| !f.left)
    }

    /// He went back to the lobby while dead (a quit): he stays dead, and may only watch.
    pub fn left_dead(&mut self, id: Id) {
        if let Some(f) = self.fallen.get_mut(&id) {
            f.left = true;
        }
    }

    /// The bar's second button for him: "Spectate" while a member of his group is alive and online
    /// in the stop he died in, else "Return to lobby".
    #[must_use]
    pub fn second_button(&self, id: Id) -> crate::death::Second {
        let living = self.fallen.get(&id).map_or(0, |f| {
            self.living_ids(id, f.stop)
                .into_iter()
                .filter(|(m, online)| *m != id && *online)
                .count()
        });
        crate::death::Second::for_living(living)
    }

    /// The members of `id`'s session alive in `stop`, in ticket order, with whether each is online:
    /// online there, or away with his seat kept whose last place was there; not spectating and not
    /// fallen.
    #[must_use]
    pub fn living_ids(&self, id: Id, stop: Stop) -> Vec<(Id, bool)> {
        self.parties
            .ticket_order(id)
            .into_iter()
            .filter(|m| !self.spectators.is_spectating(*m) && !self.fallen.contains_key(m))
            .filter_map(|m| {
                if let Some(o) = self.online.get(&m) {
                    (o.area.stop() == Some(stop)).then_some((m, true))
                } else {
                    (self.parties.is_away(m)
                        && self.away_area.get(&m).and_then(|a| a.stop()) == Some(stop))
                    .then_some((m, false))
                }
            })
            .collect()
    }

    /// `level37ValveProgress` for the player's party: the members online and those away whose
    /// seat is kept.
    #[must_use]
    pub fn valve_progress(&self, id: Id) -> i32 {
        let members: Vec<Id> = self
            .parties
            .session_members(id)
            .into_iter()
            .filter(|m| self.online.contains_key(m) || self.parties.is_away(*m))
            .collect();
        let empty = Story::default();
        let progress: Vec<(&Story, crate::data::Progress)> = members
            .iter()
            .map(|m| (self.stories.get(m).unwrap_or(&empty), self.progress(*m)))
            .collect();
        crate::story::party_valve_progress(progress.iter().map(|(s, p)| (*s, p)))
    }

    /// The last checkpoint of `id`'s party in `stop`, an index of
    /// `kit::checkpoint_spot`: in Level 37 the party's valve count (the deck, then the valve last
    /// pulled); elsewhere the furthest any member of his session (online, or away after leaving it
    /// alive) reached in this run.
    #[must_use]
    pub fn checkpoint_index(&self, id: Id, stop: Stop) -> usize {
        let last = crate::kit::checkpoint_count(stop) - 1;
        if stop == Stop::Level(Level::L37) {
            return usize::try_from(self.valve_progress(id))
                .unwrap_or(0)
                .min(last);
        }
        self.parties
            .session_members(id)
            .into_iter()
            .filter(|m| *m == id || self.online.contains_key(m) || self.parties.is_away(*m))
            .filter_map(|m| self.stories.get(&m))
            .map(|s| s.checkpoint(stop))
            .max()
            .unwrap_or(0)
            .min(last)
    }

    /// What `id`'s online party found of Level 0's events, as a mask (`places::Event::bit`): every
    /// event once a member finished the level.
    #[must_use]
    pub fn l0_events(&self, id: Id) -> u8 {
        let members: Vec<Id> = self
            .parties
            .session_members(id)
            .into_iter()
            .chain(std::iter::once(id))
            .filter(|m| self.online.contains_key(m) || self.parties.is_away(*m))
            .collect();
        let empty = Story::default();
        let progress: Vec<(&Story, crate::data::Progress)> = members
            .iter()
            .map(|m| (self.stories.get(m).unwrap_or(&empty), self.progress(*m)))
            .collect();
        crate::story::party_l0_events(progress.iter().map(|(s, p)| (*s, p)))
    }

    /// The players a chat line of `id` reaches: the online members of his session, himself
    /// included and first, the others in id order (a solo player hears only himself).
    #[must_use]
    pub fn chat_recipients(&self, id: Id) -> Vec<Id> {
        let mut out: Vec<Id> = self
            .parties
            .session_members(id)
            .into_iter()
            .filter(|m| *m == id || self.online.contains_key(m))
            .collect();
        out[1..].sort_unstable();
        out
    }

    /// The player is free for a party prompt: online and in the office.
    #[must_use]
    pub fn available(&self, id: Id) -> bool {
        self.online.get(&id).is_some_and(|o| o.area == Area::Office)
    }

    #[must_use]
    pub fn level_state(&self, level: Level) -> LevelState {
        self.levels[level.index()]
    }

    #[must_use]
    pub fn unavailable(&self, level: Level) -> bool {
        self.level_state(level) != LevelState::Ready
    }

    /// Both files are written at the next save (a test, or a change of both).
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.runs_dirty = true;
    }

    /// A player's saved progress changed (`progress_mut`, `reset_progress`): only the
    /// players file is written at the next save.
    pub fn mark_players_dirty(&mut self) {
        self.dirty = true;
    }

    /// The kept runs changed: only the runs file is written at the next save.
    pub fn mark_runs_dirty(&mut self) {
        self.runs_dirty = true;
    }

    /// The write of `path` failed: that file is written again at the next save. A path
    /// that is neither file (none is) makes both dirty: nothing is ever left unwritten.
    pub fn mark_file_dirty(&mut self, path: &str) {
        if path == self.data_file {
            self.dirty = true;
        } else if path == self.runs_file {
            self.runs_dirty = true;
        } else {
            self.mark_dirty();
        }
    }

    /// A join's name and `last_seen` (`now`, seconds). Only the players file is written,
    /// and only for a new name or when `last_seen` is a minute old: a busy server does not
    /// rewrite its files at every join.
    pub fn seen(&mut self, id: Id, name: &str, now: u64) {
        let entry = self.progress_mut(id);
        let mut changed = false;
        if crate::data::valid_name(name) && entry.name != name {
            entry.name = name.to_owned();
            changed = true;
        }
        if changed || now.saturating_sub(entry.last_seen) >= SEEN_PERIOD_SECS {
            entry.last_seen = now;
            self.dirty = true;
        }
    }

    /// A save took `total`, of which `built` inside the game's lock (the files' text):
    /// counted with the systems' times; the line to log when it was slow.
    pub fn saved_in(
        &mut self,
        built: std::time::Duration,
        total: std::time::Duration,
    ) -> Option<String> {
        let micros = u64::try_from(total.as_micros()).unwrap_or(u64::MAX);
        self.times.add(SystemTimes::SAVE, micros);
        (total.as_millis() > u128::from(SLOW_SAVE_MS)).then(|| {
            format!(
                "Backrooms Demo: a save took {total:?} ({built:?} of it building the files' text \
                 in the game's lock)"
            )
        })
    }

    // ------------------------------------------------------------ place and progress

    /// Where the player is now. Every change of a player's area goes through here (a move inside
    /// the same place changes nothing).
    pub fn set_area(&mut self, id: Id, area: Area) {
        if let Some(o) = self.online.get_mut(&id)
            && o.area != area
        {
            o.area = area;
            // A living member who left or entered a stop changes whom a fallen member may watch.
            if !self.fallen.is_empty() && !self.fallen.contains_key(&id) {
                death::others_changed(self, id);
            }
        }
    }

    /// His saved progress, to change. Every change of it goes through here.
    pub fn progress_mut(&mut self, id: Id) -> &mut Progress {
        self.store.entry(id)
    }

    /// `/backrooms reset`: his saved progress goes; whether he had any.
    pub fn reset_progress(&mut self, id: Id) -> bool {
        self.store.reset(id)
    }

    /// A player's name: as he is online, else as it was saved.
    #[must_use]
    pub fn name_of(&self, id: Id) -> Option<String> {
        self.online
            .get(&id)
            .map(|o| o.name.clone())
            .or_else(|| self.store.get(id).map(|p| p.name.clone()))
    }

    // ------------------------------------------------------------ fake blocks

    /// The fake blocks the player should see: his session's in the stop he is in or, as a
    /// spectator, in the stop he watches. None in the office and outside a session.
    #[must_use]
    pub fn fake_view(&self, id: Id) -> Option<View> {
        let session = self.parties.session_of(id)?;
        let stop = match self.spectators.get(id) {
            Some(watch) => Some(watch.stop),
            None => self.area(id).stop(),
        }?;
        Some((session, stop))
    }

    /// Where the player was last seen, and the chunks his client holds around it.
    #[must_use]
    pub fn held(&self, id: Id) -> Option<(Pos, Held)> {
        let o = self.online.get(&id)?;
        let at = geom::block_of(o.pos.0, o.pos.1, o.pos.2);
        Some((at, Held::around(at, o.view_distance)))
    }

    /// The kit's layer learns where the game last saw the player and the view distance his client
    /// holds: it queues his blocks nearest to him first, and only inside those chunks. False when
    /// he is not online.
    pub fn fake_here(&mut self, id: Id) -> bool {
        let Some(o) = self.online.get(&id) else {
            return false;
        };
        let (at, distance) = (geom::block_of(o.pos.0, o.pos.1, o.pos.2), o.view_distance);
        let transport = self.fake.transport(id).unwrap_or_default();
        self.fake.joined(id, at, distance, transport);
        true
    }

    /// Changes `view`'s fake blocks (`None`: back to the world's) and queues them for the
    /// members who see it, where their clients hold the chunk.
    pub fn fake_change(&mut self, view: View, changes: &[(Pos, Option<State>)]) {
        let members: Vec<Id> = self.fake.members_of(&view).collect();
        for m in members {
            self.fake_here(m);
        }
        self.fake.change(&view, changes);
    }

    /// The fake-block work of one tick, pure: a member whose view changed sees the new one
    /// (his old fake blocks go back, the new ones come), views of ended sessions go, and the
    /// pump's calls of this tick are returned.
    pub fn fake_plan(&mut self) -> Vec<Batch> {
        let changed: Vec<(Id, Option<View>, Option<View>)> = self
            .online
            .keys()
            .filter_map(|id| {
                // No stop draws an overlay any more: one left over
                // from before goes with the next look.
                let want = self.fake_view(*id);
                (self.fake.view_of(*id) != want.as_ref() || self.fake.overlay_of(*id).is_some())
                    .then_some((*id, want, None))
            })
            .collect();
        for (id, want, over) in changed {
            if self.fake_here(id) {
                self.fake.show(id, want, over);
            }
        }
        if self.tick.is_multiple_of(20) {
            let parties = &self.parties;
            self.fake.retain_views(|v| parties.has_session(v.0));
        }
        let (template, states) = (&self.template, &self.states);
        self.fake
            .pump(|(x, y, z)| world_state(template, states, x, y, z))
    }

    /// One game tick: due jobs, party timeouts, a slice of a running rebuild.
    pub fn on_tick(&mut self, server: &Server) {
        self.tick += 1;
        let tick = self.tick;
        // The group worlds the async makers finished (nothing while none is on its way).
        worlds::take_made(self, server);
        // Ready events that found the game busy (nothing while none did).
        records::take_waiting(self, server);
        // Where each player plays, for a lobby's friend page (writes only on a change).
        if tick % notebook::PERIOD == 0 {
            records::wheres(self, server);
        }
        let available: HashSet<Id> = self
            .online
            .iter()
            .filter(|(_, o)| o.area == Area::Office)
            .map(|(k, _)| *k)
            .collect();
        let actions = self.parties.tick(tick, &|id| available.contains(&id));
        flow::party_actions(self, server, actions);
        let systems: [fn(&mut Self, &Server); 21] = [
            |g, server| {
                events::take_late_joins(g, server);
                server_move::tick(g, server);
                flow::settle_joins(g, server);
                for job in g.due() {
                    flow::run_job(g, server, job);
                }
            },
            flow::spectators_tick,
            flow::lights_tick,
            flow::red_light_tick,
            flow::maze_tick,
            flow::decor_tick,
            boats::tick,
            survival::tick,
            stalker::tick,
            atmosphere::tick,
            drops::tick,
            flow::entity_scan,
            flow::ambience_tick,
            flow::fake_tick,
            level0::tick,
            city::tick,
            level4::tick,
            crawl::tick,
            notebook::tick,
            one_stop::tick,
            survey::tick,
        ];
        let playing = !self.online.is_empty();
        for (i, system) in systems.into_iter().enumerate() {
            if playing {
                let started = std::time::Instant::now();
                system(self, server);
                let micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                self.times.add(i, micros);
            } else {
                system(self, server);
            }
        }
        if playing && let Some(line) = self.times.tick() {
            strawberry_plugin_api::logging::log(
                strawberry_plugin_api::logging::LogLevel::Info,
                &format!("Backrooms Demo: {line}"),
            );
        }
        if self.rebuild.is_some() {
            rebuild::step(self, server);
        }
    }

    /// The files to save, if anything changed since the last save: the players, then the runs.
    /// A file damaged at load is kept as it is and blocks only itself: `save_blocked`
    /// the players file, an empty `runs_file` the runs.
    /// Each file only when it changed.
    pub fn snapshot(&mut self) -> Vec<(String, String)> {
        self.snapshot_except(|_| false)
    }

    /// [`Self::snapshot`] without the files `busy` names (the server is still writing
    /// them): such a file stays dirty and is taken at a later save, so it never has two writes at
    /// once and an older write can never land over a newer one.
    pub fn snapshot_except(&mut self, busy: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let mut files = Vec::with_capacity(2);
        if self.dirty && !self.save_blocked && !busy(&self.data_file) {
            files.push((self.data_file.clone(), self.store.to_text()));
            self.dirty = false;
        }
        if self.runs_dirty && !self.runs_file.is_empty() && !busy(&self.runs_file) {
            files.push((self.runs_file.clone(), self.runs.to_text()));
            self.runs_dirty = false;
        }
        files
    }

    /// The last save at unload: every file that changed, and every file the server is
    /// still writing (`busy`), with whether it changed since that write started (its dirty flag:
    /// [`Self::snapshot_except`] cleared it when it started, and left a busy file's flag alone). A
    /// file that did not change has the running write's text. A file damaged at load is never
    /// taken.
    pub fn snapshot_at_unload(
        &mut self,
        busy: impl Fn(&str) -> bool,
    ) -> Vec<(String, String, bool)> {
        let mut files = Vec::with_capacity(2);
        if !self.save_blocked && (self.dirty || busy(&self.data_file)) {
            files.push((self.data_file.clone(), self.store.to_text(), self.dirty));
            self.dirty = false;
        }
        if !self.runs_file.is_empty() && (self.runs_dirty || busy(&self.runs_file)) {
            files.push((self.runs_file.clone(), self.runs.to_text(), self.runs_dirty));
            self.runs_dirty = false;
        }
        files
    }
}

/// Writes the data file atomically: a temporary file, then a rename over the old one. In the
/// plugin's own call: the periodic save hands its files to the server instead
/// ([`writes`]); this is left for a file larger than one server write takes.
pub fn save(path: &str, text: &str) -> Result<(), String> {
    let temporary = format!("{path}.tmp");
    std::fs::write(&temporary, text)
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|e| e.to_string())
}

/// [`save`], and on the disk for good when it returns `Ok` (the SDK's `files` module:
/// a write is durable after `sync_all` of the file, a rename after the folder's): the paid
/// ledger before the server is told (`purchases.applied`), and the last save at unload, whose
/// answer is known. An error before the rename leaves the old file whole, and is returned. Once
/// the rename is done the file holds the new text: a failed sync of the folder is then only
/// logged (once), never returned, since a caller that rolled back would no longer match the file.
pub fn save_durably(path: &str, text: &str) -> Result<(), String> {
    use std::io::Write as _;
    static FOLDER_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let temporary = format!("{path}.tmp");
    std::fs::File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|e| e.to_string())?;
    let folder = std::path::Path::new(path)
        .parent()
        .filter(|f| !f.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    if let Err(e) = std::fs::File::open(folder).and_then(|f| f.sync_all())
        && !FOLDER_SAID.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        host::log_error(&format!(
            "Backrooms Demo: {path} is written, but its folder could not be synced ({e}); a power \
             loss could still undo the last write"
        ));
    }
    Ok(())
}

/// The world's block state at a position: the game never places a block, so it is the
/// template's.
#[must_use]
pub fn world_state(template: &Template, states: &[u16], x: i32, y: i32, z: i32) -> State {
    states
        .get(usize::from(template.block_at(x, y, z)))
        .copied()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        Game::new(
            Arc::new(Template::build()),
            vec![0; crate::palette::COUNT],
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        )
    }

    /// A saved respawn is paid for: neither a run's end (every join starts over) nor `/backrooms
    /// reset` takes it, and the run files never hold it.
    #[test]
    fn a_saved_respawn_survives_a_run_reset() {
        let mut g = game();
        let id: Id = 0x42;
        g.progress_mut(id).unlocked = true;
        g.paid.add_respawn(id);
        g.end_run(id);
        assert!(g.reset_progress(id));
        assert_eq!(g.paid.respawns(id), 1);
        g.dirty = true;
        for (path, text) in g.snapshot() {
            assert!(!text.contains("paid"), "{path}");
        }
        assert_eq!(g.paid.respawns(id), 1);
    }

    /// A spectator's camera is read only once it was put on a member: right after his death, his
    /// respawn or his join it can only be his own, which would read as a sneak and move him on to
    /// the next member.
    #[test]
    fn the_camera_is_read_only_once_it_was_put_on_a_member() {
        let mut o = Online::new("a".into(), Lang::En, 7, Area::Level(Level::L0));
        assert!(!o.camera_due(500), "joined: not on a member yet");
        o.camera_at = Some(500);
        assert!(
            !o.camera_due(501),
            "the new camera is not on the client yet"
        );
        assert!(o.camera_due(502));
        o.camera_at = None;
        assert!(
            !o.camera_due(900),
            "died: his own camera until he is put on a member again"
        );
    }

    #[test]
    fn the_game_assumes_view_distance_11_until_it_knows_better() {
        assert_eq!(VIEW_DISTANCE, 11);
        let o = Online::new("a".into(), Lang::En, 7, Area::Office);
        assert_eq!(o.view_distance, 11);
    }

    #[test]
    fn areas_follow_the_bands() {
        assert_eq!(Area::at(80.5, 65.0, 19.0), Area::Level(Level::L0));
        assert_eq!(Area::at(80.5, 65.0625, -326.5), Area::Office);
        assert_eq!(
            Area::at(98.5, 65.0625, -326.5),
            Area::Elsewhere,
            "east of the office: reality is one room"
        );
        assert_eq!(
            Area::at(89.5, 65.0625, -326.5),
            Area::Elsewhere,
            "between the rooms"
        );
        assert_eq!(Area::at(200.0, 65.0, 50.0), Area::Elsewhere);
        assert!(Area::at(300.0, 65.0, 10.0).in_backrooms());
    }

    /// The office is only its room: a player on its roof (feet at Y 70) or below its floor is not
    /// in it, so a join or a respawn puts him where he belongs. A new player spawns on top of the
    /// world spawn's column, Level 0's roof: Level 0, whose whole column is the level.
    #[test]
    fn the_office_roof_is_not_the_office() {
        assert_eq!(Area::at(80.5, 70.0, -326.5), Area::Elsewhere, "on the roof");
        assert_eq!(Area::at(80.5, 66.2, -326.5), Area::Office, "jumping inside");
        assert_eq!(
            Area::at(80.5, 63.0, -326.5),
            Area::Elsewhere,
            "below the floor"
        );
        assert_eq!(
            Area::at(80.5, 90.0, 19.0),
            Area::Level(Level::L0),
            "a level is its whole column"
        );
    }

    /// The report comes once a minute, names only what did anything, and starts over.
    #[test]
    fn the_time_report_comes_once_a_minute() {
        let mut t = SystemTimes::default();
        t.add(6, 2_400);
        t.add(6, 100);
        for _ in 1..SystemTimes::REPORT_TICKS {
            assert_eq!(t.tick(), None);
        }
        assert_eq!(
            t.tick().as_deref(),
            Some("script time per tick: boats 2 us (max 2400)")
        );
        assert_eq!(t.total[7], 0, "it starts over");
    }

    #[test]
    fn timers_run_in_tick_then_schedule_order() {
        let mut g = game();
        g.later(2, Job::Epilogue { id: 2 });
        g.later(1, Job::Epilogue { id: 1 });
        g.later(2, Job::Epilogue { id: 3 });
        g.tick = 1;
        let first: Vec<_> = g
            .due()
            .into_iter()
            .map(|j| if let Job::Epilogue { id } = j { id } else { 0 })
            .collect();
        assert_eq!(first, vec![1]);
        g.tick = 2;
        let second: Vec<_> = g
            .due()
            .into_iter()
            .map(|j| if let Job::Epilogue { id } = j { id } else { 0 })
            .collect();
        assert_eq!(second, vec![2, 3]);
        assert!(g.due().is_empty());
    }

    /// At the kit's cap a job is refused, and `later` says so; a paid life's protection whose end
    /// could not be queued is taken off at once (never invulnerable for good).
    #[test]
    fn a_full_timetable_refuses_a_job_and_a_protection_without_an_end_is_lifted() {
        let mut g = game();
        for n in 0..creator_kit::timed::MAX_EVENTS {
            assert!(g.later(10, Job::Epilogue { id: n as Id }), "{n}");
        }
        assert!(!g.later(10, Job::Epilogue { id: 1 }), "the cap");
        assert!(
            !super::death::protect(&mut g, 7, 400),
            "its end could not be queued"
        );
        assert!(!g.invulnerable.is_protected(7), "so it is lifted at once");
        let mut fresh = game();
        assert!(super::death::protect(&mut fresh, 7, 400));
        assert!(fresh.invulnerable.is_protected(7));
    }

    /// A job asked for now still waits a tick, and a late tick hands every job due once, in tick
    /// then schedule order.
    #[test]
    fn a_job_waits_at_least_a_tick_and_a_late_tick_hands_each_once() {
        let mut g = game();
        g.later(0, Job::Epilogue { id: 1 });
        assert!(g.due().is_empty(), "not on the tick it was asked");
        g.later(3, Job::Epilogue { id: 3 });
        g.later(2, Job::Epilogue { id: 2 });
        g.tick = 10;
        let all: Vec<_> = g
            .due()
            .into_iter()
            .map(|j| if let Job::Epilogue { id } = j { id } else { 0 })
            .collect();
        assert_eq!(all, vec![1, 2, 3]);
        assert!(g.due().is_empty());
    }

    #[test]
    fn access_follows_the_level_flags() {
        let mut g = game();
        assert!(g.can_access(1, Level::L0));
        assert!(!g.can_access(1, Level::L37));
        g.store.entry(1).l0_done = true;
        assert!(g.can_access(1, Level::L37));
        assert!(!g.can_access(1, Level::L4));
        g.store.entry(1).l37_done = true;
        assert!(g.can_access(1, Level::L4));
    }

    /// A member who quit keeps his seat, and the valves he pulled still count for his party.
    #[test]
    fn away_members_count_in_valve_progress() {
        let mut g = game();
        for id in [1, 2] {
            g.online.insert(
                id,
                Online::new(id.to_string(), Lang::En, 7, Area::Level(Level::L37)),
            );
            g.parties.start_group(id, 0x99, &[1, 2], 0);
        }
        let mut story = Story::default();
        story.activate(Level::L37, "valve_1", &g.progress(2));
        g.stories.insert(2, story);
        assert_eq!(g.valve_progress(1), 1);
        // Player 2 quits: the run-time state goes, the seat and the story stay.
        g.online.remove(&2);
        g.parties.on_quit(2, 10, &|_| false);
        assert_eq!(g.valve_progress(1), 1, "the away member's valve counts");
        g.parties.tick(10 + crate::party::SEAT_TICKS, &|_| false);
        assert_eq!(g.valve_progress(1), 0, "the seat expired");
    }

    /// A chat line reaches the online members of the sender's session, the sender included; a
    /// solo player's line reaches only himself.
    #[test]
    fn chat_reaches_only_the_senders_session() {
        let mut g = game();
        for id in [1, 2, 3, 4] {
            g.online
                .insert(id, Online::new(id.to_string(), Lang::En, 7, Area::Office));
        }
        for id in [1, 2] {
            g.parties.start_group(id, 0x42, &[1, 2, 5], 0);
        }
        g.parties.start_group(5, 0x42, &[1, 2, 5], 0);
        g.parties.on_quit(5, 1, &|_| false);
        g.parties.ensure_solo(3);
        assert_eq!(g.chat_recipients(1), vec![1, 2], "5 is away, so offline");
        assert_eq!(g.chat_recipients(2), vec![2, 1], "the sender first");
        assert_eq!(g.chat_recipients(3), vec![3], "a solo player hears himself");
        assert_eq!(
            g.chat_recipients(4),
            vec![4],
            "no session yet: only himself"
        );
    }

    /// Alive in a stop: a session member online there, or away with his seat kept whose last
    /// place was there, and not spectating. Spectators are not in the level's session either.
    #[test]
    fn the_living_are_the_members_alive_in_the_stop() {
        use crate::spectate::Stop;
        let mut g = game();
        let order = [5, 1, 2, 3, 4];
        for id in order {
            g.parties.start_group(id, 0x7, &order, 0);
        }
        for (id, level) in [
            (1, Level::L0),
            (2, Level::L0),
            (3, Level::L37),
            (5, Level::L0),
        ] {
            g.online.insert(
                id,
                Online::new(id.to_string(), Lang::En, 7, Area::Level(level)),
            );
        }
        g.parties.on_quit(4, 1, &|_| false);
        g.away_area.insert(4, Area::Level(Level::L0));
        assert!(
            !g.spectators
                .died(2, Stop::Level(Level::L0), (0.0, 0.0, 0.0), &[]),
            "nobody alive: not a spectator"
        );
        g.spectators.died(
            2,
            Stop::Level(Level::L0),
            (0.0, 0.0, 0.0),
            &[crate::spectate::Living {
                id: 1,
                online: true,
                pos: (0.0, 0.0, 0.0),
            }],
        );
        assert_eq!(
            g.living_ids(1, Stop::Level(Level::L0)),
            vec![(5, true), (1, true), (4, false)],
            "ticket order; 2 spectates, 3 is elsewhere"
        );
        assert_eq!(g.session_in_level(1, Level::L0), vec![1, 5], "no spectator");
        assert_eq!(
            Area::Level(Level::L37).stop(),
            Some(Stop::Level(Level::L37))
        );
        assert_eq!(Area::Office.stop(), None);
    }

    /// A player sees his session's fake blocks of the stop he is in; a spectator those of the
    /// stop he watches; nobody any in the office or outside a session.
    #[test]
    fn the_fake_view_is_the_session_in_its_stop() {
        use crate::spectate::{Living, Stop};
        let mut g = game();
        for id in [1, 2] {
            g.online.insert(
                id,
                Online::new(id.to_string(), Lang::En, 7, Area::Level(Level::L0)),
            );
            g.parties.start_group(id, 0x5, &[1, 2], 0);
        }
        let s = g.parties.session_of(1).unwrap();
        assert_eq!(g.fake_view(1), Some((s, Stop::Level(Level::L0))));
        g.online.get_mut(&2).unwrap().area = Area::Office;
        assert_eq!(g.fake_view(2), None, "the office");
        g.spectators.died(
            2,
            Stop::Level(Level::L0),
            (0.0, 0.0, 0.0),
            &[Living {
                id: 1,
                online: true,
                pos: (0.0, 0.0, 0.0),
            }],
        );
        assert_eq!(
            g.fake_view(2),
            Some((s, Stop::Level(Level::L0))),
            "a spectator sees what his party sees"
        );
        assert_eq!(g.fake_view(9), None, "no session");
    }

    /// The tick's fake-block work: a member is attached when his view changes, gets only the
    /// blocks in the chunks his client holds, and gets the world back when he leaves the stop.
    #[test]
    fn fake_blocks_follow_the_member_and_his_held_chunks() {
        use crate::fake_blocks::Batch;
        use crate::spectate::Stop;
        let mut g = game();
        let mut o = Online::new("a".into(), Lang::En, 7, Area::Level(Level::L0));
        o.pos = (88.5, 65.0, 88.5);
        o.view_distance = 4;
        g.online.insert(1, o);
        g.parties.ensure_solo(1);
        let view = (g.parties.session_of(1).unwrap(), Stop::Level(Level::L0));
        // (5, 72, 5) is in chunk (0, 0): not held from chunk (5, 5) at view distance 4.
        g.fake_change(view, &[((85, 72, 85), Some(7)), ((5, 72, 5), Some(7))]);
        assert_eq!(
            g.fake_plan(),
            vec![Batch {
                member: 1,
                transport: crate::fake_blocks::Transport::List,
                changes: vec![((85, 72, 85), 7)]
            }]
        );
        assert!(g.fake_plan().is_empty());
        // A change while he sees the view reaches him at once.
        g.fake_change(view, &[((95, 72, 85), Some(7))]);
        assert_eq!(g.fake_plan()[0].changes, vec![((95, 72, 85), 7)]);
        // He goes to the office: the world comes back (state 0 in this test's palette).
        g.online.get_mut(&1).unwrap().area = Area::Office;
        let back: Vec<_> = g.fake_plan().into_iter().flat_map(|b| b.changes).collect();
        assert_eq!(back.len(), 2);
        assert!(back.iter().all(|c| c.1 == 0));
    }

    /// A blackout of a member in the middle of Level 0's core: one call with the lights his client
    /// holds, the dark lamp; the lit wave puts the same ones back. At view distance 4 those are 196
    /// lights; at 5 his client holds the whole core, all its 324; at the game's 11 also the
    /// outskirts around it, 942 of Level 0's lights (the Blackout Zone has none and the Manila Room
    /// one; the former red zones have their grid's lights).
    #[test]
    fn a_blackout_in_the_middle_of_level_0_sends_the_held_lights_each_way() {
        for (view_distance, lights) in [(4, 196), (5, 324), (VIEW_DISTANCE, 942)] {
            blackout_at((88.5, 65.0, 88.5), view_distance, lights);
        }
    }

    /// Level 0 with its outskirts is larger than any client's view, so the rule "only what the
    /// client holds" saves again: from the core's corner a client is sent 297 lights at view
    /// distance 5 and 982 at the game's 11, of Level 0's 1,500 or so (before the outskirts: 100
    /// and 324, the whole level).
    #[test]
    fn at_the_game_servers_view_distance_a_corner_holds_part_of_the_lights() {
        blackout_at((8.5, 65.0, 8.5), 5, 297);
        blackout_at((8.5, 65.0, 8.5), VIEW_DISTANCE, 982);
    }

    fn blackout_at(at: (f64, f64, f64), view_distance: i32, lights: usize) {
        use crate::spectate::Stop;
        let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
        let mut g = Game::new(
            Arc::new(Template::build()),
            states,
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        );
        let mut o = Online::new("a".into(), Lang::En, 7, Area::Level(Level::L0));
        o.pos = at;
        o.view_distance = view_distance;
        g.online.insert(1, o);
        g.parties.ensure_solo(1);
        assert!(g.fake_plan().is_empty(), "attached, nothing fake yet");
        let view = (g.parties.session_of(1).unwrap(), Stop::Level(Level::L0));
        let lamp = u16::from(crate::palette::REDSTONE_LAMP);
        let table = g.light_table.clone();
        let dark: Vec<_> = table.iter().map(|p| (*p, Some(lamp))).collect();
        g.fake_change(view, &dark);
        let calls = g.fake_plan();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].changes.len(), lights);
        assert!(calls[0].changes.iter().all(|c| c.1 == lamp));
        let lit: Vec<_> = table.iter().map(|p| (*p, None)).collect();
        g.fake_change(view, &lit);
        let calls = g.fake_plan();
        assert_eq!(calls[0].changes.len(), lights);
        let froglight = u16::from(crate::palette::OCHRE_FROGLIGHT);
        assert!(calls[0].changes.iter().all(|c| c.1 == froglight));
    }

    #[test]
    fn saving_only_when_dirty() {
        let mut g = game();
        assert!(g.snapshot().is_empty());
        g.store.entry(5).unlocked = true;
        g.mark_dirty();
        let files: Vec<String> = g.snapshot().into_iter().map(|(p, _)| p).collect();
        assert_eq!(files, ["data/x", RUNS_FILE], "the players and the runs");
        assert!(g.snapshot().is_empty());
        g.mark_dirty();
        g.runs_file = String::new();
        assert_eq!(
            g.snapshot().len(),
            1,
            "a damaged runs file is kept as it is"
        );
        g.mark_dirty();
        g.save_blocked = true;
        assert!(
            g.snapshot().is_empty(),
            "a refused file is never overwritten"
        );
    }

    /// Every change of a player's area or saved progress goes through `Game::set_area`,
    /// `Game::progress_mut` or `Game::reset_progress`: one place each (an area change also tells the
    /// death bar whom a fallen member may watch).
    #[test]
    fn every_change_of_place_or_progress_goes_through_the_game() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("game");
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let text = std::fs::read_to_string(&path).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap();
            let here = path.ends_with("mod.rs");
            for (needle, allowed) in [(".area = ", 1), ("store.entry(", 1), ("store.reset(", 1)] {
                let n = code.matches(needle).count();
                assert_eq!(
                    n,
                    if here { allowed } else { 0 },
                    "{} has {n} of {needle}",
                    path.display()
                );
            }
        }
    }
}

#[cfg(test)]
mod run_tests;

#[cfg(test)]
mod review_tests;

#[cfg(test)]
mod one_stop_tests;

#[cfg(test)]
mod fresh_join_tests;

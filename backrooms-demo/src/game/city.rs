//! Level 188, the city, at run time: the walk in from Level 4 over the skywalk, the
//! night for whoever is in the city, the mind there, the survey's notice and its cases
//! (`design/level-188.md`, "What a party does", "Light, sound, air").
//!
//! - **The walk in.** Level 4's skywalk lobby opens onto a glass corridor; Level 188 begins at
//!   `level188::BORDER_X` (720). A player whose X passes it is in Level 188 (`geom::level_at`): no
//!   teleport, no dark, no loading. The line is Level 4's exit; it holds each member on
//!   Level 4's side until every member who plays in Level 4 reached it, and then the party's stop
//!   is the city ([`Party`]) and they walk on together. Walking back changes nothing.
//! - **The night.** A living player in the city has his own time held at a moonless midnight with no
//!   weather (the SDK's per-player time and weather), whatever the time is for the others in the
//!   world. It is set when he passes the line or lands in the city, kept if he walks back onto
//!   Level 4's side, and reset when he leaves the city any other way: a teleport of the game out of
//!   it (`/backrooms exit`, `/continue`, the return to the lobby), his death, his quit.
//! - **The mind.** Level 4's sanity bar (the food bar with the pack's sanity icons) goes on in the
//!   city: full on arrival and it does not empty with time (`juice::food_policy`). Only being seen
//!   and the things on the tables empty it, through [`take_mind`].
//! - **The notice and the cases.** The survey's notice on the arrival storey opens as its sheet in
//!   the reader's language (`notebook::show_note`); its three cases (`juice::stations`) give one juice per player and run.
//!
//! The city's state per player and per party lives in [`City`], for what is added later.

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::player::PlayerWeather;
use strawberry_plugin_api::{Player, Server};

use super::host;
use super::{Area, Game, Job, flow};
use crate::build::level188;
use crate::data::Id;
use crate::geom::{self, Level};
use crate::juice;
use crate::spectate::Stop;

/// The city's night: midnight (18 000) of a day whose moon is new (the fifth of the eight phases,
/// days 4, 12, ...), so the sky has stars and no moon. Absolute, not relative to the world's time.
pub const NIGHT_TIME: u64 = 4 * 24_000 + 18_000;

/// The night is looked at once a second (a death, a way out the hooks did not see).
const NIGHT_PERIOD: u64 = 20;

/// The survey's notice, in the reader's language.
pub const NOTICE_LINES: [&str; 3] = [
    "backrooms.l188.notice.0",
    "backrooms.l188.notice.1",
    "backrooms.l188.notice.2",
];

/// A party whose stop is Level 188.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Party {
    /// The tick its first member reached the city (the first music twenty seconds after).
    pub since: u64,
    /// That member.
    pub first: Id,
}

/// The city's run-time state.
#[derive(Debug, Default)]
pub struct City {
    /// The players whose own time is the city's night now (the host call was made).
    night: HashSet<Id>,
    /// The players who reached the city in the run they play (on foot or landed in it).
    reached: HashSet<Id>,
    /// The sessions whose stop is Level 188.
    parties: HashMap<u64, Party>,
    /// The waves, being seen, the four fronts.
    pub windows: super::city_windows::Windows,
    /// The doors each party opened.
    pub doors: super::city_doors::Doors,
}

impl City {
    /// Whether the player's time is the city's night now.
    #[must_use]
    pub fn has_night(&self, id: Id) -> bool {
        self.night.contains(&id)
    }

    /// Whether he reached the city in this run.
    #[must_use]
    pub fn reached(&self, id: Id) -> bool {
        self.reached.contains(&id)
    }

    /// The party of `session` in the city, if its stop is Level 188.
    #[must_use]
    pub fn party(&self, session: u64) -> Option<Party> {
        self.parties.get(&session).copied()
    }

    /// `id` of `session` reached the city at `now`: true for the party's first member (its stop
    /// is Level 188 from now on).
    pub fn party_reached(&mut self, session: u64, id: Id, now: u64) -> bool {
        if self.parties.contains_key(&session) {
            return false;
        }
        self.parties.insert(
            session,
            Party {
                since: now,
                first: id,
            },
        );
        true
    }

    /// He reached the city in this run: true the first time.
    pub fn player_reached(&mut self, id: Id) -> bool {
        self.reached.insert(id)
    }

    /// His run in the city is over (a death, a way out, a quit): reached no more.
    pub fn player_left(&mut self, id: Id) {
        self.reached.remove(&id);
    }

    /// The parties whose session ended go.
    pub fn retain_parties(&mut self, live: impl Fn(u64) -> bool) {
        self.parties.retain(|s, _| live(*s));
    }

    /// The stop a run of the city is at: a party whose stop is Level 188 is there, and so is a
    /// player who reached it and walked back onto Level 4's side ("walking back changes nothing"),
    /// once the story is his. `stop` is where he (or the member asked) stands.
    #[must_use]
    pub fn onward(&self, session: Option<u64>, id: Id, stop: Stop, story_completed: bool) -> Stop {
        let city = self.reached(id) || session.is_some_and(|s| self.parties.contains_key(&s));
        if stop == Stop::Level(Level::L4) && story_completed && city {
            Stop::Level(Level::L188)
        } else {
            stop
        }
    }
}

/// Whether a move from `from` to `to` is the walk across the line on the skywalk, Level 4 to
/// Level 188.
#[must_use]
pub fn crossing(from: Area, to: Area) -> bool {
    from == Area::Level(Level::L4) && to == Area::Level(Level::L188)
}

/// Whether a position is the city's: its box (`level188::BOX`), where the night is.
#[must_use]
pub fn in_city(pos: (f64, f64, f64)) -> bool {
    let (x, _, z) = geom::block_of(pos.0, pos.1, pos.2);
    level188::contains(x, z)
}

/// Whether a player should have the city's night: alive (not dead, not fallen, not spectating) and
/// in the city, or on Level 4's side after walking back with it (`has`).
#[must_use]
pub const fn wants_night(area: Area, alive: bool, has: bool) -> bool {
    alive
        && (matches!(area, Area::Level(Level::L188))
            || (has && matches!(area, Area::Level(Level::L4))))
}

/// His mind (the food bar's points, 0 to 20) after `points` are taken.
#[must_use]
pub const fn mind_after(mind: u8, points: u8) -> u8 {
    mind.saturating_sub(points)
}

// ------------------------------------------------------------------ at run time

/// Whether he is alive in the game: not dead, not fallen on his bar, not spectating.
pub(super) fn alive(g: &Game, id: Id) -> bool {
    g.online.get(&id).is_some_and(|o| !o.dead)
        && !g.is_fallen(id)
        && !g.spectators.is_spectating(id)
}

/// The night on: midnight with no moon, no weather. One host call each, only when it changes.
fn night_on(g: &mut Game, p: &Player, id: Id) {
    if g.city.night.insert(id) {
        p.set_player_time(NIGHT_TIME, false);
        p.set_player_weather(PlayerWeather::Clear);
    }
}

/// The night off: his time and weather are the world's again.
fn night_off(g: &mut Game, p: Option<&Player>, id: Id) {
    if g.city.night.remove(&id)
        && let Some(p) = p
    {
        p.reset_player_time();
        p.reset_player_weather();
    }
}

/// The move handler saw him pass the line on the skywalk, Level 4 to Level 188. `false`: he may
/// not enter Level 188 yet (Level 4 is not his: he came another way than its end), and the move is
/// to be undone. Walking back and forth again changes nothing.
pub fn walked_in(g: &mut Game, p: &Player, id: Id) -> bool {
    if !flow::may_enter(g, id, Stop::Level(Level::L188)) {
        host::bar_text(p, g.lang(id), "backrooms.previous_level_required", &[]);
        return false;
    }
    // The line is Level 4's exit; it holds him until his whole party reached it.
    if !may_cross(g, p, id) {
        return false;
    }
    night_on(g, p, id);
    if !g.city.reached(id) {
        // No dark, no teleport: the arrival's own work (the mind full, the title, the record) on
        // the next tick, as after a teleport into a level.
        g.later(
            1,
            Job::Arrival {
                id,
                level: Level::L188,
                ambient: false,
            },
        );
    }
    true
}

/// Whether the line on the skywalk lets him pass: his party is in the city already, or
/// he is the last of those who play in Level 4 to reach it (or plays there alone). Otherwise he
/// waits at it, on Level 4's side.
fn may_cross(g: &mut Game, p: &Player, id: Id) -> bool {
    if g.parties
        .session_of(id)
        .is_some_and(|s| g.city.party(s).is_some())
    {
        return true;
    }
    match super::one_stop::reach(g, id, Stop::Level(Level::L4)) {
        super::one_stop::Gate::Go(_) => true,
        super::one_stop::Gate::Wait { new } => {
            if new {
                super::one_stop::waiting_bar(g, p, id);
            }
            false
        }
    }
}

/// He arrived in the city (`Job::Arrival`: on foot, or landed by a teleport): the night, and the
/// party's stop is Level 188 (set already when the line let the whole party pass; here
/// for one who plays alone or lands in the city), and its spectators there go on.
pub fn arrived(g: &mut Game, p: &Player, id: Id) {
    if alive(g, id) {
        night_on(g, p, id);
    }
    g.city.player_reached(id);
    let now = g.tick;
    if let Some(session) = g.parties.session_of(id)
        && g.city.party_reached(session, id, now)
    {
        flow::party_leaves_forward(g, id, Stop::Level(Level::L4));
    }
}

/// A teleport of the game took him to `pos`: into the city the night is his (alive), anywhere
/// else it goes. Walking back onto Level 4's side is no teleport and keeps it.
pub fn teleported(g: &mut Game, p: &Player, pos: (f64, f64, f64)) {
    let id = host::id_of(p.get_id());
    if in_city(pos) && alive(g, id) {
        night_on(g, p, id);
    } else {
        night_off(g, Some(p), id);
    }
}

/// He left the Backrooms (`/backrooms exit`, the lobby, a death, a world change): no night, and
/// his run in the city is over.
pub fn left(g: &mut Game, p: Option<&Player>, id: Id) {
    night_off(g, p, id);
    g.city.player_left(id);
    super::city_end::left(g, id);
    // The end's white screen never leaves the fall with him.
    if let Some(p) = p {
        super::city_end::white_screen_off(p);
    }
}

/// He quit: his client goes with his time; the game forgets him.
pub fn quit(g: &mut Game, id: Id) {
    g.city.night.remove(&id);
    g.city.player_left(id);
    super::city_end::quit(g, id);
}

/// He joined: nothing of the game holds his time or weather at a join (a time kept from before is
/// put back to the world's), nor the end's white screen.
pub fn joined(p: &Player) {
    p.reset_player_time();
    p.reset_player_weather();
    // A white screen a crash left on him goes.
    super::city_end::white_screen_off(p);
}

/// Once a second: the night follows [`wants_night`] for every online player (a death, a fall, a
/// way out no hook saw), with a host call only for one whose night changes; the ended parties go.
pub fn tick(g: &mut Game, server: &Server) {
    super::city_windows::tick(g, server);
    super::city_end::tick(g, server);
    super::city_doors::tick(g);
    if !g.tick.is_multiple_of(NIGHT_PERIOD) {
        return;
    }
    let changes: Vec<(Id, bool)> = g
        .online
        .iter()
        .filter_map(|(id, o)| {
            let has = g.city.has_night(*id);
            let want = wants_night(o.area, alive(g, *id), has);
            (want != has).then_some((*id, want))
        })
        .collect();
    for (id, want) in changes {
        let p = flow::player(server, id);
        match (want, p) {
            (true, Some(p)) => night_on(g, &p, id),
            (false, p) => night_off(g, p.as_ref(), id),
            (true, None) => {}
        }
    }
    let parties = &g.parties;
    g.city.retain_parties(|s| parties.has_session(s));
}

/// Takes `points` off the mind of a player in the city (being seen; the things on the
/// tables). Returns what is left of it: 0 is an empty mind. Out of the city nothing is
/// taken and his mind is returned as it is.
pub fn take_mind(g: &Game, p: &Player, id: Id, points: u8) -> u8 {
    let mind = p.get_food_level();
    if !g.in_level(id, Level::L188) || points == 0 {
        return mind;
    }
    let left = mind_after(mind, points);
    p.set_food_level(left);
    // The saturation is never above the food, as vanilla's.
    p.set_saturation(p.get_saturation().min(f32::from(left)));
    left
}

/// A right click on a block of the city: one of its cases (one juice per case per player and run).
/// The survey's notice is a note (`notebook::found_at`). `false`: none, or he is not in
/// the city.
pub fn clicked(g: &mut Game, p: &Player, id: Id, pos: (i32, i32, i32)) -> bool {
    if !g.in_level(id, Level::L188) {
        return false;
    }
    let Some(claim) = juice::city_case_at(pos.0, pos.1, pos.2) else {
        return false;
    };
    if !super::survival::give_juice(g, p, id, claim) {
        host::bar_text(p, g.lang(id), "backrooms.l188.case_empty", &[]);
    }
    true
}

/// Whether a clicked block is the survey's notice.
#[must_use]
pub fn is_notice(pos: (i32, i32, i32)) -> bool {
    pos == level188::NOTICE
}

#[cfg(test)]
mod tests {
    use super::*;

    const MID_Z: f64 = level188::SKYWALK_Z as f64 + 0.5;
    const FEET: f64 = level188::SKYWALK_FLOOR_Y as f64 + 1.0;

    /// The stop changes where X passes 720, on the skywalk; just short of it is Level 4,
    /// just past it Level 188, and only the way east is the crossing.
    #[test]
    fn the_line_on_the_skywalk_is_x_720() {
        let border = f64::from(level188::BORDER_X);
        let before = Area::at(border - 0.01, FEET, MID_Z);
        let after = Area::at(border, FEET, MID_Z);
        assert_eq!(before, Area::Level(Level::L4));
        assert_eq!(after, Area::Level(Level::L188));
        assert_eq!(
            Area::at(border + 30.5, FEET, MID_Z),
            after,
            "the skywalk is the city's"
        );
        assert!(crossing(before, after));
        assert!(!crossing(after, before), "walking back is no crossing");
        assert!(!crossing(after, after) && !crossing(before, before));
        assert!(!crossing(Area::Office, after), "a teleport in is no walk");
    }

    /// The night: in the city's box, alive; kept on Level 4's side after walking back with it; never
    /// for a dead or spectating player, nor anywhere else.
    #[test]
    fn the_night_is_for_whoever_is_alive_in_the_city() {
        let (city, l4) = (Area::Level(Level::L188), Area::Level(Level::L4));
        assert!(wants_night(city, true, false), "he passed the line");
        assert!(wants_night(city, true, true));
        assert!(!wants_night(city, false, true), "a death resets it");
        assert!(wants_night(l4, true, true), "walking back changes nothing");
        assert!(
            !wants_night(l4, true, false),
            "Level 4 has the world's time"
        );
        for elsewhere in [
            Area::Office,
            Area::Elsewhere,
            Area::Level(Level::L0),
            Area::Level(Level::L37),
            Area::Section(geom::Section::EchoMaze),
        ] {
            assert!(!wants_night(elsewhere, true, true), "{elsewhere:?}");
        }
        // The box: the skywalk and the city's far corner are in it, Level 4 and the office not.
        let b = level188::BOX;
        assert!(in_city((f64::from(level188::BORDER_X), FEET, MID_Z)));
        assert!(in_city((
            f64::from(b[2]) + 0.9,
            22.0,
            f64::from(b[3]) + 0.9
        )));
        assert!(!in_city((f64::from(level188::BORDER_X) - 0.5, FEET, MID_Z)));
        let office = geom::office_spawn();
        assert!(!in_city((office.x, office.y, office.z)));
        let spawn = geom::level_spawn(Level::L188);
        assert!(
            in_city((spawn.x, spawn.y, spawn.z)),
            "a teleport in lands at night"
        );
    }

    /// The new moon: midnight of the fifth of the eight phases.
    #[test]
    fn the_night_is_a_moonless_midnight() {
        assert_eq!(NIGHT_TIME % 24_000, 18_000, "midnight");
        assert_eq!((NIGHT_TIME / 24_000) % 8, 4, "the new moon");
    }

    /// The party's stop is Level 188 once, from the tick the line let it pass (its whole
    /// party reached the line, `one_stop`); a run of the city stays in the city when a member walks
    /// back.
    #[test]
    fn the_party_reaches_the_city_once() {
        let mut c = City::default();
        assert!(c.party(7).is_none());
        assert!(c.party_reached(7, 1, 100), "the line let the party pass");
        assert!(
            !c.party_reached(7, 2, 140),
            "a second member's arrival changes nothing"
        );
        assert_eq!(
            c.party(7),
            Some(Party {
                since: 100,
                first: 1
            })
        );
        let (l4, city) = (Stop::Level(Level::L4), Stop::Level(Level::L188));
        // Member 2 stands on Level 4's side of the line (the story his): the party's stop is the
        // city.
        assert_eq!(c.onward(Some(7), 2, l4, true), city);
        assert_eq!(c.onward(Some(7), 2, l4, false), l4, "Level 4 not his yet");
        assert_eq!(c.onward(Some(8), 2, l4, true), l4, "another party");
        // Alone, after walking back.
        assert!(c.player_reached(3));
        assert!(!c.player_reached(3));
        assert_eq!(c.onward(None, 3, l4, true), city);
        c.player_left(3);
        assert_eq!(c.onward(None, 3, l4, true), l4, "a new run");
        // Only Level 4 is carried on.
        let l0 = Stop::Level(Level::L0);
        assert_eq!(c.onward(Some(7), 2, l0, true), l0);
        c.retain_parties(|s| s != 7);
        assert!(c.party(7).is_none(), "an ended session goes");
    }

    /// The mind: points are taken down to empty, never below.
    #[test]
    fn the_mind_empties_down_to_nothing() {
        assert_eq!(mind_after(20, 2), 18);
        assert_eq!(mind_after(5, 6), 0);
        assert_eq!(mind_after(0, 2), 0);
        assert_eq!(mind_after(20, 0), 20);
    }

    /// The mind in the city: the sanity icons (the hidden effect) and no drain with time: every
    /// exhaustion is nothing there, and a food change down (being seen, a thing) goes through.
    #[test]
    fn the_mind_does_not_fall_with_time_in_the_city() {
        let city = Some(Stop::Level(Level::L188));
        let policy = juice::food_policy();
        assert!(policy.hidden_in(city), "the same icons as in Level 4");
        assert!(policy.hidden_in(Some(Stop::Level(Level::L4))));
        for e in [0.005, 0.1, 6.0] {
            assert_eq!(juice::exhaustion_in(city, e), Some(0.0), "{e}");
        }
        assert!(policy.food_change(city, 14), "being seen takes points");
    }

    /// The survey's three cases each give one juice per player and run, claims of their own past
    /// every barrel's and the Manila Room's; its notice is a block of the arrival storey.
    #[test]
    fn the_survey_has_three_cases_and_a_notice() {
        let claims: Vec<usize> = level188::JUICE
            .into_iter()
            .map(|(x, y, z)| juice::city_case_at(x, y, z).expect("a case"))
            .collect();
        assert_eq!(claims, [61, 62, 63]);
        assert!(
            juice::stations().len() < juice::MANILA_CLAIM,
            "past every barrel"
        );
        assert!(
            claims.iter().all(|c| *c < 64),
            "a run's claims fit one number"
        );
        let mut j = juice::Juice::default();
        assert_eq!(j.claim(1, claims[0]), juice::Barrel::Juice);
        assert_eq!(j.claim(1, claims[0]), juice::Barrel::Empty, "once per run");
        assert_eq!(j.claim(1, claims[1]), juice::Barrel::Juice, "per case");
        assert_eq!(
            j.claim(1, juice::MANILA_CLAIM),
            juice::Barrel::Juice,
            "not the Manila table's"
        );
        for (x, y, z) in level188::JUICE {
            assert!(level188::contains(x, z));
            assert_eq!(juice::station_at(x, y, z), None, "no barrel");
        }
        let (x, y, z) = level188::JUICE[0];
        assert_eq!(juice::city_case_at(x, y + 1, z), None);
        assert!(is_notice(level188::NOTICE));
        assert!(!is_notice(level188::JUICE[0]));
        let (x, _, z) = level188::NOTICE;
        assert_eq!(geom::level_at(x, z), Some(Level::L188));
    }
}

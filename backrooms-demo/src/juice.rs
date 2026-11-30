//! Juice and hunger (pure). A juice is the "Forgotten Fruit Juice", a honey bottle with
//! the pack's look: it feeds (food and saturation) and gives no air. Level 0 and Level 37 have no
//! hunger at all (the bar is full and never drains there) and no barrels; Level 4 and the sections
//! start with a full bar and have juice stations (Level 4's water coolers and vending machines, the
//! Echo Maze's barrels), one juice per station per player and run.

use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use creator_kit::hunger::{Exhaustion, FoodPolicy, Rule};

use crate::data::Id;
use crate::geom::{FLOOR_Y, Level, Section};
use crate::spectate::Stop;

/// A juice's food points (a bar holds 20).
pub const JUICE_FOOD: u8 = 6;
/// A juice's saturation (as bread's 6.0 and a cooked salmon's 9.6, between them; never above the
/// food level, as vanilla).
pub const JUICE_SATURATION: f32 = 7.2;
/// A full bar at a level's start: 20 food and vanilla's starting saturation. The kit's numbers.
pub use creator_kit::hunger::{FULL_FOOD, START_SATURATION};

/// Level 4's sanity drain: every exhaustion a player in Level 4 gets (the Hunger
/// effect's own 0.005 a tick, and whatever else the server reports) counts this many times. It is
/// half of the first value, 1.5, so that the mind drains slowly. Standing still that is 0.075
/// exhaustion a second, a food point every 53 s once his saturation is gone: from a full bar about
/// 4 minutes of saturation, then about 18 minutes to empty (it was 2 and 9); a juice gives 6 points
/// back. The game's own choice: the kit's `Rule::Scaled` takes any scale.
pub const SANITY_DRAIN: f32 = 0.75;

/// The game's hunger per stop, the Creator Kit's food policy: none in Level 0 and Level 37,
/// [`SANITY_DRAIN`] in Level 4 (with the hidden Hunger effect, its sanity look), vanilla in the
/// sections and the office. Level 188: the mind, with the same look, full on arrival and
/// never drained by time: every exhaustion there counts nothing, while a change of the bar the game
/// makes (being seen, the things: `game::city::take_mind`) goes through.
pub fn food_policy() -> &'static FoodPolicy<Stop> {
    static POLICY: LazyLock<FoodPolicy<Stop>> = LazyLock::new(|| {
        FoodPolicy::new()
            .rule(Stop::Level(Level::L0), Rule::None)
            .rule(Stop::Level(Level::L37), Rule::None)
            .rule(Stop::Level(Level::L4), Rule::Scaled(SANITY_DRAIN))
            .rule(Stop::Level(Level::L188), Rule::Scaled(0.0))
            .hidden_effect(Stop::Level(Level::L4))
            .hidden_effect(Stop::Level(Level::L188))
    });
    &POLICY
}

/// The exhaustion a player gets in `stop` (the policy's answer): none where there is no hunger
/// (Level 0, Level 37), [`SANITY_DRAIN`] times it in Level 4, as it comes elsewhere.
#[must_use]
pub fn exhaustion_in(stop: Option<Stop>, exhaustion: f32) -> Option<f32> {
    match food_policy().exhaustion(stop, exhaustion) {
        Exhaustion::Cancel => None,
        Exhaustion::Vanilla => Some(exhaustion),
        Exhaustion::Set(e) => Some(e),
    }
}

/// A drink started counts for 5 s: longer than any drink takes, shorter than walking away with it.
pub const DRINK_WINDOW_TICKS: u64 = 100;

/// The claim of the Manila Room's table (its cupboard before): one juice per player and run
/// with its key, past every barrel's number.
pub const MANILA_CLAIM: usize = 60;

/// The claims of Level 188's three survey cases (`level188::JUICE`), past the Manila
/// Room's: one juice per case per player and run, as a barrel's.
pub const CITY_CLAIM: usize = MANILA_CLAIM + 1;

/// The claims of the cases in the rooms behind Level 188's doors: this plus the door's
/// number in `level188::doors`, past every claim that has a bit of its own.
pub const ROOM_CLAIM: usize = 64;

/// The claim of the city's case at a clicked block, if it is one.
#[must_use]
pub fn city_case_at(x: i32, y: i32, z: i32) -> Option<usize> {
    crate::build::level188::JUICE
        .iter()
        .position(|c| *c == (x, y, z))
        .map(|i| CITY_CLAIM + i)
}

/// One juice barrel: its stop and its block (world coordinates, on the floor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Station {
    pub stop: Stop,
    pub pos: (i32, i32, i32),
}

/// How many of the Echo Maze's dead ends get a barrel.
pub const MAZE_STATIONS: usize = 2;

/// Every juice station, numbered from 1 in this order: Level 4's ten first (`geom::L4_STATIONS`:
/// six water coolers and four vending machines), then the Echo Maze's barrels. Level 0,
/// Level 37 and Level 188 have none (the city's survey cases are claims of their own,
/// [`city_case_at`]).
#[must_use]
pub fn stations() -> &'static [Station] {
    static ALL: OnceLock<Vec<Station>> = OnceLock::new();
    ALL.get_or_init(|| {
        let level = |l: Level, (x, z): (i32, i32)| Station {
            stop: Stop::Level(l),
            pos: (l.min_x() + x, FLOOR_Y + 1, l.min_z() + z),
        };
        let section = |s: Section, (x, z): (i32, i32)| Station {
            stop: Stop::Section(s),
            pos: (x, FLOOR_Y + 1, z),
        };
        let mut out: Vec<Station> = crate::geom::L4_STATIONS
            .iter()
            .map(|s| level(Level::L4, (s.0, s.1)))
            .collect();
        out.extend(
            maze_dead_ends()
                .into_iter()
                .map(|p| section(Section::EchoMaze, p)),
        );
        out
    })
}

/// The Echo Maze's barrels: in the first dead ends off the way to the pit room, at least three
/// cells from the entry, each in its cell's north-west block (world x, z).
fn maze_dead_ends() -> Vec<(i32, i32)> {
    use crate::echo_maze::{BOX, Maze};
    let maze = Maze::carve();
    let path: std::collections::HashSet<(usize, usize)> = maze.path_to_pits().into_iter().collect();
    let mut seen = std::collections::HashSet::from([(0, 0)]);
    let mut queue = std::collections::VecDeque::from([((0_usize, 0_usize), 0_u32)]);
    let mut out = Vec::new();
    while let Some(((cx, cz), d)) = queue.pop_front() {
        let near = maze.neighbours(cx, cz);
        if near.len() == 1 && d >= 3 && !path.contains(&(cx, cz)) && out.len() < MAZE_STATIONS {
            let x = BOX[0] + 1 + 3 * i32::try_from(cx).unwrap_or(0);
            let z = BOX[1] + 1 + 3 * i32::try_from(cz).unwrap_or(0);
            out.push((x, z));
        }
        for n in near {
            if seen.insert(n) {
                queue.push_back((n, d + 1));
            }
        }
    }
    out
}

/// The station at a clicked block, numbered from 1, if it is one. A Level 4 station is two
/// blocks high (a cooler's jug, a machine's top): a click on either counts.
#[must_use]
pub fn station_at(x: i32, y: i32, z: i32) -> Option<usize> {
    stations()
        .iter()
        .position(|s| {
            s.pos == (x, y, z) || (s.stop == Stop::Level(Level::L4) && s.pos == (x, y - 1, z))
        })
        .map(|i| i + 1)
}

/// The barrels of a stop's grid, as (world x, world z).
pub fn stations_of(stop: Stop) -> impl Iterator<Item = (i32, i32)> {
    stations()
        .iter()
        .filter(move |s| s.stop == stop)
        .map(|s| (s.pos.0, s.pos.2))
}

/// What a click on a barrel gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Barrel {
    /// A juice, if he has room.
    Juice,
    /// He took this barrel's juice in this run.
    Empty,
}

/// A drink going on: the juices he held when it started, until when it counts, and his food and
/// saturation then.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drink {
    juices: u32,
    until: u64,
    food: u8,
    saturation: f32,
}

/// Every player's barrels taken in this run and his drink going on.
#[derive(Debug, Default)]
pub struct Juice {
    claims: HashMap<Id, u64>,
    /// The claims from [`ROOM_CLAIM`] on, which have no bit in `claims`.
    more: HashMap<Id, std::collections::HashSet<usize>>,
    drinks: HashMap<Id, Drink>,
}

impl Juice {
    /// A barrel was clicked: its juice once per player per run.
    pub fn claim(&mut self, id: Id, station: usize) -> Barrel {
        if station >= ROOM_CLAIM {
            return if self.more.entry(id).or_default().insert(station) {
                Barrel::Juice
            } else {
                Barrel::Empty
            };
        }
        let bit = 1u64 << (station & 63);
        let claims = self.claims.entry(id).or_default();
        if *claims & bit == 0 {
            *claims |= bit;
            Barrel::Juice
        } else {
            Barrel::Empty
        }
    }

    /// Whether he took this claim's juice in this run.
    #[must_use]
    pub fn taken(&self, id: Id, station: usize) -> bool {
        if station >= ROOM_CLAIM {
            return self.more.get(&id).is_some_and(|m| m.contains(&station));
        }
        self.claims
            .get(&id)
            .is_some_and(|c| c & (1u64 << (station & 63)) != 0)
    }

    /// He had no room for the juice: the barrel keeps it.
    pub fn unclaim(&mut self, id: Id, station: usize) {
        if station >= ROOM_CLAIM {
            if let Some(more) = self.more.get_mut(&id) {
                more.remove(&station);
            }
            return;
        }
        if let Some(claims) = self.claims.get_mut(&id) {
            *claims &= !(1u64 << (station & 63));
        }
    }

    /// A new run, or his run is over: every barrel is full again for him, and he is forgotten
    /// (`Game::fresh_start`, `Game::end_run`, `Game::seat_expired`).
    pub fn new_run(&mut self, id: Id) {
        self.claims.remove(&id);
        self.more.remove(&id);
        self.drinks.remove(&id);
    }

    /// How many players this holds anything for.
    #[must_use]
    pub fn players(&self) -> usize {
        let ids: std::collections::HashSet<&Id> = self
            .claims
            .keys()
            .chain(self.more.keys())
            .chain(self.drinks.keys())
            .collect();
        ids.len()
    }

    /// He started to drink, holding `juices` juices, with this food and saturation (the server
    /// tells when a drink starts, not when it ends).
    pub fn drink_started(&mut self, id: Id, juices: u32, food: u8, saturation: f32, now: u64) {
        self.drinks.insert(
            id,
            Drink {
                juices,
                until: now + DRINK_WINDOW_TICKS,
                food,
                saturation,
            },
        );
    }

    /// The players whose drink is going on, with the juices each held when it started. A drink
    /// that ran out of its window stops counting here.
    pub fn drinkers(&mut self, now: u64) -> Vec<(Id, u32)> {
        self.drinks.retain(|_, d| now <= d.until);
        self.drinks.iter().map(|(id, d)| (*id, d.juices)).collect()
    }

    /// The drink is done (he holds fewer juices than when it started): what his food and
    /// saturation become, from what they were when it started.
    pub fn drink_done(&mut self, id: Id) -> Option<(u8, f32)> {
        let d = self.drinks.remove(&id)?;
        Some(fed(d.food, d.saturation))
    }
}

/// Food and saturation after a juice: food up by [`JUICE_FOOD`], saturation up by
/// [`JUICE_SATURATION`], each capped as vanilla caps them (20 food, saturation no more than food).
#[must_use]
pub fn fed(food: u8, saturation: f32) -> (u8, f32) {
    let food = food.saturating_add(JUICE_FOOD).min(FULL_FOOD);
    let saturation = (saturation + JUICE_SATURATION).min(f32::from(food));
    (food, saturation)
}

/// Whether a stop has hunger: every stop but Level 0 and Level 37 (the water level), whose bar
/// stays full and never drains.
#[cfg(test)]
#[must_use]
pub fn hungry(stop: Stop) -> bool {
    food_policy().rule_of(Some(stop)) != Rule::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_juice_feeds_up_to_a_full_bar_and_gives_no_air() {
        assert_eq!(fed(10, 1.0), (16, 8.2));
        assert_eq!(fed(18, 0.0), (20, 7.2));
        assert_eq!(fed(2, 0.0), (8, 7.2));
        let (food, saturation) = fed(1, 0.0);
        assert!(saturation <= f32::from(food), "saturation never above food");
        let src = include_str!("survival.rs");
        assert!(
            !src.contains("JUICE_TICKS") && !src.contains("add_air"),
            "no air from a juice"
        );
    }

    /// The cases in the rooms behind Level 188's doors are claims past the first 64,
    /// one for each door. None of them is another's, or one of the claims that have a bit.
    #[test]
    fn a_rooms_case_is_a_claim_of_its_own() {
        let mut j = Juice::default();
        assert!(CITY_CLAIM + 2 < ROOM_CLAIM, "the survey's three cases keep their bits");
        assert_eq!(j.claim(1, ROOM_CLAIM), Barrel::Juice);
        assert_eq!(j.claim(1, ROOM_CLAIM), Barrel::Empty);
        // Bit 0 and bit 1 would be 64 and 65 folded onto the first 64.
        assert_eq!(j.claim(1, 0), Barrel::Juice);
        assert_eq!(j.claim(1, ROOM_CLAIM + 1), Barrel::Juice);
        assert_eq!(j.claim(1, 1), Barrel::Juice);
        assert_eq!(j.claim(1, ROOM_CLAIM + 400), Barrel::Juice, "any door's number");
        assert_eq!(j.claim(2, ROOM_CLAIM), Barrel::Juice, "per player");
        assert!(j.taken(1, ROOM_CLAIM + 1) && !j.taken(1, ROOM_CLAIM + 2));
        // No room for it: the case keeps it.
        j.unclaim(1, ROOM_CLAIM + 1);
        assert!(!j.taken(1, ROOM_CLAIM + 1));
        assert_eq!(j.claim(1, ROOM_CLAIM + 1), Barrel::Juice);
        assert_eq!(j.players(), 2);
        j.new_run(1);
        assert!(!j.taken(1, ROOM_CLAIM) && !j.taken(1, 0), "a new run fills every case");
        assert_eq!(j.players(), 1);
    }

    #[test]
    fn one_juice_per_barrel_per_player_and_run() {
        let mut j = Juice::default();
        assert_eq!(j.claim(1, 3), Barrel::Juice);
        assert_eq!(j.claim(1, 3), Barrel::Empty);
        assert_eq!(j.claim(2, 3), Barrel::Juice, "per player");
        assert_eq!(j.claim(1, 30), Barrel::Juice, "more than sixteen barrels");
        j.unclaim(1, 30);
        assert_eq!(j.claim(1, 30), Barrel::Juice, "he had no room");
        j.new_run(1);
        assert_eq!(j.claim(1, 3), Barrel::Juice, "a new run");
        // The Manila Room's table is a claim of its own, past every barrel.
        assert!(stations().len() < MANILA_CLAIM && MANILA_CLAIM < 64);
        assert_eq!(j.claim(1, MANILA_CLAIM), Barrel::Juice);
        assert_eq!(j.claim(1, MANILA_CLAIM), Barrel::Empty, "once per run");
        assert_eq!(j.claim(2, MANILA_CLAIM), Barrel::Juice, "per player");
        j.new_run(1);
        assert_eq!(
            j.claim(1, MANILA_CLAIM),
            Barrel::Juice,
            "again in a new run"
        );
    }

    #[test]
    fn a_drink_feeds_from_where_it_started() {
        let mut j = Juice::default();
        j.drink_started(1, 2, 12, 0.5, 100);
        assert_eq!(j.drinkers(150), vec![(1, 2)]);
        assert_eq!(j.drink_done(1), Some((18, 7.7)));
        assert_eq!(j.drink_done(1), None, "once");
        j.drink_started(1, 1, 12, 0.5, 100);
        assert!(
            j.drinkers(100 + DRINK_WINDOW_TICKS + 1).is_empty(),
            "walked away with it"
        );
    }

    #[test]
    fn the_hungry_stops_have_barrels_and_the_others_none() {
        for stop in [Stop::Level(Level::L4), Stop::Section(Section::EchoMaze)] {
            assert!(hungry(stop), "{stop:?}");
            assert!(stations_of(stop).count() >= 2, "{stop:?}");
            for (x, z) in stations_of(stop) {
                let in_stop = match stop {
                    Stop::Level(l) => crate::geom::level_at(x, z) == Some(l),
                    Stop::Section(s) => s.contains(x, z),
                };
                assert!(in_stop, "{stop:?} {x} {z}");
            }
        }
        for stop in [Stop::Level(Level::L0), Stop::Level(Level::L37)] {
            assert!(!hungry(stop), "{stop:?}: no hunger");
            assert_eq!(stations_of(stop).count(), 0, "{stop:?}: no barrel");
        }
        assert!(stations().len() <= 63, "a run's claims fit one number");
        assert_eq!(
            station_at(512 + 117, 65, 105),
            Some(1),
            "Level 4's first, as before"
        );
        assert_eq!(station_at(512 + 117, 66, 105), Some(1), "the cooler's jug");
        assert_eq!(
            station_at(512 + 191, 66, 163),
            Some(10),
            "the machine's top"
        );
        assert_eq!(station_at(512 + 191, 67, 163), None);
        assert!(
            crate::level4::CASE_CLAIM >= stations().len(),
            "the camp's cases claim past every station"
        );
        let ids: std::collections::HashSet<_> = stations().iter().map(|s| s.pos).collect();
        assert_eq!(ids.len(), stations().len());
    }

    /// Level 4's juice comes from its ten stations, the six water coolers and four
    /// vending machines of the map, each once per player and run; no other block of the level is
    /// a station (no barrel).
    #[test]
    fn level4s_coolers_and_machines_each_give_one_juice() {
        use crate::build::Template;
        use crate::geom::{FLOOR_Y, L4_STATIONS, L4Station, l4_world};
        use crate::palette::{CAULDRON, VENDING_BOTTOM};
        let template = Template::build();
        let mut j = Juice::default();
        for (i, (x, z, what)) in L4_STATIONS.iter().enumerate() {
            let (wx, wy, wz) = l4_world((*x, FLOOR_Y + 1, *z));
            let look = match what {
                L4Station::Cooler => CAULDRON,
                L4Station::Machine => VENDING_BOTTOM,
            };
            assert_eq!(template.block_at(wx, wy, wz), look, "{what:?} {x} {z}");
            let n = station_at(wx, wy, wz).expect("a station");
            assert_eq!(n, i + 1);
            assert_eq!(stations()[n - 1].stop, Stop::Level(Level::L4));
            assert_eq!(j.claim(1, n), Barrel::Juice);
            assert_eq!(j.claim(1, n), Barrel::Empty, "once per run");
            assert_eq!(j.claim(2, n), Barrel::Juice, "per player");
        }
        let l4 = Level::L4;
        let mut found = 0;
        for x in l4.min_x()..l4.min_x() + l4.width() {
            for z in l4.min_z()..l4.min_z() + l4.length() {
                for y in [FLOOR_Y + 1, FLOOR_Y + 2] {
                    if station_at(x, y, z).is_some() {
                        found += 1;
                    }
                }
            }
        }
        assert_eq!(found, 2 * L4_STATIONS.len(), "nothing else in the level");
    }

    #[test]
    fn level4_drains_at_the_sanity_rate_and_the_quiet_levels_not_at_all() {
        let l4 = Some(Stop::Level(Level::L4));
        // Half of what it was (1.5), so that it drains slowly.
        assert_eq!(SANITY_DRAIN, 0.75);
        assert_eq!(exhaustion_in(l4, 0.005), Some(0.005 * 0.75));
        assert_eq!(exhaustion_in(Some(Stop::Level(Level::L0)), 0.1), None);
        assert_eq!(exhaustion_in(Some(Stop::Level(Level::L37)), 0.1), None);
        assert_eq!(
            exhaustion_in(Some(Stop::Section(Section::EchoMaze)), 0.1),
            Some(0.1)
        );
        assert_eq!(exhaustion_in(None, 0.1), Some(0.1), "the office is vanilla");
        // Standing still with the Hunger effect: a food point (4 exhaustion) in about 53 s (it was 27 s).
        let seconds = 4.0 / (0.005 * 20.0 * SANITY_DRAIN);
        assert!((52.0..55.0).contains(&seconds), "{seconds}");
    }

    #[test]
    fn hunger_fills_at_each_way_in_and_level0_has_none() {
        let (l0, l37, maze) = (
            Stop::Level(Level::L0),
            Stop::Level(Level::L37),
            Stop::Section(Section::EchoMaze),
        );
        // The game's fill (the kit's `hunger::Fill`): a join, a /continue, a respawn after a death
        // fill; the way on fills; a teleport inside the level touches nothing.
        let mut fill = creator_kit::hunger::Fill::default();
        assert!(fill.entered(1, l37), "a join, a /continue");
        assert!(
            !fill.entered(1, l37),
            "a teleport inside the level touches nothing"
        );
        fill.reset(1);
        assert!(fill.entered(1, l37), "a respawn after a death");
        assert!(fill.entered(2, l0));
        assert!(fill.entered(2, maze), "the way on");
        assert!(fill.entered(2, l37), "the way on");
        assert!(!hungry(l0) && !hungry(l37) && hungry(maze));
    }

    /// The game's README says what this file does: no hunger and no barrel in Level 0 and
    /// Level 37, and no air timer in Level 4 (the constant it named is gone).
    #[test]
    fn the_readme_tells_the_hunger_as_it_is() {
        let readme = include_str!("../README.md").replace("\n  ", " ");
        assert!(
            readme.contains("Level 0 and Level 37 have no hunger"),
            "the README names both quiet levels"
        );
        assert!(!readme.contains("in Level 37,"), "no barrel in Level 37");
        assert!(!readme.contains("L4_AIR"), "no air timer constant");
        assert!(readme.contains(&format!(
            "ten in Level 4, {} in the Echo Maze)",
            ["", "one", "two", "three"][MAZE_STATIONS]
        )));
    }
}

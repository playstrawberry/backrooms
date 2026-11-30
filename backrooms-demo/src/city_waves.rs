//! Level 188's windows that see, pure (`design/level-188.md`, "What a party
//! does" 4 and 5). The map's tables are `build::level188`'s; what differs per party is shown by
//! fake blocks (`game::city_windows` sends them), never built.
//!
//! - **The wave**. Each party in the city has one wave of its own: silence for
//!   [`SILENCE`], then a gramophone's music; [`LEAD`] later the windows of every zone a living
//!   member is near light red ([`ZoneInfo::near`]); they stay lit while the music plays ([`LIT`]),
//!   the music stops, and [`SHUT_AFTER`] later they are shut. A silence whose end finds no member
//!   near any zone draws a new silence: no wave runs where nobody is.
//! - **The first wave** is fixed: [`FIRST_WAVE`] after the party's first member steps off the
//!   skywalk, the arrival courtyard's four zones play, whoever is near.
//! - **Being seen.** While a zone is lit, a member on its open ground ([`ZoneInfo::sees`]: within
//!   reach of its gramophone, on the side its windows look at) is seen where the map says
//!   (`level188::seen_here`), never on the skywalk he came in by ([`on_skywalk`]). Seen, he
//!   loses [`SEEN_MIND`] points of his mind a second; with an empty mind, [`SEEN_HEARTS`] of his
//!   health ([`seen_costs`]).
//! - **The Central Courtyard** is lit for the party from its arrival and its music never
//!   stops, until the four cords are pulled ([`Fronts`]). Anyone on its floor is seen while one
//!   front is lit; anyone in a room with a cord while his own front is not shut and another still
//!   is lit. The fourth cord winds its music down over [`WIND_DOWN`] and the zone never plays
//!   again.

use std::sync::OnceLock;

use crate::build::level188::{
    self, ARRIVAL_ZONES, CENTRAL_ZONES, FRONTS, Front, MUSIC_REACH, X0, Z0, ZONES,
};
use crate::fake_blocks::Pos;
use crate::palette::{COURT_WINDOW, WINDOW_LIT, WINDOW_SHUT};

/// The silence between two waves, 18 to 30 s (ticks, both ends inside).
pub const SILENCE: (u64, u64) = (360, 600);
/// From the music's first note to the windows' light: 3 s.
pub const LEAD: u64 = 60;
/// How long the windows stay lit with the music playing: 9 to 14 s.
pub const LIT: (u64, u64) = (180, 280);
/// The windows shut a second after the music stops.
pub const SHUT_AFTER: u64 = 20;
/// The first wave: 20 s after the party's first member steps off the skywalk.
pub const FIRST_WAVE: u64 = 400;
/// Being seen is looked at once a second.
pub const SEEN_TICKS: u64 = 20;
/// What being seen takes each second: one point of the mind (it was two)...
pub const SEEN_MIND: u8 = 1;
/// ... or, with the mind empty, two hearts.
pub const SEEN_HEARTS: f32 = 4.0;
/// The Central Courtyard's music winds down over five seconds after the fourth cord.
pub const WIND_DOWN: u64 = 100;
/// All four fronts shut.
pub const ALL_SHUT: u8 = 0b1111;

/// A zone of windows that see, with what the game asks of it.
#[derive(Debug, Clone)]
pub struct ZoneInfo {
    /// Its windows (world blocks).
    pub windows: Vec<Pos>,
    /// Where its gramophone stands (the feet's block).
    pub music: Pos,
    /// Its windows' line: a world X when `along_z` (a west or east front), else a world Z.
    pub line: i32,
    pub along_z: bool,
    /// The side its windows look at: +1 towards larger coordinates, -1 towards smaller.
    pub facing: i32,
}

impl ZoneInfo {
    fn new(windows: Vec<Pos>, music: Pos) -> Self {
        let first = windows.first().copied().unwrap_or(music);
        let along_z = windows.iter().all(|w| w.0 == first.0);
        let (line, at) = if along_z {
            (first.0, music.0)
        } else {
            (first.2, music.2)
        };
        Self {
            windows,
            music,
            line,
            along_z,
            facing: (at - line).signum(),
        }
    }

    /// Whether a position is within reach of the zone's gramophone (on the ground's plan): the
    /// zone is near, its music heard and its windows lit for him.
    #[must_use]
    pub fn near(&self, (x, _, z): (f64, f64, f64)) -> bool {
        let dx = x - (f64::from(self.music.0) + 0.5);
        let dz = z - (f64::from(self.music.2) + 0.5);
        dx * dx + dz * dz <= f64::from(MUSIC_REACH * MUSIC_REACH)
    }

    /// Whether the zone's windows look at a position: near it, and before its windows.
    #[must_use]
    pub fn sees(&self, pos: (f64, f64, f64)) -> bool {
        let (x, _, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
        let across = if self.along_z { x } else { z };
        self.facing != 0 && (across - self.line) * self.facing > 0 && self.near(pos)
    }
}

/// Every zone of the city, in the map's order (built once).
pub fn zones() -> &'static [ZoneInfo] {
    static ZONE_INFOS: OnceLock<Vec<ZoneInfo>> = OnceLock::new();
    ZONE_INFOS.get_or_init(|| {
        level188::zones()
            .into_iter()
            .map(|z| ZoneInfo::new(z.windows, z.music))
            .collect()
    })
}

/// The zones a wave lights where members stand at `members`: every zone but the Central
/// Courtyard's that one of them is near.
#[must_use]
pub fn near_zones(members: &[(f64, f64, f64)]) -> Vec<usize> {
    zones()
        .iter()
        .enumerate()
        .take(CENTRAL_ZONES)
        .filter(|(_, z)| members.iter().any(|m| z.near(*m)))
        .map(|(i, _)| i)
        .collect()
}

/// The arrival courtyard's four zones: the first wave.
#[must_use]
pub fn arrival_zones() -> Vec<usize> {
    (ARRIVAL_ZONES..CENTRAL_ZONES).collect()
}

/// What a wave does on a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Beat {
    /// The music begins, at the gramophones of these zones.
    Music(Vec<usize>),
    /// The blinds rattle up: these zones' windows light.
    Lit(Vec<usize>),
    /// The music stops.
    Stop(Vec<usize>),
    /// The windows of these zones are shut again.
    Shut(Vec<usize>),
}

/// Where a party's wave is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Before the first wave: nobody has stepped off the skywalk.
    Before,
    /// Silence until this tick.
    Silent { until: u64 },
    /// The music plays from `start`; the windows of `zones` are lit from `lit_at`; the music stops
    /// at `stop_at` and the windows shut at `shut_at`.
    Music {
        zones: Vec<usize>,
        lit_at: u64,
        stop_at: u64,
        shut_at: u64,
        lit: bool,
        stopped: bool,
    },
}

/// A party's wave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    pub phase: Phase,
    /// The tick its first member stepped off the skywalk.
    pub off_skywalk: Option<u64>,
    /// The fronts this party shut: the waves grow hungrier with each.
    pub shut: u64,
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            phase: Phase::Before,
            off_skywalk: None,
            shut: 0,
        }
    }
}

/// A silence between waves, shorter the more fronts are shut.
fn silence(shut: u64, random: &mut dyn FnMut(u64) -> u64) -> u64 {
    crate::survey::hungry_silence(draw(SILENCE, random), shut)
}

/// A number from `range` (both ends inside), with `random(n)` in `0..n`.
fn draw(range: (u64, u64), random: &mut dyn FnMut(u64) -> u64) -> u64 {
    range.0 + random(range.1 - range.0 + 1)
}

impl Wave {
    /// A member stepped off the skywalk at `now`: the first wave is set, once.
    pub fn stepped_off(&mut self, now: u64) {
        self.off_skywalk.get_or_insert(now);
    }

    /// The zones lit now (none outside a wave's light).
    #[must_use]
    pub fn lit(&self) -> &[usize] {
        match &self.phase {
            Phase::Music {
                zones, lit: true, ..
            } => zones,
            _ => &[],
        }
    }

    /// The zones whose music plays now.
    #[must_use]
    pub fn playing(&self) -> &[usize] {
        match &self.phase {
            Phase::Music {
                zones,
                stopped: false,
                ..
            } => zones,
            _ => &[],
        }
    }

    fn music(&mut self, zones: Vec<usize>, now: u64, random: &mut dyn FnMut(u64) -> u64) -> Beat {
        let lit_at = now + LEAD;
        let stop_at = lit_at + crate::survey::hungry_music(draw(LIT, random), self.shut);
        self.phase = Phase::Music {
            zones: zones.clone(),
            lit_at,
            stop_at,
            shut_at: stop_at + SHUT_AFTER,
            lit: false,
            stopped: false,
        };
        Beat::Music(zones)
    }

    /// One step at `now`: what changed. `near` gives the zones the members are near (asked only
    /// when a silence ends); `random(n)` is in `0..n`.
    pub fn step(
        &mut self,
        now: u64,
        near: &mut dyn FnMut() -> Vec<usize>,
        random: &mut dyn FnMut(u64) -> u64,
    ) -> Option<Beat> {
        match &mut self.phase {
            Phase::Before => {
                let off = self.off_skywalk?;
                (now >= off + FIRST_WAVE).then(|| self.music(arrival_zones(), now, random))
            }
            Phase::Silent { until } => {
                if now < *until {
                    return None;
                }
                let zones = near();
                if zones.is_empty() {
                    self.phase = Phase::Silent {
                        until: now + silence(self.shut, random),
                    };
                    return None;
                }
                Some(self.music(zones, now, random))
            }
            Phase::Music {
                zones,
                lit_at,
                stop_at,
                shut_at,
                lit,
                stopped,
            } => {
                if !*lit && now >= *lit_at {
                    *lit = true;
                    return Some(Beat::Lit(zones.clone()));
                }
                if !*stopped && now >= *stop_at {
                    *stopped = true;
                    return Some(Beat::Stop(zones.clone()));
                }
                if now >= *shut_at {
                    let zones = std::mem::take(zones);
                    self.phase = Phase::Silent {
                        until: now + silence(self.shut, random),
                    };
                    return Some(Beat::Shut(zones));
                }
                None
            }
        }
    }
}

/// The four fronts of the Central Courtyard a party shut, in the order of `FRONTS` (a bit each).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fronts {
    pub shut: u8,
    /// The tick the fourth was shut: the music winds down from it.
    pub done_at: Option<u64>,
}

impl Fronts {
    /// Whether front `i` is shut.
    #[must_use]
    pub const fn is_shut(&self, i: usize) -> bool {
        self.shut & (1 << i) != 0
    }

    /// How many are shut.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.shut.count_ones()
    }

    /// Whether all four are.
    #[must_use]
    pub const fn all(&self) -> bool {
        self.shut == ALL_SHUT
    }

    /// Front `i`'s cord was pulled at `now`: true when it shut it now (a second pull does
    /// nothing).
    pub fn pull(&mut self, i: usize, now: u64) -> bool {
        if i >= FRONTS.len() || self.is_shut(i) {
            return false;
        }
        self.shut |= 1 << i;
        if self.all() {
            self.done_at = Some(now);
        }
        true
    }

    /// Whether the courtyard's music plays at `now`: until the fourth cord, then winding down for
    /// [`WIND_DOWN`].
    #[must_use]
    pub fn music_plays(&self, now: u64) -> bool {
        self.done_at.is_none_or(|t| now < t + WIND_DOWN)
    }
}

/// The front whose cord is this block.
#[must_use]
pub fn cord_at(pos: Pos) -> Option<usize> {
    FRONTS
        .iter()
        .position(|f| level188::front_cord(f).contains(&pos))
}

/// The room with the cord a position is in (its floor, below its ceiling).
#[must_use]
pub fn room_at(pos: (f64, f64, f64)) -> Option<usize> {
    let (x, y, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    let (u, v) = (x - X0, z - Z0);
    FRONTS.iter().position(|f| in_room(f, u, y, v))
}

const fn in_room(f: &Front, u: i32, y: i32, v: i32) -> bool {
    let r = f.room;
    u >= r[0]
        && u <= r[2]
        && v >= r[1]
        && v <= r[3]
        && y > level188::floor_y(f.storey)
        && y < level188::floor_y(f.storey + 1)
}

/// Whether a position stands on the Central Courtyard's floor (any height under its ceiling).
#[must_use]
pub fn in_court(pos: (f64, f64, f64)) -> bool {
    let (x, y, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    level188::in_court(x - X0, z - Z0) && y > level188::STREET_Y && y < level188::COURT_CEILING_Y
}

/// Whether a member at `pos` is seen now: `lit` are the zones his party's wave lights, `fronts`
/// the party's shut fronts; `open(x, y, z)` is the map's answer for his feet block
/// (`level188::seen_here`).
#[must_use]
pub fn seen(
    pos: (f64, f64, f64),
    lit: &[usize],
    fronts: Fronts,
    open: &dyn Fn(i32, i32, i32) -> bool,
) -> bool {
    if let Some(i) = room_at(pos) {
        // Seen through his room's window by the fronts still lit, until he pulls its cord.
        return !fronts.is_shut(i) && (fronts.shut | (1 << i)) != ALL_SHUT;
    }
    let (x, y, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    if on_skywalk(pos) {
        // "Nothing happens on it. It is the view."
        return false;
    }
    if in_court(pos) {
        return !fronts.all() && open(x, y, z);
    }
    lit.iter()
        .any(|&i| zones().get(i).is_some_and(|z| z.sees(pos)))
        && open(x, y, z)
}

/// What being seen costs for a second: his mind after it, and the damage it deals (with his mind
/// already empty).
#[must_use]
pub const fn seen_costs(mind: u8) -> (u8, f32) {
    if mind == 0 {
        (0, SEEN_HEARTS)
    } else {
        (mind.saturating_sub(SEEN_MIND), 0.0)
    }
}

/// The view of a zone's windows: open (`true`) or the world's shut windows. Open is lit in the
/// streets, where the lit windows are a wave's signal, and dark glass with a room behind in the
/// Central Courtyard.
#[must_use]
pub fn zone_view(zone: usize, lit: bool) -> Vec<(Pos, Option<u8>)> {
    let open = if zone >= CENTRAL_ZONES {
        COURT_WINDOW
    } else {
        WINDOW_LIT
    };
    zones().get(zone).map_or_else(Vec::new, |z| {
        z.windows
            .iter()
            .map(|p| (*p, lit.then_some(open)))
            .collect()
    })
}

/// The view of a front of the Central Courtyard: lit until its cord, then its windows and its
/// room's glass shut.
#[must_use]
pub fn front_view(i: usize, shut: bool) -> Vec<(Pos, Option<u8>)> {
    let mut out = zone_view(CENTRAL_ZONES + i, !shut);
    if let Some(f) = FRONTS.get(i) {
        out.extend(
            level188::front_glass(f)
                .into_iter()
                .map(|p| (p, shut.then_some(WINDOW_SHUT))),
        );
    }
    out
}

/// A party's whole view of the city's windows: its four fronts and its wave's lit zones.
#[must_use]
pub fn party_view(fronts: Fronts, lit: &[usize]) -> Vec<(Pos, Option<u8>)> {
    let mut out: Vec<_> = (0..FRONTS.len())
        .flat_map(|i| front_view(i, fronts.is_shut(i)))
        .collect();
    for &z in lit {
        out.extend(zone_view(z, true));
    }
    out
}

/// The world block before the Central Courtyard's gramophone, on the table beside the circle.
#[must_use]
pub fn court_music() -> (f64, f64, f64) {
    let (x, y, z) = level188::TABLES[5];
    (f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5)
}

/// Whether the courtyard's music reaches a position.
#[must_use]
pub fn hears_court(pos: (f64, f64, f64)) -> bool {
    let (cx, _, cz) = court_music();
    let (dx, dz) = (pos.0 - cx, pos.2 - cz);
    dx * dx + dz * dz <= f64::from(MUSIC_REACH * MUSIC_REACH)
}

/// Whether a position has stepped off the skywalk: in the city, east of its last block.
#[must_use]
pub fn off_skywalk(pos: (f64, f64, f64)) -> bool {
    let (x, _, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    level188::contains(x, z) && x > level188::SKYWALK_END_X
}

/// Whether a position is on the skywalk into the city, from the line with Level 4 to the arrival
/// tower: at its floor's height or over it, west of the tower.
#[must_use]
pub fn on_skywalk(pos: (f64, f64, f64)) -> bool {
    let (x, y, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    level188::contains(x, z) && x <= level188::SKYWALK_END_X && y > level188::SKYWALK_FLOOR_Y
}

const _: () = assert!(ZONES == CENTRAL_ZONES + 4 && FRONTS.len() == 4);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::level188::{CORE, COURT, STREET_Y, floor_y, seen_here, world};

    fn feet((x, y, z): Pos) -> (f64, f64, f64) {
        (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5)
    }

    /// The middle of the arrival courtyard, on its ground.
    fn arrival_court() -> (f64, f64, f64) {
        feet(world(99, STREET_Y + 1, 155))
    }

    /// The wave's times: 18 to 30 s of silence, the music, 3 s later the light, 9 to
    /// 14 s of it, the music stops and a second later the windows shut.
    #[test]
    fn the_wave_keeps_its_times() {
        for pick in [0, u64::MAX] {
            let mut random = |n: u64| pick.min(n - 1);
            let mut w = Wave {
                phase: Phase::Silent { until: 1_000 },
                off_skywalk: Some(0),
                shut: 0,
            };
            let mut near = || vec![3, 4];
            assert_eq!(w.step(999, &mut near, &mut random), None);
            assert_eq!(
                w.step(1_000, &mut near, &mut random),
                Some(Beat::Music(vec![3, 4]))
            );
            assert!(w.lit().is_empty() && w.playing() == [3, 4]);
            assert_eq!(w.step(1_059, &mut near, &mut random), None);
            assert_eq!(
                w.step(1_060, &mut near, &mut random),
                Some(Beat::Lit(vec![3, 4]))
            );
            assert_eq!(w.lit(), [3, 4]);
            let lit_for = if pick == 0 { LIT.0 } else { LIT.1 };
            let stop = 1_060 + lit_for;
            assert_eq!(w.step(stop - 1, &mut near, &mut random), None);
            assert_eq!(
                w.step(stop, &mut near, &mut random),
                Some(Beat::Stop(vec![3, 4]))
            );
            assert!(
                w.playing().is_empty() && w.lit() == [3, 4],
                "lit a second more"
            );
            assert_eq!(w.step(stop + 19, &mut near, &mut random), None);
            assert_eq!(
                w.step(stop + 20, &mut near, &mut random),
                Some(Beat::Shut(vec![3, 4]))
            );
            assert!(w.lit().is_empty());
            let silence = if pick == 0 { SILENCE.0 } else { SILENCE.1 };
            assert_eq!(
                w.phase,
                Phase::Silent {
                    until: stop + 20 + silence
                }
            );
        }
        assert_eq!((SILENCE.0 / 20, SILENCE.1 / 20), (18, 30));
        assert_eq!((LIT.0 / 20, LIT.1 / 20), (9, 14));
        assert_eq!(LEAD / 20, 3);
    }

    /// No wave runs where no member is near: the silence starts again; and before anybody
    /// stepped off the skywalk nothing plays.
    /// With fronts shut the silences between waves are shorter and the music longer.
    #[test]
    fn a_party_that_shut_fronts_has_less_silence() {
        let mut random = |_| 0;
        let mut w = Wave {
            phase: Phase::Silent { until: 100 },
            off_skywalk: Some(0),
            shut: 3,
        };
        let mut near = || vec![3];
        assert_eq!(w.step(100, &mut near, &mut random), Some(Beat::Music(vec![3])));
        let Phase::Music { lit_at, stop_at, shut_at, .. } = w.phase else {
            panic!("{:?}", w.phase);
        };
        assert_eq!(stop_at - lit_at, LIT.0 + 60);
        let _ = w.step(lit_at, &mut near, &mut random);
        let _ = w.step(stop_at, &mut near, &mut random);
        assert!(matches!(w.step(shut_at, &mut near, &mut random), Some(Beat::Shut(_))));
        assert_eq!(
            w.phase,
            Phase::Silent {
                until: shut_at + SILENCE.0 / 2,
            }
        );
    }

    #[test]
    fn no_wave_runs_where_nobody_is_near() {
        let mut random = |_| 0;
        let mut w = Wave {
            phase: Phase::Silent { until: 100 },
            off_skywalk: Some(0),
            shut: 0,
        };
        let mut nobody = Vec::new;
        assert_eq!(w.step(100, &mut nobody, &mut random), None);
        assert_eq!(
            w.phase,
            Phase::Silent {
                until: 100 + SILENCE.0
            }
        );
        // Far from every zone (back in Level 4).
        assert!(near_zones(&[(600.5, 65.0, 60.5)]).is_empty());
        assert!(near_zones(&[]).is_empty());
        let mut w = Wave::default();
        assert_eq!(w.step(10_000, &mut || vec![1], &mut random), None, "before");
    }

    /// The first wave is fixed: twenty seconds after the first member steps off the skywalk, the
    /// arrival courtyard's four zones play, near or not.
    #[test]
    fn the_first_wave_plays_in_the_arrival_courtyard() {
        let mut random = |_| 0;
        let mut w = Wave::default();
        w.stepped_off(500);
        w.stepped_off(700);
        assert_eq!(w.off_skywalk, Some(500), "the first member's");
        let mut never = || -> Vec<usize> { panic!("not asked") };
        assert_eq!(w.step(899, &mut never, &mut random), None);
        assert_eq!(
            w.step(900, &mut never, &mut random),
            Some(Beat::Music(vec![56, 57, 58, 59]))
        );
        assert_eq!(arrival_zones(), [ARRIVAL_ZONES, 57, 58, CENTRAL_ZONES - 1]);
        // The end of the skywalk is off it; its last block is not.
        let end = level188::SKYWALK_END_X;
        let y = f64::from(level188::SKYWALK_FLOOR_Y + 1);
        let z = f64::from(level188::SKYWALK_Z) + 0.5;
        assert!(!off_skywalk((f64::from(end) + 0.5, y, z)));
        assert!(off_skywalk((f64::from(end) + 1.5, y, z)));
        assert!(
            !off_skywalk((f64::from(level188::X0) - 3.0, y, z)),
            "Level 4"
        );
    }

    /// The zones: their lines and the side they look at; the arrival courtyard's look in, a
    /// tower's out; one standing in the arrival courtyard is seen by its fronts and by no
    /// tower's outer front.
    #[test]
    fn a_zone_sees_its_own_open_ground() {
        let all = zones();
        assert_eq!(all.len(), ZONES);
        for (i, z) in all.iter().enumerate() {
            assert!(!z.windows.is_empty(), "zone {i}");
            assert!(z.windows.len() <= 640, "zone {i}");
            assert_eq!(z.facing.abs(), 1, "zone {i}");
            for w in &z.windows {
                assert_eq!(if z.along_z { w.0 } else { w.2 }, z.line, "zone {i}");
            }
        }
        let court = arrival_court();
        for i in arrival_zones() {
            assert!(all[i].sees(court), "arrival zone {i}");
        }
        let seers: Vec<usize> = (0..ARRIVAL_ZONES).filter(|&i| all[i].sees(court)).collect();
        assert!(seers.is_empty(), "{seers:?}");
        // The wave of one standing there lights the arrival courtyard's fronts.
        let near = near_zones(&[court]);
        for i in arrival_zones() {
            assert!(near.contains(&i));
        }
        assert!(
            near.iter().all(|&i| i < CENTRAL_ZONES),
            "never the Central Courtyard's"
        );
        // The street of the path, from the arrival tower's door south to the Core's gate: every
        // open place of its middle is seen by a zone a wave there lights; a wave lights a bounded
        // number of blocks.
        let mut open_places = 0;
        for v in 154..=209 {
            let (x, y, z) = world(151, STREET_Y + 1, v);
            let pos = feet((x, y, z));
            let near = near_zones(&[pos]);
            let blocks: usize = near.iter().map(|&i| all[i].windows.len()).sum();
            assert!(blocks <= 640 * 8, "v {v}: {blocks}");
            if seen_here(x, y, z) {
                open_places += 1;
                assert!(near.iter().any(|&i| all[i].sees(pos)), "v {v}");
            }
        }
        assert!(open_places > 20, "{open_places}");
    }

    /// Covered loses nothing, open loses one a second (it was two); an empty mind turns into two
    /// hearts a second, as before.
    #[test]
    fn being_seen_costs_the_mind_then_the_hearts() {
        assert_eq!((SEEN_TICKS, SEEN_MIND), (20, 1), "one point a second");
        assert_eq!(seen_costs(20), (19, 0.0));
        assert_eq!(seen_costs(1), (0, 0.0));
        assert_eq!(seen_costs(0), (0, 4.0));
        assert_eq!(SEEN_HEARTS, 4.0, "two hearts a second with an empty mind");
        // Ten seconds in the open from a full mind: ten points, not twenty.
        let mind = (0..10).fold(20, |m, _| seen_costs(m).0);
        assert_eq!(mind, 10);
        let lit = arrival_zones();
        let open = |x, y, z| seen_here(x, y, z);
        let court = arrival_court();
        let (x, y, z) = crate::geom::block_of(court.0, court.1, court.2);
        assert!(seen_here(x, y, z), "the courtyard's middle is open");
        assert!(seen(court, &lit, Fronts::default(), &open), "lit and open");
        assert!(!seen(court, &[], Fronts::default(), &open), "nothing lit");
        assert!(
            !seen(court, &[0], Fronts::default(), &open),
            "another zone lit"
        );
        // Under the arcade around the arrival courtyard (the first covered ground walking west
        // from its middle): covered.
        let u = (60..99)
            .rev()
            .find(|&u| {
                let (x, y, z) = world(u, STREET_Y + 1, 155);
                level188::block(x, y, z) == crate::palette::AIR && !seen_here(x, y, z)
            })
            .expect("an arcade west of the courtyard's middle");
        assert!(u >= 70, "{u}");
        let arcade = feet(world(u, STREET_Y + 1, 155));
        assert!(!seen(arcade, &lit, Fronts::default(), &open));
        // On the skywalk, near its end, with the arrival tower's west front lit below: the view,
        // never seen.
        let skywalk = (
            f64::from(level188::SKYWALK_END_X) - 1.5,
            f64::from(level188::SKYWALK_FLOOR_Y + 1),
            f64::from(level188::SKYWALK_Z) + 0.5,
        );
        assert!(on_skywalk(skywalk));
        let below = near_zones(&[skywalk]);
        assert!(!below.is_empty());
        assert!(!seen(skywalk, &below, Fronts::default(), &open));
        assert!(!on_skywalk(court));
        // Indoors, high in the arrival tower: never seen.
        let corridor = feet(world(62, floor_y(10) + 1, 156));
        assert!(!seen(corridor, &lit, Fronts::default(), &open));
    }

    /// Four cords in any order; the count; the fourth ends the courtyard's music; a
    /// second pull does nothing.
    #[test]
    fn four_cords_in_any_order_shut_the_courtyard() {
        for order in [[0, 1, 2, 3], [3, 1, 0, 2], [2, 3, 1, 0]] {
            let mut f = Fronts::default();
            for (n, &i) in order.iter().enumerate() {
                assert!(!f.all() && f.music_plays(1_000));
                assert!(f.pull(i, 1_000));
                assert!(!f.pull(i, 1_001), "once");
                assert_eq!(f.count(), u32::try_from(n + 1).unwrap());
            }
            assert!(f.all());
            assert_eq!(f.done_at, Some(1_000));
            assert!(f.music_plays(1_000 + WIND_DOWN - 1), "it winds down");
            assert!(!f.music_plays(1_000 + WIND_DOWN), "and stops for good");
        }
        assert!(!Fronts::default().pull(4, 0));
        // The cords: two blocks each, of their own front.
        for (i, f) in FRONTS.iter().enumerate() {
            for b in level188::front_cord(f) {
                assert_eq!(cord_at(b), Some(i));
            }
        }
        assert_eq!(cord_at((0, 0, 0)), None);
    }

    /// The Central Courtyard's floor is seen while one front is lit; a room's floor before its own
    /// cord, while another front is lit, and not after.
    #[test]
    fn the_courtyard_and_its_rooms_are_seen_until_the_cords() {
        let open = |x, y, z| seen_here(x, y, z);
        // The court's floor, on its open paving west of the circle.
        let floor = feet(world(COURT[0] + 6, STREET_Y + 1, level188::CIRCLE.1));
        assert!(in_court(floor));
        let mut f = Fronts::default();
        assert!(seen(floor, &[], f, &open));
        for (i, front) in FRONTS.iter().enumerate() {
            let r = front.room;
            let room = feet(world(
                (r[0] + r[2]) / 2,
                floor_y(front.storey) + 1,
                (r[1] + r[3]) / 2,
            ));
            assert_eq!(room_at(room), Some(i));
            assert!(!in_court(room));
            assert!(seen(room, &[], f, &open), "front {i} before its cord");
        }
        // Two cords: their rooms are seen no more, the two others still; the floor still is.
        let room = |i: usize| {
            let front = &FRONTS[i];
            let r = front.room;
            feet(world(r[0], floor_y(front.storey) + 1, r[1]))
        };
        assert!(f.pull(0, 0) && f.pull(1, 0));
        assert!(!seen(room(0), &[], f, &open) && !seen(room(1), &[], f, &open));
        assert!(seen(room(2), &[], f, &open) && seen(room(3), &[], f, &open));
        assert!(seen(floor, &[], f, &open));
        // Three: the last room has no other front lit to see it; the floor has its front.
        assert!(f.pull(2, 0));
        assert!(!seen(room(3), &[], f, &open), "no other front lit");
        assert!(seen(floor, &[], f, &open));
        assert!(f.pull(3, 0));
        for i in 0..4 {
            assert!(!seen(room(i), &[], f, &open));
        }
        assert!(!seen(floor, &[], f, &open), "nothing looks any more");
        // The Core's outer fronts never see into its courtyard.
        let core: Vec<usize> = (0..ARRIVAL_ZONES)
            .filter(|&i| zones()[i].sees(floor))
            .collect();
        assert!(core.is_empty(), "{core:?}");
        assert!(CORE[0] < COURT[0]);
    }

    /// The views: the four fronts open (dark glass) until their cords, 152 windows each,
    /// and their rooms' glass shown as shut blinds after; a wave's zones lit, then back to the
    /// world's.
    #[test]
    fn the_party_view_is_its_fronts_and_its_wave() {
        let lit = Some(WINDOW_LIT);
        let court = Some(COURT_WINDOW);
        let shut = Some(WINDOW_SHUT);
        let count = |v: &[(Pos, Option<u8>)], b: Option<u8>| v.iter().filter(|e| e.1 == b).count();
        let v = party_view(Fronts::default(), &[]);
        assert_eq!(count(&v, court), 4 * 152);
        assert_eq!(
            count(&v, lit),
            0,
            "the courtyard's open windows are dark glass, not lit"
        );
        assert_eq!(count(&v, shut), 0);
        assert_eq!(count(&v, None), 4 * 8, "the rooms' glass is the world's");
        let mut f = Fronts::default();
        assert!(f.pull(2, 0));
        let v = party_view(f, &[ARRIVAL_ZONES]);
        assert_eq!(count(&v, court), 3 * 152);
        assert_eq!(count(&v, lit), 176, "a street wave's windows stay lit");
        assert_eq!(count(&v, shut), 8);
        assert_eq!(count(&v, None), 152 + 3 * 8);
        assert!(
            zone_view(ARRIVAL_ZONES, false)
                .iter()
                .all(|e| e.1.is_none())
        );
        assert!(zone_view(ZONES, true).is_empty());
        // The courtyard's music reaches the circle and the four rooms with a cord.
        assert!(hears_court(feet(world(
            level188::CIRCLE.0,
            STREET_Y + 1,
            level188::CIRCLE.1
        ))));
        for front in &FRONTS {
            let r = front.room;
            assert!(hears_court(feet(world(
                r[0],
                floor_y(front.storey) + 1,
                r[1]
            ))));
        }
        assert!(!hears_court(arrival_court()));
    }
}

//! Level 188's windows that see, at run time. The rules are pure in
//! `crate::city_waves`; this module makes the host calls.
//!
//! - **The wave**: four times a second, each party in the city takes a step of its own
//!   wave (no host call unless a beat falls on it). At a beat: the music starts for each living
//!   member in the city, at the gramophone of the lit zone nearest him (one call each), or stops
//!   (one call each); the zones' windows light or shut by fake blocks of the party's view (at most
//!   640 blocks a zone); the blinds' rattle for the members near (one call each).
//! - **Being seen**: once a second, each living member in the city is looked at against the map
//!   (`level188::seen_here`, no host call); one seen costs his mind (two calls to read and write
//!   it) or, empty, two hearts (one call).
//! - **The Central Courtyard**: lit for the party from its first step into the city by
//!   its view (608 blocks), its music played to the members within reach of the circle's table
//!   (one call when it starts or loops, one when he walks out of reach). A cord's click shuts its
//!   front for the party for good (its 152 windows and its room's 8 glass blocks), counts on the
//!   party's boss bar, and the fourth winds the music down over five seconds.
//!
//! Nothing of this is saved: a restart or a reload begins every party's city again (its fronts
//! open, the first wave waiting), as Level 4's exit does.

use std::collections::{HashMap, HashSet};

use strawberry_plugin_api::common::GameMode;
use strawberry_plugin_api::wit::strawberry::plugin::damage_types::DamageType;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::{Sound, SoundCategory};
use strawberry_plugin_api::{Player, Server};

use super::host;
use super::pack_sounds::{Ears, STAND_IN_PITCH, TUNE_STAND_IN, TUNE_STOP};
use super::{Area, Game, flow};
use crate::build::level188;
use crate::city_waves::{self, Beat, Fronts, SEEN_MIND, SEEN_TICKS, WIND_DOWN, Wave};
use crate::data::Id;
use crate::fake_blocks::{Pos, State};
use crate::geom::Level;
use crate::spectate::Stop;
use crate::story::{Bar, BarColor};

/// The wave takes a step four times a second.
const STEP_TICKS: u64 = 5;
/// A volume over 1 carries the tune 16 blocks for each: heard across a courtyard, faint from the
/// arrival tower's top storey.
const TUNE_VOLUME: f32 = 4.0;
/// A wave's music plays as a record; the Central Courtyard's in its own category, so a wave's stop
/// never stops it.
const WAVE_CATEGORY: SoundCategory = SoundCategory::Records;
const COURT_CATEGORY: SoundCategory = SoundCategory::Ambient;

/// A party's windows.
#[derive(Debug, Default)]
struct Party {
    wave: Wave,
    fronts: Fronts,
    /// The members the wave's music was played to, to stop it for.
    heard: HashSet<Id>,
    /// The steps of the courtyard music's wind-down done.
    wound: u64,
}

/// The windows' run-time state: each party's, and who hears the Central Courtyard's music.
#[derive(Debug, Default)]
pub struct Windows {
    parties: HashMap<u64, Party>,
    /// The members who hear the courtyard's music, and the tick its tune ends for them.
    court: HashMap<Id, u64>,
}

impl Windows {
    /// The fronts `session` shut.
    #[must_use]
    pub fn fronts(&self, session: u64) -> Fronts {
        self.parties
            .get(&session)
            .map(|p| p.fronts)
            .unwrap_or_default()
    }

    /// The zones `session`'s wave lights now.
    #[must_use]
    pub fn lit(&self, session: u64) -> Vec<usize> {
        self.parties
            .get(&session)
            .map(|p| p.wave.lit().to_vec())
            .unwrap_or_default()
    }
}

/// The living members in the city (online, not dead, not watching), with their party and feet.
fn living_here(g: &Game) -> Vec<(Id, u64, (f64, f64, f64))> {
    g.online
        .iter()
        .filter(|(id, o)| {
            o.area == Area::Level(Level::L188) && !o.dead && super::city::alive(g, **id)
        })
        .filter_map(|(id, o)| g.parties.session_of(*id).map(|s| (*id, s, o.pos)))
        .collect()
}

fn states(g: &Game, view: Vec<(Pos, Option<u8>)>) -> Vec<(Pos, Option<State>)> {
    view.into_iter()
        .map(|(p, b)| (p, b.map(|b| g.states[usize::from(b)])))
        .collect()
}

fn change(g: &mut Game, session: u64, view: Vec<(Pos, Option<u8>)>) {
    let changes = states(g, view);
    g.fake_change((session, Stop::Level(Level::L188)), &changes);
}

/// The party's whole view of the city's windows now.
#[must_use]
pub fn view(g: &Game, session: u64) -> Vec<(Pos, Option<State>)> {
    let w = &g.city.windows;
    states(
        g,
        city_waves::party_view(w.fronts(session), &w.lit(session)),
    )
}

/// The party's city begins, if it has not: its four fronts lit. `true` when it began now.
pub fn begin(g: &mut Game, session: u64) -> bool {
    if g.city.windows.parties.contains_key(&session) {
        return false;
    }
    g.city.windows.parties.insert(session, Party::default());
    let changes = view(g, session);
    g.fake_change((session, Stop::Level(Level::L188)), &changes);
    true
}

/// The party's boss bar in the city: its fronts shut, of four, for the whole party.
#[must_use]
pub fn bar(g: &Game, id: Id) -> Bar {
    let fronts = g
        .parties
        .session_of(id)
        .map(|s| g.city.windows.fronts(s))
        .unwrap_or_default();
    Bar {
        title_key: "backrooms.objective.l188",
        done: fronts.count() as usize,
        target: level188::FRONTS.len(),
        color: if fronts.all() {
            BarColor::Green
        } else {
            BarColor::Red
        },
    }
}

/// The bar again for the party's members in the city.
fn bars(g: &mut Game, server: &Server, session: u64) {
    let members: Vec<Id> = g
        .online
        .iter()
        .filter(|(id, o)| {
            o.area == Area::Level(Level::L188) && g.parties.session_of(**id) == Some(session)
        })
        .map(|(id, _)| *id)
        .collect();
    for m in members {
        flow::show_bar(g, server, m, Level::L188);
    }
}

fn at((x, y, z): Pos) -> (f64, f64, f64) {
    (f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5)
}

/// The zone of `zones` whose gramophone is nearest to `pos`.
fn nearest(zones: &[usize], pos: (f64, f64, f64)) -> Option<usize> {
    let all = city_waves::zones();
    zones.iter().copied().min_by(|a, b| {
        let d = |i: usize| {
            let (x, _, z) = at(all[i].music);
            (x - pos.0).powi(2) + (z - pos.2).powi(2)
        };
        d(*a).total_cmp(&d(*b))
    })
}

/// One game tick: the work falls on its own ticks only.
pub fn tick(g: &mut Game, server: &Server) {
    let now = g.tick;
    if !now.is_multiple_of(STEP_TICKS) {
        return;
    }
    let here = living_here(g);
    let mut sessions: Vec<u64> = here.iter().map(|(_, s, _)| *s).collect();
    sessions.sort_unstable();
    sessions.dedup();
    for &session in &sessions {
        if begin(g, session) {
            bars(g, server, session);
        }
    }
    for &(_, session, pos) in &here {
        if city_waves::off_skywalk(pos)
            && let Some(p) = g.city.windows.parties.get_mut(&session)
        {
            p.wave.stepped_off(now);
        }
    }
    let all: Vec<u64> = g.city.windows.parties.keys().copied().collect();
    for session in all {
        wave_step(g, server, session, &here);
        wind_down(g, server, session);
    }
    if now.is_multiple_of(SEEN_TICKS) {
        seen_tick(g, server, &here);
        court_tick(g, server, &here);
        let parties = &g.parties;
        g.city
            .windows
            .parties
            .retain(|s, _| parties.has_session(*s));
    }
}

/// The party's wave takes its step; each beat is heard and shown.
fn wave_step(g: &mut Game, server: &Server, session: u64, here: &[(Id, u64, (f64, f64, f64))]) {
    let now = g.tick;
    let members: Vec<(Id, (f64, f64, f64))> = here
        .iter()
        .filter(|(_, s, _)| *s == session)
        .map(|(id, _, pos)| (*id, *pos))
        .collect();
    let Some(mut party) = g.city.windows.parties.remove(&session) else {
        return;
    };
    let mut beats = Vec::new();
    {
        let positions: Vec<_> = members.iter().map(|(_, p)| *p).collect();
        let mut near = || city_waves::near_zones(&positions);
        let mut random = |n| g.random(n);
        while let Some(beat) = party.wave.step(now, &mut near, &mut random) {
            beats.push(beat);
        }
    }
    for beat in beats {
        match beat {
            Beat::Music(zones) => {
                for &(id, pos) in &members {
                    let (Some(p), Some(z)) = (flow::player(server, id), nearest(&zones, pos))
                    else {
                        continue;
                    };
                    let spot = at(city_waves::zones()[z].music);
                    Ears::of(g, &p, id).tune(&p, spot, WAVE_CATEGORY, TUNE_VOLUME);
                    party.heard.insert(id);
                }
            }
            Beat::Lit(zones) => {
                let view = zones
                    .iter()
                    .flat_map(|&z| city_waves::zone_view(z, true))
                    .collect();
                change(g, session, view);
                rattle(
                    server,
                    &members,
                    &zones,
                    Sound::BlockBambooWoodTrapdoorOpen,
                    0.9,
                );
            }
            Beat::Stop(_) => {
                for id in party.heard.drain() {
                    if let Some(p) = flow::player(server, id) {
                        Ears::stop_tune(&p, WAVE_CATEGORY);
                    }
                }
            }
            Beat::Shut(zones) => {
                let view = zones
                    .iter()
                    .flat_map(|&z| city_waves::zone_view(z, false))
                    .collect();
                change(g, session, view);
                // The blinds of the pack come down.
                let all = city_waves::zones();
                for &(id, pos) in &members {
                    if zones.iter().any(|&z| all[z].near(pos))
                        && let Some(p) = flow::player(server, id)
                    {
                        Ears::of(g, &p, id).blinds(&p, 0.9, 0.7);
                    }
                }
            }
        }
    }
    g.city.windows.parties.insert(session, party);
}

/// The blinds rattle for the members near one of `zones`.
fn rattle(
    server: &Server,
    members: &[(Id, (f64, f64, f64))],
    zones: &[usize],
    sound: Sound,
    pitch: f32,
) {
    let all = city_waves::zones();
    for &(id, pos) in members {
        if zones.iter().any(|&z| all[z].near(pos))
            && let Some(p) = flow::player(server, id)
        {
            host::sound_at(&p, sound, 0.9, pitch);
        }
    }
}

/// Once a second: each living member seen by a lit window loses a point of his mind (`SEEN_MIND`),
/// or two hearts with it empty. Creative and spectators are never seen.
fn seen_tick(g: &mut Game, server: &Server, here: &[(Id, u64, (f64, f64, f64))]) {
    for &(id, session, pos) in here {
        let w = &g.city.windows;
        let Some(party) = w.parties.get(&session) else {
            continue;
        };
        if !city_waves::seen(pos, party.wave.lit(), party.fronts, &level188::seen_here) {
            continue;
        }
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if matches!(p.get_gamemode(), GameMode::Creative | GameMode::Spectator) {
            continue;
        }
        // An umbrella or a ringing clock hides him.
        if super::survey::covered(g, server, session, pos) {
            continue;
        }
        let (_, damage) = city_waves::seen_costs(p.get_food_level());
        if damage > 0.0 {
            p.damage(damage, DamageType::Magic);
        } else {
            super::city::take_mind(g, &p, id, SEEN_MIND);
        }
    }
}

/// Once a second: the Central Courtyard's music for the members within its reach, while it plays
/// for their party; it stops for whoever walks out of reach, dies or leaves.
fn court_tick(g: &mut Game, server: &Server, here: &[(Id, u64, (f64, f64, f64))]) {
    let now = g.tick;
    let spot = city_waves::court_music();
    let mut kept = HashSet::new();
    for &(id, session, pos) in here {
        let fronts = g.city.windows.fronts(session);
        if fronts.done_at.is_some() {
            // Winding down or done: `wind_down` has it.
            if g.city.windows.court.contains_key(&id) {
                kept.insert(id);
            }
            continue;
        }
        if !city_waves::hears_court(pos) {
            continue;
        }
        kept.insert(id);
        let ends = g.city.windows.court.get(&id).copied();
        if ends.is_some_and(|t| now < t) {
            continue;
        }
        if let Some(p) = flow::player(server, id) {
            if ends.is_some() {
                Ears::stop_tune(&p, COURT_CATEGORY);
            }
            let ears = Ears::of(g, &p, id);
            ears.tune(&p, spot, COURT_CATEGORY, TUNE_VOLUME);
            g.city.windows.court.insert(id, now + ears.tune_ticks());
        }
    }
    let gone: Vec<Id> = g
        .city
        .windows
        .court
        .keys()
        .filter(|id| !kept.contains(id))
        .copied()
        .collect();
    for id in gone {
        g.city.windows.court.remove(&id);
        if let Some(p) = flow::player(server, id) {
            Ears::stop_tune(&p, COURT_CATEGORY);
        }
    }
}

/// After the fourth cord: each second the courtyard's music starts again lower and softer, and
/// after five seconds it stops for good.
fn wind_down(g: &mut Game, server: &Server, session: u64) {
    let now = g.tick;
    let Some(party) = g.city.windows.parties.get(&session) else {
        return;
    };
    let Some(done_at) = party.fronts.done_at else {
        return;
    };
    let steps = WIND_DOWN / SEEN_TICKS;
    let due = ((now.saturating_sub(done_at)) / SEEN_TICKS + 1).min(steps + 1);
    if party.wound >= due {
        return;
    }
    let from = party.wound;
    if let Some(p) = g.city.windows.parties.get_mut(&session) {
        p.wound = due;
    }
    let hearing: Vec<Id> = g
        .city
        .windows
        .court
        .keys()
        .filter(|id| g.parties.session_of(**id) == Some(session))
        .copied()
        .collect();
    let spot = city_waves::court_music();
    for step in from..due {
        for &id in &hearing {
            let Some(p) = flow::player(server, id) else {
                continue;
            };
            let ears = Ears::of(g, &p, id);
            if ears.pack {
                // The pack's own wind-down, once, in place of the restarts.
                if step == 0 {
                    Ears::stop_tune(&p, COURT_CATEGORY);
                    host::pack_sound_in(&p, spot, TUNE_STOP, COURT_CATEGORY, TUNE_VOLUME, 1.0);
                }
                continue;
            }
            Ears::stop_tune(&p, COURT_CATEGORY);
            if step < steps {
                #[allow(clippy::cast_precision_loss)]
                let k = step as f32;
                let pitch = STAND_IN_PITCH - 0.1 * (k + 1.0);
                let volume = TUNE_VOLUME * (1.0 - 0.18 * (k + 1.0));
                host::sound_in(&p, spot, TUNE_STAND_IN, COURT_CATEGORY, volume, pitch);
            }
        }
        if step >= steps {
            for id in &hearing {
                g.city.windows.court.remove(id);
            }
        }
    }
}

/// A right click on a block of the city: a cord of the Central Courtyard's fronts lets down that
/// front's blinds for his party, for good. `false`: no cord, or he is not in the city.
pub fn clicked(g: &mut Game, server: &Server, p: &Player, id: Id, pos: Pos) -> bool {
    if !g.in_level(id, Level::L188) {
        return false;
    }
    let Some(front) = city_waves::cord_at(pos) else {
        return false;
    };
    let Some(session) = g.parties.session_of(id) else {
        return true;
    };
    // A cord of a front not shut yet works only with its winch on the front's mark.
    super::survey::ensure_party(g, session);
    if !g.city.windows.fronts(session).is_shut(front) && !g.survey.winch_right(session, front) {
        super::survey::winch_wrong(g, server, p, id, session);
        return true;
    }
    let shut = pull(g, id, session, front);
    let lang = g.lang(id);
    let (x, y, z) = pos;
    host::sound_at_pos(
        p,
        (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5),
        Sound::BlockChainStep,
        1.0,
        1.0,
    );
    if !shut {
        host::bar_text(p, lang, "backrooms.l188.blinds_already", &[]);
        return true;
    }
    change(g, session, city_waves::front_view(front, true));
    for member in flow::group_here(g, server, id) {
        let ears = Ears::of(g, &member, host::id_of(member.get_id()));
        ears.blinds(&member, 0.9, 0.8);
    }
    host::bar_text(p, lang, "backrooms.l188.blinds_down", &[]);
    bars(g, server, session);
    true
}

/// `id` pulls the cord of `front` for his party (`session`): true when it shut that front now.
/// Pulling it, shut or not, makes its room his checkpoint (the map's
/// `level188::CHECKPOINTS[3..]`, in the order of `FRONTS`).
fn pull(g: &mut Game, id: Id, session: u64, front: usize) -> bool {
    begin(g, session);
    let now = g.tick;
    let shut = g
        .city
        .windows
        .parties
        .get_mut(&session)
        .is_some_and(|party| party.fronts.pull(front, now));
    flow::reach_checkpoint(g, id, Stop::Level(Level::L188), 3 + front);
    if shut && let Some(party) = g.city.windows.parties.get_mut(&session) {
        // The waves grow hungrier with every front shut.
        party.wave.shut = u64::from(party.fronts.count());
        // With the fourth front the circle gives way.
        let count = u8::try_from(party.fronts.count()).unwrap_or(u8::MAX);
        super::city_end::set_fronts_shut(g, id, count);
    }
    shut
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::Online;
    use super::*;
    use crate::build::Template;
    use crate::build::level188::{CENTRAL_ZONES, FRONTS};
    use crate::data::Store;
    use crate::lang::Lang;
    use crate::palette::{COURT_WINDOW, WINDOW_SHUT};

    /// Each party's fronts and wave are its own view; a front one party shut
    /// stays lit for the other, and its bar counts its own fronts.
    #[test]
    fn the_fronts_are_each_partys_own() {
        let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
        let mut g = Game::new(
            Arc::new(Template::build()),
            states,
            "minecraft:overworld".into(),
            Store::default(),
            "data/x".into(),
        );
        let city = Area::Level(Level::L188);
        for (ids, group) in [([1, 2], 0x51), ([3, 4], 0x52)] {
            for id in ids {
                let mut o =
                    Online::new(format!("P{id}"), Lang::En, i32::try_from(id).unwrap(), city);
                o.pos = (800.5, 23.0, 60.5);
                g.online.insert(id, o);
                g.parties.start_group(id, group, &ids, 0);
            }
        }
        let (a, b) = (
            g.parties.session_of(1).unwrap(),
            g.parties.session_of(3).unwrap(),
        );
        assert!(begin(&mut g, a) && begin(&mut g, b));
        assert!(!begin(&mut g, a), "once");
        let shown = |g: &Game, s: u64, b: u8| {
            let b = Some(u16::from(b));
            view(g, s).into_iter().filter(|(_, v)| *v == b).count()
        };
        assert_eq!(shown(&g, a, COURT_WINDOW), 4 * 152, "the courtyard open");
        let now = g.tick;
        assert!(
            g.city
                .windows
                .parties
                .get_mut(&a)
                .unwrap()
                .fronts
                .pull(0, now)
        );
        assert_eq!(shown(&g, a, COURT_WINDOW), 3 * 152);
        assert_eq!(shown(&g, a, WINDOW_SHUT), 8, "its room's glass");
        assert_eq!(
            shown(&g, b, COURT_WINDOW),
            4 * 152,
            "the other party's open"
        );
        let first = city_waves::zones()[CENTRAL_ZONES].windows[0];
        assert!(view(&g, a).contains(&(first, None)));
        assert_eq!(bar(&g, 2).done, 1, "the whole party's");
        assert_eq!(bar(&g, 3).done, 0);
        assert_eq!(bar(&g, 2).target, FRONTS.len());
        assert_eq!(bar(&g, 2).title_key, "backrooms.objective.l188");
        // A pulled cord makes its room the puller's checkpoint, also when it was shut.
        let l188 = Stop::Level(Level::L188);
        assert!(pull(&mut g, 3, b, 2));
        assert_eq!(g.story(3).checkpoint(l188), 3 + 2);
        assert_eq!(
            g.city_end.fronts(b),
            1,
            "the circle counts the party's fronts"
        );
        assert!(!pull(&mut g, 4, b, 2), "shut already");
        assert_eq!(g.city_end.fronts(b), 1);
        assert_eq!(g.story(4).checkpoint(l188), 3 + 2);
        for front in [0, 1, 3] {
            assert!(pull(&mut g, 4, b, front));
        }
        assert_eq!(g.city_end.fronts(b), 4);
        assert!(crate::city_end::gives_way(g.city_end.fronts(b)));
        assert!(
            !crate::city_end::gives_way(g.city_end.fronts(a)),
            "the other party's own"
        );
        assert_eq!(g.story(4).checkpoint(l188), 3 + 3, "the furthest room");
        assert_eq!(level188::CHECKPOINTS.len(), 3 + FRONTS.len());
    }

    /// The bar is the party's count, red until the fourth front, green after.
    #[test]
    fn the_bar_turns_green_with_the_fourth_front() {
        let mut f = Fronts::default();
        for i in 0..4 {
            assert!(f.pull(i, 0));
        }
        assert!(f.all());
    }

    /// The bar counts the party's fronts, red until the fourth, green after.
    #[test]
    fn the_bar_counts_the_partys_fronts() {
        let mut f = Fronts::default();
        assert!(f.pull(1, 0) && f.pull(3, 0));
        let mut w = Windows::default();
        w.parties.insert(
            7,
            Party {
                fronts: f,
                ..Party::default()
            },
        );
        assert_eq!(w.fronts(7).count(), 2);
        assert_eq!(w.fronts(8).count(), 0, "another party has its own");
        assert!(w.lit(7).is_empty());
    }
}

//! The levels' mood at run time: once a second for all players, and
//! a host call only when a sting is due. Every sound goes through `host`'s switch.
//! The levels' sound loops are `flow::ambience_tick`.

use strawberry_plugin_api::wit::strawberry::plugin::sounds::{Sound, SoundCategory};
use strawberry_plugin_api::{Player, Server};

use super::{Area, Game, Job, flow, host};
use crate::ambience;
use crate::atmosphere::{
    self, Cue, FLICKER_STEPS, HIDDEN_WATER_TICKS, HIDDEN_WATER_VOLUME, Moods, PERIOD, STING_DELAY,
    Sting, flicker_step,
};
use crate::data::Id;
use crate::geom::Level;
use crate::spectate::Stop;

/// The vanilla sound of a sting.
pub const fn sound_of(sting: Sting) -> Sound {
    match sting {
        Sting::Cave => Sound::AmbientCave,
        Sting::CreakingAmbient => Sound::EntityCreakingAmbient,
        Sting::CreakingTwitch => Sound::EntityCreakingTwitch,
        Sting::HeartIdle => Sound::BlockCreakingHeartIdle,
        Sting::Shrieker => Sound::BlockSculkShriekerShriek,
        Sting::WaterAmbient => Sound::BlockWaterAmbient,
        Sting::DrownedAmbient => Sound::EntityDrownedAmbient,
        Sting::Drip => Sound::BlockPointedDripstoneDripWater,
        Sting::Splash => Sound::EntityGenericSplash,
        Sting::Pump => Sound::BlockConduitAmbientShort,
    }
}

/// One step of a player's loop: the pack's sound if his client has the pack, else its vanilla
/// stand-in; at him (a bed) or at its place of the world (Level 0's hum at the Manila Room's
/// quiet).
pub fn play_loop(p: &Player, refused_the_pack: bool, step: ambience::Step) {
    if ambience::hears_the_pack(refused_the_pack) {
        if let Some(name) = step.stop {
            host::stop_pack_sound(p, name, SoundCategory::Ambient);
        }
        match step.play {
            Some(ambience::Want { sound, at: None }) => {
                host::custom_loop(p, sound.name, sound.volume)
            }
            Some(ambience::Want {
                sound,
                at: Some(at),
            }) => {
                host::pack_sound_in(p, at, sound.name, SoundCategory::Ambient, sound.volume, 1.0);
            }
            None => {}
        }
    } else if let Some(want) = step.play {
        let (sound, volume) = (sound_of(want.sound.vanilla), want.sound.vanilla_volume);
        match want.at {
            None => host::vanilla_loop(p, sound, volume),
            Some(at) => host::sound_in(p, at, sound, SoundCategory::Ambient, volume, 1.0),
        }
    }
}

fn play(p: &Player, cues: &[Cue]) {
    for cue in cues {
        host::sound(p, sound_of(cue.sound), cue.volume, cue.pitch);
    }
}

/// Forget this player's sound timers.
pub fn forget(g: &mut Game, id: Id) {
    g.moods.by_id.remove(&id);
}

/// A number in 0..1 from the game's generator.
fn unit(g: &mut Game) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    {
        g.random(1_000) as f32 / 1_000.0
    }
}

/// Once a second: Level 37's running water for a player there. The loop plays at each
/// current's place (`geom::l37_currents`) while he is within its reach; his client fades it with
/// the distance. A client without the pack hears vanilla's water there.
fn currents(g: &mut Game, server: &Server, id: Id, pos: (f64, f64, f64), now: u64) {
    let sound = ambience::LEVEL37_CURRENT;
    for (n, at) in crate::geom::l37_currents().into_iter().enumerate() {
        let distance =
            ((pos.0 - at.0).powi(2) + (pos.1 - at.1).powi(2) + (pos.2 - at.2).powi(2)).sqrt();
        let Some(step) = g.currents.step(id, n, distance, now) else {
            continue;
        };
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        match step {
            ambience::CurrentStep::Stop => stop_current(&p),
            ambience::CurrentStep::Play => {
                if ambience::hears_the_pack(g.pack_answers.refused(id)) {
                    host::pack_sound_in(
                        &p,
                        at,
                        sound.name,
                        SoundCategory::Ambient,
                        sound.volume,
                        1.0,
                    );
                } else {
                    host::sound_in(
                        &p,
                        at,
                        sound_of(sound.vanilla),
                        SoundCategory::Ambient,
                        sound.vanilla_volume,
                        1.0,
                    );
                }
            }
        }
    }
}

/// A current's sound stops for this player (the pack's; the stand-in is a second long).
fn stop_current(p: &Player) {
    host::stop_pack_sound(p, ambience::LEVEL37_CURRENT.name, SoundCategory::Ambient);
}

/// Play ambient stings. Nobody in a level: no work.
pub fn tick(g: &mut Game, server: &Server) {
    if !g.tick.is_multiple_of(PERIOD) {
        return;
    }
    let now = g.tick;
    let players: Vec<(Id, Level, (f64, f64, f64))> = g
        .online
        .iter()
        .filter_map(|(id, o)| match o.area {
            Area::Level(level) if !g.spectators.is_spectating(*id) => Some((*id, level, o.pos)),
            _ => None,
        })
        .collect();
    // A current's sound goes with a player who left Level 37.
    let left: Vec<Id> = g
        .currents
        .listeners()
        .filter(|id| {
            !players
                .iter()
                .any(|(p, level, _)| p == id && *level == Level::L37)
        })
        .collect();
    for id in left {
        g.currents.forget(id);
        if let Some(p) = flow::player(server, id) {
            stop_current(&p);
        }
    }
    for (id, level, pos) in players {
        if level == Level::L37 && host::SOUNDS {
            currents(g, server, id, pos, now);
        }
        if level == Level::L37
            && now.is_multiple_of(HIDDEN_WATER_TICKS)
            && let Some(at) = crate::geom::hidden_water(pos.0, pos.2)
            && let Some(p) = flow::player(server, id)
        {
            host::sound_at_pos(
                &p,
                at,
                sound_of(Sting::WaterAmbient),
                HIDDEN_WATER_VOLUME,
                1.0,
            );
        }
        let mut moods = std::mem::take(&mut g.moods);
        let mood = *moods.arrive(id, now, &mut |n| g.random(n));
        g.moods = moods;
        if level != Level::L0 && now >= mood.next_sting {
            sting(g, server, id, level);
            let next = now + STING_DELAY.0 + g.random(STING_DELAY.1 - STING_DELAY.0 + 1);
            if let Some(m) = g.moods.by_id.get_mut(&id) {
                m.next_sting = next;
            }
        }
    }
}

fn sting(g: &mut Game, server: &Server, id: Id, level: Level) {
    let pitch = 0.45 + 0.30 * unit(g);
    let pick = g.random(3);
    if host::SOUNDS
        && let Some(p) = flow::player(server, id)
    {
        play(&p, &atmosphere::monster_sting(level, pitch, pick));
    }
}

/// A stalker hunts within 16 blocks.
pub fn pressure(g: &mut Game, p: &Player, id: Id, d2: f64) {
    let now = g.tick;
    let progress = g.progress(id);
    let done = g.story(id).objective_complete(Level::L0, &progress);
    let mut moods: Moods = std::mem::take(&mut g.moods);
    let close = moods.pressure(id, now, d2, done, &mut |n| g.random(n));
    g.moods = moods;
    if let Some(close) = close {
        let random = unit(g);
        play(p, &atmosphere::pressure_sting(close, random));
    }
}

/// The entry's ceiling lights flicker for the session in Level 4, by fake blocks, once while it
/// runs. The world never changes.
pub fn level4_flicker(g: &mut Game, id: Id) {
    let Some(session) = g.parties.session_of(id) else {
        return;
    };
    let now = g.tick;
    if g.flicker_until.get(&session).is_some_and(|t| now < *t) {
        return;
    }
    g.flicker_until.retain(|_, t| now < *t);
    g.flicker_until.insert(
        session,
        now + (FLICKER_STEPS + 1) * atmosphere::FLICKER_STEP_TICKS,
    );
    let view = (session, Stop::Level(Level::L4));
    // A light off looks like a dead one: a plain ceiling tile.
    let lamp = g.states[usize::from(crate::palette::SMOOTH_STONE)];
    let lights = atmosphere::level4_entry_lights();
    let dark: Vec<_> = lights.iter().map(|p| (*p, Some(lamp))).collect();
    let lit: Vec<_> = lights.iter().map(|p| (*p, None)).collect();
    g.fake_change(view, &dark);
    for n in 0..FLICKER_STEPS {
        let (delay, on) = flicker_step(n);
        let changes = if on { lit.clone() } else { dark.clone() };
        g.later(delay, Job::FakeChange { view, changes });
    }
}

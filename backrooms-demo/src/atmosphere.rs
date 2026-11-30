//! Stings near a hunting stalker, distant sounds in Levels 4 and 37, and the Level 4 entry flicker.
//! These rules calculate cues and timing. `game::atmosphere` plays them.

use std::collections::HashMap;

use crate::data::Id;
use crate::fake_blocks::Pos;
use crate::geom::{self, Level};

/// The mood's own timer: 1 Hz.
pub const PERIOD: u64 = 20;
/// A monster sting every 90 to 180 s.
pub const STING_DELAY: (u64, u64) = (1_800, 3_600);
/// The first pressure sound can play 15 to 35 s after he arrives.
const FIRST_PRESSURE: (u64, u64) = (300, 700);
/// Within this squared distance the pressure sound is the close variant.
const CLOSE_D2: f64 = 8.0 * 8.0;
/// The flicker: 6 steps, 3 ticks apart.
pub const FLICKER_STEPS: u64 = 6;
pub const FLICKER_STEP_TICKS: u64 = 3;

/// A sound to play for one player: following him (`play-sound`), at a set volume and pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub sound: Sting,
    pub volume: f32,
    pub pitch: f32,
}

/// The vanilla sounds of the mood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sting {
    Cave,
    CreakingAmbient,
    CreakingTwitch,
    HeartIdle,
    Shrieker,
    /// What stands in for Level 37's loop without the pack, and the water behind the serpentine's
    /// wall.
    WaterAmbient,
    /// What stands in for Level 4's loop without the pack.
    DrownedAmbient,
    /// Level 37's water: a drip from the ceiling.
    Drip,
    /// Level 37's water: a splash somewhere far off.
    Splash,
    /// Level 37's water: a pump's hum behind a wall.
    Pump,
}

/// How often the hidden water is heard while he walks where the serpentine doubles back.
pub const HIDDEN_WATER_TICKS: u64 = 80;
/// Its volume: close by, through the wall.
pub const HIDDEN_WATER_VOLUME: f32 = 0.7;

/// A far cave sound. Level 37's sounds are its loop and water only (no cave sound,
/// nothing that sounds alive): there the sting is one of its water sounds, `pick` (any number)
/// choosing which.
#[must_use]
pub fn monster_sting(level: Level, pitch: f32, pick: u64) -> Vec<Cue> {
    if level == Level::L37 {
        return vec![water_sting(pitch, pick)];
    }
    vec![Cue {
        sound: Sting::Cave,
        volume: 0.16,
        pitch,
    }]
}

/// One of Level 37's water sounds: a drip, a far splash or a pump's hum.
#[must_use]
pub fn water_sting(pitch: f32, pick: u64) -> Cue {
    match pick % 3 {
        0 => Cue {
            sound: Sting::Drip,
            volume: 0.6,
            pitch: pitch + 0.5,
        },
        1 => Cue {
            sound: Sting::Splash,
            volume: 0.12,
            pitch,
        },
        _ => Cue {
            sound: Sting::Pump,
            volume: 0.35,
            pitch,
        },
    }
}

/// The sound a player hears as he arrives in a level: a cave's echo, and in Level 37, whose sounds
/// are water only, a far splash.
#[must_use]
pub const fn arrival(level: Level) -> Sting {
    match level {
        Level::L37 => Sting::Splash,
        Level::L0 | Level::L4 | Level::L188 => Sting::Cave,
    }
}

/// The Creaking's pressure sting: `random` in 0..1 sets the pitch.
#[must_use]
pub fn pressure_sting(close: bool, random: f32) -> Vec<Cue> {
    let pitch = if close {
        0.55 + 0.23 * random
    } else {
        0.75 + 0.23 * random
    };
    let mut out = vec![
        Cue {
            sound: Sting::CreakingAmbient,
            volume: if close { 0.55 } else { 0.34 },
            pitch,
        },
        Cue {
            sound: Sting::CreakingTwitch,
            volume: if close { 0.42 } else { 0.25 },
            pitch: pitch + 0.08,
        },
    ];
    if close {
        out.push(Cue {
            sound: Sting::HeartIdle,
            volume: 0.36,
            pitch: 0.72,
        });
        out.push(Cue {
            sound: Sting::Shrieker,
            volume: 0.10,
            pitch: 0.66,
        });
    }
    out
}

/// One player's mood state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mood {
    pub next_sting: u64,
    next_pressure: u64,
}

/// Every player's mood.
#[derive(Debug, Default)]
pub struct Moods {
    pub by_id: HashMap<Id, Mood>,
}

impl Moods {
    /// The mood's first timers, once.
    pub fn arrive(&mut self, id: Id, now: u64, random: &mut dyn FnMut(u64) -> u64) -> &mut Mood {
        self.by_id.entry(id).or_insert_with(|| Mood {
            next_sting: now + STING_DELAY.0 + random(STING_DELAY.1 - STING_DELAY.0 + 1),
            next_pressure: now + FIRST_PRESSURE.0 + random(FIRST_PRESSURE.1 - FIRST_PRESSURE.0 + 1),
        })
    }

    /// Whether a pressure sting is due, returning the close or distant sound variant.
    pub fn pressure(
        &mut self,
        id: Id,
        now: u64,
        d2: f64,
        objective_done: bool,
        random: &mut dyn FnMut(u64) -> u64,
    ) -> Option<bool> {
        let mood = self.arrive(id, now, random);
        if objective_done || now < mood.next_pressure {
            return None;
        }
        let close = d2 <= CLOSE_D2;
        let window = if close { (160, 280) } else { (280, 520) };
        mood.next_pressure = now + window.0 + random(window.1 - window.0 + 1);
        Some(close)
    }
}

/// The nine ceiling lights over Level 4's lift lobby, where a party arrives (the map's
/// `geom::l4_lobby_lights`), for the flicker on arrival.
#[must_use]
pub fn level4_entry_lights() -> Vec<Pos> {
    geom::l4_lobby_lights()
}

/// One step of the flicker: at step `n` the lights are dark on even steps, back on odd ones; the
/// tick the step falls on after it starts; the last step leaves them as they are.
#[must_use]
pub const fn flicker_step(n: u64) -> (u64, bool) {
    ((n + 1) * FLICKER_STEP_TICKS, n % 2 == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: u64) -> u64 {
        0
    }

    /// Level 37 hears its loop and water only: drips, a far splash, a pump; no cave
    /// sound and nothing alive, not even on arriving.
    #[test]
    fn level_37_hears_water_only() {
        let water = [Sting::Drip, Sting::Splash, Sting::Pump, Sting::WaterAmbient];
        let mut heard = std::collections::HashSet::new();
        for pick in 0..30 {
            for cue in monster_sting(Level::L37, 0.5, pick) {
                assert!(water.contains(&cue.sound), "{cue:?}");
                heard.insert(format!("{:?}", cue.sound));
            }
        }
        assert_eq!(heard.len(), 3, "each of the three is heard");
        assert!(water.contains(&arrival(Level::L37)));
        assert!(water.contains(&crate::ambience::LEVEL37.vanilla));
        assert_eq!(arrival(Level::L4), Sting::Cave);
    }

    /// With the sounds on, this is what each player hears: the original game's numbers.
    #[test]
    fn the_cues_are_the_javas() {
        let l4 = monster_sting(Level::L4, 0.5, 0);
        assert_eq!(l4.len(), 1);
        assert_eq!((l4[0].sound, l4[0].volume), (Sting::Cave, 0.16));
        let far = pressure_sting(false, 0.0);
        assert_eq!(far.len(), 2);
        assert_eq!((far[0].volume, far[0].pitch), (0.34, 0.75));
        assert!(
            (far[1].pitch - 0.83).abs() < 1e-6,
            "the twitch is 0.08 higher"
        );
        let close = pressure_sting(true, 1.0);
        assert_eq!(close.len(), 4);
        assert_eq!((close[0].volume, close[1].volume), (0.55, 0.42));
        assert_eq!(close[2].sound, Sting::HeartIdle);
        assert_eq!(close[3].sound, Sting::Shrieker);
        assert!((close[0].pitch - 0.78).abs() < 1e-6);
    }

    #[test]
    fn pressure_stings_keep_their_cadence_without_a_vision_effect() {
        let mut m = Moods::default();
        assert_eq!(m.pressure(1, 0, 25.0, false, &mut none), None);
        assert_eq!(
            m.pressure(1, FIRST_PRESSURE.0, 25.0, false, &mut none),
            Some(true)
        );
        assert_eq!(
            m.pressure(1, FIRST_PRESSURE.0 + 1, 25.0, false, &mut none),
            None
        );
        let next = FIRST_PRESSURE.0 + 160;
        assert_eq!(m.pressure(1, next, 100.0, true, &mut none), None);
        assert_eq!(m.pressure(1, next, 100.0, false, &mut none), Some(false));
    }

    /// The first timers come once: arriving again keeps them.
    #[test]
    fn the_first_timers_come_once() {
        let mut m = Moods::default();
        let first = *m.arrive(1, 0, &mut |_| 5);
        assert_eq!(first.next_sting, STING_DELAY.0 + 5);
        assert_eq!(first.next_pressure, FIRST_PRESSURE.0 + 5);
        assert_eq!(*m.arrive(1, 9_000, &mut |_| 7), first);
    }

    /// Nine lights, the lift lobby's, each a ceiling light of the built level.
    #[test]
    fn the_flicker_has_nine_lights() {
        let lights = level4_entry_lights();
        assert_eq!(lights.len(), 9);
        let template = crate::build::Template::build();
        for (x, y, z) in lights {
            assert_eq!(y, geom::L4_CEILING_Y);
            assert_eq!(
                template.block_at(x, y, z),
                crate::palette::PEARLESCENT_FROGLIGHT,
                "{x} {z}"
            );
            let (lx, lz) = (x - Level::L4.min_x(), z - Level::L4.min_z());
            let [x1, z1, x2, z2] = geom::L4_LIFT_LOBBY;
            assert!(lx >= x1 && lx <= x2 && lz >= z1 && lz <= z2, "{lx} {lz}");
        }
    }

    /// Six steps three ticks apart: back on at the odd ones, so it ends lit.
    #[test]
    fn the_flicker_ends_lit() {
        assert_eq!(flicker_step(0), (3, false));
        assert_eq!(flicker_step(1), (6, true));
        assert_eq!(flicker_step(FLICKER_STEPS - 1), (18, true));
    }
}

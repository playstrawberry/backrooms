//! The levels' sound loops: each stop's custom sound from the server pack, played again
//! when its length has passed. A client without the pack (not a Java client, or one that reported
//! a failed pack) hears one vanilla sound per length instead. This module is pure: which loop a stop
//! has and when it plays.
//!
//! Level 37 has two sounds. Its bed is still water ([`LEVEL37`]): a sound in two
//! channels, which a client plays at one loudness wherever the player walks and turns, low and
//! calm. Where water runs ([`LEVEL37_CURRENT`], at the places of `geom::l37_currents`) the
//! running-water loop plays at the place itself: a sound in one channel, which the client fades
//! with the distance by itself, frame by frame, so it grows as he comes near and dies as he walks
//! away with no packet and no step ([`Currents`]).
//!
//! Level 0's hum and Level 4's loop are beds too: two files with the same sound in both
//! channels, so they stay at one loudness wherever the player walks and turns. A bed starts as he
//! arrives, plays again exactly when its length has passed (each file carries its first half-second
//! again, fading out under the next play's fade-in, so a packet a little late leaves no gap), and
//! stops when he leaves the level. Near the Manila Room Level 0's hum is a place of its own: the
//! bed stops once at the edge of the room's quiet and the hum is heard from that edge
//! ([`LEVEL0_EDGE`], `manila::hum_from`).

use std::collections::{HashMap, HashSet};

use crate::atmosphere::Sting;
use crate::data::Id;
use crate::geom::{Level, Section};
use crate::spectate::Stop;

/// One looping sound of the pack, and what stands in for it without the pack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loop {
    /// The sound event in the pack's `sounds.json`: the one place these names are written.
    pub name: &'static str,
    /// Its length in ticks: it plays again when they have passed.
    pub ticks: u64,
    /// How far its file runs past that length, in ticks: its first ticks again, fading out under
    /// the next play's fade-in (`pack/gramophone/src/beds.rs`). 0: the file is the loop.
    pub tail: u64,
    /// Its volume. Over 1, a sound in one channel carries further (16 blocks for each 1) but is
    /// no louder at its place; a sound in two channels is as loud as this says, everywhere.
    pub volume: f32,
    /// The vanilla sound for a client without the pack, and its volume.
    pub vanilla: Sting,
    pub vanilla_volume: f32,
}

/// The fade at each end of a bed's file (`pack/gramophone/src/beds.rs`): half a second.
pub const BED_TAIL: u64 = 10;
/// The volume of Level 0's and Level 4's beds. The old loops were one channel played at the
/// player's feet, at full there (a client plays nothing above 1; their 3.5 and 3.3 were only how
/// far they carried). A client sends a one-channel sound in front of him to both ears at about 0.71
/// each, and a two-channel sound's channels each to its own ear at the volume played; so the beds
/// play at 0.71 to be as loud at his spot as the old loops were.
pub const BED_VOLUME: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Level 0's hum, the bed: 28.3 s in two channels.
pub const LEVEL0: Loop = Loop {
    name: "backrooms_demo:level0",
    ticks: 566,
    tail: BED_TAIL,
    volume: BED_VOLUME,
    vanilla: Sting::Cave,
    vanilla_volume: 0.55 * 3.16,
};
/// Level 0's hum at the edge of the Manila Room's quiet (`manila::hum_from`): the same loop in one
/// channel, at a place of the world. Full at its place (as loud as the bed), nothing 16 blocks
/// away (`manila::EDGE_REACH`); the vanilla stand-in is played there too.
pub const LEVEL0_EDGE: Loop = Loop {
    name: "backrooms_demo:level0_edge",
    ticks: 566,
    tail: BED_TAIL,
    volume: 1.0,
    vanilla: Sting::Cave,
    vanilla_volume: 1.0,
};
/// Level 37's bed: still water, 36 s in two channels (`pack/gramophone/src/water.rs`), at half
/// its own low loudness.
pub const LEVEL37: Loop = Loop {
    name: "backrooms_demo:level37_still",
    ticks: 720,
    tail: 0,
    volume: 0.5,
    vanilla: Sting::WaterAmbient,
    vanilla_volume: 0.3,
};
/// Level 37's running water: a loop of 45 s in one channel, played at a current's
/// place. Its volume is its reach: full at the place, nothing 28 blocks away.
pub const LEVEL37_CURRENT: Loop = Loop {
    name: "backrooms_demo:level37",
    ticks: 900,
    tail: 0,
    volume: 1.75,
    vanilla: Sting::WaterAmbient,
    vanilla_volume: 1.0,
};

/// How far a sound in one channel is heard, in blocks: a client fades it in a straight line from
/// its place to nothing at 16 blocks for each 1 of its volume (never under 16).
#[must_use]
pub fn reach(l: Loop) -> f64 {
    16.0 * f64::from(l.volume.max(1.0))
}

/// Beyond a current's reach by this many blocks, its sound is stopped for a player (it is silent
/// there already; the client's channel is given back).
pub const CURRENT_STOP_BEYOND: f64 = 8.0;

/// What to do with a current's sound for one player now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentStep {
    /// Play the loop at the current's place.
    Play,
    /// Stop it.
    Stop,
}

/// The currents each player hears, and when each plays again.
#[derive(Debug, Default)]
pub struct Currents {
    again: HashMap<(Id, usize), u64>,
}

impl Currents {
    /// The step for `id`, who stands `distance` blocks from current `n` at tick `tick`; `None`
    /// when nothing changes. The loop starts as he comes within its reach, where it is still
    /// silent, plays again when its length has passed, and is stopped once he is well out of
    /// reach. Everything between is the client's own fade.
    pub fn step(&mut self, id: Id, n: usize, distance: f64, tick: u64) -> Option<CurrentStep> {
        let reach = reach(LEVEL37_CURRENT);
        let key = (id, n);
        match self.again.get(&key).copied() {
            Some(_) if distance > reach + CURRENT_STOP_BEYOND => {
                self.again.remove(&key);
                Some(CurrentStep::Stop)
            }
            Some(again) if tick < again || distance > reach => None,
            None if distance > reach => None,
            _ => {
                self.again.insert(key, tick + LEVEL37_CURRENT.ticks);
                Some(CurrentStep::Play)
            }
        }
    }

    /// The players who hear a current.
    pub fn listeners(&self) -> impl Iterator<Item = Id> + '_ {
        let ids: std::collections::BTreeSet<Id> = self.again.keys().map(|k| k.0).collect();
        ids.into_iter()
    }

    /// He left Level 37 or the game: true when a current was playing for him.
    pub fn forget(&mut self, id: Id) -> bool {
        let before = self.again.len();
        self.again.retain(|k, _| k.0 != id);
        self.again.len() != before
    }
}
/// Level 4's loop, the bed: 27.5 s in two channels.
pub const LEVEL4: Loop = Loop {
    name: "backrooms_demo:level4",
    ticks: 550,
    tail: BED_TAIL,
    volume: BED_VOLUME,
    vanilla: Sting::DrownedAmbient,
    vanilla_volume: 0.5 * 3.16,
};

/// Whether this client hears the pack's sound: one that did not report a failed pack. Java and
/// Bedrock alike: a Bedrock client takes the server's pack as it joins and reports nothing, and the
/// server sends it a pack's sound by the name the pack gives it there.
#[must_use]
pub const fn hears_the_pack(refused_the_pack: bool) -> bool {
    !refused_the_pack
}

/// The loop of a stop. The Echo Maze keeps only its dripping water, Level 188's sound comes
/// later, and the office (no stop) has none.
#[must_use]
pub const fn loop_of(stop: Option<Stop>) -> Option<Loop> {
    match stop {
        Some(Stop::Level(Level::L0)) => Some(LEVEL0),
        Some(Stop::Level(Level::L37)) => Some(LEVEL37),
        Some(Stop::Level(Level::L4)) => Some(LEVEL4),
        Some(Stop::Level(Level::L188) | Stop::Section(Section::EchoMaze)) | None => None,
    }
}

/// What a resource pack answer says about the client: `Some(true)` it has the pack, `Some(false)` it
/// never will this session, `None` it is still on the way.
#[must_use]
pub fn pack_answer(status: &str) -> Option<bool> {
    match status.to_ascii_lowercase().as_str() {
        "downloadsuccess" => Some(true),
        "accepted" | "downloaded" => None,
        _ => Some(false),
    }
}

/// The packs each player's client reported it will not have. The server lists two packs, so a yes
/// about one says nothing of the other: a client hears the pack's sounds with none refused.
#[derive(Debug, Default)]
pub struct PackAnswers {
    refused: HashMap<Id, HashSet<String>>,
}

impl PackAnswers {
    /// The client's answer `status` about the pack `pack`.
    pub fn answer(&mut self, id: Id, pack: &str, status: &str) {
        match pack_answer(status) {
            Some(true) => {
                if let Some(packs) = self.refused.get_mut(&id) {
                    packs.remove(pack);
                    if packs.is_empty() {
                        self.refused.remove(&id);
                    }
                }
            }
            Some(false) => {
                self.refused.entry(id).or_default().insert(pack.to_owned());
            }
            None => {}
        }
    }

    /// Whether the client refused a pack it has not taken since.
    #[must_use]
    pub fn refused(&self, id: Id) -> bool {
        self.refused.contains_key(&id)
    }

    /// He left.
    pub fn forget(&mut self, id: Id) {
        self.refused.remove(&id);
    }
}

/// What a player should hear: a loop, at his own place (a bed, `at` `None`) or at a place of the
/// world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    pub sound: Loop,
    pub at: Option<(f64, f64, f64)>,
}

impl Want {
    /// A bed: played at him, heard the same everywhere.
    #[must_use]
    pub const fn bed(sound: Loop) -> Self {
        Self { sound, at: None }
    }

    /// A sound at a place of the world.
    #[must_use]
    pub const fn at(sound: Loop, at: (f64, f64, f64)) -> Self {
        Self {
            sound,
            at: Some(at),
        }
    }
}

/// What to do for one player now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Stop this sound: he left its level, or it moved.
    pub stop: Option<&'static str>,
    /// Play this.
    pub play: Option<Want>,
}

/// What each player hears, and the tick it plays again.
#[derive(Debug, Default)]
pub struct Playing {
    now: HashMap<Id, (Want, u64)>,
}

impl Playing {
    /// The step for `id`, who should hear `want` at tick `tick`; `None` when nothing changes.
    /// What he hears starts once and plays again exactly when its length has passed, never
    /// stopped for that (its file's tail and the next play's fade-in overlap); a new `want`
    /// stops the old sound and starts the new one, and `None` stops it.
    pub fn step(&mut self, id: Id, want: Option<Want>, tick: u64) -> Option<Step> {
        let old = self.now.get(&id).copied();
        let Some(want) = want else {
            self.now.remove(&id);
            return old.map(|(w, _)| Step {
                stop: Some(w.sound.name),
                play: None,
            });
        };
        match old {
            Some((w, next)) if w == want && tick < next => None,
            _ => {
                self.now.insert(id, (want, tick + want.sound.ticks));
                Some(Step {
                    stop: old.filter(|(w, _)| *w != want).map(|(w, _)| w.sound.name),
                    play: Some(want),
                })
            }
        }
    }

    /// Whether a loop must play again at `tick`: the game looks every tick for that, and once a
    /// second for everything else.
    #[must_use]
    pub fn due(&self, tick: u64) -> bool {
        self.now.values().any(|(_, next)| *next <= tick)
    }

    /// Where his sound plays, when it plays at a place of the world.
    #[must_use]
    pub fn place(&self, id: Id) -> Option<(f64, f64, f64)> {
        self.now.get(&id).and_then(|(w, _)| w.at)
    }

    /// He left: nothing to stop, his client is gone.
    pub fn forget(&mut self, id: Id) {
        self.now.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stop_has_its_loop() {
        let level = |l| Some(Stop::Level(l));
        let section = |s| Some(Stop::Section(s));
        assert_eq!(loop_of(level(Level::L0)), Some(LEVEL0));
        assert_eq!(loop_of(section(Section::EchoMaze)), None, "only the drip");
        assert_eq!(loop_of(level(Level::L37)), Some(LEVEL37));
        assert_eq!(loop_of(level(Level::L4)), Some(LEVEL4));
        assert_eq!(loop_of(level(Level::L188)), None, "no loop");
        assert_eq!(loop_of(None), None, "the office");
    }

    /// The loops' lengths in ticks are the files' lengths: 28.3 s, 36 s, 45 s and 27.5 s.
    #[test]
    fn the_lengths_are_the_files() {
        assert_eq!(LEVEL0.ticks, 566);
        assert_eq!(LEVEL0_EDGE.ticks, 566);
        assert_eq!(LEVEL37.ticks, 720);
        assert_eq!(LEVEL37_CURRENT.ticks, 900);
        assert_eq!(LEVEL4.ticks, 550);
    }

    /// The file's channels, rate and length in seconds (its last page's sample count), read from
    /// an Ogg Vorbis file's own headers.
    fn ogg(name: &str) -> (u8, u32, f64) {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("pack/sounds")
            .join(name);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let find = |needle: &[u8], last: bool| {
            let mut at = None;
            for (i, window) in bytes.windows(needle.len()).enumerate() {
                if window == needle {
                    at = Some(i);
                    if !last {
                        break;
                    }
                }
            }
            at.unwrap_or_else(|| panic!("{name}: no {needle:?}"))
        };
        let head = find(b"\x01vorbis", false) + 7;
        let channels = bytes[head + 4];
        let rate = u32::from_le_bytes(bytes[head + 5..head + 9].try_into().unwrap());
        let page = find(b"OggS", true);
        let samples = u64::from_le_bytes(bytes[page + 6..page + 14].try_into().unwrap());
        #[allow(clippy::cast_precision_loss)]
        let seconds = samples as f64 / f64::from(rate);
        (channels, rate, seconds)
    }

    /// Level 37's water is low and calm where it lies still, louder only where it runs,
    /// and it comes and goes smoothly.
    ///
    /// - The bed is a sound in two channels: a client plays such a sound at one loudness wherever
    ///   the player walks, so it neither swells nor fades. Its volume is far under the running water's.
    /// - The running water is a sound in one channel at its own place: the client fades it with
    ///   the distance by itself.
    /// - The other levels' loops are untouched.
    #[test]
    fn level_37_is_still_water_and_a_current_at_its_place() {
        let file = |l: Loop| {
            format!(
                "backrooms_{}.ogg",
                l.name.strip_prefix("backrooms_demo:").unwrap()
            )
        };
        let (channels, rate, seconds) = ogg(&file(LEVEL37));
        assert_eq!((channels, rate), (2, 22_050), "the bed");
        #[allow(clippy::cast_precision_loss)]
        let ticks = LEVEL37.ticks as f64;
        assert!((seconds * 20.0 - ticks).abs() < 0.01, "{seconds}");
        assert!(
            LEVEL37.volume <= 0.5 && LEVEL37.vanilla_volume <= 0.5,
            "low"
        );
        let (channels, _, seconds) = ogg(&file(LEVEL37_CURRENT));
        assert_eq!(channels, 1, "a place in the world");
        #[allow(clippy::cast_precision_loss)]
        let ticks = LEVEL37_CURRENT.ticks as f64;
        assert!((seconds * 20.0 - ticks).abs() < 0.01, "{seconds}");
        assert!((reach(LEVEL37_CURRENT) - 28.0).abs() < 1e-6);
        assert_eq!(loop_of(Some(Stop::Level(Level::L37))), Some(LEVEL37));
    }

    /// Level 0's hum and Level 4's loop are beds, the sound in two channels, each file
    /// its loop and half a second more (the start again, fading out under the next play). They are
    /// played at the volume that keeps the old loudness at the player's spot, under 1. Level 0's
    /// hum at the Manila Room's quiet is the same loop in one channel, full at its place and gone
    /// at the edge's reach.
    #[test]
    fn level_0_and_level_4_are_beds_in_two_channels() {
        let file = |l: Loop| {
            format!(
                "backrooms_{}.ogg",
                l.name.strip_prefix("backrooms_demo:").unwrap()
            )
        };
        for (l, channels) in [(LEVEL0, 2), (LEVEL4, 2), (LEVEL0_EDGE, 1)] {
            let (c, rate, seconds) = ogg(&file(l));
            assert_eq!((c, rate), (channels, 22_050), "{}", l.name);
            #[allow(clippy::cast_precision_loss)]
            let ticks = (l.ticks + l.tail) as f64;
            assert!(
                (seconds * 20.0 - ticks).abs() < 0.01,
                "{}: {seconds}",
                l.name
            );
            assert_eq!(l.tail, BED_TAIL, "{}", l.name);
        }
        assert_eq!(BED_TAIL, 10, "half a second, as `beds::FADE`");
        for l in [LEVEL0, LEVEL4] {
            assert!(
                (l.volume - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6,
                "{}",
                l.name
            );
        }
        assert!(
            (LEVEL0_EDGE.volume - 1.0).abs() < f32::EPSILON,
            "full at its place"
        );
        assert!((reach(LEVEL0_EDGE) - crate::manila::EDGE_REACH).abs() < 1e-9);
        assert_eq!(LEVEL37.tail, 0, "Level 37's files are their loops");
        assert_eq!(LEVEL37_CURRENT.tail, 0);
    }

    /// A current's loop starts at the edge of its reach, plays again when its 45 s have passed
    /// while he is within reach, stays as it is between (the client fades it), and is stopped
    /// once he is 8 blocks beyond.
    #[test]
    fn a_current_plays_within_its_reach_and_stops_beyond_it() {
        use CurrentStep::{Play, Stop};
        let mut c = Currents::default();
        assert_eq!(c.step(1, 0, 60.0, 0), None, "far away: nothing");
        assert_eq!(c.step(1, 0, 28.5, 20), None, "just out of reach");
        assert_eq!(c.step(1, 0, 27.0, 40), Some(Play));
        for (distance, tick) in [(20.0, 60), (2.0, 400), (27.9, 900), (30.0, 920)] {
            assert_eq!(c.step(1, 0, distance, tick), None, "{distance} at {tick}");
        }
        assert_eq!(c.step(1, 0, 10.0, 940), Some(Play), "its length has passed");
        assert_eq!(
            c.step(1, 0, 33.0, 1_000),
            None,
            "out of reach, not yet stopped"
        );
        assert_eq!(c.step(1, 0, 36.5, 1_020), Some(Stop));
        assert_eq!(c.step(1, 0, 36.5, 1_040), None);
        assert_eq!(c.step(1, 0, 30.0, 1_900), None, "no new start out of reach");
        assert_eq!(c.step(1, 0, 5.0, 1_920), Some(Play));
        // Each player and each current on its own.
        assert_eq!(c.step(2, 0, 5.0, 1_920), Some(Play));
        assert_eq!(c.step(1, 1, 5.0, 1_920), Some(Play));
        assert_eq!(c.listeners().collect::<Vec<_>>(), vec![1, 2]);
        assert!(c.forget(1));
        assert!(!c.forget(1));
        assert_eq!(c.listeners().collect::<Vec<_>>(), vec![2]);
        assert_eq!(c.step(1, 0, 5.0, 1_940), Some(Play), "he came back");
    }

    /// The vanilla stand-ins keep the original game's loop volumes: over 1, so a sound started
    /// where he stood still carries when he has walked on.
    #[test]
    fn the_stand_ins_are_the_javas() {
        for (l, sound, vanilla) in [
            (LEVEL0, Sting::Cave, 1.738),
            (LEVEL4, Sting::DrownedAmbient, 1.58),
        ] {
            assert_eq!(l.vanilla, sound, "{}", l.name);
            assert!((l.vanilla_volume - vanilla).abs() < 1e-3, "{}", l.name);
        }
    }

    /// Either edition hears the pack's sounds; only a client that reported a failed pack
    /// gets the vanilla stand-in. A Bedrock client reports none.
    #[test]
    fn every_client_but_one_with_a_failed_pack_hears_the_pack() {
        assert!(hears_the_pack(false));
        assert!(!hears_the_pack(true), "a failed pack");
        // Neither player of a loop or a sting asks for the edition.
        for code in [
            include_str!("game/atmosphere.rs"),
            include_str!("game/pack_sounds.rs"),
        ] {
            assert!(code.contains("ambience::hears_the_pack("));
            assert!(!code.contains("Edition::Java"));
        }
    }

    fn plays(want: Want) -> Option<Step> {
        Some(Step {
            stop: None,
            play: Some(want),
        })
    }

    /// A loop plays again exactly when its length has passed, without a stop (its tail and the
    /// next play's fade-in overlap); the game looks for that every tick.
    #[test]
    fn a_loop_plays_again_when_its_length_passed() {
        let mut p = Playing::default();
        let bed = Want::bed(LEVEL0);
        assert_eq!(p.step(1, Some(bed), 100), plays(bed));
        assert_eq!(p.step(1, Some(bed), 120), None);
        assert!(!p.due(665));
        assert_eq!(p.step(1, Some(bed), 665), None);
        assert!(p.due(666), "on its tick, not at the next second");
        assert_eq!(p.step(1, Some(bed), 666), plays(bed));
        assert!(!p.due(667));
        assert_eq!(p.place(1), None, "a bed is at him");
    }

    #[test]
    fn a_new_stop_changes_the_loop_and_the_office_stops_it() {
        let mut p = Playing::default();
        p.step(1, Some(Want::bed(LEVEL0)), 0);
        assert_eq!(
            p.step(1, Some(Want::bed(LEVEL37)), 40),
            Some(Step {
                stop: Some(LEVEL0.name),
                play: Some(Want::bed(LEVEL37)),
            })
        );
        assert_eq!(
            p.step(1, None, 80),
            Some(Step {
                stop: Some(LEVEL37.name),
                play: None,
            })
        );
        assert_eq!(p.step(1, None, 100), None, "nothing plays");
        p.step(2, Some(Want::bed(LEVEL4)), 0);
        p.forget(2);
        assert_eq!(
            p.step(2, None, 10),
            None,
            "he left; a new client has nothing to stop"
        );
        assert!(!p.due(1_000_000), "nobody hears anything");
    }

    /// What Level 0's hum does for a player who arrives far from the Manila Room and
    /// walks to it, as the game decides it once a second (`manila::hum_from`). The bed starts once
    /// as he arrives and is never stopped or started again on the way but at its length; at the
    /// quiet's edge it stops once and the hum plays at that edge, where it stays as he walks on
    /// into the room (his client fades it) and plays again at its length; two blocks out of the
    /// quiet the bed is back. Before this, the hum was stopped and started again at three steps.
    #[test]
    fn the_bed_starts_once_per_arrival_and_the_quiet_never_restarts_it() {
        use crate::manila::{HUM_FADE, MIDDLE, QUIET_LEAVE, edge_at, hum_from};
        let want = |p: &Playing, x: f64| match hum_from(x, MIDDLE.1, p.place(1).map(|a| (a.0, a.2)))
        {
            None => Want::bed(LEVEL0),
            Some(e) => Want::at(LEVEL0_EDGE, edge_at(e)),
        };
        let mut p = Playing::default();
        let mut steps = Vec::new();
        // One block a second from 200 blocks east of the room's middle to its middle, then out.
        let mut tick: u64 = 0;
        let walk: Vec<f64> = (0..=200)
            .rev()
            .map(f64::from)
            .chain((0..=40).map(f64::from))
            .collect();
        for x in walk {
            for t in tick..tick + 20 {
                let w = want(&p, MIDDLE.0 + x);
                if (t.is_multiple_of(20) || p.due(t))
                    && let Some(step) = p.step(1, Some(w), t)
                {
                    steps.push((t, x, step));
                }
            }
            tick += 20;
        }
        let bed = Want::bed(LEVEL0);
        let edge = Want::at(LEVEL0_EDGE, edge_at((MIDDLE.0 + HUM_FADE, MIDDLE.1)));
        let starts: Vec<_> = steps.iter().filter(|s| s.2.stop.is_some()).collect();
        assert_eq!(starts.len(), 2, "two changes in all: {starts:?}");
        assert_eq!(
            starts[0].2,
            Step {
                stop: Some(LEVEL0.name),
                play: Some(edge)
            }
        );
        assert!(
            (starts[0].1 - (HUM_FADE - 1.0)).abs() < 1e-9,
            "at the quiet's edge"
        );
        assert_eq!(
            starts[1].2,
            Step {
                stop: Some(LEVEL0_EDGE.name),
                play: Some(bed)
            }
        );
        assert!(starts[1].1 > QUIET_LEAVE, "out of the quiet");
        assert_eq!(
            steps[0],
            (0, 200.0, plays(bed).unwrap()),
            "the bed starts as he arrives"
        );
        // Every other step plays the same sound again exactly at its length.
        for pair in steps.windows(2) {
            let ((t0, _, s0), (t1, _, s1)) = (pair[0], pair[1]);
            if s1.stop.is_none() {
                assert_eq!(s1.play, s0.play, "the same sound again at {t1}");
                assert_eq!(t1 - t0, LEVEL0.ticks, "at its length, at {t1}");
            }
        }
        let flow = include_str!("game/flow.rs");
        assert!(flow.contains("crate::manila::hum_from(o.pos.0, o.pos.2"));
        assert!(flow.contains("g.playing.due(tick)"));
    }

    /// Two packs: a yes about one does not undo a no about the other.
    #[test]
    fn a_refused_pack_stays_refused_whatever_the_other_answers() {
        let mut a = PackAnswers::default();
        assert!(!a.refused(1));
        a.answer(1, "lobby", "Accepted");
        a.answer(1, "lobby", "DownloadSuccess");
        assert!(!a.refused(1));
        a.answer(1, "game", "Declined");
        assert!(a.refused(1));
        a.answer(1, "lobby", "DownloadSuccess");
        assert!(a.refused(1), "the other pack's yes changes nothing");
        a.answer(1, "game", "Accepted");
        assert!(a.refused(1), "on the way, not there yet");
        a.answer(1, "game", "DownloadSuccess");
        assert!(!a.refused(1), "he took it after all");
        a.answer(2, "game", "DownloadFail");
        a.forget(2);
        assert!(!a.refused(2));
    }

    #[test]
    fn a_pack_answer_says_whether_the_client_has_the_pack() {
        assert_eq!(pack_answer("DownloadSuccess"), Some(true));
        assert_eq!(pack_answer("Accepted"), None);
        assert_eq!(pack_answer("Downloaded"), None);
        assert_eq!(pack_answer("Declined"), Some(false));
        assert_eq!(pack_answer("DownloadFail"), Some(false));
        assert_eq!(pack_answer("ReloadFailed"), Some(false));
        assert_eq!(pack_answer("Discarded"), Some(false));
    }
}

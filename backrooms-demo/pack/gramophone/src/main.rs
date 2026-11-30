//! Level 188's gramophone (`design/level-188.md`, "Light, sound, air"): one slow tune of
//! our own played by a soft piano on an old gramophone, the tune winding down when the record loses
//! its power, and the rattle of metal blinds. And Level 37's still water (`water.rs`).
//! Everything is computed here from fixed seeds, so the same program writes the same bytes. Level 0's and Level 4's
//! beds (`beds.rs`) are made from recordings, or computed with the running water (`computed.rs`).
//!
//!   cargo run --release -- make <folder>        writes the four .ogg files into <folder>
//!   cargo run --release -- computed <folder>    writes the beds and the running water, computed
//!   cargo run --release -- beds <sources> <folder>  writes the three beds' files from the recordings
//!                                                  in <sources> into <folder>
//!   cargo run --release -- measure <file.ogg>…  prints length, peak and loudness of each file
//!   cargo run --release -- chords <tune.ogg>     the three loudest pitch classes of each bar
//!   cargo run --release -- slope <file.ogg>      loudness and brightness every quarter second
//!
//! The tune is composed here (the score is below); no melody, recording or sample of anyone is used.

use std::f64::consts::PI;
use std::io::Cursor;
use std::num::{NonZeroU8, NonZeroU32};
use std::path::Path;

use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisDecoder, VorbisEncoderBuilder};

mod beds;
mod computed;
mod water;

/// Samples a second: the level loops' rate. The horn passes nothing above about 4 kHz, so a higher
/// rate would only make the files larger.
const SR: f64 = 22_050.0;
/// One beat of the waltz, in seconds (66.7 a minute: slow).
const BEAT: f64 = 0.9;
/// Bars of three beats.
const BARS: usize = 24;
/// The Ogg stream serial of each file (fixed, so the bytes are the same every time).
const SERIAL: i32 = 0x0188_0057;
/// Vorbis quality, in libvorbis's -0.2..1 range: the short sounds, and the long tune (a little
/// lower, which its own hiss and crackle hide; it keeps the pack's two halves near even).
const QUALITY: f32 = 0.5;
const TUNE_QUALITY: f32 = 0.35;
/// The still water's quality and its stream serial: a bed of soft noise in two channels, with
/// nothing above 2.4 kHz, so the lowest quality loses nothing a player would hear.
const WATER_QUALITY: f32 = -0.1;
const WATER_SERIAL: i32 = 0x0037_0101;
/// Level 0's and Level 4's beds: the quality of the recordings and a little over,
/// so that the second encoding loses as little as it can.
const BED_QUALITY: f32 = 0.3;
const BED_SERIAL: i32 = 0x0000_0116;
/// Level 37's computed running water.
const STREAM_QUALITY: f32 = 0.2;
const STREAM_SERIAL: i32 = 0x0037_0201;
/// Where the wind-down starts in the tune: the first beat of bar 21 (the F before the wrong G).
const STOP_FROM_BAR: usize = 20;

fn tune_len() -> usize {
    (BEAT * 3.0 * BARS as f64 * SR).round() as usize
}

// ---------------------------------------------------------------- a small random source

/// SplitMix64: enough for crackle and small irregularities, and the same on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// In [0, 1).
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
    fn sign(&mut self) -> f64 {
        if self.next() & 1 == 0 { 1.0 } else { -1.0 }
    }
}

// ---------------------------------------------------------------- the score

/// The left hand of each bar: the bass on the first beat, a soft chord on the second and third.
/// Notes are MIDI numbers (60 is middle C). Bar 15 changes its chord on the third beat.
const CHORDS: [(i32, [i32; 3]); BARS] = [
    (45, [52, 57, 60]), // 1  A minor
    (43, [52, 57, 60]), // 2  A minor over G
    (41, [57, 60, 64]), // 3  F major seventh
    (40, [56, 59, 62]), // 4  E seventh
    (45, [52, 57, 60]), // 5  A minor
    (38, [53, 57, 59]), // 6  D minor sixth
    (47, [50, 53, 56]), // 7  B diminished seventh
    (40, [56, 59, 64]), // 8  E major
    (45, [52, 57, 60]), // 9  A minor
    (43, [52, 57, 60]), // 10 A minor over G
    (41, [57, 60, 64]), // 11 F major seventh
    (40, [55, 60, 64]), // 12 C major over E
    (38, [53, 57, 62]), // 13 D minor
    (48, [52, 57, 60]), // 14 A minor over C
    (40, [57, 59, 62]), // 15 E suspended, then E seventh
    (45, [52, 57, 60]), // 16 A minor
    (41, [53, 57, 60]), // 17 F major
    (40, [55, 60, 64]), // 18 C major over E
    (38, [53, 57, 62]), // 19 D minor
    (45, [52, 57, 60]), // 20 A minor
    (41, [53, 57, 60]), // 21 F major
    (43, [53, 56, 59]), // 22 G seventh with a flat ninth: the wrong chord
    (40, [57, 59, 64]), // 23 E suspended
    (40, [56, 59, 62]), // 24 E seventh, back to the first bar
];

/// The right hand: per bar, (note, beats), one after the other.
const MELODY: [&[(i32, f64)]; BARS] = [
    &[(76, 2.0), (72, 1.0)],
    &[(71, 2.0), (69, 1.0)],
    &[(69, 2.0), (76, 1.0)],
    &[(74, 2.0), (71, 1.0)],
    &[(72, 1.5), (71, 0.5), (69, 1.0)],
    &[(74, 2.0), (77, 1.0)],
    &[(77, 1.0), (74, 1.0), (71, 1.0)],
    &[(68, 3.0)],
    &[(76, 2.0), (72, 1.0)],
    &[(71, 2.0), (69, 1.0)],
    &[(69, 2.0), (76, 1.0)],
    &[(76, 1.0), (74, 1.0), (72, 1.0)],
    &[(77, 2.0), (76, 1.0)],
    &[(76, 2.0), (72, 1.0)],
    &[(71, 1.0), (69, 1.0), (68, 1.0)],
    &[(69, 3.0)],
    &[(72, 2.0), (69, 1.0)],
    &[(67, 2.0), (72, 1.0)],
    &[(77, 2.0), (74, 1.0)],
    &[(76, 3.0)],
    &[(81, 2.0), (77, 1.0)],
    &[(74, 2.0), (68, 1.0)],
    &[(69, 1.0), (71, 1.0), (74, 1.0)],
    &[(71, 2.0), (68, 1.0)],
];

/// A few notes are a little out of tune, as on an old instrument nobody looks after (cents).
fn out_of_tune(bar: usize, note: i32) -> f64 {
    match (bar, note) {
        (7, 68) => -9.0,
        (20, 81) => 7.0,
        (21, 68) => -16.0,
        (23, 68) => -6.0,
        _ => 0.0,
    }
}

struct Note {
    start: f64,
    midi: i32,
    cents: f64,
    /// How long the key is held, in seconds.
    hold: f64,
    /// How long the damper takes after the key rises.
    release: f64,
    vel: f64,
}

fn score(rng: &mut Rng) -> Vec<Note> {
    let mut notes = Vec::new();
    for bar in 0..BARS {
        let t0 = bar as f64 * 3.0 * BEAT;
        let (bass, chord) = CHORDS[bar];
        notes.push(Note {
            start: t0,
            midi: bass,
            cents: 0.0,
            hold: 2.7 * BEAT,
            release: 0.35,
            vel: 0.62 + rng.range(-0.03, 0.03),
        });
        for beat in 1..3 {
            let chord = if bar == 14 && beat == 2 {
                [56, 59, 62]
            } else {
                chord
            };
            for (i, &m) in chord.iter().enumerate() {
                notes.push(Note {
                    // a chord is never struck quite together
                    start: t0 + beat as f64 * BEAT + 0.006 * i as f64 + rng.range(0.0, 0.006),
                    midi: m,
                    cents: 0.0,
                    hold: 0.62 * BEAT,
                    release: 0.25,
                    vel: if beat == 1 { 0.34 } else { 0.30 } + rng.range(-0.03, 0.03),
                });
            }
        }
        let mut at = 0.0;
        for &(m, beats) in MELODY[bar] {
            let accent = if at == 0.0 { 0.80 } else { 0.70 };
            // the phrase's last note comes softly
            let soft = if bar % 8 == 7 { 0.88 } else { 1.0 };
            notes.push(Note {
                start: t0 + at * BEAT + 0.014 + rng.range(-0.008, 0.008),
                midi: m,
                cents: out_of_tune(bar, m),
                hold: beats * BEAT + 0.12,
                release: 0.4,
                vel: (accent + rng.range(-0.04, 0.04)) * soft,
            });
            at += beats;
        }
    }
    notes
}

// ---------------------------------------------------------------- the piano

/// Adds one note of a soft, felted piano to `buf`, wrapping around its end (the tune is a loop).
fn strike(buf: &mut [f64], note: &Note, rng: &mut Rng) {
    let n = buf.len();
    let f0 = 440.0 * 2f64.powf((note.midi as f64 - 69.0 + note.cents / 100.0) / 12.0);
    // stiff strings: the partials sit a little sharp
    let b = 0.00032;
    // lower notes ring longer
    let t60 = (6.5 * (261.6 / f0).sqrt()).clamp(2.2, 9.0);
    let end = note.hold + note.release;
    let len = (end * SR) as usize;
    let first = (note.start * SR).round() as usize;
    let attack = 0.006 * SR;
    let hold = note.hold * SR;
    let release = note.release * SR;
    // a softer touch is a darker one
    let tilt = 1.15 + 0.7 * (1.0 - note.vel);
    for k in 1..=14 {
        let fk = k as f64 * f0 * (1.0 + b * (k * k) as f64).sqrt();
        if fk > 7000.0 {
            break;
        }
        let amp = note.vel * (k as f64).powf(-tilt) * if k == 1 { 1.0 } else { 0.9 };
        let tau = t60 / 6.91 / (1.0 + 0.45 * (k - 1) as f64);
        let decay = (-1.0 / (tau * SR)).exp();
        // two strings, a hair apart, for the slow beating of a real piano
        let strings: &[f64] = if f0 > 140.0 { &[-0.7, 0.7] } else { &[0.0] };
        for &cents in strings {
            let f = fk * 2f64.powf(cents / 1200.0);
            let w = 2.0 * PI * f / SR;
            let (cr, ci) = (w.cos(), w.sin());
            let phase = rng.range(0.0, 2.0 * PI);
            let (mut re, mut im) = (phase.cos(), phase.sin());
            let mut a = amp / strings.len() as f64;
            for i in 0..len {
                let x = i as f64;
                let mut env = a;
                if x < attack {
                    env *= 0.5 - 0.5 * (PI * x / attack).cos();
                }
                if x > hold {
                    let r = ((x - hold) / release).min(1.0);
                    env *= 0.5 + 0.5 * (PI * r).cos();
                }
                buf[(first + i) % n] += env * im;
                let nre = re * cr - im * ci;
                im = re * ci + im * cr;
                re = nre;
                a *= decay;
                if i % 4096 == 4095 {
                    let m = (re * re + im * im).sqrt();
                    re /= m;
                    im /= m;
                }
                if a < 1e-6 {
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------- signal helpers

/// Catmull-Rom read of `x` at fractional index `p`, around the loop.
fn read_loop(x: &[f64], p: f64) -> f64 {
    let n = x.len() as isize;
    let i = p.floor() as isize;
    let t = p - p.floor();
    let at = |j: isize| x[(((i + j) % n + n) % n) as usize];
    let (p0, p1, p2, p3) = (at(-1), at(0), at(1), at(2));
    p1 + 0.5
        * t
        * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn new(b: [f64; 3], a: [f64; 3]) -> Self {
        Biquad {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }
    fn lowpass(f: f64, q: f64) -> Self {
        let w = 2.0 * PI * f / SR;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Self::new(
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            [1.0 + al, -2.0 * c, 1.0 - al],
        )
    }
    fn highpass(f: f64, q: f64) -> Self {
        let w = 2.0 * PI * f / SR;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Self::new(
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            [1.0 + al, -2.0 * c, 1.0 - al],
        )
    }
    fn peak(f: f64, q: f64, db: f64) -> Self {
        let w = 2.0 * PI * f / SR;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        let g = 10f64.powf(db / 40.0);
        Self::new(
            [1.0 + al * g, -2.0 * c, 1.0 - al * g],
            [1.0 + al / g, -2.0 * c, 1.0 - al / g],
        )
    }
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// The horn and the soundbox: nothing under about 300 Hz or over about 4 kHz, a hump in the
/// middle where the horn sings, a smaller one higher up.
fn horn() -> Vec<Biquad> {
    vec![
        Biquad::highpass(290.0, 0.54),
        Biquad::highpass(290.0, 1.31),
        Biquad::lowpass(3900.0, 0.54),
        Biquad::lowpass(3900.0, 1.31),
        Biquad::peak(1150.0, 0.9, 4.5),
        Biquad::peak(2600.0, 2.2, 2.0),
    ]
}

/// The same horn heard while the record dies: its low edge gentler, so the last low groan of the
/// slowing tune is heard, as it is beside a real gramophone.
fn horn_dying() -> Vec<Biquad> {
    vec![
        Biquad::highpass(150.0, 0.7),
        Biquad::lowpass(3900.0, 0.54),
        Biquad::lowpass(3900.0, 1.31),
        Biquad::peak(1150.0, 0.9, 4.5),
        Biquad::peak(2600.0, 2.2, 2.0),
    ]
}

/// A small, hard room: four damped combs and two allpasses.
struct Room {
    combs: Vec<(Vec<f64>, usize, f64)>,
    damp: Vec<f64>,
    alls: Vec<(Vec<f64>, usize)>,
    wet: f64,
}

impl Room {
    fn new(wet: f64, size: f64) -> Self {
        // delays in samples at 48 kHz, scaled to the rate
        let scale = SR / 48_000.0;
        let combs = [1687usize, 1601, 2053, 2251]
            .iter()
            .map(|&d| (vec![0.0; (d as f64 * size * scale) as usize], 0, 0.0))
            .collect();
        let alls = [605usize, 480]
            .iter()
            .map(|&d| (vec![0.0; (d as f64 * scale) as usize], 0))
            .collect();
        Room {
            combs,
            damp: vec![0.0; 4],
            alls,
            wet,
        }
    }
    fn run(&mut self, x: f64) -> f64 {
        let mut s = 0.0;
        for (i, (line, pos, _)) in self.combs.iter_mut().enumerate() {
            let out = line[*pos];
            self.damp[i] = out * 0.65 + self.damp[i] * 0.35;
            line[*pos] = x + self.damp[i] * 0.70;
            *pos = (*pos + 1) % line.len();
            s += out;
        }
        let mut y = s * 0.25;
        for (line, pos) in self.alls.iter_mut() {
            let d = line[*pos];
            let v = y + d * 0.5;
            line[*pos] = v;
            *pos = (*pos + 1) % line.len();
            y = d - v * 0.5;
        }
        x * (1.0 - self.wet) + y * self.wet
    }
}

/// Runs `x` through the horn and the room as a loop: the filters go round twice, so the end of the
/// tune has already sounded into its beginning.
fn play_loop(x: &[f64]) -> Vec<f64> {
    let mut h = horn();
    let mut room = Room::new(0.16, 1.0);
    let mut out = vec![0.0; x.len()];
    for pass in 0..2 {
        for (i, &v) in x.iter().enumerate() {
            let mut y = v;
            for f in h.iter_mut() {
                y = f.run(y);
            }
            y = room.run(y);
            if pass == 1 {
                out[i] = y;
            }
        }
    }
    out
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0f64, |m, v| m.max(v.abs()))
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

// ---------------------------------------------------------------- the record

/// One click of the needle in dust: a tiny decaying spike, signed at random.
fn click(buf: &mut [f64], at: usize, amp: f64, tau_ms: f64, sign: f64, wrap: bool) {
    let n = buf.len();
    let tau = tau_ms / 1000.0 * SR;
    let len = (tau * 8.0) as usize + 2;
    for i in 0..len {
        let j = at + i;
        let j = if wrap {
            j % n
        } else if j < n {
            j
        } else {
            break;
        };
        // a spike and its small rebound
        let v = (-(i as f64) / tau).exp() * if i == 1 { -0.45 } else { 1.0 };
        buf[j] += sign * amp * v;
    }
}

/// The record's own noise for `n` samples: hiss that swells with each turn of a 78, and small
/// clicks. `turns` is how many turns the record makes in that time.
///
/// The tune was good, but a sound came now and then like a computer's.
/// The record had a pop every three seconds (22 in the loop, three to ten times a click's size).
/// A pop is one hard spike, and the horn's hump and the small hard room round the gramophone
/// rang after each one: a short blip at one pitch, which is how a machine sounds, not a record.
/// So there is no pop any more, and no click is larger than a grain of dust. The pops' numbers
/// are still drawn, so that everything drawn after them (the wind-down, the blinds) is what it
/// was.
fn surface(n: usize, turns: f64, rng: &mut Rng, wrap: bool) -> Vec<f64> {
    let mut hiss = vec![0.0; n];
    let mut hp = Biquad::highpass(1400.0, 0.7);
    let mut lp = Biquad::lowpass(7000.0, 0.7);
    for (i, h) in hiss.iter_mut().enumerate() {
        let white = rng.range(-1.0, 1.0);
        let turn = 1.0 + 0.3 * (2.0 * PI * turns * i as f64 / n as f64).sin();
        *h = lp.run(hp.run(white)) * 0.010 * turn;
    }
    let secs = n as f64 / SR;
    for _ in 0..(secs * 11.0) as usize {
        let at = (rng.f() * n as f64) as usize;
        let amp = 0.006 + 0.012 * rng.f().powi(3);
        let s = rng.sign();
        click(&mut hiss, at, amp, rng.range(0.08, 0.2), s, wrap);
    }
    for _ in 0..(secs * 0.35).max(1.0) as usize {
        let _pop = (rng.f(), rng.range(0.07, 0.13), rng.sign(), rng.range(0.3, 0.6));
    }
    hiss
}

/// The groove as the needle meets it, before the horn: the piano with the record's slow wobble,
/// a little worn, and the record's noise. A loop of exactly the tune's length.
fn groove(rng: &mut Rng) -> Vec<f64> {
    let n = tune_len();
    let mut dry = vec![0.0; n];
    for note in score(rng) {
        strike(&mut dry, &note, rng);
    }
    let p = peak(&dry);
    for v in dry.iter_mut() {
        *v *= 0.7 / p;
    }
    // Wow and flutter, all whole cycles over the loop so that it joins: a slow drift that leaves
    // the tune a little flat and sharp in turns, the record's off-centre wobble, and a fast flutter.
    let len = n as f64 / SR;
    let wobble = [
        (3.0, 0.0045, 0.4),
        (49.0, 0.0022, 1.3),
        (389.0, 0.0004, 2.1),
    ];
    let mut warped = vec![0.0; n];
    for (i, w) in warped.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let mut d = 0.0;
        for &(cycles, depth, ph) in &wobble {
            let f = cycles / len;
            // `depth` is the pitch's swing; the time shift is its integral
            d += depth / (2.0 * PI * f) * (2.0 * PI * f * t + ph).sin();
        }
        *w = read_loop(&dry, i as f64 - d * SR);
    }
    // a worn groove clips the loudest notes softly
    for v in warped.iter_mut() {
        *v = (1.5 * *v).tanh() / 1.5;
    }
    let noise = surface(n, (len * 78.0 / 60.0).round(), rng, true);
    warped.iter().zip(&noise).map(|(a, b)| a + b).collect()
}

/// The wind-down: the tune from `STOP_FROM_BAR`, the turntable losing its power (speed and pitch
/// fall together, and with the speed the loudness), then the needle's last crackle.
fn wind_down(groove: &[f64], gain: f64, rng: &mut Rng) -> Vec<f64> {
    let n = groove.len();
    let len = (5.0 * SR) as usize;
    let pre = (0.6 * SR) as usize;
    let from = STOP_FROM_BAR as f64 * 3.0 * BEAT * SR;
    let mut out = vec![0.0; pre + len];
    let mut p = from - pre as f64;
    for (i, o) in out.iter_mut().enumerate() {
        let t = (i as f64 - pre as f64) / SR;
        let s = if t < 0.3 {
            1.0
        } else if t < 4.3 {
            (1.0 - (t - 0.3) / 4.0).powf(1.25)
        } else {
            0.0
        };
        *o = read_loop(groove, p.rem_euclid(n as f64)) * s.powf(0.35);
        p += s;
    }
    // the needle's last grains as the platter stops
    let tail = surface(len, 1.0, rng, false);
    for i in 0..len {
        let t = i as f64 / SR;
        let fade = if t < 2.8 {
            0.0
        } else {
            let u = ((t - 2.8) / 2.2).min(1.0);
            (PI * u).sin().powi(2) * (1.0 - u).powf(0.5)
        };
        out[pre + i] += tail[i] * fade * 3.0;
    }
    let mut h = horn_dying();
    let mut room = Room::new(0.16, 1.0);
    let mut sound: Vec<f64> = out
        .iter()
        .map(|&v| {
            let mut y = v;
            for f in h.iter_mut() {
                y = f.run(y);
            }
            room.run(y) * gain
        })
        .skip(pre)
        .collect();
    let edge = (0.012 * SR) as usize;
    let last = (0.35 * SR) as usize;
    let total = sound.len();
    for (i, v) in sound.iter_mut().enumerate() {
        if i < edge {
            *v *= i as f64 / edge as f64;
        }
        if i + last > total {
            let u = (total - i) as f64 / last as f64;
            *v *= 0.5 - 0.5 * (PI * u).cos();
        }
    }
    sound
}

/// Metal blinds let down: the slats fall onto each other from the top, the bottom rail lands with a
/// clack, and a few slats knock on for a moment.
fn blinds(rng: &mut Rng) -> Vec<f64> {
    let len = (2.2 * SR) as usize;
    let mut out = vec![0.0; len];
    let hit = |out: &mut Vec<f64>, t: f64, amp: f64, base: f64, rng: &mut Rng| {
        let first = (t * SR) as usize;
        // a thin aluminium slat: the modes of a free bar
        for (k, &ratio) in [1.0, 2.76, 5.40, 8.93].iter().enumerate() {
            let f = base * ratio * rng.range(0.985, 1.015);
            if f > 0.45 * SR {
                continue;
            }
            let tau = rng.range(0.018, 0.045) / (1.0 + 0.6 * k as f64);
            let a = amp * [1.0, 0.55, 0.32, 0.18][k];
            let w = 2.0 * PI * f / SR;
            let ph = rng.range(0.0, 2.0 * PI);
            let n = (tau * 7.0 * SR) as usize;
            for i in 0..n {
                let j = first + i;
                if j >= out.len() {
                    break;
                }
                let x = i as f64;
                let on = (x / (0.0004 * SR)).min(1.0);
                out[j] += a * on * (-x / (tau * SR)).exp() * (w * x + ph).sin();
            }
        }
        // the knock itself
        for i in 0..(0.0012 * SR) as usize {
            let j = first + i;
            if j < out.len() {
                out[j] += amp * 0.35 * rng.range(-1.0, 1.0) * (1.0 - i as f64 / (0.0012 * SR));
            }
        }
    };
    let slats = 34;
    for s in 0..slats {
        let u = s as f64 / slats as f64;
        let t = 0.04 + 0.95 * u.powf(1.25) + rng.range(-0.012, 0.012);
        let amp = rng.range(0.25, 0.45) * (0.7 + 0.3 * u);
        let base = rng.range(1100.0, 1900.0);
        hit(&mut out, t, amp, base, rng);
        // a bounce or two
        let bounces = (rng.f() * 3.0) as usize;
        let mut tb = t;
        for b in 0..bounces {
            tb += rng.range(0.025, 0.06);
            hit(
                &mut out,
                tb,
                amp * 0.35 / (b + 1) as f64,
                base * rng.range(0.97, 1.03),
                rng,
            );
        }
    }
    // the bottom rail lands
    let land = 1.06;
    hit(&mut out, land, 1.0, 820.0, rng);
    hit(&mut out, land + 0.003, 0.6, 1450.0, rng);
    // the slats settle
    let mut t = land + 0.05;
    while t < 2.0 {
        let left = 1.0 - (t - land) / (2.0 - land);
        hit(
            &mut out,
            t,
            rng.range(0.05, 0.18) * left * left,
            rng.range(1100.0, 1900.0),
            rng,
        );
        t += rng.range(0.03, 0.12) / (0.4 + left);
    }
    let mut hp = Biquad::highpass(160.0, 0.7);
    let mut room = Room::new(0.12, 0.7);
    let mut y: Vec<f64> = out.iter().map(|&v| room.run(hp.run(v))).collect();
    let g = 10f64.powf(-4.0 / 20.0) / peak(&y);
    let last = (0.2 * SR) as usize;
    let total = y.len();
    for (i, v) in y.iter_mut().enumerate() {
        *v *= g;
        if i + last > total {
            *v *= (total - i) as f64 / last as f64;
        }
    }
    y
}

// ---------------------------------------------------------------- files

fn encode(samples: &[f64], quality: f32) -> Vec<u8> {
    encode_mono(samples, quality, SERIAL)
}

/// A sound in one channel, with its own stream serial.
fn encode_mono(samples: &[f64], quality: f32, serial: i32) -> Vec<u8> {
    let rate = NonZeroU32::new(SR as u32).expect("rate");
    let mut builder =
        VorbisEncoderBuilder::new_with_serial(rate, NonZeroU8::MIN, Vec::new(), serial);
    builder.bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        target_quality: quality,
    });
    let mut encoder = builder.build().expect("encoder");
    let block: Vec<f32> = samples.iter().map(|&v| v as f32).collect();
    for chunk in block.chunks(4096) {
        encoder.encode_audio_block([chunk]).expect("encode");
    }
    encoder.finish().expect("finish")
}

/// A sound in two channels, left and right.
fn encode_stereo(samples: &[Vec<f64>; 2], quality: f32, serial: i32) -> Vec<u8> {
    let rate = NonZeroU32::new(SR as u32).expect("rate");
    let two = NonZeroU8::new(2).expect("two channels");
    let mut builder = VorbisEncoderBuilder::new_with_serial(rate, two, Vec::new(), serial);
    builder.bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        target_quality: quality,
    });
    let mut encoder = builder.build().expect("encoder");
    let [left, right] = samples.each_ref().map(|c| c.iter().map(|&v| v as f32).collect::<Vec<f32>>());
    for (l, r) in left.chunks(4096).zip(right.chunks(4096)) {
        encoder.encode_audio_block([l, r]).expect("encode");
    }
    encoder.finish().expect("finish")
}

fn decode(bytes: Vec<u8>) -> (u32, Vec<f32>) {
    let mut decoder = VorbisDecoder::new(Cursor::new(bytes)).expect("decoder");
    let rate = decoder.sampling_frequency().get();
    let channels = decoder.channels().get() as usize;
    let mut mono = Vec::new();
    while let Some(block) = decoder.decode_audio_block().expect("decode") {
        let s = block.samples();
        for i in 0..s[0].len() {
            mono.push((0..channels).map(|c| s[c][i]).sum::<f32>() / channels as f32);
        }
    }
    (rate, mono)
}

fn measure(path: &Path) {
    let bytes = std::fs::read(path).expect("read");
    let size = bytes.len();
    let channels = VorbisDecoder::new(Cursor::new(bytes.as_slice()))
        .expect("decoder")
        .channels()
        .get();
    let (rate, x) = decode(bytes);
    let x: Vec<f64> = x.iter().map(|&v| v as f64).collect();
    let secs = x.len() as f64 / rate as f64;
    let db = |v: f64| 20.0 * v.max(1e-9).log10();
    println!(
        "{}: {} bytes, {} channel(s), {} Hz, {:.3} s ({:.1} ticks), peak {:.1} dBFS, rms {:.1} dBFS",
        path.display(),
        size,
        channels,
        rate,
        secs,
        secs * 20.0,
        db(peak(&x)),
        db(rms(&x))
    );
}

/// How far a bed's body is from the recording it was made from: the loudness of the loop and
/// of the difference after the fade-in (the second encoding's loss), in dBFS.
fn compare(loop_file: &Path, bed_file: &Path) {
    let (_, x) = decode(std::fs::read(loop_file).expect("read"));
    let (_, y) = decode(std::fs::read(bed_file).expect("read"));
    let body = beds::FADE..x.len();
    let db = |e: f64, n: usize| 10.0 * (e / n as f64).max(1e-18).log10();
    let signal: f64 = x[body.clone()].iter().map(|&v| f64::from(v).powi(2)).sum();
    let error: f64 = body.clone().map(|i| f64::from(x[i] - y[i]).powi(2)).sum();
    println!(
        "{}: the loop {:.1} dBFS, the difference {:.1} dBFS ({:.1} dB under it)",
        bed_file.display(),
        db(signal, body.len()),
        db(error, body.len()),
        db(signal, 1) - db(error, 1)
    );
}

const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// Goertzel power of frequency `f` over `x`.
fn power(x: &[f64], f: f64, rate: f64) -> f64 {
    let w = 2.0 * PI * f / rate;
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &v in x {
        let s0 = v + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    s1 * s1 + s2 * s2 - c * s1 * s2
}

/// What a listener would check by ear: which notes sound in each bar of the tune.
fn chords(path: &Path) {
    let (rate, x) = decode(std::fs::read(path).expect("read"));
    let x: Vec<f64> = x.iter().map(|&v| v as f64).collect();
    let bar = (3.0 * BEAT * rate as f64) as usize;
    for b in 0..BARS {
        let part = &x[b * bar..((b + 1) * bar).min(x.len())];
        let mut chroma = [0.0; 12];
        for midi in 43..=88 {
            let f = 440.0 * 2f64.powf((midi as f64 - 69.0) / 12.0);
            chroma[(midi % 12) as usize] += power(part, f, rate as f64).sqrt();
        }
        let mut order: Vec<usize> = (0..12).collect();
        order.sort_by(|a, b| chroma[*b].total_cmp(&chroma[*a]));
        let top: Vec<&str> = order[..4].iter().map(|&i| NAMES[i]).collect();
        println!("bar {:2}: {}", b + 1, top.join(" "));
    }
}

/// Loudness and zero crossings (a rough brightness, which falls with the pitch) every 0.25 s.
fn slope(path: &Path) {
    let (rate, x) = decode(std::fs::read(path).expect("read"));
    let x: Vec<f64> = x.iter().map(|&v| v as f64).collect();
    let step = rate as usize / 4;
    for (i, part) in x.chunks(step).enumerate() {
        let zc = part
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        println!(
            "{:5.2} s  rms {:6.1} dBFS  crossings {:5}/s",
            i as f64 * 0.25,
            20.0 * rms(part).max(1e-9).log10(),
            zc * 4
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("make") => {
            let dir = Path::new(args.get(2).expect("a folder"));
            let mut rng = Rng(0x0188_6772_616D_6F70);
            let groove = groove(&mut rng);
            let played = play_loop(&groove);
            let gain = 10f64.powf(-3.0 / 20.0) / peak(&played);
            let tune: Vec<f64> = played.iter().map(|v| v * gain).collect();
            let stop = wind_down(&groove, gain, &mut rng);
            let rattle = blinds(&mut rng);
            let seam = (tune[tune.len() - 1] - tune[0]).abs();
            println!(
                "tune: {} samples, {:.3} s, {} ticks; seam step {:.5}; stop peak {:.4}",
                tune.len(),
                tune.len() as f64 / SR,
                tune.len() as f64 / SR * 20.0,
                seam,
                peak(&stop)
            );
            for (name, x, quality) in [
                ("backrooms_gramophone.ogg", &tune, TUNE_QUALITY),
                ("backrooms_gramophone_stop.ogg", &stop, QUALITY),
                ("backrooms_blinds.ogg", &rattle, QUALITY),
            ] {
                let path = dir.join(name);
                std::fs::write(&path, encode(x, quality)).expect("write");
                measure(&path);
            }
            // Level 37's still water, from a seed of its own.
            let still = water::still_water(&mut Rng(0x0037_7374_696C_6C77));
            let seam = (still[0][still[0].len() - 1] - still[0][0]).abs();
            println!("still water: {} samples a channel; seam step {seam:.5}", still[0].len());
            let path = dir.join("backrooms_level37_still.ogg");
            let bytes = encode_stereo(&still, WATER_QUALITY, WATER_SERIAL);
            std::fs::write(&path, bytes).expect("write");
            measure(&path);
        }
        Some("beds") => {
            let sources = Path::new(args.get(2).expect("the folder of the recordings"));
            let dir = Path::new(args.get(3).expect("a folder"));
            for (level, edge) in [("level0", true), ("level4", false)] {
                let name = format!("backrooms_{level}.ogg");
                let (rate, x) = decode(std::fs::read(sources.join(&name)).expect("read"));
                assert_eq!(f64::from(rate), SR, "{name}: the loops' rate");
                let x: Vec<f64> = x.iter().map(|&v| f64::from(v)).collect();
                let (step, end, start) = beds::seam(&x);
                println!(
                    "{name}: {} samples; seam step {step:.5}, last 0.1 s {end:.1} dBFS, first {start:.1}",
                    x.len()
                );
                let path = dir.join(&name);
                std::fs::write(
                    &path,
                    encode_stereo(&beds::bed(&x), BED_QUALITY, BED_SERIAL),
                )
                .expect("write");
                measure(&path);
                if edge {
                    let path = dir.join(format!("backrooms_{level}_edge.ogg"));
                    let one = beds::edge(&x);
                    std::fs::write(&path, encode_mono(&one, BED_QUALITY, BED_SERIAL + 1))
                        .expect("write");
                    measure(&path);
                }
            }
        }
        // The three loops that are otherwise recordings, computed instead (`computed.rs`), into the same files.
        Some("computed") => {
            let dir = Path::new(args.get(2).expect("a folder"));
            let lamps = computed::lamps(&mut Rng(0x4C45_5645_4C30_0001));
            let office = computed::office(&mut Rng(0x4C45_5645_4C34_0001));
            let stream = computed::stream(&mut Rng(0x4C45_5645_4C33_3701));
            for (name, bytes) in [
                (
                    "backrooms_level0.ogg",
                    encode_stereo(&beds::bed(&lamps), BED_QUALITY, BED_SERIAL),
                ),
                (
                    "backrooms_level0_edge.ogg",
                    encode_mono(&beds::edge(&lamps), BED_QUALITY, BED_SERIAL + 1),
                ),
                (
                    "backrooms_level4.ogg",
                    encode_stereo(&beds::bed(&office), BED_QUALITY, BED_SERIAL),
                ),
                (
                    "backrooms_level37.ogg",
                    encode_mono(&stream, STREAM_QUALITY, STREAM_SERIAL),
                ),
            ] {
                let path = dir.join(name);
                std::fs::write(&path, bytes).expect("write");
                measure(&path);
            }
        }
        Some("compare") => compare(Path::new(&args[2]), Path::new(&args[3])),
        Some("chords") => chords(Path::new(&args[2])),
        Some("slope") => slope(Path::new(&args[2])),
        Some("measure") => {
            for p in &args[2..] {
                measure(Path::new(p));
            }
        }
        _ => eprintln!(
            "usage: make <folder> | beds <sources> <folder> | computed <folder> | compare <loop.ogg> <bed.ogg> | measure <file.ogg>... | chords <file.ogg> | slope <file.ogg>"
        ),
    }
}

//! Level 37's still water: the level's quiet bed. Where the water of a room is flat the sound is low and
//! calm, calm water in the back; only where water runs is it louder.
//!
//! A hall of tile over still pools, heard from inside it: the air of the hall, water lapping at
//! a pool's edge now and then, a few drops. Nothing is recorded; everything is computed here from
//! a fixed seed. Two channels: a client plays a two-channel sound at one loudness wherever the
//! player walks and turns (a one-channel sound it places in the world and fades with distance),
//! which is what a bed must do. A loop: every part is computed round its own end.

use std::f64::consts::PI;

use super::{Biquad, Rng, SR};

/// The loop's length: 36 s, 720 ticks. Long enough that no lap is known again, short enough to
/// keep the pack small.
pub const SECONDS: f64 = 36.0;
/// Its loudness (the root mean square of both channels) and the most a sample may reach, in
/// dBFS: about 5 dB under the running water, and the game plays it at half the volume.
const LOUDNESS: f64 = -31.0;
const CEILING: f64 = -12.0;

/// The bed: left and right.
pub fn still_water(rng: &mut Rng) -> [Vec<f64>; 2] {
    let n = (SECONDS * SR).round() as usize;
    let mut dry = [vec![0.0; n], vec![0.0; n]];
    air(&mut dry, rng);
    laps(&mut dry, rng);
    drops(&mut dry, rng);
    level(hall(&dry))
}

/// Adds `x`, starting at sample `at` and going round the loop's end, to both channels: `pan` 0
/// is the left, 1 the right, with the same power everywhere between.
fn place(out: &mut [Vec<f64>; 2], at: usize, x: &[f64], pan: f64) {
    let n = out[0].len();
    let (l, r) = ((pan * PI / 2.0).cos(), (pan * PI / 2.0).sin());
    for (i, v) in x.iter().enumerate() {
        let j = (at + i) % n;
        out[0][j] += v * l;
        out[1][j] += v * r;
    }
}

/// The hall's air: a low, even breath under everything, a little different in each ear, slowly
/// heavier and lighter. Filtered twice round the loop, so its end runs into its beginning.
fn air(out: &mut [Vec<f64>; 2], rng: &mut Rng) {
    let n = out[0].len();
    for (c, channel) in out.iter_mut().enumerate() {
        let white: Vec<f64> = (0..n).map(|_| rng.range(-1.0, 1.0)).collect();
        let mut filters = [
            Biquad::highpass(70.0, 0.7),
            Biquad::lowpass(330.0, 0.7),
            Biquad::lowpass(520.0, 0.7),
        ];
        // whole cycles over the loop: two swells in the left ear, three in the right
        let swells = 2.0 + c as f64;
        let phase = rng.range(0.0, 2.0 * PI);
        for pass in 0..2 {
            for (i, &w) in white.iter().enumerate() {
                let mut y = w;
                for f in filters.iter_mut() {
                    y = f.run(y);
                }
                if pass == 1 {
                    let swell = 1.0 + 0.22 * (2.0 * PI * swells * i as f64 / n as f64 + phase).sin();
                    channel[i] += y * 0.05 * swell;
                }
            }
        }
    }
}

/// One small bubble: a tone that dies in a few hundredths of a second and rises a little as it
/// dies, the sound of air let go under water.
fn bubble(hz: f64, rise: f64, tau: f64, amp: f64) -> Vec<f64> {
    let len = (tau * 7.0 * SR) as usize;
    let attack = 0.002 * SR;
    let mut phase = 0.0;
    (0..len)
        .map(|i| {
            let t = i as f64 / SR;
            let f = hz * (1.0 + rise * (t / (3.0 * tau)).min(1.0));
            phase += 2.0 * PI * f / SR;
            let fade = (i as f64 / attack).min(1.0);
            amp * fade * (-t / tau).exp() * phase.sin()
        })
        .collect()
}

/// Water lapping at a pool's edge: every four to nine seconds a soft wash that swells for a
/// second and sinks for two or three, with a few small bubbles at its crest. Each comes from its
/// own side.
fn laps(out: &mut [Vec<f64>; 2], rng: &mut Rng) {
    let n = out[0].len();
    let mut t = rng.range(0.5, 3.0);
    while t < SECONDS {
        let pan = rng.range(0.12, 0.88);
        let (rise, fall) = (rng.range(0.5, 1.1), rng.range(1.4, 2.8));
        let amp = rng.range(0.06, 0.11);
        let mut band = [
            Biquad::highpass(rng.range(240.0, 480.0), 0.7),
            Biquad::lowpass(rng.range(850.0, 1500.0), 0.7),
            Biquad::lowpass(2400.0, 0.7),
        ];
        let len = ((rise + fall) * SR) as usize;
        let wash: Vec<f64> = (0..len)
            .map(|i| {
                let s = i as f64 / SR;
                let env = if s < rise {
                    (PI / 2.0 * s / rise).sin().powi(2)
                } else {
                    (PI / 2.0 * (s - rise) / fall).cos().powi(2)
                };
                let mut y = rng.range(-1.0, 1.0);
                for f in band.iter_mut() {
                    y = f.run(y);
                }
                y * env * amp
            })
            .collect();
        let at = (t * SR) as usize % n;
        place(out, at, &wash, pan);
        for _ in 0..2 + (rng.f() * 4.0) as usize {
            let when = t + rng.range(0.6 * rise, rise + 0.5 * fall);
            let b = bubble(
                rng.range(380.0, 900.0),
                rng.range(0.10, 0.25),
                rng.range(0.025, 0.060),
                rng.range(0.006, 0.014),
            );
            let side = (pan + rng.range(-0.15, 0.15)).clamp(0.0, 1.0);
            place(out, (when * SR) as usize % n, &b, side);
        }
        t += rng.range(4.0, 9.0);
    }
}

/// A drop into still water, three in the loop: the drop's small tick, the bubble it leaves, and a
/// lower, fainter one after it.
fn drops(out: &mut [Vec<f64>; 2], rng: &mut Rng) {
    let n = out[0].len();
    for third in 0..3 {
        let t = (third as f64 + rng.range(0.15, 0.85)) * SECONDS / 3.0;
        let pan = rng.range(0.1, 0.9);
        let at = (t * SR) as usize % n;
        let mut edge = Biquad::highpass(2500.0, 0.7);
        let tick: Vec<f64> = (0..(0.002 * SR) as usize)
            .map(|i| edge.run(rng.range(-1.0, 1.0)) * 0.012 * (1.0 - i as f64 / (0.002 * SR)))
            .collect();
        place(out, at, &tick, pan);
        let hz = rng.range(1100.0, 1900.0);
        let first = bubble(hz, 0.25, rng.range(0.022, 0.040), rng.range(0.018, 0.028));
        place(out, at + (rng.range(0.03, 0.06) * SR) as usize, &first, pan);
        let second = bubble(hz * 0.6, 0.2, 0.03, 0.009);
        place(out, at + (rng.range(0.10, 0.15) * SR) as usize, &second, pan);
    }
}

/// One ear's echo of the hall: four damped combs and two allpasses. The level's sound dies
/// quickly (its design): the echo is gone in under a second.
struct Echo {
    combs: Vec<(Vec<f64>, usize, f64, f64)>,
    alls: Vec<(Vec<f64>, usize)>,
}

impl Echo {
    /// `delays` are the combs' lengths in milliseconds; the echo falls by 60 dB in `seconds`.
    fn new(delays: [f64; 4], seconds: f64) -> Self {
        let combs = delays
            .iter()
            .map(|&ms| {
                let gain = 10f64.powf(-3.0 * ms / 1000.0 / seconds);
                (vec![0.0; (ms / 1000.0 * SR) as usize], 0, 0.0, gain)
            })
            .collect();
        let alls = [5.0, 1.7]
            .iter()
            .map(|&ms: &f64| (vec![0.0; (ms / 1000.0 * SR) as usize], 0))
            .collect();
        Echo { combs, alls }
    }

    fn run(&mut self, x: f64) -> f64 {
        let mut s = 0.0;
        for (line, pos, damp, gain) in self.combs.iter_mut() {
            let out = line[*pos];
            // tile gives the high notes back almost as it got them
            *damp = out * 0.75 + *damp * 0.25;
            line[*pos] = x + *damp * *gain;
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
        y
    }
}

/// The hall round the water: each ear hears mostly its own side and a little of the other, with
/// its own echo. Twice round the loop, so the end's echo is already in the beginning.
fn hall(dry: &[Vec<f64>; 2]) -> [Vec<f64>; 2] {
    let n = dry[0].len();
    let mut echoes = [
        Echo::new([29.7, 37.1, 41.1, 43.7], 0.85),
        Echo::new([30.5, 36.3, 42.3, 45.1], 0.85),
    ];
    let wet = 0.42;
    let mut out = [vec![0.0; n], vec![0.0; n]];
    for pass in 0..2 {
        for i in 0..n {
            for c in 0..2 {
                let own = dry[c][i];
                let heard = 0.8 * own + 0.2 * dry[1 - c][i];
                let echo = echoes[c].run(heard);
                if pass == 1 {
                    out[c][i] = own * (1.0 - wet) + echo * wet;
                }
            }
        }
    }
    out
}

/// Sets the bed's loudness, and lowers it further if a drop would reach over the ceiling.
fn level(mut x: [Vec<f64>; 2]) -> [Vec<f64>; 2] {
    let n = (x[0].len() + x[1].len()) as f64;
    let rms = (x.iter().flatten().map(|v| v * v).sum::<f64>() / n).sqrt();
    let peak = x.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    let db = |d: f64| 10f64.powf(d / 20.0);
    let gain = (db(LOUDNESS) / rms).min(db(CEILING) / peak);
    for v in x.iter_mut().flatten() {
        *v *= gain;
    }
    x
}

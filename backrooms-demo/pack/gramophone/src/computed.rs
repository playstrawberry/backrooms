//! Computed sounds for the three loops that are otherwise recordings: Level 0's lamps, Level 4's office air and
//! Level 37's running water. Nothing is recorded or sampled. Each loop is exactly as long as the game plays it
//! (`src/ambience.rs`), is built to run into its own beginning, and is brought to the loudness the levels are mixed
//! for.

use std::f64::consts::PI;

use super::{Biquad, Rng, SR};

/// Level 0's loop: 28.3 s, the game's 566 ticks.
pub const LAMPS: usize = 624_015;
/// Level 4's loop: 27.5 s, 550 ticks.
pub const OFFICE: usize = 606_375;
/// Level 37's running water: 45 s, 900 ticks.
pub const STREAM: usize = 992_250;

/// Loudness (root mean square, dBFS) each loop is brought to.
const LAMPS_DB: f64 = -26.4;
const OFFICE_DB: f64 = -28.2;
const STREAM_DB: f64 = -25.6;

/// A sine of `hz`, moved to the nearest whole number of cycles over `n` samples so that it joins, added to `out`.
fn tone(out: &mut [f64], hz: f64, amp: f64, phase: f64) {
    let n = out.len() as f64;
    let cycles = (hz * n / SR).round();
    for (i, v) in out.iter_mut().enumerate() {
        *v += amp * (2.0 * PI * cycles * i as f64 / n + phase).sin();
    }
}

/// Noise through `filters`, run twice round the loop and kept the second time, so the filters' memory at the start
/// is the end's.
fn noise(n: usize, filters: &[Biquad], rng: &mut Rng) -> Vec<f64> {
    let white: Vec<f64> = (0..n).map(|_| rng.range(-1.0, 1.0)).collect();
    let mut filters = filters.to_vec();
    let mut out = vec![0.0; n];
    for pass in 0..2 {
        for (i, &w) in white.iter().enumerate() {
            let y = filters.iter_mut().fold(w, |x, f| f.run(x));
            if pass == 1 {
                out[i] = y;
            }
        }
    }
    out
}

/// A slow unevenness around 1: each part `(cycles over the loop, depth)`.
fn swell(i: usize, n: usize, parts: &[(f64, f64)]) -> f64 {
    let at = 2.0 * PI * i as f64 / n as f64;
    1.0 + parts.iter().map(|&(c, d)| d * (c * at + c).sin()).sum::<f64>()
}

/// Brings `x` to `db` dBFS root mean square.
fn level(mut x: Vec<f64>, db: f64) -> Vec<f64> {
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
    let gain = 10f64.powf(db / 20.0) / rms.max(1e-12);
    for v in &mut x {
        *v *= gain;
    }
    x
}

/// Level 0: old fluorescent lamps. The ballasts' hum at twice the mains frequency with its overtones, each doubled
/// a hair off so that they beat slowly, and the thin buzz that opens twice in every cycle of the mains.
pub fn lamps(rng: &mut Rng) -> Vec<f64> {
    let n = LAMPS;
    let mut x = vec![0.0; n];
    for (k, amp) in [1.0, 0.55, 0.24, 0.13, 0.08, 0.05].into_iter().enumerate() {
        let hz = 120.0 * (k + 1) as f64;
        tone(&mut x, hz, amp, rng.range(0.0, 2.0 * PI));
        tone(&mut x, hz + 0.12 * (k + 1) as f64, 0.35 * amp, rng.range(0.0, 2.0 * PI));
    }
    let band = noise(n, &[Biquad::highpass(2_200.0, 0.9), Biquad::lowpass(4_200.0, 0.9)], rng);
    let air = noise(n, &[Biquad::highpass(60.0, 0.7), Biquad::lowpass(240.0, 0.7)], rng);
    for (i, v) in x.iter_mut().enumerate() {
        let mains = (2.0 * PI * 60.0 * i as f64 / SR).sin().abs();
        *v += 1.6 * band[i] * mains.powi(8) + 0.5 * air[i];
        *v *= swell(i, n, &[(3.0, 0.05), (7.0, 0.03)]);
    }
    level(x, LAMPS_DB)
}

/// Level 4: an office left running. The ventilation's low breath, a faint hiss from the ducts and a transformer
/// somewhere behind a wall.
pub fn office(rng: &mut Rng) -> Vec<f64> {
    let n = OFFICE;
    let mut x = noise(
        n,
        &[Biquad::highpass(45.0, 0.7), Biquad::lowpass(260.0, 0.7), Biquad::lowpass(420.0, 0.7)],
        rng,
    );
    let hiss = noise(n, &[Biquad::highpass(900.0, 0.7), Biquad::lowpass(2_600.0, 0.7)], rng);
    for (i, v) in x.iter_mut().enumerate() {
        *v = (*v + 0.05 * hiss[i]) * swell(i, n, &[(2.0, 0.14), (5.0, 0.06)]);
    }
    tone(&mut x, 120.0, 0.012, 0.0);
    tone(&mut x, 240.0, 0.005, 1.0);
    level(x, OFFICE_DB)
}

/// Level 37: water running through a gap. A rush with a quick, uneven ripple, a low pull under it, and many small
/// bubbles: each a tone that rises as it dies.
pub fn stream(rng: &mut Rng) -> Vec<f64> {
    let n = STREAM;
    let body = noise(n, &[Biquad::highpass(260.0, 0.7), Biquad::lowpass(1_700.0, 0.7)], rng);
    let spray = noise(n, &[Biquad::highpass(1_800.0, 0.7), Biquad::lowpass(5_000.0, 0.7)], rng);
    let pull = noise(n, &[Biquad::lowpass(140.0, 0.7), Biquad::lowpass(200.0, 0.7)], rng);
    // 3 to 11 ripples a second, as whole numbers of cycles over the loop
    let ripples: Vec<(f64, f64)> = [(131.0, 0.16), (223.0, 0.13), (347.0, 0.10), (487.0, 0.08)].to_vec();
    let mut x: Vec<f64> = (0..n)
        .map(|i| {
            let r = swell(i, n, &ripples);
            0.8 * body[i] * r + 0.16 * spray[i] * (2.0 - r) + 0.9 * pull[i]
        })
        .collect();
    let seconds = n as f64 / SR;
    for _ in 0..(seconds * 16.0) as usize {
        let at = (rng.f() * n as f64) as usize;
        let length = (rng.range(0.012, 0.045) * SR) as usize;
        let from = rng.range(350.0, 1_500.0);
        let rise = rng.range(0.3, 0.8);
        let amp = 0.05 + 0.22 * rng.f().powi(3);
        let mut phase = 0.0;
        for j in 0..length {
            let t = j as f64 / length as f64;
            phase += 2.0 * PI * from * (1.0 + rise * t) / SR;
            let envelope = (PI * (t * 8.0).min(1.0) / 2.0).sin() * (-4.0 * t).exp();
            // round the loop's end into its beginning
            x[(at + j) % n] += amp * envelope * phase.sin();
        }
    }
    level(x, STREAM_DB)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each loop is as long as the game plays it, is as loud as its level is mixed for, never clips, and its end
    /// runs into its beginning with a step no larger than the steps inside it.
    #[test]
    fn the_computed_loops_fit_the_game() {
        for (name, x, length, db) in [
            ("lamps", lamps(&mut Rng(1)), 624_015, LAMPS_DB),
            ("office", office(&mut Rng(2)), 606_375, OFFICE_DB),
            ("stream", stream(&mut Rng(3)), 992_250, STREAM_DB),
        ] {
            assert_eq!(x.len(), length, "{name}");
            let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
            assert!((20.0 * rms.log10() - db).abs() < 0.1, "{name}");
            assert!(x.iter().all(|v| v.abs() < 0.9), "{name} clips");
            let largest = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
            assert!((x[0] - x[length - 1]).abs() <= largest, "{name}: a click at the seam");
        }
    }
}

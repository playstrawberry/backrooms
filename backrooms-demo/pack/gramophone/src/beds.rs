//! Level 0's hum and Level 4's loop as beds: a loop of one channel written with the same sound in both
//! channels. The loop is a recording (`../sources/`) or computed (`computed.rs`).
//!
//! Why two channels: a client places a sound of one channel in the world, so the old loops, started
//! where the player stood, sank as he walked off, came from behind him as he turned and jumped
//! back to full each time they were played again. A sound of two channels it plays as it is, at
//! one loudness wherever he walks and turns.
//!
//! Why a fade at each end: the server plays a loop again when its length has passed, and the
//! packet reaches the client a little early or late. So each file is the loop, its first
//! half-second fading in, and after its end the same half-second again, fading out ([`FADE`]).
//! When the next play starts on time, its fade-in and the last play's fade-out are the same
//! samples and add up to the loop exactly (the two curves sum to one); when it starts a little
//! early or late, the two overlap for that half-second instead of leaving a gap. The first play,
//! as the player arrives, comes in over that half-second.
//!
//! Level 0's hum is also written in one channel ([`edge`]): near the Manila Room the hum is heard
//! from the edge of the room's quiet, a place in the world (`design/level-0.md`, "Light, sound,
//! air").

use std::f64::consts::PI;

use super::SR;

/// The fade at each end, in samples: half a second (10 ticks).
pub const FADE: usize = (SR / 2.0) as usize;

/// The weight of the fade-in at sample `i` of [`FADE`]: a raised cosine from 0 to 1; the fade-out
/// is one minus it, so the two always add up to one.
fn rise(i: usize) -> f64 {
    0.5 - 0.5 * (PI * i as f64 / FADE as f64).cos()
}

/// The loop `x` (one channel) as it is played: its first [`FADE`] samples fading in, the rest as
/// it is, and its first [`FADE`] samples again after its end, fading out. `x.len()` + [`FADE`]
/// samples.
pub fn edge(x: &[f64]) -> Vec<f64> {
    assert!(x.len() > 2 * FADE, "a loop longer than its fades");
    let mut y = Vec::with_capacity(x.len() + FADE);
    y.extend(
        x.iter()
            .enumerate()
            .map(|(i, v)| if i < FADE { v * rise(i) } else { *v }),
    );
    y.extend(
        x[..FADE]
            .iter()
            .enumerate()
            .map(|(i, v)| v * (1.0 - rise(i))),
    );
    y
}

/// The bed: [`edge`] in both channels, left and right the same.
pub fn bed(x: &[f64]) -> [Vec<f64>; 2] {
    let one = edge(x);
    [one.clone(), one]
}

/// How the loop joins round its end: the step from its last sample to its first, and the loudness
/// (root mean square, dBFS) of its last and of its first tenth of a second.
pub fn seam(x: &[f64]) -> (f64, f64, f64) {
    let tenth = (SR / 10.0) as usize;
    let db = |part: &[f64]| {
        let rms = (part.iter().map(|v| v * v).sum::<f64>() / part.len() as f64).sqrt();
        20.0 * rms.max(1e-9).log10()
    };
    (
        (x[x.len() - 1] - x[0]).abs(),
        db(&x[x.len() - tenth..]),
        db(&x[..tenth]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Played again on time, the bed is the loop without a seam of its own: where two plays
    /// overlap, the fade-out of one and the fade-in of the next add up to the loop's first
    /// samples exactly.
    #[test]
    fn two_plays_on_time_are_the_loop() {
        let n = 3 * FADE + 7;
        let x: Vec<f64> = (0..n)
            .map(|i| ((i * 7919) % 101) as f64 / 101.0 - 0.5)
            .collect();
        let y = edge(&x);
        assert_eq!(y.len(), n + FADE);
        for i in FADE..n {
            assert_eq!(y[i], x[i], "the body is the loop as it is");
        }
        for i in 0..FADE {
            let both = y[n + i] + y[i];
            assert!((both - x[i]).abs() < 1e-12, "{i}");
        }
        assert_eq!(y[0], 0.0, "the first play comes in from silence");
        let [l, r] = bed(&x);
        assert_eq!(l, r, "the same sound in both channels");
        assert_eq!(l, y);
    }
}

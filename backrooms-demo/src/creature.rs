//! The Level 0 creature's own figure (`design/creature.md`): its pieces, where each
//! swings, and its animations as keyframes the server plays. Pure.
//!
//! The frame is a display entity's at the creature's feet: the figure faces +Z at yaw 0, +Y up.
//! A piece's model is built around its pivot at half size (`pack/creature-model.cjs`), so its
//! transformation moves the pivot into place, turns it and draws it twice as large. The model's
//! own frame faces -Z (an item display turns it half round), so a model pivot `(x, y, z)` stands
//! at `(-x, y, -z)` here.

/// Ticks between two keyframes (five a second).
pub const STEP: u32 = 4;
/// The model is built at half size.
pub const SCALE: f32 = 2.0;

/// One piece.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    /// The pack's item model.
    pub model: &'static str,
    /// Where it swings, in the model's units (16 a block, the feet at 0).
    pub pivot: [f32; 3],
    /// The piece it rides, so that the body's lean carries the head and the arms.
    pub parent: Option<usize>,
}

const fn piece(model: &'static str, pivot: [f32; 3], parent: Option<usize>) -> Piece {
    Piece {
        model,
        pivot,
        parent,
    }
}

const BODY: usize = 0;
const HEAD: usize = 1;
const ARM_A: usize = 2;
const ARM_B: usize = 3;
const LEG_A: usize = 4;
const LEG_B: usize = 5;

/// The pieces; a parent comes before its children.
pub const PIECES: [Piece; 6] = [
    piece("backrooms_demo:creature_body", [0.0, 19.0, 1.0], None),
    piece("backrooms_demo:creature_head", [0.0, 33.0, -1.0], Some(BODY)),
    piece("backrooms_demo:creature_arm_a", [5.5, 32.0, -0.5], Some(BODY)),
    piece("backrooms_demo:creature_arm_b", [-5.5, 32.0, -0.5], Some(BODY)),
    piece("backrooms_demo:creature_leg_a", [2.5, 19.0, 1.0], None),
    piece("backrooms_demo:creature_leg_b", [-2.5, 19.0, 1.0], None),
];

/// What the figure does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Motion {
    /// It stands: it sways, and its head jerks to one side.
    Idle,
    /// It roams.
    Walk,
    /// It chases: bent forward, arms out, a quicker step.
    Chase,
    /// Its blow lands.
    Strike,
}

pub const MOTIONS: [Motion; 4] = [Motion::Idle, Motion::Walk, Motion::Chase, Motion::Strike];

impl Motion {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Walk => "walk",
            Self::Chase => "chase",
            Self::Strike => "strike",
        }
    }

    /// Its length in ticks.
    #[must_use]
    pub const fn length(self) -> u32 {
        match self {
            Self::Idle => 80,
            Self::Walk => 24,
            Self::Chase => 16,
            Self::Strike => 20,
        }
    }

    #[must_use]
    pub const fn looped(self) -> bool {
        !matches!(self, Self::Strike)
    }
}

/// A piece's turn (degrees about X, Y, Z; positive X leans forward) at its ticks.
type Track = &'static [(u32, [f32; 3])];

const REST: Track = &[(0, [0.0, 0.0, 0.0])];

/// The keys of `piece` in `motion`. A looping track ends as it begins.
#[must_use]
pub fn track(motion: Motion, piece: usize) -> Track {
    match (motion, piece) {
        (Motion::Idle, BODY) => &[(0, [6.0, 0.0, 0.0]), (40, [9.0, 3.0, 0.0]), (80, [6.0, 0.0, 0.0])],
        (Motion::Idle, HEAD) => &[
            (0, [0.0, 0.0, 0.0]),
            (28, [0.0, 0.0, 0.0]),
            (32, [4.0, 22.0, 14.0]),
            (56, [4.0, 22.0, 14.0]),
            (60, [0.0, -8.0, -3.0]),
            (80, [0.0, 0.0, 0.0]),
        ],
        (Motion::Idle, ARM_A) => &[(0, [0.0, 0.0, -3.0]), (40, [-5.0, 0.0, -6.0]), (80, [0.0, 0.0, -3.0])],
        (Motion::Idle, ARM_B) => &[(0, [-3.0, 0.0, 3.0]), (40, [2.0, 0.0, 5.0]), (80, [-3.0, 0.0, 3.0])],
        (Motion::Walk, BODY) => &[(0, [14.0, 6.0, 0.0]), (12, [14.0, -6.0, 0.0]), (24, [14.0, 6.0, 0.0])],
        (Motion::Walk, HEAD) => &[(0, [-8.0, -4.0, 5.0]), (12, [-8.0, 4.0, -5.0]), (24, [-8.0, -4.0, 5.0])],
        (Motion::Walk, LEG_A) => &[(0, [30.0, 0.0, 0.0]), (12, [-30.0, 0.0, 0.0]), (24, [30.0, 0.0, 0.0])],
        (Motion::Walk, LEG_B) => &[(0, [-30.0, 0.0, 0.0]), (12, [30.0, 0.0, 0.0]), (24, [-30.0, 0.0, 0.0])],
        (Motion::Walk, ARM_A) => &[(0, [-22.0, 0.0, -5.0]), (12, [18.0, 0.0, -9.0]), (24, [-22.0, 0.0, -5.0])],
        (Motion::Walk, ARM_B) => &[(0, [18.0, 0.0, 9.0]), (12, [-22.0, 0.0, 5.0]), (24, [18.0, 0.0, 9.0])],
        (Motion::Chase, BODY) => &[(0, [28.0, 8.0, 0.0]), (8, [28.0, -8.0, 0.0]), (16, [28.0, 8.0, 0.0])],
        (Motion::Chase, HEAD) => &[(0, [-26.0, 0.0, 10.0]), (8, [-26.0, 0.0, -10.0]), (16, [-26.0, 0.0, 10.0])],
        (Motion::Chase, LEG_A) => &[(0, [45.0, 0.0, 0.0]), (8, [-45.0, 0.0, 0.0]), (16, [45.0, 0.0, 0.0])],
        (Motion::Chase, LEG_B) => &[(0, [-45.0, 0.0, 0.0]), (8, [45.0, 0.0, 0.0]), (16, [-45.0, 0.0, 0.0])],
        (Motion::Chase, ARM_A) => &[(0, [-70.0, 0.0, -12.0]), (8, [-40.0, 0.0, -16.0]), (16, [-70.0, 0.0, -12.0])],
        (Motion::Chase, ARM_B) => &[(0, [-40.0, 0.0, 16.0]), (8, [-70.0, 0.0, 12.0]), (16, [-40.0, 0.0, 16.0])],
        (Motion::Strike, BODY) => &[(0, [8.0, 0.0, 0.0]), (4, [-8.0, 0.0, 0.0]), (8, [30.0, 0.0, 0.0]), (20, [8.0, 0.0, 0.0])],
        (Motion::Strike, HEAD) => &[(0, [0.0, 0.0, 0.0]), (4, [-14.0, 0.0, 18.0]), (8, [20.0, 0.0, -10.0]), (20, [0.0, 0.0, 0.0])],
        (Motion::Strike, ARM_A) => &[(0, [0.0, 0.0, -4.0]), (4, [-130.0, 0.0, -25.0]), (8, [-70.0, 0.0, 12.0]), (20, [0.0, 0.0, -4.0])],
        (Motion::Strike, ARM_B) => &[(0, [0.0, 0.0, 4.0]), (4, [-130.0, 0.0, 25.0]), (8, [-70.0, 0.0, -12.0]), (20, [0.0, 0.0, 4.0])],
        _ => REST,
    }
}

/// The turn of `piece` at `tick`, between its keys.
#[must_use]
pub fn angles(motion: Motion, piece: usize, tick: u32) -> [f32; 3] {
    let keys = track(motion, piece);
    let after = keys.iter().position(|(t, _)| *t > tick);
    match after {
        None => keys.last().map_or([0.0; 3], |k| k.1),
        Some(0) => keys[0].1,
        Some(i) => {
            let ((t0, a), (t1, b)) = (keys[i - 1], keys[i]);
            #[allow(clippy::cast_precision_loss)]
            let f = (tick - t0) as f32 / (t1 - t0) as f32;
            [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f)
        }
    }
}

/// A quaternion `[x, y, z, w]`.
type Quat = [f32; 4];

fn mul(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// About X first, then Y, then Z.
fn turn([x, y, z]: [f32; 3]) -> Quat {
    let half = |d: f32| (d.to_radians() / 2.0).sin_cos();
    let ((sx, cx), (sy, cy), (sz, cz)) = (half(x), half(y), half(z));
    mul([0.0, 0.0, sz, cz], mul([0.0, sy, 0.0, cy], [sx, 0.0, 0.0, cx]))
}

fn rotate(q: Quat, v: [f32; 3]) -> [f32; 3] {
    let p = mul(mul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
    [p[0], p[1], p[2]]
}

/// A model pivot in the display's frame, in blocks.
fn stand([x, y, z]: [f32; 3]) -> [f32; 3] {
    [-x / 16.0, y / 16.0, -z / 16.0]
}

/// Where a piece's display stands: its translation and rotation (the scale is [`SCALE`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
}

/// Every piece at `tick` of `motion`.
#[must_use]
pub fn placements(motion: Motion, tick: u32) -> [Placement; PIECES.len()] {
    let mut out = [Placement {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    }; PIECES.len()];
    for (i, p) in PIECES.iter().enumerate() {
        let own = turn(angles(motion, i, tick));
        out[i] = match p.parent {
            None => Placement {
                translation: stand(p.pivot),
                rotation: own,
            },
            Some(up) => {
                let parent = out[up];
                let from = stand(PIECES[up].pivot);
                let to = stand(p.pivot);
                let offset = rotate(parent.rotation, [0, 1, 2].map(|k| to[k] - from[k]));
                Placement {
                    translation: [0, 1, 2].map(|k| parent.translation[k] + offset[k]),
                    rotation: mul(parent.rotation, own),
                }
            }
        };
    }
    out
}

/// The ticks the server is given a keyframe at: every [`STEP`] from its start to its end.
#[must_use]
pub fn keyframes(motion: Motion) -> Vec<u32> {
    (0..=motion.length()).step_by(STEP as usize).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIVOTS: &str = include_str!("../pack/creature-pivots.json");
    const PACK: &str = include_str!("../pack/backrooms-demo-pack.json");

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4)
    }

    /// The code swings each piece where the pack's model was built around.
    #[test]
    fn the_pieces_swing_where_their_models_were_built() {
        let pivots: serde_json::Value = serde_json::from_str(PIVOTS).unwrap();
        for p in &PIECES {
            let name = p.model.trim_start_matches("backrooms_demo:");
            let at = pivots[name].as_array().unwrap();
            let at = [0, 1, 2].map(|k| at[k].as_f64().unwrap() as f32);
            assert!(close(at, p.pivot), "{name}");
            assert!(PACK.contains(&format!("\"model\": \"models/item/{name}.json\"")), "{name}");
        }
        for (i, p) in PIECES.iter().enumerate() {
            assert!(p.parent.is_none_or(|up| up < i));
        }
    }

    /// At rest every pivot stands where the model has it, half round.
    #[test]
    fn at_rest_the_pieces_stand_on_their_pivots() {
        let rest = placements(Motion::Walk, 6);
        // Half way through a step the legs are straight.
        for leg in [LEG_A, LEG_B] {
            assert!(close(rest[leg].translation, stand(PIECES[leg].pivot)));
            assert!((rest[leg].rotation[3] - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn the_body_carries_the_head_and_the_legs_swing_against_each_other() {
        let bent = placements(Motion::Chase, 0);
        let straight = stand(PIECES[HEAD].pivot);
        // Bent forward (+Z), the head comes forward and down.
        assert!(bent[HEAD].translation[2] > straight[2] + 0.2);
        assert!(bent[HEAD].translation[1] < straight[1]);
        for motion in [Motion::Walk, Motion::Chase] {
            let a = angles(motion, LEG_A, 0)[0];
            let b = angles(motion, LEG_B, 0)[0];
            assert!((a + b).abs() < 1e-5 && a.abs() > 20.0);
        }
        // An arm raised to strike points forward.
        let arm = placements(Motion::Strike, 4)[ARM_A].rotation;
        assert!(rotate(arm, [0.0, -1.0, 0.0])[2] > 0.5);
    }

    #[test]
    fn a_loop_ends_where_it_begins_and_keyframes_rise_within_the_length() {
        for motion in MOTIONS {
            for i in 0..PIECES.len() {
                if motion.looped() {
                    assert!(close(angles(motion, i, 0), angles(motion, i, motion.length())), "{motion:?} {i}");
                }
            }
            let ticks = keyframes(motion);
            assert!(ticks.windows(2).all(|w| w[1] - w[0] == STEP), "{motion:?}");
            assert_eq!(ticks.last(), Some(&motion.length()), "{motion:?}");
        }
    }
}

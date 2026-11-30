//! Level 0 and Level 37 from the same places in three builds, to look at them side by
//! side: the level's first version (with this file and this `render.rs` copied into it), what was
//! there before the mending, and this build.
//!
//! ```text
//! BACKROOMS_PICTURES_OUT=<folder> cargo test -p backrooms-demo --lib -- --ignored pictures_before_and_after
//! ```
//!
//! The file names nothing that only one of the three builds has: places are numbers. Level 37's
//! water is drawn in the one blue the game gives it today (its two colours come later).

use super::Template;
use super::render::{OUT, Shot, Stage, Top, take};
use crate::palette::AIR;

const FLOOR_Y: i32 = 64;
/// Level 37's west edge in the world; its tables are local to it.
const L37_X: i32 = 256;

fn shot(name: &'static str, at: (f64, f64, f64), yaw: f32, pitch: f32) -> Shot {
    Shot {
        name,
        at,
        yaw,
        pitch,
    }
}

fn top(name: &'static str, bounds: [i32; 4], from_y: i32, to_y: i32, scale: usize) -> Top {
    Top {
        name,
        bounds,
        from_y,
        to_y,
        scale,
        reach: None,
    }
}

/// A place to stand at or beside the asked one: the same column if its two blocks over the floor
/// are free, else the nearest column within three blocks where they are. Says so when it moved.
fn stand(t: &Template, name: &str, at: (f64, f64, f64)) -> (f64, f64, f64) {
    #[allow(clippy::cast_possible_truncation)]
    let (x, y, z) = (
        at.0.floor() as i32,
        at.1.floor() as i32,
        at.2.floor() as i32,
    );
    let free = |x: i32, z: i32| t.block_at(x, y, z) == AIR && t.block_at(x, y + 1, z) == AIR;
    if free(x, z) {
        return at;
    }
    let mut best: Option<(i32, i32, i32)> = None;
    for dx in -3..=3_i32 {
        for dz in -3..=3_i32 {
            let d = dx * dx + dz * dz;
            if free(x + dx, z + dz) && best.is_none_or(|b| d < b.0) {
                best = Some((d, x + dx, z + dz));
            }
        }
    }
    match best {
        Some((_, nx, nz)) => {
            println!("{name}: a wall stands at {x} {z} in this build; taken from {nx} {nz}");
            (f64::from(nx) + 0.5, at.1, f64::from(nz) + 0.5)
        }
        None => {
            println!("{name}: no free place within three blocks of {x} {z} in this build");
            at
        }
    }
}

/// A build with its roofs lifted off, for the views from above: in every column a player can be in
/// (air in one of the three blocks over the floor's layer), everything from its ceiling up is air,
/// so each room shows under its own ceiling however high or low it is.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn roofless(t: &Template, bounds: [i32; 4], lid: i32) -> impl Fn(i32, i32, i32) -> u8 + '_ {
    let [x1, z1, x2, z2] = bounds;
    let (w, l) = ((x2 - x1 + 1) as usize, (z2 - z1 + 1) as usize);
    let mut cut = vec![i32::MAX; w * l];
    for x in x1..=x2 {
        for z in z1..=z2 {
            let Some(air) = (FLOOR_Y + 1..=FLOOR_Y + 3).find(|&y| t.block_at(x, y, z) == AIR)
            else {
                continue;
            };
            let ceiling = (air..=lid + 40).find(|&y| t.block_at(x, y, z) != AIR);
            cut[(x - x1) as usize * l + (z - z1) as usize] = ceiling.unwrap_or(i32::MAX);
        }
    }
    move |x, y, z| {
        if x < x1 || x > x2 || z < z1 || z > z2 {
            return t.block_at(x, y, z);
        }
        if y >= cut[(x - x1) as usize * l + (z - z1) as usize] {
            AIR
        } else {
            t.block_at(x, y, z)
        }
    }
}

/// Level 0 and Level 37 from the same places.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_before_and_after() {
    if std::env::var(OUT).is_err() {
        println!("set {OUT} to the folder the pictures go into");
        return;
    }
    let t = Template::build();
    level_37(&t);
    level_0(&t);
}

fn level_37(t: &Template) {
    let whole = [L37_X, 0, L37_X + 247, 207];
    let stage_box = [L37_X - 2, 50, -2, L37_X + 249, 100, 209];
    let stage = Stage::new(&|x, y, z| t.block_at(x, y, z), stage_box);
    // From above: the roofs off, cut seven blocks over the decks.
    let lid = FLOOR_Y + 8;
    let open_world = roofless(t, whole, lid);
    let open = Stage::new(&open_world, [L37_X - 2, 50, -2, L37_X + 249, lid, 209]);
    let x = |local: f64| f64::from(L37_X) + local;
    let tops = [
        top("l37-top-whole-level", whole, lid, 52, 5),
        top(
            "l37-top-first-two-rooms",
            [L37_X + 6, 4, L37_X + 80, 64],
            lid,
            52,
            12,
        ),
        top(
            "l37-top-twin-pools-and-long-hall",
            [L37_X + 92, 104, L37_X + 206, 208],
            lid,
            52,
            8,
        ),
    ];
    take(&open, &tops, &[]);
    let feet = f64::from(FLOOR_Y + 1);
    let places: [(&'static str, (f64, f64, f64), f32, f32); 15] = [
        (
            "l37-01-first-room-from-its-west-deck",
            (x(12.5), feet, 27.5),
            -90.0,
            0.0,
        ),
        (
            "l37-02-first-room-and-its-hole",
            (x(27.5), feet, 12.5),
            0.0,
            -22.0,
        ),
        (
            "l37-03-first-room-across-the-pool",
            (x(14.5), feet, 13.5),
            -42.0,
            4.0,
        ),
        (
            "l37-04-second-room-from-its-north-end",
            (x(62.5), feet, 16.5),
            0.0,
            4.0,
        ),
        (
            "l37-05-second-room-towards-the-channel",
            (x(70.5), feet, 45.5),
            -90.0,
            0.0,
        ),
        (
            "l37-06-great-basin-from-its-door",
            (x(106.5), feet, 45.5),
            -90.0,
            -8.0,
        ),
        (
            "l37-07-great-basin-from-its-south-deck",
            (x(124.5), feet, 80.5),
            180.0,
            -6.0,
        ),
        (
            "l37-08-twin-pools-from-the-north-deck",
            (x(108.5), feet, 110.5),
            -35.0,
            2.0,
        ),
        (
            "l37-09-twin-pools-and-their-hole",
            (x(103.5), feet, 147.5),
            -140.0,
            -14.0,
        ),
        (
            "l37-10-long-hall-from-its-north-deck",
            (x(186.5), feet, 112.5),
            0.0,
            -4.0,
        ),
        (
            "l37-11-long-hall-clean-pool-and-hole",
            (x(186.5), feet, 176.5),
            180.0,
            -12.0,
        ),
        (
            "l37-12-the-room-after-the-canal",
            (x(199.5), feet, 196.5),
            90.0,
            6.0,
        ),
        ("l37-13-lane-hall", (x(214.5), feet, 198.5), -150.0, 8.0),
        (
            "l37-14-south-siphon-and-the-dam",
            (x(240.5), feet, 100.5),
            150.0,
            3.0,
        ),
        (
            "l37-15-last-bath-and-its-basin",
            (x(228.5), feet, 38.5),
            180.0,
            5.0,
        ),
    ];
    let shots: Vec<Shot> = places
        .iter()
        .map(|&(name, at, yaw, pitch)| shot(name, stand(t, name, at), yaw, pitch))
        .collect();
    take(&stage, &[], &shots);
}

fn level_0(t: &Template) {
    // The whole level with the open air round it, from under the carpet to over the ceiling.
    let stage = Stage::new(
        &|x, y, z| t.block_at(x, y, z),
        [-213, 54, -115, 242, 78, 276],
    );
    let cut = FLOOR_Y + 7;
    let low = FLOOR_Y + 3;
    let tops = [
        top("l0-top-whole-level", [-211, -113, 240, 274], cut, 56, 3),
        top(
            "l0-top-where-the-arches-are",
            [-168, 42, -126, 84],
            low,
            56,
            14,
        ),
        top(
            "l0-top-where-the-pillar-hall-is",
            [63, -112, 105, -70],
            low,
            56,
            14,
        ),
        top(
            "l0-top-landing-room-and-its-partition",
            [56, 2, 116, 40],
            low,
            56,
            14,
        ),
    ];
    let feet = f64::from(FLOOR_Y + 1);
    let places: [(&'static str, (f64, f64, f64), f32, f32); 9] = [
        ("l0-01-landing-room", (80.5, feet, 19.5), 55.0, 4.0),
        (
            "l0-02-landing-room-the-other-way",
            (80.5, feet, 19.5),
            -120.0,
            4.0,
        ),
        ("l0-03-core-long-look", (20.5, feet, 88.5), -90.0, 2.0),
        ("l0-04-manila-room-door", (157.5, feet, 247.5), 0.0, 2.0),
        ("l0-05-red-zone-doorway", (28.5, feet, -83.5), -90.0, 2.0),
        ("l0-06-where-the-arches-are", (-146.5, feet, 49.5), 0.0, 2.0),
        (
            "l0-07-inside-where-the-arches-are",
            (-157.5, feet, 52.5),
            -42.0,
            3.0,
        ),
        (
            "l0-08-where-the-pillar-hall-is",
            (72.5, feet, -102.5),
            -45.0,
            3.0,
        ),
        (
            "l0-09-the-partition-with-the-vent",
            (94.5, feet, 22.5),
            0.0,
            22.0,
        ),
    ];
    let shots: Vec<Shot> = places
        .iter()
        .map(|&(name, at, yaw, pitch)| shot(name, stand(t, name, at), yaw, pitch))
        .collect();
    take(&stage, &tops, &shots);
}

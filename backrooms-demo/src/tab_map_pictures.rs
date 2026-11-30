//! The pictures of the map on Tab, made by code from the built levels: one floor plan
//! per level (`pack/maps/<level id>.png`) and its black backdrop (`pack/maps/<level id>_dark.png`),
//! the pack's `fonts`. Test-only; the pictures are committed, and
//! [`the_tab_map_pictures_are_what_the_levels_draw`] says they are the levels' own. To make them
//! again after a level changed: `BACKROOMS_WRITE_TAB_MAPS=1 cargo test -p backrooms-demo --lib
//! tab_map_pictures`, then build the pack (`pack/build.sh`).
//!
//! - **Scale:** [`BLOCKS`] blocks a pixel, so one tile of [`TILE`] pixels is one cell of
//!   `tab_map` ([`crate::tab_map::CELL`] blocks). The picture is the level's cells, the last
//!   ones cut by its edge left see-through.
//! - **What a pixel shows** (the top of its blocks, the ceiling cut away): a floor a player can
//!   stand on, light; a wall, dark; water, blue; nothing (the void around a level), see-through,
//!   so the black backdrop shows.
//! - **A floor** is a block with two passable blocks over it and, inside, a roof somewhere above
//!   (so the top of a ceiling is no floor); the highest one in the level's band of heights wins
//!   (Level 4's upper floor over its lower one). Level 188 is drawn at street level, open to the sky.

use std::io::Write as _;
use std::sync::OnceLock;

use crate::build::Template;
use crate::build::level188;
use crate::geom::{self, Level};
use crate::palette::{AIR, WATER, passable};
use crate::tab_map::{CELL, cells};

/// Blocks per pixel, each way.
pub const BLOCKS: i32 = 2;
/// The side of a tile, in pixels: one cell.
pub const TILE: i32 = CELL / BLOCKS;
/// A floor, a wall and water, RGBA.
pub const FLOOR: [u8; 4] = [0xd6, 0xcc, 0x9a, 0xff];
pub const WALL: [u8; 4] = [0x4a, 0x43, 0x30, 0xff];
pub const WET: [u8; 4] = [0x4c, 0x7a, 0x94, 0xff];
/// The backdrop, where nothing is open.
pub const DARK: [u8; 4] = [0x00, 0x00, 0x00, 0xff];
/// The environment variable that writes the pictures instead of comparing them.
pub const WRITE: &str = "BACKROOMS_WRITE_TAB_MAPS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    Void,
    Floor,
    Wall,
    Water,
}

/// The heights a level's floors are looked for at (the block under the feet), highest first, and
/// whether a floor needs a roof over it. Level 4 has only its two carpets: the tops of its
/// cubicles' panels and desks are no floor of the plan.
fn band(level: Level) -> (Vec<i32>, bool) {
    let range = |low: i32, high: i32| (low..=high).rev().collect();
    match level {
        Level::L0 => (range(geom::FLOOR_Y - 6, geom::CEILING_Y + 2), true),
        Level::L37 => (range(geom::BUILD_MIN_Y, geom::FLOOR_Y + 34), true),
        Level::L4 => (vec![geom::L4_UPPER_FLOOR_Y, geom::FLOOR_Y], true),
        Level::L188 => (range(level188::GROUND_Y - 3, level188::GROUND_Y + 4), false),
    }
}

fn template() -> &'static Template {
    static T: OnceLock<Template> = OnceLock::new();
    T.get_or_init(Template::build)
}

fn solid(block: u8) -> bool {
    block != AIR && block != WATER && !passable(block)
}

fn ground(t: &Template, level: Level, x: i32, z: i32) -> Ground {
    let (heights, roofed) = band(level);
    let mut wet = false;
    let mut any = false;
    for y in heights {
        let b = t.block_at(x, y, z);
        wet |= b == WATER;
        if !solid(b) {
            continue;
        }
        any = true;
        let open = passable(t.block_at(x, y + 1, z)) && passable(t.block_at(x, y + 2, z));
        let roof = !roofed || (y + 3..=y + 40).any(|above| t.block_at(x, above, z) != AIR);
        if open && roof {
            return Ground::Floor;
        }
    }
    if wet {
        Ground::Water
    } else if any {
        Ground::Wall
    } else {
        Ground::Void
    }
}

/// One pixel of `BLOCKS` x `BLOCKS` blocks: a wall when half of it is wall, else a floor when any
/// of it is, else water, else a wall, else nothing.
fn pixel(grounds: &[Ground]) -> [u8; 4] {
    let count = |g: Ground| grounds.iter().filter(|x| **x == g).count();
    let half = grounds.len().div_ceil(2);
    if grounds.is_empty() {
        [0; 4]
    } else if count(Ground::Wall) >= half {
        WALL
    } else if count(Ground::Floor) > 0 {
        FLOOR
    } else if count(Ground::Water) > 0 {
        WET
    } else if count(Ground::Wall) > 0 {
        WALL
    } else {
        [0; 4]
    }
}

/// A level's picture: `(width, height, RGBA rows)`.
fn picture(level: Level) -> (u32, u32, Vec<u8>) {
    let t = template();
    let (columns, rows) = cells(level);
    let (w, h) = (columns * TILE.cast_unsigned(), rows * TILE.cast_unsigned());
    let [x1, z1, ..] = level.area();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for py in 0..h.cast_signed() {
        for px in 0..w.cast_signed() {
            let mut grounds = Vec::with_capacity(4);
            for dz in 0..BLOCKS {
                for dx in 0..BLOCKS {
                    let (x, z) = (x1 + px * BLOCKS + dx, z1 + py * BLOCKS + dz);
                    if level.contains(x, z) {
                        grounds.push(ground(t, level, x, z));
                    }
                }
            }
            rgba.extend_from_slice(&pixel(&grounds));
        }
    }
    (w, h, rgba)
}

/// His arrow on the map, pointing north (up the map): white inside (`o`) and dark
/// around (`#`), like a vanilla map's player marker, so it reads on the black backdrop and on the
/// light floor. 8 x 8, so its middle is the middle of a 4 x 4 cell.
const ARROW_NORTH: [&str; 8] = [
    "...##...", //
    "..#oo#..", //
    "..#oo#..", //
    ".#oooo#.", //
    ".#oooo#.", //
    "#oooooo#", //
    "#oo##oo#", //
    ".##..##.", //
];
/// The same pointing north-east, drawn by hand: a 45° turn of a pixel picture is no picture.
const ARROW_NORTH_EAST: [&str; 8] = [
    "......#.", //
    "...###o#", //
    ".##ooo#.", //
    "#ooooo#.", //
    ".##ooo#.", //
    "...#o#..", //
    "...#o#..", //
    "....#...", //
];
/// The inside and the edge of an arrow, RGBA.
pub const ARROW_FILL: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
pub const ARROW_EDGE: [u8; 4] = [0x1c, 0x18, 0x10, 0xff];

/// One arrow: `b'o'` inside, `b'#'` its edge, `b'.'` see-through; row by row.
type Arrow = [[u8; 8]; 8];

fn arrow(rows: [&str; 8]) -> Arrow {
    let mut out = [[b'.'; 8]; 8];
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(row.len(), 8);
        out[y].copy_from_slice(row.as_bytes());
    }
    out
}

/// A quarter turn clockwise: the pixel `(x, y)` goes to `(7 - y, x)`.
fn quarter(a: &Arrow) -> Arrow {
    let mut out = [[b'.'; 8]; 8];
    for (y, row) in a.iter().enumerate() {
        for (x, p) in row.iter().enumerate() {
            out[x][7 - y] = *p;
        }
    }
    out
}

/// The eight arrows in the order of `tab_map_font::ARROWS` (north, then clockwise by 45°).
fn arrows() -> [Arrow; 8] {
    let (n, ne) = (arrow(ARROW_NORTH), arrow(ARROW_NORTH_EAST));
    let mut out = [n; 8];
    let (mut straight, mut slant) = (n, ne);
    for k in 0..4 {
        out[2 * k] = straight;
        out[2 * k + 1] = slant;
        straight = quarter(&straight);
        slant = quarter(&slant);
    }
    out
}

/// The arrow sheet (`pack/maps/arrows.png`): the eight arrows side by side, one 8 x 8 box each.
fn arrow_sheet() -> (u32, u32, Vec<u8>) {
    let all = arrows();
    let mut rgba = Vec::with_capacity(64 * 8 * 4);
    for y in 0..8 {
        for a in &all {
            for p in a[y] {
                rgba.extend_from_slice(&match p {
                    b'o' => ARROW_FILL,
                    b'#' => ARROW_EDGE,
                    _ => [0; 4],
                });
            }
        }
    }
    (64, 8, rgba)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

/// A whole 32-bit RGBA PNG (what the pack tool's fonts take), the same bytes every time.
fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let stride = (w * 4) as usize;
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    for row in rgba.chunks(stride) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).unwrap();
    let data = z.finish().unwrap();
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut head = Vec::new();
    head.extend_from_slice(&w.to_be_bytes());
    head.extend_from_slice(&h.to_be_bytes());
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &data);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn pack_file(rel: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("pack")
        .join(rel)
}

#[test]
fn a_pixel_keeps_thin_walls_and_shows_floor_beside_them() {
    use Ground::{Floor, Void, Wall, Water};
    assert_eq!(pixel(&[Wall, Wall, Floor, Floor]), WALL);
    assert_eq!(pixel(&[Wall, Floor, Floor, Floor]), FLOOR);
    assert_eq!(pixel(&[Water, Water, Floor, Void]), FLOOR);
    assert_eq!(pixel(&[Water, Wall, Void, Void]), WET);
    assert_eq!(pixel(&[Wall, Void, Void, Void]), WALL);
    assert_eq!(pixel(&[Void; 4]), [0; 4]);
    assert_eq!(pixel(&[]), [0; 4]);
}

#[test]
fn the_spawns_stand_on_floor_and_the_void_is_nothing() {
    let t = template();
    for level in Level::ALL {
        let spot = geom::level_spawn(level);
        let (x, _, z) = geom::block_of(spot.x, spot.y, spot.z);
        assert_eq!(
            ground(t, level, x, z),
            Ground::Floor,
            "{level:?} at {x} {z}"
        );
    }
    let [x1, z1, ..] = Level::L0.area();
    assert_eq!(ground(t, Level::L0, x1 - 20, z1 - 20), Ground::Void);
}

/// Every level's picture and backdrop are committed as the levels draw them now (the pack tool
/// takes them from `pack/maps`). With [`WRITE`] set, they are written instead.
#[test]
fn the_tab_map_pictures_are_what_the_levels_draw() {
    let write = std::env::var_os(WRITE).is_some();
    for level in Level::ALL {
        let (w, h, rgba) = picture(level);
        assert!(
            w <= 256 && h <= 256,
            "{level:?}: {w} x {h} (a backdrop is one glyph)"
        );
        let dark: Vec<u8> = DARK.repeat((w * h) as usize);
        for (name, bytes) in [
            (format!("maps/{}.png", level.id()), png(w, h, &rgba)),
            (format!("maps/{}_dark.png", level.id()), png(w, h, &dark)),
        ] {
            let path = pack_file(&name);
            if write {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, &bytes).unwrap();
            } else {
                let committed = std::fs::read(&path)
                    .unwrap_or_else(|e| panic!("{name}: {e} (run with {WRITE}=1)"));
                assert!(committed == bytes, "{name} is not what the level draws now");
            }
        }
        // Floor, walls and see-through all appear: a plan, not one colour.
        for colour in [FLOOR, WALL, [0; 4]] {
            assert!(
                rgba.chunks(4).any(|p| p == colour),
                "{level:?} has no {colour:?}"
            );
        }
    }
}

/// The game's copy of the font measurements (`pack/backrooms-demo-fonts.json`, read by
/// `tab_map_font`) is what the pack tool writes when it builds the pack from its description: the
/// build runs here into a folder of its own, with a copy of the last build's record.
#[test]
fn the_games_font_measurements_are_what_the_pack_build_writes() {
    let out = std::env::temp_dir().join(format!("backrooms-tab-map-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let record = out.join("record.json");
    std::fs::copy(pack_file("backrooms-demo-record.json"), &record).unwrap();
    let args = pack_convert::cli::Args {
        description: pack_file("backrooms-demo-pack.json"),
        root: pack_file(""),
        out: out.clone(),
        record,
    };
    let built = pack_convert::cli::build(&args);
    let written = std::fs::read(out.join("backrooms-demo-fonts.json"));
    let _ = std::fs::remove_dir_all(&out);
    assert!(built.is_ok(), "{built:?}");
    assert!(
        written.unwrap() == crate::tab_map_font::FONTS_JSON.as_bytes(),
        "pack/backrooms-demo-fonts.json is not what the pack build writes: build the pack and copy it"
    );
}

/// The arrow sheet is committed as the code draws it (`pack/maps/arrows.png`; with
/// [`WRITE`] set, it is written instead), and each arrow is a closed white shape in a dark edge
/// that points its own way.
#[test]
fn the_arrow_sheet_is_what_the_code_draws_and_each_arrow_points_its_way() {
    let (w, h, rgba) = arrow_sheet();
    assert_eq!(
        (w, h),
        (
            8 * crate::tab_map_font::ARROWS.len() as u32,
            crate::tab_map_font::ARROW as u32
        )
    );
    let bytes = png(w, h, &rgba);
    let path = pack_file("maps/arrows.png");
    if std::env::var_os(WRITE).is_some() {
        std::fs::write(&path, &bytes).unwrap();
    } else {
        let committed = std::fs::read(&path)
            .unwrap_or_else(|e| panic!("maps/arrows.png: {e} (run with {WRITE}=1)"));
        assert!(
            committed == bytes,
            "maps/arrows.png is not what the code draws now"
        );
    }
    let all = arrows();
    for (k, a) in all.iter().enumerate() {
        let at = |x: i32, y: i32| {
            if (0..8).contains(&x) && (0..8).contains(&y) {
                a[y as usize][x as usize]
            } else {
                b'.'
            }
        };
        let fill: Vec<(i32, i32)> = (0..8)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|&(x, y)| at(x, y) == b'o')
            .collect();
        assert!(fill.len() >= 10, "arrow {k} is a shape");
        // Closed: every white pixel touches only white or the dark edge, never see-through.
        for &(x, y) in &fill {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                assert_ne!(
                    at(x + dx, y + dy),
                    b'.',
                    "arrow {k}: an open edge at {x} {y}"
                );
            }
        }
        // It points its way: along it, the white comes to a narrower end in front than behind.
        // Twice the distance along `(dx, dy)` from the middle, whole numbers for every arrow.
        let (dx, dy) = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ][k];
        let along: Vec<i32> = fill
            .iter()
            .map(|&(x, y)| (2 * x - 7) * dx + (2 * y - 7) * dy)
            .collect();
        let (front, back) = (*along.iter().max().unwrap(), *along.iter().min().unwrap());
        let count = |v: i32| along.iter().filter(|a| **a == v).count();
        assert!(front >= -back, "arrow {k} reaches as far forward as back");
        assert!(
            count(front) < count(back),
            "arrow {k} has its point in front"
        );
        // Its middle is the box's middle: what reaches one side reaches the other within a pixel.
        let xs = fill.iter().map(|p| p.0);
        let (lo, hi) = (xs.clone().min().unwrap(), xs.max().unwrap());
        assert!((lo + hi - 7).abs() <= 1, "arrow {k}: {lo}..{hi}");
    }
    // Eight different arrows, the same shape every quarter turn.
    for (k, a) in all.iter().enumerate() {
        assert!(all[..k].iter().all(|b| b != a));
        assert_eq!(quarter(a), all[(k + 2) % 8]);
    }
}

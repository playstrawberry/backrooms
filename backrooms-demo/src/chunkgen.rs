//! The chunk generator's pure part: which fills one chunk needs to hold the template's blocks.
//!
//! Generation writes only into the chunk buffer the server hands over (`fill-cuboid`), so the
//! levels exist from the moment their chunks are generated, off the tick, with no build at play
//! time. Every chunk outside the templates stays empty (void), as in the original game.
//! Fills are merged into as few boxes as possible: each one is a call into the server.

use crate::build::{Template, level188, outskirts};
use crate::palette::AIR;

/// A box to fill in chunk-local X/Z and world Y, inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub x0: u8,
    pub z0: u8,
    pub x1: u8,
    pub z1: u8,
    pub y0: i32,
    pub y1: i32,
    pub block: u8,
}

/// The column runs (y0, y1, block) of every column of a chunk, air left out.
fn column_runs(template: &Template, chunk_x: i32, chunk_z: i32) -> Vec<Vec<(i32, i32, u8)>> {
    let mut columns = vec![Vec::new(); 256];
    for grid in template.grids() {
        let (gx0, gz0, gx1, gz1) = grid.world_box();
        let (cx0, cz0) = (chunk_x * 16, chunk_z * 16);
        if gx1 < cx0 || gx0 > cx0 + 15 || gz1 < cz0 || gz0 > cz0 + 15 {
            continue;
        }
        for lx in 0..16 {
            for lz in 0..16 {
                let (wx, wz) = (cx0 + lx, cz0 + lz);
                if wx < gx0 || wx > gx1 || wz < gz0 || wz > gz1 {
                    continue;
                }
                let column = grid.column(wx - grid.origin_x, wz - grid.origin_z);
                let runs = &mut columns[usize::try_from(lx * 16 + lz).unwrap_or(0)];
                let mut start = 0;
                while start < column.len() {
                    let block = column[start];
                    let mut end = start;
                    while end + 1 < column.len() && column[end + 1] == block {
                        end += 1;
                    }
                    if block != AIR {
                        let y = |i: usize| grid.min_y + i32::try_from(i).unwrap_or(0);
                        runs.push((y(start), y(end), block));
                    }
                    start = end + 1;
                }
            }
        }
    }
    // Level 0's outskirts: a pure function of each column, nothing stored (`build::outskirts`).
    let (cx0, cz0) = (chunk_x * 16, chunk_z * 16);
    for lx in 0..16 {
        for lz in 0..16 {
            let runs = outskirts::column(cx0 + lx, cz0 + lz);
            if !runs.is_empty() {
                columns[usize::try_from(lx * 16 + lz).unwrap_or(0)].extend(runs);
            }
            // Level 188, the city: the same, east of Level 4 (`build::level188`).
            let runs = level188::column(cx0 + lx, cz0 + lz);
            if !runs.is_empty() {
                columns[usize::try_from(lx * 16 + lz).unwrap_or(0)].extend(runs);
            }
        }
    }
    columns
}

/// The fills of one chunk: column runs merged into boxes, first along X, then along Z.
#[must_use]
pub fn chunk_fills(template: &Template, chunk_x: i32, chunk_z: i32) -> Vec<Fill> {
    let columns = column_runs(template, chunk_x, chunk_z);
    let mut keys: Vec<(i32, i32, u8)> = columns.iter().flatten().copied().collect();
    keys.sort_unstable();
    keys.dedup();
    let mut fills = Vec::new();
    for key in keys {
        let mut mask = [[false; 16]; 16];
        for (i, runs) in columns.iter().enumerate() {
            if runs.contains(&key) {
                mask[i / 16][i % 16] = true;
            }
        }
        for z in 0..16 {
            for x in 0..16 {
                if !mask[x][z] {
                    continue;
                }
                let mut x1 = x;
                while x1 + 1 < 16 && mask[x1 + 1][z] {
                    x1 += 1;
                }
                let mut z1 = z;
                while z1 + 1 < 16 && (x..=x1).all(|xx| mask[xx][z1 + 1]) {
                    z1 += 1;
                }
                for row in mask.iter_mut().take(x1 + 1).skip(x) {
                    for cell in row.iter_mut().take(z1 + 1).skip(z) {
                        *cell = false;
                    }
                }
                let byte = |v: usize| u8::try_from(v).unwrap_or(0);
                fills.push(Fill {
                    x0: byte(x),
                    z0: byte(z),
                    x1: byte(x1),
                    z1: byte(z1),
                    y0: key.0,
                    y1: key.1,
                    block: key.2,
                });
            }
        }
    }
    fills
}

/// The biome a chunk's generator sets: plains outside Level 37, and over Level 37 the colour of
/// its water: a warm sea over clean water, a swamp over murky water. Each is named by
/// the vanilla biome it looks like and is the game's own biome ([`ChunkBiome::id`]), so that no
/// music of Minecraft plays in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChunkBiome {
    Plains,
    WarmOcean,
    Swamp,
}

impl ChunkBiome {
    /// The game's own biome of this look, in its data pack ([`datapack`]): vanilla's climate and
    /// colours, and no music. A server that does not know it yet (the data pack is read at the next
    /// start) gets the vanilla biome instead.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Plains => "backrooms:rooms",
            Self::WarmOcean => "backrooms:clean_water",
            Self::Swamp => "backrooms:murky_water",
        }
    }
}

/// Every biome the generator sets but the city's.
pub const BIOMES: [ChunkBiome; 3] = [ChunkBiome::Plains, ChunkBiome::WarmOcean, ChunkBiome::Swamp];

/// The biomes of one chunk: one for the whole chunk (`fill`), and the cells of 4 x 4 columns
/// that differ from it, by their first column (chunk-local x, z). A biome is kept for a cell of
/// 4 x 4 x 4 blocks; each cell named here is set at every height of the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkBiomes {
    pub fill: ChunkBiome,
    pub cells: Vec<(u8, u8, ChunkBiome)>,
}

/// The biome of the cell that holds world column (x, z), from the map (`geom::water_biome_at`).
#[must_use]
pub fn biome_at(world_x: i32, world_z: i32) -> ChunkBiome {
    match crate::geom::water_biome_at(world_x, world_z) {
        None => ChunkBiome::Plains,
        Some(crate::geom::Water::Clean) => ChunkBiome::WarmOcean,
        Some(crate::geom::Water::Murky) => ChunkBiome::Swamp,
    }
}

/// The biomes of chunk (`chunk_x`, `chunk_z`): the most common cell biome fills the chunk, the
/// others are set cell by cell. A chunk outside Level 37 is one fill of plains.
#[must_use]
pub fn chunk_biomes(chunk_x: i32, chunk_z: i32) -> ChunkBiomes {
    let mut cells = Vec::with_capacity(16);
    for cx in (0..16_u8).step_by(4) {
        for cz in (0..16_u8).step_by(4) {
            let biome = biome_at(chunk_x * 16 + i32::from(cx), chunk_z * 16 + i32::from(cz));
            cells.push((cx, cz, biome));
        }
    }
    let count = |b: ChunkBiome| cells.iter().filter(|c| c.2 == b).count();
    let fill = [ChunkBiome::Plains, ChunkBiome::WarmOcean, ChunkBiome::Swamp]
        .into_iter()
        .max_by_key(|&b| count(b))
        .unwrap_or(ChunkBiome::Plains);
    cells.retain(|c| c.2 != fill);
    ChunkBiomes { fill, cells }
}

/// Level 188's own biome (`design/level-188.md`, "The air"): the night's red is the
/// sky's light. It comes with the game's data pack ([`datapack`]); the generator lays it over the
/// city's box.
pub const CITY_BIOME: &str = "backrooms:level_188";
/// The data pack's id (`plugin/backrooms-demo/backrooms` on the server).
pub const DATAPACK_ID: &str = "backrooms";

/// One file of the data pack that is also in the pack folder (`pack/<path>`).
macro_rules! pack_file {
    ($path:literal) => {
        ($path, include_str!(concat!("../pack/", $path)))
    };
}

/// The data pack's biomes, in vanilla's format (Java 26.3). The files in the pack folder are their
/// one source: the script registers them, and the pack build names each in the pack's
/// description, from which Bedrock gets the same colours.
const BIOME_FILES: [(&str, &str); 4] = [
    pack_file!("data/backrooms/worldgen/biome/level_188.json"),
    pack_file!("data/backrooms/worldgen/biome/rooms.json"),
    pack_file!("data/backrooms/worldgen/biome/clean_water.json"),
    pack_file!("data/backrooms/worldgen/biome/murky_water.json"),
];

/// The game's data pack: its `pack.mcmeta`, the city's biome and the generator's three
/// ([`BIOMES`]). The city's colours are `attributes` (`visual/sky_color`, `visual/fog_color`, and
/// `visual/sky_light_color`, by which the light map multiplies the sky's share of a place's light:
/// what the sky lights is red, what a lamp lights keeps the lamp's colour). The generator's three
/// have vanilla's climate and colours of the biome each looks like. No rain in the city, no mobs
/// anywhere.
///
/// No music of Minecraft anywhere in the game: a client chooses its background music by
/// the biome it stands in, so each of the game's biomes names no track (an empty
/// `audio/background_music` in place of the dimension's `music.game`) and turns the music's volume
/// to nothing (`audio/music_volume`: a track that began elsewhere fades out). A chunk made before
/// this keeps vanilla's biome and its music.
#[must_use]
pub fn datapack() -> Vec<(String, Vec<u8>)> {
    let mcmeta = r#"{
  "pack": {
    "description": "Backrooms: the game's biomes",
    "min_format": 88,
    "max_format": 999
  }
}
"#;
    std::iter::once(("pack.mcmeta", mcmeta))
        .chain(BIOME_FILES)
        .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
        .collect()
}

/// The part of chunk (`chunk_x`, `chunk_z`) inside the city's box (`level188::BOX`), chunk-local
/// `[x0, z0, x1, z1]`, both ends inside; `None` for a chunk outside it.
#[must_use]
pub fn city_part(chunk_x: i32, chunk_z: i32) -> Option<[u8; 4]> {
    let [bx0, bz0, bx1, bz1] = level188::BOX;
    let (x0, z0) = (chunk_x * 16, chunk_z * 16);
    let (lx0, lx1) = (bx0.max(x0) - x0, bx1.min(x0 + 15) - x0);
    let (lz0, lz1) = (bz0.max(z0) - z0, bz1.min(z0 + 15) - z0);
    if lx0 > lx1 || lz0 > lz1 {
        return None;
    }
    let byte = |v: i32| u8::try_from(v).ok();
    Some([byte(lx0)?, byte(lz0)?, byte(lx1)?, byte(lz1)?])
}

/// A box of columns of one chunk that takes one biome, chunk-local, both corners inside (the
/// whole height of the world).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BiomeBox {
    pub x0: u8,
    pub z0: u8,
    pub x1: u8,
    pub z1: u8,
    pub biome: &'static str,
}

/// The boxes the generator's biomes of chunk (`chunk_x`, `chunk_z`) come to, in the order
/// `generate_biomes` sets them: the whole chunk with its fill, then the city's box
/// ([`city_part`]) with [`CITY_BIOME`], then each cell of [`chunk_biomes`] as its 4 x 4 columns.
/// A later box overwrites an earlier one, so the order is part of the answer. The level
/// rebuild sets these on a chunk that was generated before its biomes were the game's
/// own.
#[must_use]
pub fn biome_boxes(chunk_x: i32, chunk_z: i32) -> Vec<BiomeBox> {
    let biomes = chunk_biomes(chunk_x, chunk_z);
    let mut boxes = Vec::with_capacity(2 + biomes.cells.len());
    boxes.push(BiomeBox {
        x0: 0,
        z0: 0,
        x1: 15,
        z1: 15,
        biome: biomes.fill.id(),
    });
    if let Some([x0, z0, x1, z1]) = city_part(chunk_x, chunk_z) {
        boxes.push(BiomeBox {
            x0,
            z0,
            x1,
            z1,
            biome: CITY_BIOME,
        });
    }
    for (x, z, b) in biomes.cells {
        boxes.push(BiomeBox {
            x0: x,
            z0: z,
            x1: x + 3,
            z1: z + 3,
            biome: b.id(),
        });
    }
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Level;

    /// The city's biome covers its box exactly, column by column, and nothing else.
    #[test]
    fn the_city_biome_covers_the_citys_box_and_nothing_else() {
        let [bx0, bz0, bx1, bz1] = level188::BOX;
        let inside = |x: i32, z: i32| x >= bx0 && x <= bx1 && z >= bz0 && z <= bz1;
        for cx in (bx0 >> 4) - 2..=(bx1 >> 4) + 2 {
            for cz in (bz0 >> 4) - 2..=(bz1 >> 4) + 2 {
                let part = city_part(cx, cz);
                for lx in 0..16_u8 {
                    for lz in 0..16_u8 {
                        let (x, z) = (cx * 16 + i32::from(lx), cz * 16 + i32::from(lz));
                        let ours = part.is_some_and(|[x0, z0, x1, z1]| {
                            (x0..=x1).contains(&lx) && (z0..=z1).contains(&lz)
                        });
                        assert_eq!(ours, inside(x, z), "{x} {z}");
                    }
                }
            }
        }
        // A biome is kept per 4 x 4 x 4 cell: the box's edges lie on the cells' edges.
        assert_eq!((bx0 % 4, bz0.rem_euclid(4)), (0, 0));
        assert_eq!(((bx1 + 1) % 4, (bz1 + 1).rem_euclid(4)), (0, 0));
        // Level 37's water biomes lie elsewhere.
        for (x, z) in [(bx0, bz0), (bx1, bz1), ((bx0 + bx1) / 2, (bz0 + bz1) / 2)] {
            assert_eq!(biome_at(x, z), ChunkBiome::Plains);
        }
    }

    /// The data pack holds the city's biome with the design's three colours, the
    /// climate the server needs, and a `pack.mcmeta`; only files a plugin may register.
    #[test]
    fn the_data_pack_holds_the_citys_biome() {
        let files = datapack();
        let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [
                "pack.mcmeta",
                "data/backrooms/worldgen/biome/level_188.json",
                "data/backrooms/worldgen/biome/rooms.json",
                "data/backrooms/worldgen/biome/clean_water.json",
                "data/backrooms/worldgen/biome/murky_water.json"
            ]
        );
        let biome = String::from_utf8(files[1].1.clone()).unwrap();
        for line in [
            r##""minecraft:visual/sky_color": "#0f0303""##,
            r##""minecraft:visual/fog_color": "#1c0606""##,
            r##""minecraft:visual/sky_light_color": "#ff473d""##,
            r#""has_precipitation": false"#,
            r#""temperature": 0.8"#,
            r#""downfall": 0.0"#,
        ] {
            assert!(biome.contains(line), "{line}");
        }
        assert_eq!(biome.matches('{').count(), biome.matches('}').count());
        let id = DATAPACK_ID;
        assert!(
            id.len() <= 64
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c))
        );
        for (path, _) in &files {
            assert!(path == "pack.mcmeta" || path.starts_with("data/"));
            assert_eq!(path.to_lowercase(), *path);
        }
    }

    /// No biome of the game names a track of Minecraft's music, and each turns the
    /// music's volume to nothing; the generator's three keep the water and the sky of the vanilla
    /// biome they stand in for, so nothing looks different.
    #[test]
    fn no_biome_of_the_game_plays_minecrafts_music() {
        let files = datapack();
        let biomes: Vec<(&str, String)> = files
            .iter()
            .filter(|(p, _)| p.contains("/worldgen/biome/"))
            .map(|(p, b)| (p.as_str(), String::from_utf8(b.clone()).unwrap()))
            .collect();
        assert_eq!(biomes.len(), 1 + BIOMES.len(), "the city's and the generator's");
        for (path, text) in &biomes {
            assert!(
                text.contains(r#""minecraft:audio/background_music": {}"#),
                "{path}"
            );
            assert!(text.contains(r#""minecraft:audio/music_volume": 0.0"#), "{path}");
            assert!(!text.contains("minecraft:music."), "{path} names a track");
            assert_eq!(text.matches('{').count(), text.matches('}').count(), "{path}");
            assert_eq!(text.matches('[').count(), text.matches(']').count(), "{path}");
            assert!(!text.contains(",\n  }") && !text.contains(",\n}"), "{path}");
        }
        let file = |b: ChunkBiome| {
            let name = b.id().strip_prefix("backrooms:").unwrap();
            &biomes
                .iter()
                .find(|(p, _)| p.ends_with(&format!("/{name}.json")))
                .unwrap()
                .1
        };
        for (biome, water, sky) in [
            (ChunkBiome::Plains, "#3f76e4", "#78a7ff"),
            (ChunkBiome::WarmOcean, "#43d5ee", "#7ba4ff"),
            (ChunkBiome::Swamp, "#617b64", "#78a7ff"),
        ] {
            let text = file(biome);
            assert!(text.contains(&format!(r#""water_color": "{water}""#)), "{biome:?}");
            assert!(
                text.contains(&format!(r#""minecraft:visual/sky_color": "{sky}""#)),
                "{biome:?}"
            );
        }
        assert!(file(ChunkBiome::Swamp).contains(r#""grass_color_modifier": "swamp""#));
        assert!(file(ChunkBiome::WarmOcean).contains(r##""minecraft:visual/water_fog_color": "#041f33""##));
        // Three ids of their own, none of them vanilla's.
        let ids: std::collections::HashSet<&str> = BIOMES.iter().map(|b| b.id()).collect();
        assert_eq!(ids.len(), BIOMES.len());
        assert!(ids.iter().all(|id| id.starts_with("backrooms:")));
        assert!(!ids.contains(CITY_BIOME));
    }

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    /// Applying the fills of every chunk to an empty world gives back every grid block for block.
    #[test]
    fn the_fills_reproduce_the_template_exactly() {
        let t = template();
        let mut world: std::collections::HashMap<(i32, i32, i32), u8> =
            std::collections::HashMap::new();
        for cx in -15..45 {
            for cz in -22..19 {
                for f in chunk_fills(t, cx, cz) {
                    for x in f.x0..=f.x1 {
                        for z in f.z0..=f.z1 {
                            for y in f.y0..=f.y1 {
                                let key = (cx * 16 + i32::from(x), y, cz * 16 + i32::from(z));
                                assert!(
                                    world.insert(key, f.block).is_none(),
                                    "two fills overlap at {key:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
        let mut solid = 0;
        for g in t.grids() {
            for x in 0..g.width {
                for z in 0..g.length {
                    for y in g.min_y..g.min_y + g.height {
                        let b = g.get(x, y, z);
                        let got = world
                            .get(&(g.origin_x + x, y, g.origin_z + z))
                            .copied()
                            .unwrap_or(AIR);
                        assert_eq!(got, b, "at {} {y} {}", g.origin_x + x, g.origin_z + z);
                        solid += usize::from(b != AIR);
                    }
                }
            }
        }
        let [x1, z1, x2, z2] = outskirts::BOX;
        for x in x1..=x2 {
            for z in z1..=z2 {
                for y in crate::geom::BUILD_MIN_Y..=crate::geom::BUILD_MAX_Y {
                    let b = outskirts::block(x, y, z);
                    if outskirts::contains(x, z) {
                        assert_eq!(
                            world.get(&(x, y, z)).copied().unwrap_or(AIR),
                            b,
                            "{x} {y} {z}"
                        );
                        solid += usize::from(b != AIR);
                    }
                }
            }
        }
        assert_eq!(
            world.len(),
            solid,
            "nothing written outside the templates and the outskirts"
        );
    }

    /// The outskirts' chunks hold exactly the outskirts' blocks.
    #[test]
    fn the_fills_reproduce_the_outskirts() {
        let t = template();
        for (cx, cz) in [(-5, 3), (-14, -7), (3, -6), (0, 11), (10, 17), (-1, -1)] {
            let mut got = std::collections::HashMap::new();
            for f in chunk_fills(t, cx, cz) {
                for x in f.x0..=f.x1 {
                    for z in f.z0..=f.z1 {
                        for y in f.y0..=f.y1 {
                            got.insert((i32::from(x), y, i32::from(z)), f.block);
                        }
                    }
                }
            }
            for x in 0..16 {
                for z in 0..16 {
                    for y in crate::geom::BUILD_MIN_Y..=crate::geom::BUILD_MAX_Y {
                        let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                        let want = t.block_at(wx, y, wz);
                        assert_eq!(
                            got.get(&(x, y, z)).copied().unwrap_or(AIR),
                            want,
                            "{wx} {y} {wz}"
                        );
                    }
                }
            }
        }
        assert_eq!(
            t.block_at(-100, crate::geom::FLOOR_Y, 50),
            crate::palette::YELLOW_CONCRETE
        );
    }

    #[test]
    fn chunks_outside_every_level_are_empty() {
        let t = template();
        assert!(chunk_fills(t, 100, 100).is_empty());
        assert!(
            chunk_fills(t, 11, 0).is_empty(),
            "the gap between Level 0 and Level 37"
        );
        assert!(
            chunk_fills(t, 0, -9).is_empty(),
            "north of Level 0's outskirts, south of reality"
        );
        assert!(!chunk_fills(t, 5, -21).is_empty(), "the office");
        assert_eq!(
            crate::build::outskirts::block(80, crate::geom::FLOOR_Y, -36),
            crate::palette::YELLOW_CONCRETE,
            "where the office stood before FIX1: the outskirts now"
        );
        assert!(!chunk_fills(t, Level::L37.min_x() / 16, 0).is_empty());
        assert!(!chunk_fills(t, -5, 3).is_empty(), "the outskirts, west");
        assert!(!chunk_fills(t, 3, -6).is_empty(), "the outskirts, north");
        assert!(!chunk_fills(t, 3, 16).is_empty(), "the outskirts, south");
        assert!(
            chunk_fills(t, -15, 3).is_empty(),
            "west of Level 0's outer wall"
        );
    }

    /// A measurement: `cargo test --release --lib -- --ignored --nocapture measure_generation`.
    /// Every chunk's fills, timed; then Level 0's core and outskirts apart.
    #[test]
    #[ignore = "measurement, run by hand"]
    fn measure_generation() {
        let t = template();
        let start = std::time::Instant::now();
        let (mut chunks, mut fills, mut max) = (0, 0, 0);
        for cx in -15..46 {
            for cz in -22..19 {
                let n = chunk_fills(t, cx, cz).len();
                if n > 0 {
                    chunks += 1;
                    fills += n;
                    max = max.max(n);
                }
            }
        }
        let elapsed = start.elapsed();
        println!(
            "chunks with blocks: {chunks}, fills: {fills} (mean {:.1}, max {max})",
            fills as f64 / chunks as f64
        );
        println!(
            "time to compute every chunk's fills: {elapsed:?} ({:?} per chunk)",
            elapsed / chunks
        );
        let [x1, z1, x2, z2] = crate::build::outskirts::BOX;
        for (name, core) in [("Level 0's core", true), ("Level 0's outskirts", false)] {
            let list: Vec<(i32, i32)> = (x1.div_euclid(16)..=x2.div_euclid(16))
                .flat_map(|cx| (z1.div_euclid(16)..=z2.div_euclid(16)).map(move |cz| (cx, cz)))
                .filter(|&(cx, cz)| {
                    let inside = (0..16).all(|x| {
                        (0..16).all(|z| crate::build::outskirts::in_core(cx * 16 + x, cz * 16 + z))
                    });
                    inside == core
                })
                .collect();
            let start = std::time::Instant::now();
            let mut fills = 0;
            for _ in 0..20 {
                for &(cx, cz) in &list {
                    fills += chunk_fills(t, cx, cz).len();
                }
            }
            let per = start.elapsed() / (20 * u32::try_from(list.len()).unwrap());
            println!(
                "{name}: {} chunks, {:.1} fills per chunk, {per:?} per chunk",
                list.len(),
                fills as f64 / (20.0 * list.len() as f64)
            );
        }
    }

    /// Every water column gets the same biome from its chunk's fill and from the recovery
    /// rule. Check the mixed cells at the Twin Pools and the Last Bath's special basin.
    #[test]
    fn level37_recovery_matches_chunk_water_biomes() {
        use crate::geom::{FLOOR_Y, L37_BASIN, Water, is_l37_dangerous_water, l37};

        let maps = l37();
        let (x0, z0) = (Level::L37.min_x(), Level::L37.min_z());
        let mut recoverable = 0;
        let mut mixed = 0;
        let mut basin = 0;
        for cx in (x0 >> 4)..=(Level::L37.max_x() >> 4) {
            for cz in (z0 >> 4)..=(Level::L37.max_z() >> 4) {
                let biomes = chunk_biomes(cx, cz);
                for lx in 0..16 {
                    for lz in 0..16 {
                        let (wx, wz) = (cx * 16 + lx, cz * 16 + lz);
                        let cell = biomes
                            .cells
                            .iter()
                            .find(|c| (i32::from(c.0), i32::from(c.1)) == (lx & !3, lz & !3));
                        let biome = cell.map_or(biomes.fill, |c| c.2);
                        assert_eq!(biome, biome_at(wx, wz), "{wx} {wz}");
                        let (x, z) = (wx - x0, wz - z0);
                        let y = maps.bed_y(x, z);
                        let recovers = is_l37_dangerous_water(wx, FLOOR_Y, wz);
                        match maps.water(x, z) {
                            Some(Water::Clean) => {
                                assert_eq!(biome, ChunkBiome::WarmOcean, "{wx} {wz}");
                                assert!(!recovers, "{wx} {wz}");
                            }
                            Some(Water::Murky) => {
                                let [bx0, bz0, bx1, bz1] = L37_BASIN;
                                let at_basin = (bx0..=bx1).contains(&x) && (bz0..=bz1).contains(&z);
                                if at_basin {
                                    basin += 1;
                                    assert_eq!(biome, ChunkBiome::Swamp, "basin");
                                } else if biome == ChunkBiome::WarmOcean {
                                    mixed += 1;
                                }
                                assert_eq!(
                                    recovers,
                                    !at_basin && biome == ChunkBiome::Swamp,
                                    "{wx} {wz}"
                                );
                                recoverable += usize::from(recovers);
                            }
                            None => assert!(!recovers, "{wx} {wz}"),
                        }
                        assert!(!is_l37_dangerous_water(wx, y, wz), "pool bed");
                        assert!(!is_l37_dangerous_water(wx, FLOOR_Y + 1, wz), "above water");
                    }
                }
            }
        }
        assert_eq!(basin, 49);
        assert!(mixed > 0 && recoverable > 5_000);
        let swimming = |x: i32, z: i32| {
            crate::survival::in_dirty_water((f64::from(x0 + x) + 0.5, 63.5, f64::from(z) + 0.5))
        };
        for (x, z) in [(127, 130), (128, 130), (129, 130), (131, 130), (228, 22)] {
            assert!(!swimming(x, z), "clean edge or basin at {x} {z}");
        }
        for (x, z) in [(79, 45), (80, 45), (132, 130)] {
            assert!(swimming(x, z), "murky water at {x} {z}");
        }
    }

    /// The boxes the rebuild sets, painted in order on a chunk's 16 x 16 columns, give
    /// every column the biome `generate_biomes` gives it: the chunk's fill, the city's biome on a
    /// column of the city, then the 4 x 4 cells that differ (rules written out here from
    /// `chunk_biomes` and the city's bounds, not from the boxes). Chunks of each kind: outside
    /// every level, Level 37 with clean and with murky water, in the city (its box ends on chunk
    /// borders, so no chunk is half in it) and beside it.
    #[test]
    fn biome_boxes_set_what_the_generator_sets() {
        let [bx0, bz0, bx1, bz1] = level188::BOX;
        let (l37x, l37z) = (Level::L37.min_x() >> 4, Level::L37.min_z() >> 4);
        let (l37x1, l37z1) = (Level::L37.max_x() >> 4, Level::L37.max_z() >> 4);
        let mut chunks = vec![(0, 0), (1000, -1000), (-7, 400)];
        for cx in l37x - 1..=l37x1 + 1 {
            for cz in l37z - 1..=l37z1 + 1 {
                chunks.push((cx, cz));
            }
        }
        for cx in (bx0 >> 4) - 1..=(bx1 >> 4) + 1 {
            for cz in (bz0 >> 4) - 1..=(bz1 >> 4) + 1 {
                chunks.push((cx, cz));
            }
        }
        // What was met: [outside, clean fill, murky fill, murky cells, clean cells, city].
        let mut met = [0_u32; 6];
        for (cx, cz) in chunks {
            let mut grid = [[""; 16]; 16];
            for b in biome_boxes(cx, cz) {
                assert!(
                    b.x0 <= b.x1 && b.z0 <= b.z1 && b.x1 < 16 && b.z1 < 16,
                    "{cx} {cz}"
                );
                for x in b.x0..=b.x1 {
                    for z in b.z0..=b.z1 {
                        grid[usize::from(x)][usize::from(z)] = b.biome;
                    }
                }
            }
            let biomes = chunk_biomes(cx, cz);
            let city = city_part(cx, cz);
            for lx in 0..16_u8 {
                for lz in 0..16_u8 {
                    // `generate_biomes`: the fill, the city over its columns, then the cells.
                    let mut want = biomes.fill.id();
                    if level188::contains(cx * 16 + i32::from(lx), cz * 16 + i32::from(lz)) {
                        want = CITY_BIOME;
                    }
                    if let Some(c) = biomes
                        .cells
                        .iter()
                        .find(|c| (c.0, c.1) == (lx & !3, lz & !3))
                    {
                        want = c.2.id();
                    }
                    assert_eq!(
                        grid[usize::from(lx)][usize::from(lz)],
                        want,
                        "{cx} {cz} {lx} {lz}"
                    );
                }
            }
            match (biomes.fill, city) {
                (_, Some(_)) => met[5] += 1,
                (ChunkBiome::WarmOcean, None) => met[1] += 1,
                (ChunkBiome::Swamp, None) => met[2] += 1,
                (ChunkBiome::Plains, None) if biomes.cells.is_empty() => met[0] += 1,
                (ChunkBiome::Plains, None) => {}
            }
            if biomes.cells.iter().any(|c| c.2 == ChunkBiome::Swamp) {
                met[3] += 1;
            }
            if biomes.cells.iter().any(|c| c.2 == ChunkBiome::WarmOcean) {
                met[4] += 1;
            }
        }
        assert!(
            met.iter().all(|n| *n > 0),
            "every kind of chunk was met: {met:?}"
        );
        // A chunk outside every level is one box of plains, the game's own.
        assert_eq!(
            biome_boxes(1000, -1000),
            vec![BiomeBox {
                x0: 0,
                z0: 0,
                x1: 15,
                z1: 15,
                biome: ChunkBiome::Plains.id()
            }]
        );
    }
}

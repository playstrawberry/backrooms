//! Pictures of the built maps for the design work, without a window: top views (the ceiling cut
//! away, coloured by block, water blue by depth, lights marked, a scale), reachability views (a
//! walk from a start: reached floor green, the rest red) and walking views (a small ray caster at a
//! player's eye). Test-only; the shot lists of the levels are in `build::pictures`.
//!
//! A [`Stage`] is a box of a world taken through any `Fn(x, y, z) -> palette index`, with its
//! light worked out the way the game does it: block light floods from the light blocks and falls
//! by one a block, sky light comes down every column that is open above and spreads the same way.
//! [`take`] writes the pictures as PNG files into the folder the environment variable
//! [`OUT`] names.
//!
//! What the walking views show and what they leave out: the blocks the pack retextures wear the
//! pack's own PNGs (`palette::RETEXTURES`, `pack/textures/block`); every other block is one flat
//! stand-in colour ([`STAND_INS`]) with a darker edge; slabs, stairs, carpets, doors, levers and
//! the like are plain boxes of their size; glass and water are tinted layers. Display entities
//! (the props), particles, players and the packet-made blocks of a party are not drawn, except the
//! turned boxes a picture puts on its stage ([`Solid`]): Level 188's figures as plain boxes, and its
//! things as the game draws them, the boxes of our own item models with their pictures
//! ([`model_solids`]).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::too_many_lines
)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::palette;

/// The environment variable that names the folder the pictures are written into.
pub const OUT: &str = "BACKROOMS_PICTURES_OUT";
/// The size of a walking view.
pub const VIEW: (usize, usize) = (960, 540);
/// The vertical field of view of a walking view, in degrees (the game's default).
pub const FOV: f64 = 70.0;
/// The height of a player's eye above his feet.
pub const EYE: f64 = 1.62;
/// The largest file a picture may be, in bytes (see [`Image::save`]).
pub const MAX_FILE: usize = 590_000;

// ------------------------------------------------------------------ the image

/// A picture: 8-bit RGB, rows from the top.
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
}

/// The 5 x 7 letters of the captions: capitals, digits and a few signs (small letters are drawn
/// as capitals). Each row is five bits, the left pixel the highest.
const FONT: &[(char, [u8; 7])] = &[
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
    ('3', [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E]),
    ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
    ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C]),
    ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('B', [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E]),
    ('C', [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E]),
    ('D', [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E]),
    ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
    ('F', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10]),
    ('G', [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F]),
    ('H', [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('I', [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('J', [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C]),
    ('K', [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11]),
    ('L', [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F]),
    ('M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
    ('N', [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
    ('O', [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
    ('Q', [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D]),
    ('R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
    ('S', [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E]),
    ('T', [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04]),
    ('U', [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('V', [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04]),
    ('W', [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11]),
    ('X', [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11]),
    ('Y', [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04]),
    ('Z', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F]),
    ('-', [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00]),
    ('.', [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C]),
    (',', [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08]),
    (':', [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00]),
    (';', [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x04, 0x08]),
    ('=', [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00]),
    ('/', [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10]),
    ('(', [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02]),
    (')', [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08]),
    ('[', [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E]),
    (']', [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E]),
    ('_', [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F]),
    ('+', [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00]),
];

impl Image {
    #[must_use]
    pub fn new(w: usize, h: usize, fill: [u8; 3]) -> Self {
        let mut rgb = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            rgb.extend_from_slice(&fill);
        }
        Self { w, h, rgb }
    }

    pub fn put(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 3;
            self.rgb[i..i + 3].copy_from_slice(&c);
        }
    }

    #[must_use]
    pub fn get(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// Mixes `c` over the pixel, `a` of it (0 to 1).
    pub fn blend(&mut self, x: i64, y: i64, c: [u8; 3], a: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let old = self.get(x as usize, y as usize);
            let mix = |o: u8, n: u8| (f32::from(o) * (1.0 - a) + f32::from(n) * a).round() as u8;
            self.put(
                x,
                y,
                [mix(old[0], c[0]), mix(old[1], c[1]), mix(old[2], c[2])],
            );
        }
    }

    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }

    /// The width of a text in pixels at a scale.
    #[must_use]
    pub fn text_width(text: &str, scale: i64) -> i64 {
        text.chars().count() as i64 * 6 * scale
    }

    /// Draws a text, its top left at (x, y).
    pub fn text(&mut self, x: i64, y: i64, scale: i64, text: &str, c: [u8; 3]) {
        for (n, ch) in text.chars().enumerate() {
            let ch = ch.to_ascii_uppercase();
            let Some((_, rows)) = FONT.iter().find(|(f, _)| *f == ch) else {
                continue;
            };
            let left = x + n as i64 * 6 * scale;
            for (r, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10 >> col) != 0 {
                        self.rect(left + col * scale, y + r as i64 * scale, scale, scale, c);
                    }
                }
            }
        }
    }

    /// A text on a dark plate, so that it reads on any picture.
    pub fn label(&mut self, x: i64, y: i64, scale: i64, text: &str) {
        let (w, h) = (Self::text_width(text, scale) + 2 * scale, 9 * scale);
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, [0, 0, 0], 0.6);
            }
        }
        self.text(x + scale, y + scale, scale, text, [255, 255, 255]);
    }

    /// The picture as a PNG file's bytes.
    #[must_use]
    pub fn png(&self) -> Vec<u8> {
        let stride = self.w * 3;
        let mut raw = Vec::with_capacity((stride + 1) * self.h);
        let zero = vec![0_u8; stride];
        let mut best = vec![0_u8; stride];
        let mut tried = vec![0_u8; stride];
        for y in 0..self.h {
            let row = &self.rgb[y * stride..(y + 1) * stride];
            let up = if y == 0 {
                &zero[..]
            } else {
                &self.rgb[(y - 1) * stride..y * stride]
            };
            let (mut kind, mut score) = (0_u8, u64::MAX);
            for k in 0..5_u8 {
                for i in 0..stride {
                    let a = if i >= 3 { row[i - 3] } else { 0 };
                    let b = up[i];
                    let c = if i >= 3 { up[i - 3] } else { 0 };
                    let predicted = match k {
                        0 => 0,
                        1 => a,
                        2 => b,
                        3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                        _ => paeth(a, b, c),
                    };
                    tried[i] = row[i].wrapping_sub(predicted);
                }
                let s: u64 = tried
                    .iter()
                    .map(|&v| u64::from(v.min(v.wrapping_neg())))
                    .sum();
                if s < score {
                    score = s;
                    kind = k;
                    std::mem::swap(&mut best, &mut tried);
                }
            }
            raw.push(kind);
            raw.extend_from_slice(&best);
        }
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(&raw).unwrap();
        let data = z.finish().unwrap();
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut head = Vec::new();
        head.extend_from_slice(&(self.w as u32).to_be_bytes());
        head.extend_from_slice(&(self.h as u32).to_be_bytes());
        head.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(&mut out, *b"IHDR", &head);
        chunk(&mut out, *b"IDAT", &data);
        chunk(&mut out, *b"IEND", &[]);
        out
    }

    /// Writes the picture as a PNG file (its folder is made if it is missing). A file over
    /// [`MAX_FILE`] is written with its colours rounded, a bit a channel at a time, until it fits:
    /// the pictures are kept in git and shown to reviewers.
    pub fn save(&self, path: &Path) {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).unwrap();
        }
        let mut bytes = self.png();
        let mut bits = 8_u32;
        while bytes.len() > MAX_FILE && bits > 4 {
            bits -= 1;
            let drop = 8 - bits;
            let rounded = Self {
                w: self.w,
                h: self.h,
                rgb: self
                    .rgb
                    .iter()
                    .map(|&v| {
                        let top = v >> drop << drop;
                        top | (top >> bits)
                    })
                    .collect(),
            };
            bytes = rounded.png();
        }
        std::fs::write(path, bytes).unwrap();
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (ia, ib, ic) = (i32::from(a), i32::from(b), i32::from(c));
    let p = ia + ib - ic;
    let (pa, pb, pc) = ((p - ia).abs(), (p - ib).abs(), (p - ic).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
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

fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A texture of the pack: RGBA, rows from the top.
pub struct Texture {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<[u8; 4]>,
}

impl Texture {
    pub(crate) fn mean(&self) -> [f32; 3] {
        let mut sum = [0.0_f32; 3];
        for p in &self.rgba {
            for (s, v) in sum.iter_mut().zip(p) {
                *s += f32::from(*v) / 255.0;
            }
        }
        let n = self.rgba.len().max(1) as f32;
        [sum[0] / n, sum[1] / n, sum[2] / n]
    }

    fn at(&self, u: f64, v: f64) -> [f32; 3] {
        let p = self.pixel(u, v);
        [
            f32::from(p[0]) / 255.0,
            f32::from(p[1]) / 255.0,
            f32::from(p[2]) / 255.0,
        ]
    }

    /// The pixel at (u, v), both 0..1 from the top left.
    fn pixel(&self, u: f64, v: f64) -> [u8; 4] {
        let x = ((u.max(0.0) * self.w as f64) as usize).min(self.w - 1);
        let y = ((v.max(0.0) * self.h as f64) as usize).min(self.h - 1);
        self.rgba[y * self.w + x]
    }
}

/// Reads a PNG file's bytes: eight bits a channel, not interlaced (what the pack's textures are).
#[must_use]
pub fn decode_png(bytes: &[u8]) -> Option<Texture> {
    if bytes.get(..8)? != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        return None;
    }
    let (mut w, mut h, mut kind) = (0_usize, 0_usize, 0_u8);
    let (mut colours, mut alphas, mut packed) = (Vec::new(), Vec::new(), Vec::new());
    let mut at = 8;
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().ok()?) as usize;
        let name = &bytes[at + 4..at + 8];
        let data = bytes.get(at + 8..at + 8 + len)?;
        match name {
            b"IHDR" => {
                w = u32::from_be_bytes(data.get(0..4)?.try_into().ok()?) as usize;
                h = u32::from_be_bytes(data.get(4..8)?.try_into().ok()?) as usize;
                kind = *data.get(9)?;
                if *data.get(8)? != 8 || *data.get(12)? != 0 {
                    return None;
                }
            }
            b"PLTE" => colours = data.to_vec(),
            b"tRNS" => alphas = data.to_vec(),
            b"IDAT" => packed.extend_from_slice(data),
            _ => {}
        }
        at += 12 + len;
    }
    let channels = match kind {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => return None,
    };
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&packed[..])
        .read_to_end(&mut raw)
        .ok()?;
    let stride = w * channels;
    if w == 0 || raw.len() < (stride + 1) * h {
        return None;
    }
    let mut rows = vec![0_u8; stride * h];
    for y in 0..h {
        let filter = raw[y * (stride + 1)];
        for i in 0..stride {
            let a = if i >= channels {
                rows[y * stride + i - channels]
            } else {
                0
            };
            let b = if y > 0 { rows[(y - 1) * stride + i] } else { 0 };
            let c = if y > 0 && i >= channels {
                rows[(y - 1) * stride + i - channels]
            } else {
                0
            };
            let predicted = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => paeth(a, b, c),
                _ => return None,
            };
            rows[y * stride + i] = raw[y * (stride + 1) + 1 + i].wrapping_add(predicted);
        }
    }
    let rgba = rows
        .chunks(channels)
        .map(|p| match kind {
            0 => [p[0], p[0], p[0], 255],
            4 => [p[0], p[0], p[0], p[1]],
            2 => [p[0], p[1], p[2], 255],
            6 => [p[0], p[1], p[2], p[3]],
            _ => {
                let i = usize::from(p[0]);
                let c = colours.get(i * 3..i * 3 + 3).unwrap_or(&[255, 0, 255]);
                [c[0], c[1], c[2], alphas.get(i).copied().unwrap_or(255)]
            }
        })
        .collect();
    Some(Texture { w, h, rgba })
}

// ------------------------------------------------------------------ how a block looks

/// The stand-in colour of every vanilla block the pictures know by name. A block that is not
/// here gets a colour from the colour or wood in its name, or grey ([`stand_in`]); add a line
/// when a level uses a new block.
pub const STAND_INS: &[(&str, [u8; 3])] = &[
    ("yellow_terracotta", [186, 133, 35]),
    ("yellow_wool", [249, 198, 40]),
    ("yellow_concrete", [241, 175, 21]),
    ("ochre_froglight", [250, 240, 180]),
    ("verdant_froglight", [215, 245, 205]),
    ("pearlescent_froglight", [248, 240, 240]),
    ("lodestone", [119, 120, 123]),
    ("quartz_block", [236, 230, 223]),
    ("smooth_quartz", [236, 230, 223]),
    ("quartz_pillar", [235, 230, 224]),
    ("quartz_bricks", [235, 229, 222]),
    ("chiseled_quartz_block", [232, 227, 217]),
    ("white_concrete", [207, 213, 214]),
    ("dark_prismarine", [52, 92, 76]),
    ("prismarine", [99, 156, 151]),
    ("water", [50, 95, 200]),
    ("light_blue_concrete", [36, 137, 199]),
    ("sea_lantern", [200, 225, 215]),
    ("gray_concrete", [55, 58, 62]),
    ("light_gray_terracotta", [135, 107, 98]),
    ("gray_terracotta", [58, 42, 36]),
    ("smooth_stone", [159, 159, 159]),
    ("glowstone", [235, 195, 120]),
    ("polished_andesite", [132, 135, 134]),
    ("light_gray_concrete", [125, 125, 115]),
    ("barrel", [135, 101, 58]),
    ("bookshelf", [117, 95, 60]),
    ("chiseled_bookshelf", [170, 140, 90]),
    ("cauldron", [74, 73, 74]),
    ("iron_block", [220, 220, 220]),
    ("iron_trapdoor", [203, 202, 202]),
    ("iron_door", [194, 194, 194]),
    ("iron_bars", [137, 139, 136]),
    ("iron_chain", [51, 58, 74]),
    ("cobweb", [229, 233, 234]),
    ("polished_tuff", [98, 104, 100]),
    ("redstone_lamp", [95, 55, 30]),
    ("respawn_anchor", [40, 24, 60]),
    ("calcite", [223, 224, 220]),
    ("lever", [110, 93, 67]),
    ("crafting_table", [120, 86, 55]),
    ("furnace", [110, 110, 110]),
    ("lectern", [160, 125, 75]),
    ("cartography_table", [72, 50, 34]),
    ("magma_block", [142, 63, 32]),
    ("anvil", [68, 68, 68]),
    ("chipped_anvil", [68, 68, 68]),
    ("damaged_anvil", [68, 68, 68]),
    ("lantern", [230, 190, 110]),
    ("potted_dead_bush", [124, 79, 45]),
    ("tinted_glass", [44, 39, 46]),
    ("glass", [200, 222, 232]),
    ("white_stained_glass", [240, 244, 246]),
    ("smooth_quartz_slab", [236, 230, 223]),
    ("glass_pane", [200, 222, 232]),
    ("composter", [112, 70, 32]),
    ("smooth_sandstone", [223, 214, 170]),
    ("smooth_sandstone_stairs", [223, 214, 170]),
    ("smooth_sandstone_slab", [223, 214, 170]),
    ("black_glazed_terracotta", [68, 30, 32]),
    ("green_glazed_terracotta", [117, 142, 67]),
    ("cyan_glazed_terracotta", [52, 119, 125]),
    ("blue_glazed_terracotta", [47, 65, 139]),
    ("polished_andesite_stairs", [132, 135, 134]),
    ("observer", [84, 84, 84]),
    ("ladder", [125, 97, 56]),
    ("light_gray_wool", [142, 142, 135]),
    ("spruce_slab", [115, 85, 49]),
    ("dark_oak_fence", [67, 43, 20]),
    ("andesite", [136, 136, 137]),
    ("moss_block", [89, 109, 45]),
    ("shroomlight", [241, 147, 71]),
    ("stripped_birch_wood", [196, 176, 118]),
];

/// The colour words and woods a block's name may hold, the longer ones first.
const WORDS: &[(&str, [u8; 3])] = &[
    ("light_gray", [142, 142, 135]),
    ("light_blue", [58, 175, 217]),
    ("dark_oak", [67, 43, 20]),
    ("white", [234, 236, 237]),
    ("orange", [240, 118, 19]),
    ("magenta", [189, 68, 179]),
    ("yellow", [249, 198, 40]),
    ("lime", [112, 185, 26]),
    ("pink", [237, 141, 172]),
    ("gray", [63, 68, 72]),
    ("cyan", [21, 138, 145]),
    ("purple", [122, 42, 173]),
    ("blue", [53, 57, 157]),
    ("brown", [114, 72, 41]),
    ("green", [85, 110, 28]),
    ("red", [161, 39, 35]),
    ("black", [21, 21, 26]),
    ("spruce", [115, 85, 49]),
    ("birch", [192, 175, 121]),
    ("oak", [162, 131, 79]),
    ("sandstone", [223, 214, 170]),
    ("stone", [125, 125, 125]),
    ("iron", [200, 200, 200]),
    ("quartz", [236, 230, 223]),
];

/// A vanilla block's stand-in colour, and whether its name was found in [`STAND_INS`].
#[must_use]
pub fn stand_in(name: &str) -> ([u8; 3], bool) {
    if let Some((_, c)) = STAND_INS.iter().find(|(n, _)| *n == name) {
        return (*c, true);
    }
    if let Some((_, c)) = WORDS.iter().find(|(w, _)| name.contains(w)) {
        // Terracotta and concrete are duller than wool.
        let dull = name.ends_with("terracotta");
        let c = if dull {
            [
                (u16::from(c[0]) * 3 / 4 + 30) as u8,
                (u16::from(c[1]) * 3 / 4 + 20) as u8,
                (u16::from(c[2]) * 3 / 4 + 15) as u8,
            ]
        } else {
            *c
        };
        return (c, name.contains('_'));
    }
    ([128, 128, 128], false)
}

/// How a block takes part in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// Not there: air, the light block, a barrier.
    Empty,
    /// A whole block.
    Cube,
    Water,
    /// Glass, a pane, a cobweb: a tinted layer.
    Glass,
    /// One or more boxes smaller than the block.
    Boxes,
}

struct Look {
    name: &'static str,
    class: Class,
    colour: [f32; 3],
    texture: Option<usize>,
    /// The block light it gives off.
    emit: u8,
    /// `[x0, y0, z0, x1, y1, z1]` inside the block, for [`Class::Boxes`].
    boxes: Vec<[f64; 6]>,
    /// A player walks through it.
    walk: bool,
    /// Its colour is a stand-in, not the pack's texture.
    known: bool,
    /// A door's leaf: the horizontal axis it runs along (0 X, 2 Z) and whether its hinge is at
    /// that axis' high end. The game lays a door's picture with its left edge at the hinge on
    /// both faces of the leaf (it mirrors the picture for the other hinge), so the handle,
    /// drawn at the picture's right, is always at the free edge.
    leaf: Option<(usize, bool)>,
    /// A picture the game turns a quarter with the block's facing (a wooden trapdoor's, facing east
    /// or west): its rows run along Z on the top and the underside.
    turned: bool,
    /// A pane the pack draws (Level 4's cubicles): its boxes are the game's thin pane, its picture
    /// runs along the pane on both faces and on its ends, a clear pixel is seen through, and its top
    /// and underside wear this other picture (the game's `_pane_top`).
    pane_edge: Option<usize>,
    /// A whole block whose faces wear three pictures, by the axis a face looks along (east and
    /// west, top and bottom, north and south): Level 4's drawer pedestal.
    faces: Option<[usize; 3]>,
    /// Its faces' pictures start at its box's own corner, as a model that names its faces' `uv`
    /// from 0 lays them (Level 4's computer: the dried ghast's faces take the picture's top left
    /// ten sixteenths), not at the block's.
    box_uv: bool,
    /// A clear pixel of its picture is seen through (a plant's cross: the tufts of grass).
    cutout: bool,
}

fn prop<'a>(props: &'a [(String, String)], key: &str) -> &'a str {
    props
        .iter()
        .find(|(k, _)| k == key)
        .map_or("", |(_, v)| v.as_str())
}

const S: f64 = 1.0 / 16.0;

/// The shape of a block from its name and properties.
fn shape(name: &str, props: &[(String, String)]) -> (Class, Vec<[f64; 6]>) {
    let boxes = |b: Vec<[f64; 6]>| (Class::Boxes, b);
    // The side a thing leans on: the box `thick` deep at the block's `side`.
    let slab_at = |side: &str, thick: f64| match side {
        "north" => [0.0, 0.0, 0.0, 1.0, 1.0, thick],
        "south" => [0.0, 0.0, 1.0 - thick, 1.0, 1.0, 1.0],
        "west" => [0.0, 0.0, 0.0, thick, 1.0, 1.0],
        _ => [1.0 - thick, 0.0, 0.0, 1.0, 1.0, 1.0],
    };
    let opposite = |side: &str| match side {
        "north" => "south",
        "south" => "north",
        "west" => "east",
        _ => "west",
    };
    match name {
        "air" | "cave_air" | "void_air" | "light" | "barrier" | "structure_void" => {
            (Class::Empty, Vec::new())
        }
        "water" => (Class::Water, Vec::new()),
        "cobweb" => (Class::Glass, Vec::new()),
        "lever" => {
            let mut b = slab_at(opposite(prop(props, "facing")), 6.0 * S);
            (b[1], b[4]) = (4.0 * S, 12.0 * S);
            if b[0] == 0.0 && b[3] == 1.0 {
                (b[0], b[3]) = (5.0 * S, 11.0 * S);
            } else {
                (b[2], b[5]) = (5.0 * S, 11.0 * S);
            }
            boxes(vec![b])
        }
        "lantern" | "soul_lantern" => {
            let y = if prop(props, "hanging") == "true" {
                2.0 * S
            } else {
                0.0
            };
            boxes(vec![[5.0 * S, y, 5.0 * S, 11.0 * S, y + 9.0 * S, 11.0 * S]])
        }
        "chain" | "iron_chain" => boxes(vec![[7.0 * S, 0.0, 7.0 * S, 9.0 * S, 1.0, 9.0 * S]]),
        // A ladder hangs on the block behind it.
        "ladder" => boxes(vec![slab_at(opposite(prop(props, "facing")), 2.0 * S)]),
        "iron_bars" => {
            // Bars, not a plate: four upright rods and a rail at the top and the bottom, so
            // that a view goes through them as in the game.
            let on = |k: &str| prop(props, k) == "true";
            let mut b = Vec::new();
            let rods = [1.0, 5.0, 9.0, 13.0];
            if on("east") || on("west") {
                for r in rods {
                    b.push([r * S, 0.0, 7.0 * S, (r + 2.0) * S, 1.0, 9.0 * S]);
                }
                b.push([0.0, 0.0, 7.0 * S, 1.0, S, 9.0 * S]);
                b.push([0.0, 15.0 * S, 7.0 * S, 1.0, 1.0, 9.0 * S]);
            }
            if on("north") || on("south") {
                for r in rods {
                    b.push([7.0 * S, 0.0, r * S, 9.0 * S, 1.0, (r + 2.0) * S]);
                }
                b.push([7.0 * S, 0.0, 0.0, 9.0 * S, S, 1.0]);
                b.push([7.0 * S, 15.0 * S, 0.0, 9.0 * S, 1.0, 1.0]);
            }
            if b.is_empty() {
                b.push([7.0 * S, 0.0, 7.0 * S, 9.0 * S, 1.0, 9.0 * S]);
            }
            boxes(b)
        }
        // Level 4's computer: the dried ghast's body, ten sixteenths each way on the block's floor
        // (its tentacles, one sixteenth high, the pack draws clear).
        "dried_ghast" => boxes(vec![[3.0 * S, 0.0, 3.0 * S, 13.0 * S, 10.0 * S, 13.0 * S]]),
        // A plant's cross, as two thin planes through the block's middle.
        "short_dry_grass" => boxes(vec![
            [0.0, 0.0, 7.5 * S, 1.0, 1.0, 8.5 * S],
            [7.5 * S, 0.0, 0.0, 8.5 * S, 1.0, 1.0],
        ]),
        "lectern" => boxes(vec![
            [0.0, 0.0, 0.0, 1.0, 2.0 * S, 1.0],
            [4.0 * S, 2.0 * S, 4.0 * S, 12.0 * S, 14.0 * S, 12.0 * S],
        ]),
        "anvil" | "chipped_anvil" | "damaged_anvil" => {
            boxes(vec![[2.0 * S, 0.0, 2.0 * S, 14.0 * S, 1.0, 14.0 * S]])
        }
        _ if name.contains("glass") => (Class::Glass, Vec::new()),
        _ if name.starts_with("potted_") => {
            boxes(vec![[5.0 * S, 0.0, 5.0 * S, 11.0 * S, 6.0 * S, 11.0 * S]])
        }
        _ if name.ends_with("_carpet") => boxes(vec![[0.0, 0.0, 0.0, 1.0, S, 1.0]]),
        _ if name.ends_with("_slab") => match prop(props, "type") {
            "top" => boxes(vec![[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]]),
            "double" => (Class::Cube, Vec::new()),
            _ => boxes(vec![[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]]),
        },
        _ if name.ends_with("_stairs") => {
            let top = prop(props, "half") == "top";
            let (slab, step) = if top { (0.5, 0.0) } else { (0.0, 0.5) };
            let mut back = slab_at(prop(props, "facing"), 0.5);
            (back[1], back[4]) = (step, step + 0.5);
            boxes(vec![[0.0, slab, 0.0, 1.0, slab + 0.5, 1.0], back])
        }
        _ if name.ends_with("_trapdoor") => {
            if prop(props, "half") == "top" {
                boxes(vec![[0.0, 13.0 * S, 0.0, 1.0, 1.0, 1.0]])
            } else {
                boxes(vec![[0.0, 0.0, 0.0, 1.0, 3.0 * S, 1.0]])
            }
        }
        _ if name.ends_with("_door") => boxes(vec![slab_at(door_leaf(props).0, 3.0 * S)]),
        _ if name.ends_with("_fence") || name.ends_with("_wall") => {
            boxes(vec![[6.0 * S, 0.0, 6.0 * S, 10.0 * S, 1.0, 10.0 * S]])
        }
        _ => (Class::Cube, Vec::new()),
    }
}

/// Where a door's leaf is, as the game's block state file and door models place it: the edge of
/// the block it stands at, and the side its hinge is on.
///
/// A shut door's leaf is at the edge opposite to `facing` (the Minecraft wiki: "a door facing
/// east occupies the west part of its block when closed"); its hinge is to the left of somebody
/// who looks along `facing`, or to his right (`hinge`). An open door has turned a quarter about
/// its hinge: its leaf is at the edge on the hinge's side, and the hinge is at the end the shut
/// leaf was at.
fn door_leaf(props: &[(String, String)]) -> (&'static str, &'static str) {
    let opposite = |side: &str| match side {
        "north" => "south",
        "south" => "north",
        "west" => "east",
        _ => "west",
    };
    // To the left of somebody who looks that way.
    let left = |side: &str| match side {
        "north" => "west",
        "east" => "north",
        "south" => "east",
        _ => "south",
    };
    let facing = prop(props, "facing");
    let hinge = if prop(props, "hinge") == "right" {
        opposite(left(facing))
    } else {
        left(facing)
    };
    if prop(props, "open") == "true" {
        (hinge, opposite(facing))
    } else {
        (opposite(facing), hinge)
    }
}

pub(crate) fn emission(name: &str, props: &[(String, String)]) -> u8 {
    match name {
        "light" => prop(props, "level").parse().unwrap_or(15),
        "magma_block" => 3,
        "redstone_lamp" => {
            if prop(props, "lit") == "true" {
                15
            } else {
                0
            }
        }
        "torch" | "wall_torch" | "end_rod" => 14,
        "soul_lantern" => 10,
        _ if name.ends_with("froglight") => 15,
        "sea_lantern" | "glowstone" | "lantern" | "shroomlight" | "beacon" => 15,
        _ => 0,
    }
}

/// The looks of all 256 palette indices, and the textures they point into.
/// Level 4's cubicles: the blocks the pack draws with its own pictures (Java texture
/// overrides): the panel's lower and upper block, the worktop, the task chair.
const CUBICLE_PICTURES: &[(&str, &str)] = &[
    ("light_gray_stained_glass_pane", "broomsl4_partition"),
    ("gray_stained_glass_pane", "broomsl4_partition_top"),
    ("pale_oak_trapdoor", "broomsl4_worktop"),
    ("polished_blackstone_stairs", "broomsl4_chair"),
];

/// The pictures of the panel's top and underside (the game's `_pane_top`): dark in the lower
/// block, clear in the upper, so that nothing is drawn in the air over the top rail.
const CUBICLE_PANE_EDGES: &[(&str, &str)] = &[
    ("light_gray_stained_glass_pane", "broomsl4_partition_edge"),
    ("gray_stained_glass_pane", "broomsl4_clear"),
];

/// A pane's boxes, as the game's pane models place them: a post two sixteenths square in the
/// middle and an arm to each side it joins.
fn pane_boxes(props: &[(String, String)]) -> Vec<[f64; 6]> {
    let on = |k: &str| prop(props, k) == "true";
    let mut b = vec![[7.0 * S, 0.0, 7.0 * S, 9.0 * S, 1.0, 9.0 * S]];
    if on("north") {
        b.push([7.0 * S, 0.0, 0.0, 9.0 * S, 1.0, 7.0 * S]);
    }
    if on("south") {
        b.push([7.0 * S, 0.0, 9.0 * S, 9.0 * S, 1.0, 1.0]);
    }
    if on("west") {
        b.push([0.0, 0.0, 7.0 * S, 7.0 * S, 1.0, 9.0 * S]);
    }
    if on("east") {
        b.push([9.0 * S, 0.0, 7.0 * S, 1.0, 1.0, 9.0 * S]);
    }
    b
}

fn looks() -> (Vec<Look>, Vec<Texture>) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("pack/textures/block");
    let mut textures: Vec<Texture> = Vec::new();
    let mut load = |file: &str| -> Option<(usize, [f32; 3])> {
        let bytes = std::fs::read(folder.join(format!("{file}.png"))).ok()?;
        let texture = decode_png(&bytes)?;
        let mean = texture.mean();
        textures.push(texture);
        Some((textures.len() - 1, mean))
    };
    let mut out = Vec::with_capacity(256);
    for index in 0..=u8::MAX {
        let Some((full, props)) = palette::describe(index) else {
            out.push(Look {
                name: "",
                class: Class::Empty,
                colour: [0.0; 3],
                texture: None,
                emit: 0,
                boxes: Vec::new(),
                walk: true,
                known: true,
                leaf: None,
                turned: false,
                pane_edge: None,
                faces: None,
                box_uv: false,
                cutout: false,
            });
            continue;
        };
        let name = full.strip_prefix("minecraft:").unwrap_or(full);
        let (class, boxes) = shape(name, &props);
        let file = palette::RETEXTURES
            .iter()
            .find(|r| r.block == index)
            .map(|r| r.texture.to_owned())
            .or_else(|| {
                (name == "iron_door").then(|| {
                    if prop(&props, "half") == "upper" {
                        "iron_door_top".to_owned()
                    } else {
                        "iron_door_bottom".to_owned()
                    }
                })
            })
            // A vent's cover: the pack draws the iron trapdoor (Java). The game lays a shut
            // trapdoor's picture the same way whatever its facing: its rows run east and west.
            .or_else(|| (name == "iron_trapdoor").then(|| "iron_trapdoor".to_owned()))
            // Level 4's ceiling light: the pack draws the froglight's end faces (Java).
            .or_else(|| (name == "pearlescent_froglight").then(|| "broomsl4_light".to_owned()))
            // Level 4's hall fittings, dark: the pack draws polished diorite as the
            // panel switched off (Java).
            .or_else(|| (name == "polished_diorite").then(|| "broomsl4_light_off".to_owned()))
            // Level 4's tables: the pack draws the birch trapdoor as their laminate (Java).
            .or_else(|| (name == "birch_trapdoor").then(|| "broomsl4_table".to_owned()))
            // Level 4's cubicles, all Java texture overrides: the panel's two blocks, the
            // worktop, the task chair.
            .or_else(|| {
                CUBICLE_PICTURES
                    .iter()
                    .find(|c| c.0 == name)
                    .map(|c| c.1.to_owned())
            });
        let loaded = file.and_then(|f| load(&f));
        let texture = loaded.map(|l| l.0);
        let pane_edge = CUBICLE_PANE_EDGES
            .iter()
            .find(|c| c.0 == name)
            .and_then(|c| load(c.1))
            .map(|l| l.0);
        // The drawer pedestal: the game's fletching table, its faces drawn by the pack; the
        // computer: the dried ghast, its screen to its facing.
        let mut three =
            |side: &str, top: &str, front: &str| match (load(side), load(top), load(front)) {
                (Some(s), Some(t), Some(f)) => Some(([s.0, t.0, f.0], f)),
                _ => None,
            };
        let (faces, loaded) = match name {
            "fletching_table" => three(
                "broomsl4_pedestal_side",
                "broomsl4_worktop",
                "broomsl4_pedestal_front",
            )
            .map_or((None, loaded), |(f, l)| (Some(f), Some(l))),
            "dried_ghast" => three(
                "broomsl4_monitor_side",
                "broomsl4_monitor_top",
                "broomsl4_monitor_front",
            )
            .map_or((None, loaded), |(mut f, l)| {
                // Facing east or west, the screen is on a face along X.
                if matches!(prop(&props, "facing"), "east" | "west") {
                    f.swap(0, 2);
                }
                (Some(f), Some(l))
            }),
            _ => (None, loaded),
        };
        // The tufts of grass: the pack draws the short dry grass (Java).
        let (texture, loaded) = if name == "short_dry_grass" {
            load("brooms188_grass_tuft").map_or((texture, loaded), |l| (Some(l.0), Some(l)))
        } else {
            (texture, loaded)
        };
        let texture = texture.or(faces.map(|f| f[2]));
        let (class, boxes) = if pane_edge.is_some() && texture.is_some() {
            (Class::Boxes, pane_boxes(&props))
        } else {
            (class, boxes)
        };
        let (flat, known) = stand_in(name);
        // A lamp that is on shows its bright face.
        let flat = if name == "redstone_lamp" && prop(&props, "lit") == "true" {
            [208, 140, 74]
        } else {
            flat
        };
        let colour = loaded.map_or(
            [
                f32::from(flat[0]) / 255.0,
                f32::from(flat[1]) / 255.0,
                f32::from(flat[2]) / 255.0,
            ],
            |l| l.1,
        );
        let walk = (class == Class::Empty && name != "barrier")
            || name.ends_with("_carpet")
            || name == "lever"
            || name == "ladder"
            // A trapdoor that lies shut on a floor is walked over.
            || (name.ends_with("_trapdoor")
                && prop(&props, "half") == "bottom"
                // A table's top (birch) lies a block over the floor: a head does not go in it.
                && name != "birch_trapdoor")
            || palette::passable(index);
        out.push(Look {
            name,
            class,
            colour,
            texture,
            emit: emission(name, &props),
            boxes,
            walk,
            known: texture.is_some() || known,
            leaf: name.ends_with("_door").then(|| {
                let (edge, hinge) = door_leaf(&props);
                // A leaf at the block's north or south edge runs along X.
                let axis = if matches!(edge, "north" | "south") {
                    0
                } else {
                    2
                };
                (axis, matches!(hinge, "east" | "south"))
            }),
            turned: name == "birch_trapdoor" && matches!(prop(&props, "facing"), "east" | "west"),
            pane_edge,
            faces,
            box_uv: name == "dried_ghast",
            cutout: name == "short_dry_grass",
        });
    }
    (out, textures)
}

// ------------------------------------------------------------------ the stage

/// A box of a world with its blocks and its light.
pub struct Stage {
    min: [i32; 3],
    size: [usize; 3],
    blocks: Vec<u8>,
    block_light: Vec<u8>,
    sky_light: Vec<u8>,
    looks: Vec<Look>,
    textures: Vec<Texture>,
    /// How bright the sky's light is: 1 at noon, about 0.2 at night.
    pub sky: f32,
    /// What a ray sees that leaves the box upwards.
    pub sky_colour: [f32; 3],
    /// What a ray sees that leaves the box sideways or downwards, and the far fog.
    pub fog: [f32; 3],
    /// The colour of the sky's light: what the game's `visual/sky_light_color` makes of a place lit
    /// by the sky (white by default; the light map multiplies the sky's share by it, a lamp's share
    /// not).
    pub sky_light_colour: [f32; 3],
    /// A faint haze towards [`Stage::fog`] that grows with distance from the eye: the distance at
    /// which it has covered about a third of what is seen (0: none). The fog of [`Stage::far`] is
    /// on top of it.
    pub haze: f64,
    /// How far a walking view sees; the fog starts at three quarters of it.
    pub far: f64,
    /// How far above a top view's cut a light is still marked on it (a ceiling's lamps); every
    /// light of the stage unless a stage says less.
    pub lights_above: i32,
    /// The colour of the water of a column `(x, z)`, where the game's biomes give water another
    /// than the stand-in's blue. Only the colour differs: water hides what is behind it as fast
    /// in every biome.
    pub water: Option<WaterColour>,
    /// Display entities drawn as turned boxes ([`Solid`]); none unless a picture adds them.
    pub solids: Vec<Solid>,
}

/// See [`Stage::water`].
pub type WaterColour = Box<dyn Fn(i32, i32) -> [f32; 3] + Send + Sync>;

/// A display entity for the walking views: a box from its corner `origin` along its three edges
/// `axes` (each as long as the box is that way), lit by the light of the air it stands in, in one
/// colour or with a picture on its two faces across its third edge (u along the first edge, v down
/// the second). A `mask` of the first two edges' (u, v), 0..1 from the corner, lets the ray through
/// where it says no: a round clock, a horn, the shape of a flat item's picture. With `faces` it is
/// a box of an item model instead, each face drawn with its part of the model's picture.
pub struct Solid {
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub colour: [f32; 3],
    pub picture: Option<Texture>,
    pub mask: Option<fn(f64, f64) -> bool>,
    pub faces: Option<Faces>,
    /// The inverse of the edges' matrix: a world offset to the box's own 0..1 units.
    inverse: [[f64; 3]; 3],
}

impl Solid {
    /// A box of one colour; `None` if its edges are flat (no volume).
    #[must_use]
    pub fn new(origin: [f64; 3], axes: [[f64; 3]; 3], colour: [f32; 3]) -> Option<Self> {
        let [a, b, c] = axes;
        // The matrix's columns are the edges; its inverse's rows are the cross products / det.
        let cross = |u: [f64; 3], v: [f64; 3]| {
            [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ]
        };
        let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
        let det = a[0] * bc[0] + a[1] * bc[1] + a[2] * bc[2];
        if det.abs() < 1e-12 {
            return None;
        }
        let row = |r: [f64; 3]| [r[0] / det, r[1] / det, r[2] / det];
        Some(Self {
            origin,
            axes,
            colour,
            picture: None,
            mask: None,
            faces: None,
            inverse: [row(bc), row(ca), row(ab)],
        })
    }

    /// Where a ray from `o` along `d` first meets the box (and, with a mask, its shape): the
    /// distance, the box's point in its own units, and the edge whose face it came through (3 when
    /// it met the shape inside the box, a face across the third edge).
    fn hit(&self, o: [f64; 3], d: [f64; 3]) -> Option<(f64, [f64; 3], usize)> {
        let local = |v: [f64; 3]| {
            let m = &self.inverse;
            [
                m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
                m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
                m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
            ]
        };
        let lo = local([
            o[0] - self.origin[0],
            o[1] - self.origin[1],
            o[2] - self.origin[2],
        ]);
        let ld = local(d);
        let (mut near, mut far, mut axis) = (0.0_f64, f64::INFINITY, 3_usize);
        for k in 0..3 {
            if ld[k].abs() < 1e-12 {
                if lo[k] < 0.0 || lo[k] > 1.0 {
                    return None;
                }
                continue;
            }
            let (t1, t2) = ((0.0 - lo[k]) / ld[k], (1.0 - lo[k]) / ld[k]);
            let (t1, t2) = (t1.min(t2), t1.max(t2));
            if t1 > near {
                near = t1;
                axis = k;
            }
            far = far.min(t2);
        }
        if near > far {
            return None;
        }
        let at = |t: f64| [lo[0] + ld[0] * t, lo[1] + ld[1] * t, lo[2] + ld[2] * t];
        let Some(mask) = self.mask else {
            return Some((near, at(near), axis));
        };
        // The shape is the mask pushed through the box: walk the ray across it.
        let steps = 24;
        for i in 0..=steps {
            let t = near + (far - near) * f64::from(i) / f64::from(steps);
            let p = at(t);
            if mask(p[0].clamp(0.0, 1.0), p[1].clamp(0.0, 1.0)) {
                return Some((t, p, if i == 0 { axis } else { 2 }));
            }
        }
        None
    }
}

/// The faces of a box of a Java item model ([`Solid::faces`]): the box's edges are the model's x,
/// y and z, and each face, in the order west, east, down, up, north, south (each edge's low end,
/// then its high end), is drawn with a rectangle of the picture, `[u0, v0, u1, v1]` in 0..1 from
/// its top left, or not at all. A face maps its rectangle the way the game maps a face's `uv`
/// (north: u from the box's +x end, v from its top; up: u along +x, v along +z). A pixel the
/// picture leaves clear lets the ray on to the box's far face.
pub struct Faces {
    pub picture: std::sync::Arc<Texture>,
    pub uv: [Option<[f64; 4]>; 6],
    /// Whether the faces take the game's shading by direction (the model's `shade`).
    pub shade: bool,
}

impl Faces {
    /// The colour of the face `k` (an index of [`Faces::uv`]) at the box's point `p` (0..1 along
    /// each edge), or `None` where the face is not drawn or the picture is clear.
    fn at(&self, k: usize, p: [f64; 3]) -> Option<[f32; 3]> {
        let r = self.uv[k]?;
        let (s, t) = match k {
            0 => (p[2], 1.0 - p[1]),
            1 => (1.0 - p[2], 1.0 - p[1]),
            2 => (p[0], 1.0 - p[2]),
            3 => (p[0], p[2]),
            4 => (1.0 - p[0], 1.0 - p[1]),
            _ => (p[0], 1.0 - p[1]),
        };
        let c = self
            .picture
            .pixel(r[0] + (r[2] - r[0]) * s, r[1] + (r[3] - r[1]) * t);
        (c[3] >= 128).then(|| {
            [
                f32::from(c[0]) / 255.0,
                f32::from(c[1]) / 255.0,
                f32::from(c[2]) / 255.0,
            ]
        })
    }
}

impl Solid {
    /// Where a ray from `o` along `d` meets a box with [`Solid::faces`]: the nearer of its two faces
    /// the ray crosses that is drawn and not clear there, with its colour, its distance, and the
    /// face's normal (the edge's direction, turned out of the box).
    fn hit_faces(&self, o: [f64; 3], d: [f64; 3]) -> Option<([f32; 3], f64, [f64; 3])> {
        let faces = self.faces.as_ref()?;
        let local = |v: [f64; 3]| {
            let m = &self.inverse;
            [
                m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
                m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
                m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
            ]
        };
        let lo = local([
            o[0] - self.origin[0],
            o[1] - self.origin[1],
            o[2] - self.origin[2],
        ]);
        let ld = local(d);
        let (mut near, mut far, mut k_in, mut k_out) = (f64::NEG_INFINITY, f64::INFINITY, 0, 0);
        for k in 0..3 {
            if ld[k].abs() < 1e-12 {
                if lo[k] < 0.0 || lo[k] > 1.0 {
                    return None;
                }
                continue;
            }
            let (t1, t2) = ((0.0 - lo[k]) / ld[k], (1.0 - lo[k]) / ld[k]);
            let (t1, t2) = (t1.min(t2), t1.max(t2));
            if t1 > near {
                near = t1;
                k_in = k;
            }
            if t2 < far {
                far = t2;
                k_out = k;
            }
        }
        if near > far || far <= 0.0 {
            return None;
        }
        for (t, k) in [(near, k_in), (far, k_out)] {
            if t <= 0.0 {
                continue;
            }
            let p = [0, 1, 2].map(|i| (lo[i] + ld[i] * t).clamp(0.0, 1.0));
            let high = p[k] > 0.5;
            if let Some(c) = faces.at(2 * k + usize::from(high), p) {
                let a = self.axes[k];
                let n = if high { a } else { [-a[0], -a[1], -a[2]] };
                return Some((c, t, n));
            }
        }
        None
    }
}

/// A straight cut through a stage for [`Stage::section`], along X or along Z: from one column to
/// another, both inside.
pub struct Cut {
    pub name: &'static str,
    pub from: (i32, i32),
    pub to: (i32, i32),
}

/// A walking view: the feet's position (the eye is [`EYE`] above), yaw and pitch as the game
/// writes them (yaw 0 looks to +Z, 90 to -X; pitch 90 looks down).
pub struct Shot {
    pub name: &'static str,
    pub at: (f64, f64, f64),
    pub yaw: f32,
    pub pitch: f32,
}

/// A top view of the columns `[x1, z1, x2, z2]`: each column shows the first block found going
/// down from `from_y` to `to_y` (so `from_y` is one under the ceiling to cut it away). `scale` is
/// the pixels a block gets (0: as many as fit a picture about 1500 wide). With `reach`, the feet's
/// block of a walk's start, it is a reachability view.
pub struct Top {
    pub name: &'static str,
    pub bounds: [i32; 4],
    pub from_y: i32,
    pub to_y: i32,
    pub scale: usize,
    pub reach: Option<(i32, i32, i32)>,
}

const NEAR: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

impl Stage {
    /// Takes the box `[x1, y1, z1, x2, y2, z2]` (both ends inside) of a world and lights it. The
    /// sky is the game's noon; change the public fields for another.
    #[must_use]
    pub fn new(world: &dyn Fn(i32, i32, i32) -> u8, bounds: [i32; 6]) -> Self {
        let min = [bounds[0], bounds[1], bounds[2]];
        let size = [
            (bounds[3] - bounds[0] + 1) as usize,
            (bounds[4] - bounds[1] + 1) as usize,
            (bounds[5] - bounds[2] + 1) as usize,
        ];
        let (looks, textures) = looks();
        let mut blocks = vec![0_u8; size[0] * size[1] * size[2]];
        let mut i = 0;
        for x in 0..size[0] {
            for z in 0..size[2] {
                for y in 0..size[1] {
                    blocks[i] = world(min[0] + x as i32, min[1] + y as i32, min[2] + z as i32);
                    i += 1;
                }
            }
        }
        let mut stage = Self {
            min,
            size,
            block_light: vec![0; blocks.len()],
            sky_light: vec![0; blocks.len()],
            blocks,
            looks,
            textures,
            sky: 1.0,
            sky_colour: [0.47, 0.65, 1.0],
            fog: [0.75, 0.85, 1.0],
            sky_light_colour: [1.0, 1.0, 1.0],
            haze: 0.0,
            far: 160.0,
            lights_above: i32::MAX,
            water: None,
            solids: Vec::new(),
        };
        stage.light();
        stage
    }

    /// The names of the blocks in the box whose colour is only a guess from their name.
    #[must_use]
    pub fn guessed(&self) -> Vec<&'static str> {
        let mut seen = [false; 256];
        for &b in &self.blocks {
            seen[usize::from(b)] = true;
        }
        let mut out: Vec<&'static str> = (0..256)
            .filter(|&i| seen[i] && !self.looks[i].known && self.looks[i].class != Class::Empty)
            .map(|i| self.looks[i].name)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn index(&self, x: i32, y: i32, z: i32) -> Option<usize> {
        let (dx, dy, dz) = (x - self.min[0], y - self.min[1], z - self.min[2]);
        if dx < 0 || dy < 0 || dz < 0 {
            return None;
        }
        let (dx, dy, dz) = (dx as usize, dy as usize, dz as usize);
        (dx < self.size[0] && dy < self.size[1] && dz < self.size[2])
            .then(|| (dx * self.size[2] + dz) * self.size[1] + dy)
    }

    fn block(&self, x: i32, y: i32, z: i32) -> u8 {
        self.index(x, y, z).map_or(0, |i| self.blocks[i])
    }

    fn look(&self, x: i32, y: i32, z: i32) -> &Look {
        &self.looks[usize::from(self.block(x, y, z))]
    }

    fn opaque(&self, x: i32, y: i32, z: i32) -> bool {
        self.look(x, y, z).class == Class::Cube
    }

    /// The colour of the water of a column.
    fn water_colour(&self, x: i32, z: i32, look: &Look) -> [f32; 3] {
        self.water.as_ref().map_or(look.colour, |w| w(x, z))
    }

    /// Floods one kind of light from its seeds: a block passes on one less than it has.
    fn flood(&self, light: &mut [u8], seeds: Vec<(usize, [i32; 3])>) {
        let mut levels: Vec<Vec<(usize, [i32; 3])>> = vec![Vec::new(); 16];
        for (i, at) in seeds {
            levels[usize::from(light[i])].push((i, at));
        }
        for level in (2..16_u8).rev() {
            let mut queue: VecDeque<(usize, [i32; 3])> =
                std::mem::take(&mut levels[usize::from(level)]).into();
            while let Some((i, at)) = queue.pop_front() {
                if light[i] != level {
                    continue;
                }
                for d in NEAR {
                    let n = [at[0] + d[0], at[1] + d[1], at[2] + d[2]];
                    let Some(ni) = self.index(n[0], n[1], n[2]) else {
                        continue;
                    };
                    if light[ni] + 1 < level
                        && self.looks[usize::from(self.blocks[ni])].class != Class::Cube
                    {
                        light[ni] = level - 1;
                        levels[usize::from(level - 1)].push((ni, n));
                    }
                }
            }
        }
    }

    fn light(&mut self) {
        let mut block_light = vec![0_u8; self.blocks.len()];
        let mut sky_light = vec![0_u8; self.blocks.len()];
        let (mut lamps, mut open) = (Vec::new(), Vec::new());
        for x in 0..self.size[0] {
            for z in 0..self.size[2] {
                let mut sky = true;
                for y in (0..self.size[1]).rev() {
                    let i = (x * self.size[2] + z) * self.size[1] + y;
                    let look = &self.looks[usize::from(self.blocks[i])];
                    let at = [
                        self.min[0] + x as i32,
                        self.min[1] + y as i32,
                        self.min[2] + z as i32,
                    ];
                    if look.emit > 0 {
                        block_light[i] = look.emit;
                        lamps.push((i, at));
                    }
                    sky &= look.class != Class::Cube;
                    if sky {
                        sky_light[i] = 15;
                    }
                }
            }
        }
        // The sky's light spreads from where it ends: only a lit block beside an unlit one can
        // pass light on (a city's open air is most of its box, and none of it needs a place in
        // the queue).
        for x in 0..self.size[0] {
            for z in 0..self.size[2] {
                for y in 0..self.size[1] {
                    let i = (x * self.size[2] + z) * self.size[1] + y;
                    if sky_light[i] != 15 {
                        continue;
                    }
                    let at = [
                        self.min[0] + x as i32,
                        self.min[1] + y as i32,
                        self.min[2] + z as i32,
                    ];
                    let edge = NEAR.iter().any(|d| {
                        self.index(at[0] + d[0], at[1] + d[1], at[2] + d[2])
                            .is_some_and(|n| sky_light[n] < 15)
                    });
                    if edge {
                        open.push((i, at));
                    }
                }
            }
        }
        self.flood(&mut block_light, lamps);
        self.flood(&mut sky_light, open);
        self.block_light = block_light;
        self.sky_light = sky_light;
    }

    /// The block light (0 to 15) of a place of the stage, as the game spreads it from the light
    /// blocks; 0 outside the stage.
    #[must_use]
    pub fn block_light(&self, x: i32, y: i32, z: i32) -> u8 {
        self.index(x, y, z).map_or(0, |i| self.block_light[i])
    }

    /// The light of a block that is not a whole block: (block light, sky light).
    fn light_at(&self, x: i32, y: i32, z: i32) -> (f32, f32) {
        self.index(x, y, z).map_or((0.0, 15.0), |i| {
            (f32::from(self.block_light[i]), f32::from(self.sky_light[i]))
        })
    }

    /// What the game's light map makes of a block light and a sky light (0 to 15 each): the
    /// factor a texture is multiplied by, with the brightness setting in the middle.
    fn brightness(&self, block: f32, sky: f32) -> [f32; 3] {
        let curve = |level: f32| {
            let f = (level / 15.0).clamp(0.0, 1.0);
            f / (4.0 - 3.0 * f)
        };
        // The game multiplies a lamp's light by 1.5 before it tints it.
        let (b, s) = (curve(block) * 1.5, curve(sky) * self.sky);
        let lamp = [
            b,
            b * ((b * 0.6 + 0.4) * 0.6 + 0.4),
            b * (b * b * 0.6 + 0.4),
        ];
        let mut out = [0.0; 3];
        for ((o, l), tint) in out.iter_mut().zip(lamp).zip(self.sky_light_colour) {
            let c = (l + s * tint).min(1.0);
            let c = c + (0.75 - c) * 0.04;
            let lifted = 1.0 - (1.0 - c).powi(4);
            let c = c + (lifted - c) * 0.5;
            *o = (c + (0.75 - c) * 0.04).clamp(0.0, 1.0);
        }
        out
    }

    /// The smooth light and the corner shade of a point on a whole block's face: `cell` is the
    /// block, `axis` and `sign` its face's normal, `(f1, f2)` the point along the two other axes.
    fn face_light(&self, cell: [i32; 3], axis: usize, sign: i32, f1: f64, f2: f64) -> [f32; 3] {
        let (t1, t2) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut front = cell;
        front[axis] += sign;
        let sample = |o1: i32, o2: i32| -> Option<(f32, f32)> {
            let mut c = front;
            c[t1] += o1;
            c[t2] += o2;
            (!self.opaque(c[0], c[1], c[2])).then(|| self.light_at(c[0], c[1], c[2]))
        };
        let centre = sample(0, 0);
        let mut corners = [[0.0_f32; 3]; 4];
        for (n, corner) in corners.iter_mut().enumerate() {
            let (s1, s2) = (if n % 2 == 0 { -1 } else { 1 }, if n < 2 { -1 } else { 1 });
            let (side1, side2) = (sample(s1, 0), sample(0, s2));
            let diagonal = if side1.is_none() && side2.is_none() {
                None
            } else {
                sample(s1, s2)
            };
            let four = [centre, side1, side2, diagonal];
            let lit: Vec<(f32, f32)> = four.iter().flatten().copied().collect();
            let n_lit = lit.len().max(1) as f32;
            let block = lit.iter().map(|l| l.0).sum::<f32>() / n_lit;
            let sky = lit.iter().map(|l| l.1).sum::<f32>() / n_lit;
            let shade = four
                .iter()
                .map(|c| if c.is_some() { 1.0 } else { 0.2 })
                .sum::<f32>()
                / 4.0;
            let bright = self.brightness(block, sky);
            *corner = [bright[0] * shade, bright[1] * shade, bright[2] * shade];
        }
        let (a, b) = (f1 as f32, f2 as f32);
        let mut out = [0.0; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let low = corners[0][k] * (1.0 - a) + corners[1][k] * a;
            let high = corners[2][k] * (1.0 - a) + corners[3][k] * a;
            *o = low * (1.0 - b) + high * b;
        }
        out
    }

    /// The colour of a point of a block: its texture at (u, v) or its flat colour with a darker
    /// edge.
    fn paint(&self, look: &Look, face: usize, u: f64, v: f64) -> [f32; 3] {
        if let Some(faces) = look.faces {
            return self.textures[faces[face.min(2)]].at(u, v);
        }
        if let Some(t) = look.texture {
            return self.textures[t].at(u, v);
        }
        let edge = u < S || v < S || u > 1.0 - S || v > 1.0 - S;
        let k = if edge { 0.86 } else { 1.0 };
        [look.colour[0] * k, look.colour[1] * k, look.colour[2] * k]
    }

    /// The nearest of the stage's [`Solid`]s a ray meets: its lit colour and its distance.
    fn solid(&self, o: [f64; 3], d: [f64; 3]) -> Option<([f32; 3], f64)> {
        const SHADE: [[f32; 2]; 3] = [[0.6, 0.6], [0.5, 1.0], [0.8, 0.8]];
        let mut best: Option<([f32; 3], f64, [f64; 3], bool)> = None;
        for s in &self.solids {
            let met = if s.faces.is_some() {
                s.hit_faces(o, d)
                    .map(|(c, t, n)| (c, t, n, s.faces.as_ref().is_none_or(|f| f.shade)))
            } else {
                s.hit(o, d).map(|(t, p, edge)| {
                    let base = match &s.picture {
                        Some(picture) => {
                            picture.at(p[0].clamp(0.0, 1.0), 1.0 - p[1].clamp(0.0, 1.0))
                        }
                        None => s.colour,
                    };
                    (base, t, s.axes[edge.min(2)], true)
                })
            };
            if let Some(m) = met {
                if best.as_ref().is_none_or(|b| m.1 < b.1) {
                    best = Some(m);
                }
            }
        }
        let (base, t, n, shaded) = best?;
        // The face's normal in the world, turned to the eye: its largest part picks the shade.
        let dot = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
        let f = if dot < 0.0 { n } else { [-n[0], -n[1], -n[2]] };
        let k = (0..3)
            .max_by(|&a, &b| f[a].abs().total_cmp(&f[b].abs()))
            .unwrap_or(1);
        let shade = if shaded {
            SHADE[k][usize::from(f[k] > 0.0)]
        } else {
            1.0
        };
        let back = [
            o[0] + d[0] * (t - 0.02),
            o[1] + d[1] * (t - 0.02),
            o[2] + d[2] * (t - 0.02),
        ];
        let (bl, sl) = self.light_at(
            back[0].floor() as i32,
            back[1].floor() as i32,
            back[2].floor() as i32,
        );
        let light = self.brightness(bl, sl);
        Some((
            [
                base[0] * light[0] * shade,
                base[1] * light[1] * shade,
                base[2] * light[2] * shade,
            ],
            t,
        ))
    }

    /// What a ray from `o` along `d` (a unit vector) sees.
    fn trace(&self, o: [f64; 3], d: [f64; 3]) -> [f32; 3] {
        const SHADE: [[f32; 2]; 3] = [[0.6, 0.6], [0.5, 1.0], [0.8, 0.8]];
        let mut cell = [
            o[0].floor() as i32,
            o[1].floor() as i32,
            o[2].floor() as i32,
        ];
        let step = [
            if d[0] > 0.0 { 1 } else { -1 },
            if d[1] > 0.0 { 1 } else { -1 },
            if d[2] > 0.0 { 1 } else { -1 },
        ];
        let mut t_max = [0.0_f64; 3];
        let mut t_delta = [f64::INFINITY; 3];
        for k in 0..3 {
            if d[k] == 0.0 {
                t_max[k] = f64::INFINITY;
            } else {
                let edge = f64::from(cell[k]) + if d[k] > 0.0 { 1.0 } else { 0.0 };
                t_max[k] = (edge - o[k]) / d[k];
                t_delta[k] = (1.0 / d[k]).abs();
            }
        }
        let background = {
            let up = d[1].clamp(0.0, 1.0) as f32;
            let mut c = [0.0; 3];
            for (k, v) in c.iter_mut().enumerate() {
                *v = self.fog[k] + (self.sky_colour[k] - self.fog[k]) * up.sqrt();
            }
            c
        };
        // Layers in front (water, glass): what they add, and how much of what is behind is left.
        let (mut front, mut left) = ([0.0_f32; 3], 1.0_f32);
        let mut veil = |colour: [f32; 3], a: f32, left: &mut f32| {
            for k in 0..3 {
                front[k] += *left * a * colour[k];
            }
            *left *= 1.0 - a;
        };
        let (mut t, mut face, mut before) = (0.0_f64, 3_usize, 0_u8);
        let mut seen: Option<([f32; 3], f64)> = None;
        let solid = self.solid(o, d);
        while t < self.far {
            if solid.is_some_and(|(_, at)| at <= t) {
                break;
            }
            let Some(i) = self.index(cell[0], cell[1], cell[2]) else {
                break;
            };
            let block = self.blocks[i];
            let look = &self.looks[usize::from(block)];
            let t_exit = t_max[0].min(t_max[1]).min(t_max[2]);
            match look.class {
                Class::Empty => {}
                Class::Cube if face == 3 => {}
                Class::Cube => {
                    let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
                    let frac = |k: usize| (p[k] - f64::from(cell[k])).clamp(0.0, 1.0);
                    let (u, v) = match face {
                        0 => (frac(2), 1.0 - frac(1)),
                        1 => (frac(0), frac(2)),
                        _ => (frac(0), 1.0 - frac(1)),
                    };
                    let base = self.paint(look, face, u, v);
                    let colour = if look.emit >= 10 {
                        base
                    } else {
                        let sign = -step[face];
                        let light = self.face_light(
                            cell,
                            face,
                            sign,
                            frac((face + 1) % 3),
                            frac((face + 2) % 3),
                        );
                        let shade = SHADE[face][usize::from(sign > 0)];
                        [
                            base[0] * light[0] * shade,
                            base[1] * light[1] * shade,
                            base[2] * light[2] * shade,
                        ]
                    };
                    seen = Some((colour, t));
                    break;
                }
                Class::Water => {
                    let (bl, sl) = self.light_at(cell[0], cell[1], cell[2]);
                    let b = self.brightness(bl, sl);
                    let tint = self.water_colour(cell[0], cell[2], look);
                    let c = [tint[0] * b[0], tint[1] * b[1], tint[2] * b[2]];
                    let mut a = 1.0 - (-0.14 * (t_exit.min(self.far) - t) as f32).exp();
                    if before != block {
                        a = 1.0 - (1.0 - a) * 0.72;
                    }
                    veil(c, a, &mut left);
                }
                Class::Glass => {
                    if before != block {
                        let (bl, sl) = self.light_at(cell[0], cell[1], cell[2]);
                        let b = self.brightness(bl, sl);
                        let c = [
                            look.colour[0] * b[0],
                            look.colour[1] * b[1],
                            look.colour[2] * b[2],
                        ];
                        veil(c, 0.4, &mut left);
                    }
                }
                Class::Boxes => {
                    let mut hits: Vec<(f64, usize, usize)> = Vec::new();
                    for (i, b) in look.boxes.iter().enumerate() {
                        let (mut near, mut far, mut axis) = (f64::NEG_INFINITY, f64::INFINITY, 0);
                        for k in 0..3 {
                            let (lo, hi) =
                                (f64::from(cell[k]) + b[k], f64::from(cell[k]) + b[k + 3]);
                            if d[k] == 0.0 {
                                if o[k] < lo || o[k] > hi {
                                    near = f64::INFINITY;
                                }
                                continue;
                            }
                            let (t1, t2) = ((lo - o[k]) / d[k], (hi - o[k]) / d[k]);
                            let (t1, t2) = (t1.min(t2), t1.max(t2));
                            if t1 > near {
                                near = t1;
                                axis = k;
                            }
                            far = far.min(t2);
                        }
                        if near <= far && near >= t - 1e-9 && near <= t_exit + 1e-9 {
                            hits.push((near, axis, i));
                        }
                    }
                    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                    // The nearest face met, but a pane's or a plant's clear pixel is seen through.
                    let met = hits.into_iter().find_map(|(hit, axis, i)| {
                        let p = [o[0] + d[0] * hit, o[1] + d[1] * hit, o[2] + d[2] * hit];
                        let frac = |k: usize| (p[k] - f64::from(cell[k])).clamp(0.0, 1.0);
                        if look.cutout {
                            let (u, v) = match axis {
                                0 => (frac(2), 1.0 - frac(1)),
                                1 => (frac(0), frac(2)),
                                _ => (frac(0), 1.0 - frac(1)),
                            };
                            let px = self.textures[look.texture?].pixel(u, v);
                            return (px[3] >= 128).then_some((hit, axis, i, p, None));
                        }
                        let Some(edge) = look.pane_edge else {
                            return Some((hit, axis, i, p, None));
                        };
                        // The faces along the pane show its picture across the block; an end
                        // (the game's `noside` face, at the post) shows the picture's middle
                        // columns, as the game's model takes them.
                        let (picture, u, v) = match axis {
                            0 => (look.texture?, frac(2), 1.0 - frac(1)),
                            1 => (edge, frac(0), frac(2)),
                            _ => (look.texture?, frac(0), 1.0 - frac(1)),
                        };
                        let px = self.textures[picture].pixel(u, v);
                        (px[3] >= 128).then(|| {
                            let c = [
                                f32::from(px[0]) / 255.0,
                                f32::from(px[1]) / 255.0,
                                f32::from(px[2]) / 255.0,
                            ];
                            (hit, axis, i, p, Some(c))
                        })
                    });
                    if let Some((hit, axis, i, p, pane)) = met {
                        let frac = |k: usize| (p[k] - f64::from(cell[k])).clamp(0.0, 1.0);
                        let b = look.boxes[i];
                        let (u, v) = match (axis, look.leaf) {
                            // A picture laid from the box's own corner.
                            (0, _) if look.box_uv => (frac(2) - b[2], b[4] - frac(1)),
                            (1, _) if look.box_uv => (frac(0) - b[0], frac(2) - b[2]),
                            (_, _) if look.box_uv => (frac(0) - b[0], b[4] - frac(1)),
                            // A door's face: the picture's left edge is at the hinge.
                            (0 | 2, Some((run, high))) if run != axis => (
                                if high { 1.0 - frac(run) } else { frac(run) },
                                1.0 - frac(1),
                            ),
                            (0, _) => (frac(2), 1.0 - frac(1)),
                            (1, _) if look.turned => (frac(2), 1.0 - frac(0)),
                            (1, _) => (frac(0), frac(2)),
                            _ => (frac(0), 1.0 - frac(1)),
                        };
                        let base = pane.unwrap_or_else(|| self.paint(look, axis, u, v));
                        let colour = if look.emit >= 10 {
                            base
                        } else {
                            let (bl, sl) = self.light_at(cell[0], cell[1], cell[2]);
                            let light = self.brightness(bl, sl);
                            // A plant's cross takes no shade by direction (the game's `cross`
                            // model: `shade` false).
                            let shade = if look.cutout {
                                1.0
                            } else {
                                SHADE[axis][usize::from(step[axis] < 0)]
                            };
                            [
                                base[0] * light[0] * shade,
                                base[1] * light[1] * shade,
                                base[2] * light[2] * shade,
                            ]
                        };
                        seen = Some((colour, hit));
                        break;
                    }
                }
            }
            before = block;
            face = if t_max[0] <= t_max[1] && t_max[0] <= t_max[2] {
                0
            } else if t_max[1] <= t_max[2] {
                1
            } else {
                2
            };
            t = t_max[face];
            t_max[face] += t_delta[face];
            cell[face] += step[face];
        }
        if let Some((colour, at)) = solid {
            if at < self.far && seen.is_none_or(|(_, block)| at < block) {
                seen = Some((colour, at));
            }
        }
        let behind = match seen {
            Some((colour, dist)) => {
                let far = ((dist - self.far * 0.75) / (self.far * 0.25)).clamp(0.0, 1.0);
                let haze = if self.haze > 0.0 {
                    (1.0 - (-dist / self.haze / 2.5).exp()) * 0.85
                } else {
                    0.0
                };
                let f = (1.0 - (1.0 - far) * (1.0 - haze)) as f32;
                [
                    colour[0] + (self.fog[0] - colour[0]) * f,
                    colour[1] + (self.fog[1] - colour[1]) * f,
                    colour[2] + (self.fog[2] - colour[2]) * f,
                ]
            }
            None => background,
        };
        [
            front[0] + left * behind[0],
            front[1] + left * behind[1],
            front[2] + left * behind[2],
        ]
    }

    /// A walking view, [`VIEW`] in size, with its caption.
    #[must_use]
    pub fn walking(&self, shot: &Shot) -> Image {
        let (w, h) = VIEW;
        let (yaw, pitch) = (
            f64::from(shot.yaw).to_radians(),
            f64::from(shot.pitch).to_radians(),
        );
        let forward = [
            -yaw.sin() * pitch.cos(),
            -pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        // Right of a player who looks to +Z is -X; the camera's up is square to both.
        let right = [-yaw.cos(), 0.0, -yaw.sin()];
        let up = [
            right[1] * forward[2] - right[2] * forward[1],
            right[2] * forward[0] - right[0] * forward[2],
            right[0] * forward[1] - right[1] * forward[0],
        ];
        let eye = [shot.at.0, shot.at.1 + EYE, shot.at.2];
        let half = (FOV.to_radians() / 2.0).tan();
        let aspect = w as f64 / h as f64;
        let mut image = Image::new(w, h, [0, 0, 0]);
        let threads = std::thread::available_parallelism().map_or(4, usize::from);
        let rows = h.div_ceil(threads);
        std::thread::scope(|scope| {
            for (n, part) in image.rgb.chunks_mut(rows * w * 3).enumerate() {
                scope.spawn(move || {
                    for (r, row) in part.chunks_mut(w * 3).enumerate() {
                        let py = n * rows + r;
                        for px in 0..w {
                            let mut sum = [0.0_f32; 3];
                            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                            {
                                let sx = ((px as f64 + ox) / w as f64 * 2.0 - 1.0) * half * aspect;
                                let sy = (1.0 - (py as f64 + oy) / h as f64 * 2.0) * half;
                                let mut d = [0.0; 3];
                                for k in 0..3 {
                                    d[k] = forward[k] + right[k] * sx + up[k] * sy;
                                }
                                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                                let c = self.trace(eye, [d[0] / len, d[1] / len, d[2] / len]);
                                for k in 0..3 {
                                    sum[k] += c[k];
                                }
                            }
                            for k in 0..3 {
                                row[px * 3 + k] =
                                    (sum[k] / 4.0 * 255.0).round().clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                });
            }
        });
        let line = format!(
            "{}  at {:.1} {:.1} {:.1}  yaw {:.0} pitch {:.0}",
            shot.name, shot.at.0, shot.at.1, shot.at.2, shot.yaw, shot.pitch
        );
        image.label(6, h as i64 - 34, 1, &line);
        image.label(
            6,
            h as i64 - 22,
            1,
            if self.solids.is_empty() {
                "vanilla blocks drawn as flat colour; props and entities not drawn"
            } else {
                "vanilla blocks drawn as flat colour; our item models with their pictures"
            },
        );
        image
    }

    /// Whether a player's feet can be in the block: room for him, and floor or water under him.
    fn stands(&self, x: i32, y: i32, z: i32) -> bool {
        let through = |y: i32| {
            let l = self.look(x, y, z);
            l.walk || l.class == Class::Water
        };
        self.index(x, y, z).is_some()
            && self.index(x, y - 1, z).is_some()
            && through(y)
            && through(y + 1)
            && (!self.look(x, y - 1, z).walk || self.look(x, y, z).class == Class::Water)
    }

    /// Every block a walk from `start` (the feet's block) reaches: steps along the axes, one
    /// block up, up to three down, swimming where there is water, climbing where there is a ladder.
    fn reached(&self, start: (i32, i32, i32)) -> Vec<bool> {
        let mut seen = vec![false; self.blocks.len()];
        let Some(first) = self.index(start.0, start.1, start.2) else {
            return seen;
        };
        if !self.stands(start.0, start.1, start.2) {
            return seen;
        }
        seen[first] = true;
        let mut queue = VecDeque::from([start]);
        let free = |x: i32, y: i32, z: i32| {
            let l = self.look(x, y, z);
            l.walk || l.class == Class::Water
        };
        while let Some((x, y, z)) = queue.pop_front() {
            // Up a ladder he is in, as far as it goes; from its top he steps off sideways.
            if self.look(x, y, z).name == "ladder"
                && free(x, y + 1, z)
                && free(x, y + 2, z)
                && let Some(i) = self.index(x, y + 1, z)
                && !seen[i]
            {
                seen[i] = true;
                queue.push_back((x, y + 1, z));
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                for dy in [1, 0, -1, -2, -3] {
                    let ny = y + dy;
                    if !self.stands(nx, ny, nz) {
                        continue;
                    }
                    let room = if dy > 0 {
                        free(x, y + 2, z)
                    } else {
                        (ny..=y + 1).all(|yy| free(nx, yy, nz))
                    };
                    if !room {
                        continue;
                    }
                    if let Some(i) = self.index(nx, ny, nz)
                        && !seen[i]
                    {
                        seen[i] = true;
                        queue.push_back((nx, ny, nz));
                    }
                    break;
                }
            }
        }
        seen
    }

    /// A top view (see [`Top`]).
    #[must_use]
    pub fn top(&self, top: &Top) -> Image {
        let [x1, z1, x2, z2] = top.bounds;
        let (cols, rows) = ((x2 - x1 + 1) as usize, (z2 - z1 + 1) as usize);
        let scale = if top.scale > 0 {
            top.scale
        } else {
            (1500 / cols.max(rows)).clamp(1, 24)
        };
        let (left, head, foot) = (34_usize, 12_usize, 26_usize);
        let s = scale as i64;
        let mut image = Image::new(
            left + cols * scale + 4,
            head + rows * scale + foot,
            [24, 24, 28],
        );
        let reached = top.reach.map(|start| self.reached(start));
        let to8 = |c: [f32; 3]| {
            [
                (c[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        };
        let span = (top.from_y - top.to_y).max(1) as f32;
        let mut lights = Vec::new();
        for cx in 0..cols {
            for cz in 0..rows {
                let (x, z) = (x1 + cx as i32, z1 + cz as i32);
                let mut colour = [0.0_f32; 3];
                let mut y = top.from_y;
                while y >= top.to_y {
                    let look = self.look(x, y, z);
                    match look.class {
                        Class::Empty => {}
                        Class::Water => {
                            let mut bed = y;
                            while bed >= top.to_y && self.look(x, bed, z).class == Class::Water {
                                bed -= 1;
                            }
                            let depth = (y - bed) as f32;
                            let under = self.look(x, bed, z).colour;
                            let a = (0.45 + 0.12 * depth).min(0.92);
                            let blue = self.water.as_ref().map_or(
                                [0.10, 0.30, 0.85 - (0.07 * depth).min(0.45)],
                                |w| {
                                    let (c, k) = (w(x, z), 1.0 - (0.05 * depth).min(0.4));
                                    [c[0] * k, c[1] * k, c[2] * k]
                                },
                            );
                            for k in 0..3 {
                                colour[k] = under[k] * (1.0 - a) + blue[k] * a;
                            }
                            break;
                        }
                        _ => {
                            let height = (y - top.to_y) as f32 / span;
                            let k = if y == top.from_y && look.class == Class::Cube {
                                0.42
                            } else {
                                0.45 + 0.55 * height
                            };
                            let glow = if look.emit >= 10 { 1.0 } else { k };
                            colour = [
                                look.colour[0] * glow,
                                look.colour[1] * glow,
                                look.colour[2] * glow,
                            ];
                            break;
                        }
                    }
                    y -= 1;
                }
                let (px, py) = ((left + cx * scale) as i64, (head + cz * scale) as i64);
                image.rect(px, py, s, s, to8(colour));
                if let Some(seen) = &reached {
                    // The highest block under the cut a player can stand in.
                    let stand = (top.to_y..=top.from_y)
                        .rev()
                        .find(|&yy| self.stands(x, yy, z));
                    if let Some(yy) = stand {
                        let ok = self.index(x, yy, z).is_some_and(|i| seen[i]);
                        let tint = if ok { [40, 200, 70] } else { [235, 40, 40] };
                        for dy in 0..s {
                            for dx in 0..s {
                                image.blend(px + dx, py + dy, tint, 0.62);
                            }
                        }
                    }
                }
                // A light above the cut (the ceiling's lamps).
                let top_y = (self.min[1] + self.size[1] as i32 - 1)
                    .min(top.from_y.saturating_add(self.lights_above));
                if (top.from_y + 1..=top_y).any(|yy| self.look(x, yy, z).emit >= 10) {
                    lights.push((px, py));
                }
            }
        }
        for (px, py) in lights {
            let m = (s / 2).max(2).min(s.max(2));
            let off = (s - m) / 2;
            if s >= 4 {
                image.rect(px + off - 1, py + off - 1, m + 2, m + 2, [60, 40, 0]);
            }
            image.rect(px + off, py + off, m, m, [255, 250, 200]);
        }
        // The axes: a tick and the coordinate every so many blocks.
        let every = [5, 10, 20, 50, 100]
            .into_iter()
            .find(|n| n * scale >= 42)
            .unwrap_or(200) as i32;
        let grey = [170, 170, 170];
        for x in x1..=x2 {
            if x.rem_euclid(every) == 0 {
                let px = left as i64 + i64::from(x - x1) * s;
                image.rect(px, head as i64 - 3, 1, 3, grey);
                image.text(px + 3, 2, 1, &x.to_string(), grey);
            }
        }
        for z in z1..=z2 {
            if z.rem_euclid(every) == 0 {
                let py = head as i64 + i64::from(z - z1) * s;
                image.rect(left as i64 - 3, py, 3, 1, grey);
                image.text(1, py + 2, 1, &z.to_string(), grey);
            }
        }
        // The foot: a scale bar and what the picture is.
        let bar = if every >= 50 { 50 } else { 10 };
        let base = (head + rows * scale) as i64;
        image.rect(
            left as i64,
            base + 8,
            i64::from(bar) * s,
            3,
            [255, 255, 255],
        );
        image.rect(left as i64, base + 5, 1, 9, [255, 255, 255]);
        image.rect(
            left as i64 + i64::from(bar) * s,
            base + 5,
            1,
            9,
            [255, 255, 255],
        );
        let what = if top.reach.is_some() {
            "walk: green reached, red not"
        } else {
            "top view, ceiling cut away"
        };
        let line = format!(
            "{bar} blocks   {}   x {x1}..{x2}  z {z1}..{z2}  y {}..{}   {what}",
            top.name, top.to_y, top.from_y
        );
        image.text(left as i64, base + 16, 1, &line, [230, 230, 230]);
        image
    }

    /// A cutaway: each row of `rows` is a line of cuts side by side, every cut the blocks of its
    /// columns from `y.1` down to `y.0`, a block `sx` pixels wide and `sy` high. Air is shown by
    /// its light (daylight pale blue, lamp light warm, none black), water in its colour, a lamp
    /// white.
    #[must_use]
    pub fn section(
        &self,
        title: &str,
        rows: &[&[Cut]],
        y: (i32, i32),
        sx: usize,
        sy: usize,
    ) -> Image {
        let (gap, left, head) = (14_usize, 30_usize, 14_usize);
        let length = |c: &Cut| ((c.to.0 - c.from.0).abs() + (c.to.1 - c.from.1).abs() + 1) as usize;
        let high = (y.1 - y.0 + 1) as usize * sy;
        let wide = rows
            .iter()
            .map(|r| r.iter().map(|c| length(c) * sx + gap).sum::<usize>())
            .max()
            .unwrap_or(0);
        let mut image = Image::new(
            left + wide + 4,
            rows.len() * (head + high + 22) + 16,
            [24, 24, 28],
        );
        let to8 = |c: [f32; 3]| {
            [
                (c[0] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[1] * 255.0).round().clamp(0.0, 255.0) as u8,
                (c[2] * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        };
        let grey = [170, 170, 170];
        for (r, row) in rows.iter().enumerate() {
            let top = (r * (head + high + 22) + head) as i64;
            for yy in y.0..=y.1 {
                if yy.rem_euclid(4) == 0 {
                    let py = top + i64::from(y.1 - yy) * sy as i64;
                    image.rect(left as i64 - 4, py, 3, 1, grey);
                    image.text(2, py - 3, 1, &yy.to_string(), grey);
                }
            }
            let mut px = left as i64;
            for cut in *row {
                let n = length(cut) as i32;
                let (dx, dz) = (
                    (cut.to.0 - cut.from.0).signum(),
                    (cut.to.1 - cut.from.1).signum(),
                );
                for i in 0..n {
                    let (x, z) = (cut.from.0 + dx * i, cut.from.1 + dz * i);
                    // What is built in this column: air above it is open to the sky, air below
                    // it is the void under the level. Both are drawn flat, so that only the
                    // air inside the level shows how its light falls.
                    let built = |yy: &i32| self.look(x, *yy, z).class != Class::Empty;
                    let (lowest, highest) = (
                        (y.0..=y.1).find(built).unwrap_or(i32::MAX),
                        (y.0..=y.1).rev().find(built).unwrap_or(i32::MIN),
                    );
                    for yy in y.0..=y.1 {
                        let look = self.look(x, yy, z);
                        let (bl, sl) = self.light_at(x, yy, z);
                        let lit = self.brightness(bl, sl);
                        let colour = match look.class {
                            Class::Water => {
                                let c = self.water_colour(x, z, look);
                                let k = 0.55 + 0.45 * lit[1];
                                [c[0] * k, c[1] * k, c[2] * k]
                            }
                            Class::Cube if look.emit >= 10 => [1.0, 0.98, 0.80],
                            Class::Cube => [
                                look.colour[0] * 0.78,
                                look.colour[1] * 0.78,
                                look.colour[2] * 0.78,
                            ],
                            _ if yy > highest && self.sky < 0.5 => [0.10, 0.04, 0.06],
                            _ if yy > highest => [0.56, 0.68, 0.90],
                            _ if yy < lowest => [0.04, 0.04, 0.06],
                            _ => {
                                let (b, s) = (bl / 15.0, sl / 15.0 * self.sky);
                                [
                                    (0.03 + 0.42 * b + 0.50 * s).min(1.0),
                                    (0.03 + 0.34 * b + 0.60 * s).min(1.0),
                                    (0.05 + 0.20 * b + 0.75 * s).min(1.0),
                                ]
                            }
                        };
                        image.rect(
                            px + i64::from(i) * sx as i64,
                            top + i64::from(y.1 - yy) * sy as i64,
                            sx as i64,
                            sy as i64,
                            to8(colour),
                        );
                    }
                }
                let along = if dx != 0 {
                    format!(
                        "{}  z {}  x {}..{}",
                        cut.name, cut.from.1, cut.from.0, cut.to.0
                    )
                } else {
                    format!(
                        "{}  x {}  z {}..{}",
                        cut.name, cut.from.0, cut.from.1, cut.to.1
                    )
                };
                image.text(px, top + high as i64 + 4, 1, &along, [230, 230, 230]);
                px += i64::from(n) * sx as i64 + gap as i64;
            }
        }
        let base = (rows.len() * (head + high + 22)) as i64;
        let line = format!(
            "{title}   y {}..{}   a block is {sx} x {sy} pixels",
            y.0, y.1
        );
        image.text(left as i64, base + 4, 1, &line, [230, 230, 230]);
        image
    }
}

/// Writes the top views and the walking views of a stage into the folder [`OUT`] names, each as
/// `<name>.png`, and returns the files; nothing without that variable.
pub fn take(stage: &Stage, tops: &[Top], shots: &[Shot]) -> Vec<PathBuf> {
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return Vec::new();
    };
    let out = PathBuf::from(out);
    let mut files = Vec::new();
    for top in tops {
        let path = out.join(format!("{}.png", top.name));
        stage.top(top).save(&path);
        files.push(path);
    }
    for shot in shots {
        let path = out.join(format!("{}.png", shot.name));
        stage.walking(shot).save(&path);
        files.push(path);
    }
    for file in &files {
        let size = std::fs::metadata(file).map_or(0, |m| m.len());
        println!("{} ({} KB)", file.display(), size / 1024);
    }
    let guessed = stage.guessed();
    if !guessed.is_empty() {
        println!("colour guessed from the name, add to STAND_INS: {guessed:?}");
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::{
        AIR, GRAY_CONCRETE, OCHRE_FROGLIGHT, PANE_EAST, PANE_WEST, PARTITION, PARTITION_TOP,
        YELLOW_CONCRETE, YELLOW_TERRACOTTA,
    };

    /// The leaf where the game's own model puts it. In the vanilla 26.3 client every door model
    /// (`models/block/door_bottom_left.json`, `_right`, `_left_open`, `_right_open`, and the tops)
    /// is one box from [0, 0, 0] to [3, 16, 16]: the west edge, 3/16 thick.
    /// `blockstates/iron_door.json` turns it about y by the degrees below; a turn of 90 clockwise
    /// seen from above takes the west edge to the north.
    #[test]
    fn a_doors_leaf_is_where_the_games_model_puts_it() {
        let turned = |y: u32| match y {
            0 => "west",
            90 => "north",
            180 => "east",
            _ => "south",
        };
        let props = |facing: &str, hinge: &str, open: bool| -> Vec<(String, String)> {
            [
                ("facing", facing),
                ("hinge", hinge),
                ("open", if open { "true" } else { "false" }),
            ]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
        };
        let shut = [("east", 0), ("south", 90), ("west", 180), ("north", 270)];
        for (facing, y) in shut {
            for hinge in ["left", "right"] {
                let leaf = door_leaf(&props(facing, hinge, false)).0;
                assert_eq!(leaf, turned(y), "shut, facing {facing}, hinge {hinge}");
            }
        }
        let open = [
            ("east", "left", 90),
            ("east", "right", 270),
            ("north", "left", 0),
            ("north", "right", 180),
            ("south", "left", 180),
            ("south", "right", 0),
            ("west", "left", 270),
            ("west", "right", 90),
        ];
        for (facing, hinge, y) in open {
            let leaf = door_leaf(&props(facing, hinge, true)).0;
            assert_eq!(leaf, turned(y), "open, facing {facing}, hinge {hinge}");
        }
    }

    #[test]
    fn a_png_written_is_read_back_the_same() {
        let mut image = Image::new(40, 30, [10, 20, 30]);
        for i in 0..30 {
            image.put(i, i, [200, (i * 8) as u8, 7]);
        }
        image.text(2, 2, 1, "Level 0", [255, 255, 255]);
        let back = decode_png(&image.png()).unwrap();
        assert_eq!((back.w, back.h), (40, 30));
        for y in 0..30 {
            for x in 0..40 {
                let p = back.rgba[y * 40 + x];
                assert_eq!([p[0], p[1], p[2]], image.get(x, y), "{x} {y}");
            }
        }
    }

    #[test]
    fn the_packs_textures_are_read() {
        let (looks, textures) = looks();
        for r in &palette::RETEXTURES {
            let t = looks[usize::from(r.block)]
                .texture
                .unwrap_or_else(|| panic!("{} is not read", r.texture));
            assert!(textures[t].w >= 16 && textures[t].w == textures[t].h);
        }
    }

    /// A room of 7 x 7 with a lamp in its ceiling: the light falls by one a block, a walking view
    /// is brighter under the lamp than in the corner, and a walk reaches the whole floor.
    #[test]
    fn a_small_room_is_lit_walked_and_seen() {
        let world = |x: i32, y: i32, z: i32| {
            let inside = (0..7).contains(&x) && (0..7).contains(&z);
            if !(-1..=7).contains(&x) || !(-1..=7).contains(&z) || !(0..=5).contains(&y) {
                AIR
            } else if y == 0 {
                YELLOW_CONCRETE
            } else if y == 5 {
                if (x, z) == (3, 3) {
                    OCHRE_FROGLIGHT
                } else {
                    YELLOW_TERRACOTTA
                }
            } else if inside {
                AIR
            } else {
                YELLOW_TERRACOTTA
            }
        };
        let stage = Stage::new(&world, [-3, -2, -3, 9, 8, 9]);
        let light = |x, y, z| stage.light_at(x, y, z).0;
        assert_eq!(light(3, 4, 3), 14.0);
        assert_eq!(light(3, 1, 3), 11.0);
        assert_eq!(light(0, 1, 0), 5.0);
        assert_eq!(stage.light_at(3, 1, 3).1, 0.0, "no sky in a closed room");
        assert_eq!(stage.light_at(3, 7, 3).1, 15.0, "the sky above it");
        let seen = stage.reached((3, 1, 3));
        let floor = (0..7)
            .flat_map(|x| (0..7).map(move |z| (x, z)))
            .filter(|&(x, z)| stage.index(x, 1, z).is_some_and(|i| seen[i]))
            .count();
        assert_eq!(floor, 49);
        let down = stage.trace([3.5, 2.6, 3.5], [0.0, -1.0, 0.0]);
        let corner = stage.trace([0.5, 2.6, 0.5], [0.0, -1.0, 0.0]);
        assert!(down[0] > corner[0] * 1.5, "{down:?} {corner:?}");
        let lamp = stage.trace([3.5, 2.6, 3.5], [0.0, 1.0, 0.0]);
        assert!(lamp[0] > 0.9, "the lamp itself is bright: {lamp:?}");
    }

    /// A cubicle's panel as the game draws it: two sixteenths thick in the middle of its
    /// blocks, its fabric up to half the upper block, clear above the top rail. A ray at the panel's
    /// side sees past it; one at its face sees the fabric; one over the rail sees the wall behind.
    #[test]
    fn a_cubicles_panel_is_thin_and_ends_half_way_up() {
        let mask = PANE_EAST | PANE_WEST;
        let world = |x: i32, y: i32, z: i32| match (x, y, z) {
            (_, 0, _) => GRAY_CONCRETE,
            (-2..=2, 1, 0) => PARTITION + mask,
            (-2..=2, 2, 0) => PARTITION_TOP + mask,
            (_, 1..=4, 3) => YELLOW_TERRACOTTA,
            _ => AIR,
        };
        let stage = Stage::new(&world, [-4, -1, -4, 5, 6, 5]);
        let north = [0.0, 0.0, 1.0];
        let wall = stage.trace([0.5, 3.5, -2.0], north);
        let fabric = stage.trace([0.5, 1.5, -2.0], north);
        let low = stage.trace([0.5, 2.25, -2.0], north);
        let high = stage.trace([0.5, 2.8, -2.0], north);
        assert!(fabric[2] > fabric[0], "blue-grey fabric: {fabric:?}");
        assert!(wall[0] > wall[2], "the yellow wall: {wall:?}");
        assert!(
            low[2] > low[0],
            "the panel's upper block, low: fabric {low:?}"
        );
        assert!(high[0] > high[2], "over the rail, the wall: {high:?}");
        // From above: a sixteenth beside the panel's face, the floor; on the panel, nothing at its
        // top in the air, and in its slit the lower block's dark top.
        let down = [0.0, -1.0, 0.0];
        let floor = stage.trace([0.5, 3.5, 6.5 / 16.0], down);
        let slit = stage.trace([0.5, 3.5, 0.5], down);
        let sum = |c: [f32; 3]| c[0] + c[1] + c[2];
        assert!(sum(floor) > 1.5 * sum(slit), "{floor:?} {slit:?}");
    }
}

// ------------------------------------------------------------------ item models

/// A point of a Java model's box turned as the game turns the box (`rotation`): about the axis
/// `axis` through `origin`, right-handed, by `angle` degrees.
#[must_use]
pub fn turn_point(p: [f64; 3], axis: &str, angle: f64, origin: [f64; 3]) -> [f64; 3] {
    let (s, c) = angle.to_radians().sin_cos();
    let [x, y, z] = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let q = match axis {
        "x" => [x, y * c - z * s, y * s + z * c],
        "y" => [x * c + z * s, y, -x * s + z * c],
        _ => [x * c - y * s, x * s + y * c, z],
    };
    [q[0] + origin[0], q[1] + origin[1], q[2] + origin[2]]
}

/// A JSON value, enough to read the pack's item models in the pictures and their checks.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// Reads a whole JSON text; `None` if it is not one value of JSON.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut p = JsonReader {
            b: text.as_bytes(),
            i: 0,
        };
        let v = p.value()?;
        p.space();
        (p.i == p.b.len()).then_some(v)
    }

    /// An object's value for `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    #[must_use]
    pub fn num(&self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(*n),
            _ => None,
        }
    }

    #[must_use]
    pub fn str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    /// An array's items (none for anything else).
    #[must_use]
    pub fn arr(&self) -> &[Self] {
        match self {
            Self::Arr(a) => a,
            _ => &[],
        }
    }

    /// An object's keys and values (none for anything else).
    #[must_use]
    pub fn entries(&self) -> &[(String, Self)] {
        match self {
            Self::Obj(o) => o,
            _ => &[],
        }
    }
}

struct JsonReader<'a> {
    b: &'a [u8],
    i: usize,
}

impl JsonReader<'_> {
    fn space(&mut self) {
        while self.b.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.space();
        (self.b.get(self.i) == Some(&c)).then(|| self.i += 1)
    }

    fn value(&mut self) -> Option<Json> {
        self.space();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut out = Vec::new();
                if self.eat(b'}').is_some() {
                    return Some(Json::Obj(out));
                }
                loop {
                    self.space();
                    let Json::Str(k) = self.string()? else {
                        return None;
                    };
                    self.eat(b':')?;
                    out.push((k, self.value()?));
                    if self.eat(b',').is_none() {
                        self.eat(b'}')?;
                        return Some(Json::Obj(out));
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut out = Vec::new();
                if self.eat(b']').is_some() {
                    return Some(Json::Arr(out));
                }
                loop {
                    out.push(self.value()?);
                    if self.eat(b',').is_none() {
                        self.eat(b']')?;
                        return Some(Json::Arr(out));
                    }
                }
            }
            b'"' => self.string(),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'n' => self.word("null", Json::Null),
            _ => {
                let start = self.i;
                while self
                    .b
                    .get(self.i)
                    .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[start..self.i])
                    .ok()?
                    .parse()
                    .ok()
                    .map(Json::Num)
            }
        }
    }

    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }

    fn string(&mut self) -> Option<Json> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok().map(Json::Str),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                            let ch = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
                            self.i += 4;
                            out.extend_from_slice(ch.to_string().as_bytes());
                        }
                        other => out.push(other),
                    }
                }
                _ => out.push(c),
            }
        }
    }
}

/// The boxes of a Java item model as an item display draws it, each a [`Solid`] with its faces: the
/// model's boxes turned as the game turns them, the model half round about Y and centred on the
/// display's point, then the display's scale, rotation, translation and origin. `None` if the
/// model or its picture cannot be read.
#[must_use]
pub fn model_solids(
    model: &str,
    picture: &[u8],
    origin: [f64; 3],
    translation: [f64; 3],
    rotation: [f64; 4],
    scale: [f64; 3],
) -> Option<Vec<Solid>> {
    let json = Json::parse(model)?;
    let picture = std::sync::Arc::new(decode_png(picture)?);
    let world = |m: [f64; 3]| {
        let v = (
            (8.0 - m[0]) / 16.0 * scale[0],
            (m[1] - 8.0) / 16.0 * scale[1],
            (8.0 - m[2]) / 16.0 * scale[2],
        );
        let r = crate::props::rotate(rotation, v);
        [
            origin[0] + translation[0] + r.0,
            origin[1] + translation[1] + r.1,
            origin[2] + translation[2] + r.2,
        ]
    };
    let mut out = Vec::new();
    for e in json.get("elements")?.arr() {
        let v = |key: &str| -> Option<[f64; 3]> {
            let a = e.get(key)?.arr();
            Some([a.first()?.num()?, a.get(1)?.num()?, a.get(2)?.num()?])
        };
        let (from, mut to) = (v("from")?, v("to")?);
        // A flat box (a plane of twigs) gets a hair of thickness, so that the ray meets it.
        for k in 0..3 {
            if to[k] - from[k] < 0.01 {
                to[k] = from[k] + 0.01;
            }
        }
        let turn = match e.get("rotation") {
            Some(r) => {
                let o = r.get("origin")?.arr();
                Some((
                    r.get("axis")?.str()?.to_owned(),
                    r.get("angle")?.num()?,
                    [o.first()?.num()?, o.get(1)?.num()?, o.get(2)?.num()?],
                ))
            }
            None => None,
        };
        let point = |m: [f64; 3]| {
            world(match &turn {
                Some((axis, angle, o)) => turn_point(m, axis, *angle, *o),
                None => m,
            })
        };
        let o = point(from);
        let edge = |k: usize| {
            let mut m = from;
            m[k] = to[k];
            let w = point(m);
            [w[0] - o[0], w[1] - o[1], w[2] - o[2]]
        };
        let faces = e.get("faces")?;
        let uv = ["west", "east", "down", "up", "north", "south"].map(|name| {
            let a = faces.get(name)?.get("uv")?.arr();
            Some([
                a.first()?.num()? / 16.0,
                a.get(1)?.num()? / 16.0,
                a.get(2)?.num()? / 16.0,
                a.get(3)?.num()? / 16.0,
            ])
        });
        if let Some(mut solid) = Solid::new(o, [edge(0), edge(1), edge(2)], [0.5; 3]) {
            solid.faces = Some(Faces {
                picture: picture.clone(),
                uv,
                shade: e.get("shade") != Some(&Json::Bool(false)),
            });
            out.push(solid);
        }
    }
    Some(out)
}

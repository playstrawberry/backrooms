//! The map on Tab, its picture: the header text that draws one level's map with only a
//! player's open cells, from the pack's own fonts.
//!
//! The pack tool measures the fonts when it builds the pack and writes `<pack>-fonts.json`; the
//! game keeps a copy (`pack/backrooms-demo-fonts.json`, the same bytes, a test checks it) and reads
//! it here. Each level has two things in it:
//!
//! - **the backdrop**, one black image the size of the level's map, in the font of the images:
//!   drawn first, then a move back to where it began, so the line's width is the map's alone;
//! - **the map**, one font per level whose characters are its tiles (one tile, one `tab_map` cell),
//!   each row of tiles drawn one tile lower than the row before. A player's open cells are drawn
//!   over the backdrop, each at its place; every other cell is moved past, so it stays black.
//!
//! - **his arrow**, one letter of the arrow sheet: eight arrows, one per way he can face
//!   (`tab_map::facing`), the sheet placed at the height of every row of the maps (one small font
//!   per height). It is drawn over his own cell, its 8 x 8 box centred on the cell's 4 x 4 tile, from
//!   where the map's line ends and back there, so the line keeps the map's width.
//!
//! The whole map is one line of text; empty lines under it make room for it in the Tab list. Java
//! only: a Bedrock player's list has no header.

use std::sync::OnceLock;

use crate::geom::Level;
use crate::tab_map::{Explored, cells};

/// What the pack tool measured, as the pack build wrote it.
pub const FONTS_JSON: &str = include_str!("../pack/backrooms-demo-fonts.json");
/// The sheet of his arrow in the pack's description.
pub const ARROW_SHEET: &str = "arrows";
/// Its letters, one per way (`tab_map::facing`): north, then clockwise by 45°. The pack tool keeps
/// the private use area for its own characters, so the letters are the arrows of Unicode; each
/// height of the sheet is a font of its own, so they meet no other letter.
pub const ARROWS: [char; 8] = [
    '\u{2191}', '\u{2197}', '\u{2192}', '\u{2198}', '\u{2193}', '\u{2199}', '\u{2190}', '\u{2196}',
];
/// The side of an arrow's box, in pixels: 8, so its middle is a 4 x 4 tile's middle.
pub const ARROW: i32 = 8;
/// From the top of a text line down to its baseline: nothing `h` high may start above `7 - h`.
pub const BASELINE: i32 = 7;
/// The height of a line of text in the Tab list, in interface pixels.
pub const LINE: i32 = 9;

/// One tile: its character and how far the text moves after it.
pub type Tile = Option<(char, i32)>;

/// A level's map in its font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFont {
    pub font: String,
    pub tile_width: i32,
    pub tile_height: i32,
    /// How far below the top of the line each row of tiles is drawn.
    pub tops: Vec<i32>,
    /// Row by row, column by column, as `tab_map`'s cells.
    pub rows: Vec<Vec<Tile>>,
}

/// A level's black backdrop: one image in the font of the images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backdrop {
    pub text: char,
    pub advance: i32,
    pub width: i32,
    pub height: i32,
    pub top: i32,
}

/// The arrow sheet at one height: its font and each arrow's advance, in [`ARROWS`] order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrowFont {
    pub top: i32,
    pub font: String,
    pub advances: [i32; 8],
}

/// Everything the header needs, per level in `Level::index` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    /// The font of the images (the backdrops).
    pub images: String,
    /// The move characters and their pixels (negative: left), the same in every font of the pack.
    pub moves: Vec<(char, i32)>,
    pub maps: Vec<MapFont>,
    pub backdrops: Vec<Backdrop>,
    /// The arrow sheet at every height a row of a map has, by `top`.
    pub arrows: Vec<ArrowFont>,
}

/// His arrow over his cell, drawn after the map: a move from where the map's line ends
/// to the arrow's box, the arrow, and a move back there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    /// The move to the arrow, in [`Fonts::images`].
    pub to: String,
    pub arrow: char,
    /// The arrow sheet's font at his row's height.
    pub font: String,
    /// The move back to where the map's line ended, in [`Fonts::images`].
    pub back: String,
}

/// One header: the backdrop's text (in [`Fonts::images`]), the map's text (in its map font), his
/// arrow and the empty lines under them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub backdrop: String,
    pub map: String,
    /// None when he stands in no cell of this level.
    pub marker: Option<Marker>,
    pub font: String,
    pub lines: usize,
}

fn one_char(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

fn int(v: &serde_json::Value) -> Option<i32> {
    v.as_i64().and_then(|n| i32::try_from(n).ok())
}

impl Fonts {
    /// The game's own copy, read once.
    #[must_use]
    pub fn get() -> Option<&'static Self> {
        static FONTS: OnceLock<Option<Fonts>> = OnceLock::new();
        FONTS.get_or_init(|| Self::parse(FONTS_JSON).ok()).as_ref()
    }

    /// Reads a `-fonts.json` of format 1: a backdrop image `<level id>_dark` and a map `<level id>`
    /// for every level, each map exactly the level's cells, and the arrow sheet at the height of
    /// every row of a map.
    ///
    /// # Errors
    /// Not that file, a level's backdrop or map missing or not the level's size, or a row of a map
    /// without its arrows.
    pub fn parse(json: &str) -> Result<Self, String> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if v["format"].as_i64() != Some(1) {
            return Err("not a fonts file of format 1".into());
        }
        let images = v["font"].as_str().ok_or("no font of images")?.to_owned();
        let moves = v["moves"]
            .as_object()
            .ok_or("no moves")?
            .iter()
            .map(|(c, px)| Some((one_char(c)?, int(px)?)))
            .collect::<Option<Vec<_>>>()
            .ok_or("a bad move")?;
        let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
        let (all_images, all_maps) = (list("images"), list("maps"));
        let mut arrows = Vec::new();
        for sheet in list("sheets") {
            if sheet["sheet"].as_str() != Some(ARROW_SHEET) {
                continue;
            }
            let top = int(&sheet["top"]).ok_or("an arrow sheet without its top")?;
            let bad = |what: &str| format!("the arrows at {top}: {what}");
            if int(&sheet["height"]) != Some(ARROW) {
                return Err(bad("not the arrows' height"));
            }
            let mut advances = [0; 8];
            for (advance, letter) in advances.iter_mut().zip(ARROWS) {
                *advance = int(&sheet["advances"][letter.to_string()])
                    .filter(|a| (1..=ARROW + 1).contains(a))
                    .ok_or_else(|| bad("an arrow missing"))?;
            }
            arrows.push(ArrowFont {
                top,
                font: sheet["font"]
                    .as_str()
                    .ok_or_else(|| bad("no font"))?
                    .to_owned(),
                advances,
            });
        }
        let mut maps = Vec::new();
        let mut backdrops = Vec::new();
        for level in Level::ALL {
            let (columns, rows) = cells(level);
            let bad = |what: &str| format!("{}: {what}", level.id());
            let m = all_maps
                .iter()
                .find(|m| m["map"].as_str() == Some(level.id()))
                .ok_or_else(|| bad("no map"))?;
            let tile_width = int(&m["tile_width"]).ok_or_else(|| bad("no tile width"))?;
            let tile_height = int(&m["tile_height"]).ok_or_else(|| bad("no tile height"))?;
            let rows_of = m["rows"].as_array().ok_or_else(|| bad("no rows"))?;
            if rows_of.len() != rows as usize {
                return Err(bad("not its cells' rows"));
            }
            let mut tiles = Vec::with_capacity(rows_of.len());
            let mut tops = Vec::with_capacity(rows_of.len());
            for row in rows_of {
                let top = int(&row["top"]).ok_or_else(|| bad("a row without its top"))?;
                let arrow = top + (tile_height - ARROW) / 2;
                if arrows.iter().all(|a| a.top != arrow) {
                    return Err(bad(&format!("no arrows at {arrow} for the row at {top}")));
                }
                tops.push(top);
                let (texts, advances) = (row["text"].as_array(), row["advance"].as_array());
                let (Some(texts), Some(advances)) = (texts, advances) else {
                    return Err(bad("a row without its tiles"));
                };
                if texts.len() != columns as usize || advances.len() != texts.len() {
                    return Err(bad("not its cells' columns"));
                }
                let row = texts
                    .iter()
                    .zip(advances)
                    .map(|(t, a)| match (t.as_str()?, int(a)?) {
                        ("", 0) => Some(None),
                        (t, a) => Some(Some((one_char(t)?, a))),
                    })
                    .collect::<Option<Vec<Tile>>>()
                    .ok_or_else(|| bad("a bad tile"))?;
                tiles.push(row);
            }
            maps.push(MapFont {
                font: m["font"].as_str().ok_or_else(|| bad("no font"))?.to_owned(),
                tile_width,
                tile_height,
                tops,
                rows: tiles,
            });
            let name = format!("{}_dark", level.id());
            let d = all_images
                .iter()
                .find(|i| i["image"].as_str() == Some(&name))
                .ok_or_else(|| bad("no backdrop"))?;
            let field = |key: &str| int(&d[key]).ok_or_else(|| bad(key));
            let backdrop = Backdrop {
                text: d["text"]
                    .as_str()
                    .and_then(one_char)
                    .ok_or_else(|| bad("text"))?,
                advance: field("advance")?,
                width: field("width")?,
                height: field("height")?,
                top: field("top")?,
            };
            if backdrop.width != tile_width * columns.cast_signed() {
                return Err(bad("the backdrop is not the map's width"));
            }
            backdrops.push(backdrop);
        }
        Ok(Self {
            images,
            moves,
            maps,
            backdrops,
            arrows,
        })
    }

    /// The characters that move the text by `pixels` (left when negative).
    #[must_use]
    pub fn shift(&self, pixels: i32) -> String {
        let mut moves: Vec<(char, i32)> = self
            .moves
            .iter()
            .copied()
            .filter(|(_, px)| *px != 0 && (*px < 0) == (pixels < 0))
            .collect();
        moves.sort_by_key(|(_, px)| -px.abs());
        let mut left = pixels;
        let mut out = String::new();
        for (c, px) in moves {
            if px.abs() <= left.abs() {
                out.push(c);
                left -= px;
            }
        }
        out
    }

    /// The header of `level` for a player whose open cells are `explored` (none: all black).
    #[must_use]
    pub fn header(&self, level: Level, explored: Option<&Explored>) -> Header {
        self.header_at(level, explored, None)
    }

    /// The arrow sheet's font at `top`.
    #[must_use]
    pub fn arrows_at(&self, top: i32) -> Option<&ArrowFont> {
        self.arrows.iter().find(|a| a.top == top)
    }

    /// Where his arrow's box is drawn over the cell `(column, row)` of `level`: its left edge from
    /// the start of the map, and its top from the top of the line; centred on the cell's tile.
    #[must_use]
    pub fn arrow_box(&self, level: Level, column: u32, row: u32) -> Option<(i32, i32)> {
        let map = &self.maps[level.index()];
        let top = *map.tops.get(row as usize)?;
        (column < cells(level).0).then(|| {
            (
                map.tile_width * column.cast_signed() + (map.tile_width - ARROW) / 2,
                top + (map.tile_height - ARROW) / 2,
            )
        })
    }

    /// [`Fonts::header`] with his arrow over the cell `(column, row)` he stands in,
    /// pointing his way (`tab_map::facing`, `0..8`). His cell itself is drawn as any open cell.
    #[must_use]
    pub fn header_at(
        &self,
        level: Level,
        explored: Option<&Explored>,
        here: Option<((u32, u32), u8)>,
    ) -> Header {
        let map = &self.maps[level.index()];
        let dark = self.backdrops[level.index()];
        let mut backdrop = String::from(dark.text);
        backdrop.push_str(&self.shift(-dark.advance));
        let mut text = String::new();
        let mut pen = 0;
        if let Some(e) = explored {
            for (row, tiles) in (0_u32..).zip(&map.rows) {
                for (column, tile) in (0_u32..).zip(tiles) {
                    let Some((c, advance)) = *tile else { continue };
                    if !e.is_open(level, column, row) {
                        continue;
                    }
                    let x = map.tile_width * column.cast_signed();
                    text.push_str(&self.shift(x - pen));
                    text.push(c);
                    pen = x + advance;
                }
            }
        }
        text.push_str(&self.shift(dark.width - pen));
        let marker = here.and_then(|((column, row), way)| {
            let (left, top) = self.arrow_box(level, column, row)?;
            let font = self.arrows_at(top)?;
            let way = usize::from(way) % ARROWS.len();
            Some(Marker {
                to: self.shift(left - dark.width),
                arrow: ARROWS[way],
                font: font.font.clone(),
                back: self.shift(dark.width - left - font.advances[way]),
            })
        });
        // Room under the line for the map and for an arrow on its last row, which reaches past it.
        let last = map
            .tops
            .last()
            .map_or(0, |t| t + (map.tile_height - ARROW) / 2 + ARROW);
        let bottom = (dark.top + dark.height).max(last);
        Header {
            backdrop,
            map: text,
            marker,
            font: map.font.clone(),
            lines: ((bottom + LINE - 1) / LINE).unsigned_abs() as usize,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a header back as the client lays it out: where each map tile is drawn, and where the
    /// text ends. Panics on a character that is neither a move nor a tile.
    fn lay_out(fonts: &Fonts, level: Level, text: &str) -> (Vec<(u32, u32, i32)>, i32) {
        let map = &fonts.maps[level.index()];
        let mut pen = 0;
        let mut drawn = Vec::new();
        for c in text.chars() {
            if let Some((_, px)) = fonts.moves.iter().find(|(m, _)| *m == c) {
                pen += px;
                continue;
            }
            let (row, column, advance) = map
                .rows
                .iter()
                .enumerate()
                .find_map(|(r, tiles)| {
                    tiles.iter().enumerate().find_map(|(col, t)| {
                        t.filter(|(ch, _)| *ch == c)
                            .map(|(_, a)| (r as u32, col as u32, a))
                    })
                })
                .unwrap_or_else(|| panic!("{c:?} is no tile of {level:?}"));
            drawn.push((column, row, pen));
            pen += advance;
        }
        (drawn, pen)
    }

    fn real() -> &'static Fonts {
        Fonts::get().expect("the committed fonts read")
    }

    #[test]
    fn the_committed_fonts_have_every_level_cut_as_its_cells() {
        let fonts = real();
        assert_eq!(fonts.images, "backrooms_demo:fonts/ui");
        for level in Level::ALL {
            let (columns, rows) = cells(level);
            let map = &fonts.maps[level.index()];
            assert_eq!(
                map.font,
                format!("backrooms_demo:fonts/maps/{}", level.id())
            );
            assert_eq!(map.rows.len(), rows as usize, "{level:?}");
            assert!(map.rows.iter().all(|r| r.len() == columns as usize));
            let dark = fonts.backdrops[level.index()];
            assert_eq!(dark.width, map.tile_width * columns.cast_signed());
            assert_eq!(dark.advance, dark.width + 1, "a full black image");
        }
    }

    #[test]
    fn a_shift_moves_exactly_its_pixels_either_way() {
        let fonts = real();
        for px in [-233, -197, -5, -1, 0, 1, 3, 4, 8, 196, 232, 1000] {
            let text = fonts.shift(px);
            let (drawn, pen) = lay_out(fonts, Level::L0, &text);
            assert!(drawn.is_empty());
            assert_eq!(pen, px);
            assert!(text.chars().count() <= 11);
        }
        assert_eq!(fonts.shift(0), "");
    }

    #[test]
    fn nothing_open_is_all_black_and_as_wide_as_the_map() {
        let fonts = real();
        for level in Level::ALL {
            let h = fonts.header(level, None);
            let dark = fonts.backdrops[level.index()];
            assert!(h.backdrop.starts_with(dark.text));
            let back = &h.backdrop[dark.text.len_utf8()..];
            assert_eq!(lay_out(fonts, level, back).1, -dark.advance);
            let (drawn, pen) = lay_out(fonts, level, &h.map);
            assert!(drawn.is_empty(), "{level:?}");
            assert_eq!(pen, dark.width, "the line is the map's width");
            assert_eq!(h.font, fonts.maps[level.index()].font);
            // Room for the whole map under its line, and for an arrow on its last row.
            let map = &fonts.maps[level.index()];
            let (_, arrow_top) = fonts
                .arrow_box(level, 0, map.rows.len() as u32 - 1)
                .unwrap();
            let bottom = (dark.top + dark.height).max(arrow_top + ARROW);
            assert!(h.lines as i32 * LINE >= bottom, "{level:?}");
            assert!(
                (h.lines as i32 - 1) * LINE < bottom,
                "{level:?}: no more than needed"
            );
            assert_eq!(h.marker, None);
            assert_eq!(fonts.header(level, Some(&Explored::default())), h);
        }
    }

    #[test]
    fn each_open_cell_is_drawn_at_its_place_and_only_those() {
        let fonts = real();
        for level in Level::ALL {
            let [x1, z1, x2, z2] = level.area();
            let mut e = Explored::default();
            for (x, z) in [
                (x1, z1),
                (x2, z2),
                (x1 + 40, z1 + 24),
                ((x1 + x2) / 2, (z1 + z2) / 2),
            ] {
                e.visit(level, x, z);
            }
            let map = &fonts.maps[level.index()];
            let (drawn, pen) = lay_out(fonts, level, &fonts.header(level, Some(&e)).map);
            assert_eq!(pen, fonts.backdrops[level.index()].width);
            let (columns, rows) = cells(level);
            let mut want = Vec::new();
            for row in 0..rows {
                for column in 0..columns {
                    if e.is_open(level, column, row)
                        && map.rows[row as usize][column as usize].is_some()
                    {
                        want.push((column, row, map.tile_width * column.cast_signed()));
                    }
                }
            }
            assert!(!want.is_empty(), "{level:?}");
            assert_eq!(drawn, want, "{level:?}");
        }
    }

    /// Plays his marker back from where the map's line ends (the map's width): the arrow drawn,
    /// its font, where its box's left edge is, and where the text ends.
    fn lay_out_marker(fonts: &Fonts, level: Level, m: &Marker) -> (char, String, i32, i32) {
        let dark = fonts.backdrops[level.index()];
        let (to, x) = lay_out(fonts, level, &m.to);
        assert!(to.is_empty(), "the move to the arrow draws nothing");
        let font = fonts
            .arrows
            .iter()
            .find(|a| a.font == m.font)
            .expect("an arrow font");
        let way = ARROWS.iter().position(|a| *a == m.arrow).expect("an arrow");
        let left = dark.width + x;
        let (back, moved) = lay_out(fonts, level, &m.back);
        assert!(back.is_empty(), "the move back draws nothing");
        (
            m.arrow,
            m.font.clone(),
            left,
            left + font.advances[way] + moved,
        )
    }

    /// His arrow is drawn over his own cell, centred on it, pointing his way, on every
    /// level, at its first, middle and last row and column; the map under it is drawn as before and
    /// the line keeps the map's width.
    #[test]
    fn his_arrow_is_drawn_on_his_cell_pointing_his_way() {
        let fonts = real();
        for level in Level::ALL {
            let (columns, rows) = cells(level);
            let map = &fonts.maps[level.index()];
            let dark = fonts.backdrops[level.index()];
            let mut e = Explored::default();
            let [x1, z1, ..] = level.area();
            e.visit(level, x1, z1);
            for row in [0, rows / 2, rows - 1] {
                for column in [0, columns / 2, columns - 1] {
                    for way in 0..8_u8 {
                        let h = fonts.header_at(level, Some(&e), Some(((column, row), way)));
                        assert_eq!(h.map, fonts.header(level, Some(&e)).map, "the map itself");
                        assert_eq!(lay_out(fonts, level, &h.map).1, dark.width);
                        let m = h.marker.as_ref().expect("his arrow");
                        let (arrow, font, left, end) = lay_out_marker(fonts, level, m);
                        assert_eq!(arrow, ARROWS[usize::from(way)], "{level:?} {way}");
                        assert_eq!(end, dark.width, "{level:?}: the line keeps its width");
                        // Its box is centred on his cell's tile, both ways.
                        let top = fonts.arrows.iter().find(|a| a.font == font).unwrap().top;
                        let (x, y) = (
                            map.tile_width * column.cast_signed(),
                            map.tops[row as usize],
                        );
                        assert_eq!(2 * left + ARROW, 2 * x + map.tile_width, "{level:?}");
                        assert_eq!(2 * top + ARROW, 2 * y + map.tile_height, "{level:?}");
                        // The game draws it: its top is no higher than its height allows.
                        assert!(top >= BASELINE - ARROW, "{level:?} row {row}");
                        // And the lines under the header make room for it.
                        assert!(top + ARROW <= h.lines as i32 * LINE, "{level:?} row {row}");
                    }
                }
            }
            // Out of the level's cells, or nowhere: no arrow.
            assert_eq!(
                fonts.header_at(level, None, Some(((columns, 0), 0))).marker,
                None
            );
            assert_eq!(
                fonts.header_at(level, None, Some(((0, rows), 0))).marker,
                None
            );
            assert_eq!(fonts.header_at(level, None, None).marker, None);
        }
    }

    /// The arrow sheet is placed at the height of every row of every map, its eight
    /// arrows measured, and nothing else of the arrows is placed.
    #[test]
    fn the_arrows_are_placed_at_every_row_of_every_map() {
        let fonts = real();
        let mut wanted = std::collections::BTreeSet::new();
        for level in Level::ALL {
            let (columns, rows) = cells(level);
            for row in 0..rows {
                let (_, top) = fonts.arrow_box(level, columns - 1, row).unwrap();
                assert!(fonts.arrows_at(top).is_some(), "{level:?} row {row}");
                wanted.insert(top);
            }
        }
        let placed: std::collections::BTreeSet<i32> = fonts.arrows.iter().map(|a| a.top).collect();
        assert_eq!(placed, wanted, "one height per row height, no more");
        for a in &fonts.arrows {
            assert!(
                a.font.starts_with("backrooms_demo:fonts/arrows_"),
                "{}",
                a.font
            );
            assert!(a.advances.iter().all(|w| (2..=ARROW + 1).contains(w)));
        }
    }

    /// The header is sent again only when a cell opens: even a whole level open stays a small text.
    #[test]
    fn a_whole_level_open_is_a_few_kilobytes() {
        let fonts = real();
        for level in Level::ALL {
            let [x1, z1, x2, z2] = level.area();
            let mut e = Explored::default();
            for x in (x1..=x2).step_by(8) {
                for z in (z1..=z2).step_by(8) {
                    e.visit(level, x, z);
                }
            }
            let h = fonts.header(level, Some(&e));
            assert!(
                h.map.len() + h.backdrop.len() <= 24 * 1024,
                "{level:?}: {}",
                h.map.len()
            );
        }
    }

    #[test]
    fn a_file_that_is_not_the_games_is_refused() {
        assert!(Fonts::parse("").is_err());
        assert!(Fonts::parse("{\"format\": 2}").is_err());
        let without_level4 = FONTS_JSON.replace("\"map\":\"level4\"", "\"map\":\"other\"");
        assert_ne!(without_level4, FONTS_JSON);
        assert!(Fonts::parse(&without_level4).is_err());
        // Without its arrows, a map's rows are refused.
        let without_arrows = FONTS_JSON.replace("\"sheet\":\"arrows\"", "\"sheet\":\"other\"");
        assert_ne!(without_arrows, FONTS_JSON);
        assert!(
            Fonts::parse(&without_arrows)
                .unwrap_err()
                .contains("no arrows")
        );
    }
}

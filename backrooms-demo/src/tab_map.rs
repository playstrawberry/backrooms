//! The map on Tab, its pure part: which places of each level a player has been to.
//!
//! Holding Tab shows the map of the places walked, and only those; the rest is black. This module
//! keeps that record; it draws nothing and makes no server call (the picture is `tab_map_font`).
//!
//! - **A cell** is [`CELL`] x [`CELL`] blocks of a level's area (`Level::area`, Level 0 with its
//!   outskirts). A cell opens when the player stands in it; it never closes during a run. The
//!   picture may draw coarser tiles than the cells (a tile is open when any of its cells is).
//! - **Per player** (`design/platform-features.md`, "The map on Tab": a friend's walk does not
//!   open his map). [`Explored::union`] is the party's view, if the design ever shares it.
//! - **Cost**: one integer division and one bit test per move; a move only matters when it
//!   opens a cell ([`Maps::moved`] says so), which is when a picture would be sent again.
//! - **His way**: the way he looks, in eight ways of 45° ([`facing`]), for his arrow on
//!   the map; a few float operations and one comparison per move or turn ([`Maps::turn`]).
//! - **Runs** (`runs.rs`): a join starts a new run with nothing open ([`Maps::start`]). A player
//!   who leaves alive keeps his map with his seat in the kept run ([`Maps::keep`]); `/continue`
//!   gives it back with the seat ([`Maps::resume`]); a run that ends takes its maps with it
//!   ([`Maps::retain_runs`]). Saved as `tab-map.tsv` beside `runs.tsv`, at the same moments.

use std::collections::{BTreeMap, HashMap};

use crate::data::Id;
use crate::geom::Level;

/// The side of a cell, in blocks.
pub const CELL: i32 = 8;
/// The first line of the save.
pub const HEADER: &str = "backrooms tab-map 1";
/// At most this many kept maps (one per member of a kept run); past it, the oldest run's go first.
pub const MAX_KEPT: usize = 20_000;
/// A save larger than this is refused.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

/// A level's cells: `(columns, rows)` over its area, the last ones cut by its edge.
#[must_use]
pub const fn cells(level: Level) -> (u32, u32) {
    let [x1, z1, x2, z2] = level.area();
    (
        ((x2 - x1 + 1 + CELL - 1) / CELL) as u32,
        ((z2 - z1 + 1 + CELL - 1) / CELL) as u32,
    )
}

/// The cell `(column, row)` of a block column, or none outside the level's area.
#[must_use]
pub fn cell_of(level: Level, block_x: i32, block_z: i32) -> Option<(u32, u32)> {
    if !level.contains(block_x, block_z) {
        return None;
    }
    let [x1, z1, ..] = level.area();
    // Inside the area both offsets are 0 or more, so the casts lose nothing.
    Some((
        ((block_x - x1) / CELL).cast_unsigned(),
        ((block_z - z1) / CELL).cast_unsigned(),
    ))
}

/// The ways his arrow points on the map: north (up the map), then clockwise by 45°.
pub const FACINGS: u8 = 8;
/// How far past the edge between two ways, in degrees, a look turns his arrow: a look held on
/// the edge does not flip it back and forth.
pub const FACING_SLACK: f32 = 5.0;

/// The way a look of `yaw` (Minecraft degrees: 0 south, 90 west, 180 north, -90 east) points on
/// the map, `0..FACINGS` clockwise from north; `previous`, his way so far, stays until the look is
/// [`FACING_SLACK`] past its edge.
#[must_use]
pub fn facing(yaw: f32, previous: Option<u8>) -> u8 {
    // Clockwise from north, as the map is drawn (north up, east right).
    let heading = (yaw + 180.0).rem_euclid(360.0);
    let way = |h: f32| ((h / 45.0).round() as i32).rem_euclid(i32::from(FACINGS)) as u8;
    let now = way(heading);
    match previous {
        Some(before) if before < FACINGS && before != now => {
            // How far the look is from the middle of his way so far, either side.
            let off = (heading - f32::from(before) * 45.0).rem_euclid(360.0);
            if off.min(360.0 - off) <= 22.5 + FACING_SLACK {
                before
            } else {
                now
            }
        }
        _ => now,
    }
}

/// The bytes of one level's bits.
const fn bytes(level: Level) -> usize {
    let (columns, rows) = cells(level);
    (columns * rows).div_ceil(8) as usize
}

/// The bit of a cell: its index in the level's cells, row by row.
const fn bit(level: Level, column: u32, row: u32) -> usize {
    (row * cells(level).0 + column) as usize
}

/// The places of every level one player has been to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Explored {
    /// Per level (`Level::index`), one bit per cell, row by row; empty while nothing is open.
    bits: [Vec<u8>; 4],
}

impl Explored {
    /// He stands at the block column `(block_x, block_z)` of `level`: true when this opened a
    /// cell (only then would his picture change).
    pub fn visit(&mut self, level: Level, block_x: i32, block_z: i32) -> bool {
        let Some((column, row)) = cell_of(level, block_x, block_z) else {
            return false;
        };
        let bits = &mut self.bits[level.index()];
        if bits.is_empty() {
            bits.resize(bytes(level), 0);
        }
        let i = bit(level, column, row);
        let (byte, mask) = (i / 8, 1_u8 << (i % 8));
        let opened = bits[byte] & mask == 0;
        bits[byte] |= mask;
        opened
    }

    /// Whether the cell `(column, row)` of `level` is open.
    #[must_use]
    pub fn is_open(&self, level: Level, column: u32, row: u32) -> bool {
        let (columns, rows) = cells(level);
        if column >= columns || row >= rows {
            return false;
        }
        let i = bit(level, column, row);
        self.bits[level.index()]
            .get(i / 8)
            .is_some_and(|b| b & (1 << (i % 8)) != 0)
    }

    /// How many cells of `level` are open.
    #[must_use]
    pub fn open_count(&self, level: Level) -> usize {
        self.bits[level.index()]
            .iter()
            .map(|b| b.count_ones() as usize)
            .sum()
    }

    /// Nothing open anywhere.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|b| b.iter().all(|byte| *byte == 0))
    }

    /// Every cell open in either: a party's shared view.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        let mut out = self.clone();
        for (mine, theirs) in out.bits.iter_mut().zip(&other.bits) {
            if mine.is_empty() {
                mine.clone_from(theirs);
            } else {
                for (m, t) in mine.iter_mut().zip(theirs) {
                    *m |= t;
                }
            }
        }
        out
    }

    /// The saved form: `<level id>=<hex>` for each level with an open cell, separated by spaces.
    #[must_use]
    pub fn to_field(&self) -> String {
        let mut out = String::new();
        for level in Level::ALL {
            let bits = &self.bits[level.index()];
            if bits.iter().all(|b| *b == 0) {
                continue;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(level.id());
            out.push('=');
            for b in bits {
                out.push_str(&format!("{b:02x}"));
            }
        }
        out
    }

    /// A field of [`Self::to_field`]: every level at most once, its hex exactly its cells long,
    /// no bit past its last cell.
    #[must_use]
    pub fn from_field(field: &str) -> Option<Self> {
        let mut out = Self::default();
        for part in field.split(' ').filter(|p| !p.is_empty()) {
            let (id, hex) = part.split_once('=')?;
            let level = Level::ALL.into_iter().find(|l| l.id() == id)?;
            let bits = &mut out.bits[level.index()];
            if !bits.is_empty() || hex.len() != bytes(level) * 2 {
                return None;
            }
            *bits = (0..hex.len())
                .step_by(2)
                .map(|i| {
                    let pair = hex.get(i..i + 2)?;
                    if !pair.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return None;
                    }
                    u8::from_str_radix(pair, 16).ok()
                })
                .collect::<Option<Vec<u8>>>()?;
            // No bit past the last cell.
            let (columns, rows) = cells(level);
            let used = (columns * rows) % 8;
            if used != 0 && bits.last().is_some_and(|b| b >> used != 0) {
                return None;
            }
        }
        Some(out)
    }
}

/// The maps of the players online and the maps kept with the seats of kept runs.
#[derive(Debug, Default)]
pub struct Maps {
    live: HashMap<Id, Explored>,
    /// The last cell each online player stood in, so a move inside it costs one comparison.
    last: HashMap<Id, (Level, u32, u32)>,
    kept: BTreeMap<(u64, Id), Explored>,
    /// The level whose map each player's Tab header shows now.
    shown: HashMap<Id, Level>,
    /// The way each online player's arrow points ([`facing`]).
    facing: HashMap<Id, u8>,
}

impl Maps {
    /// A move of an online player to the block column `(block_x, block_z)` of `level`: true when
    /// it opened a cell. A spectator or a fallen player is not asked (he walks nowhere).
    pub fn moved(&mut self, id: Id, level: Level, block_x: i32, block_z: i32) -> bool {
        let Some((column, row)) = cell_of(level, block_x, block_z) else {
            return false;
        };
        if self.last.insert(id, (level, column, row)) == Some((level, column, row)) {
            return false;
        }
        self.live
            .entry(id)
            .or_default()
            .visit(level, block_x, block_z)
    }

    /// A move of an online player in `level` (as [`Self::moved`]): true when his Tab header must
    /// be drawn again, because he is in another cell (his marker moves; a cell may
    /// open) or it shows no map or another level's.
    pub fn update(&mut self, id: Id, level: Level, block_x: i32, block_z: i32) -> bool {
        let Some((column, row)) = cell_of(level, block_x, block_z) else {
            return false;
        };
        // His marker moves with him, so another cell draws it again even when open.
        let another = self.last.get(&id) != Some(&(level, column, row));
        self.moved(id, level, block_x, block_z);
        let other = self.shown.insert(id, level) != Some(level);
        another || other
    }

    /// The cell he stands in now, for his marker.
    #[must_use]
    pub fn here(&self, id: Id) -> Option<(Level, u32, u32)> {
        self.last.get(&id).copied()
    }

    /// He looks along `yaw` (on any move or turn): true when his header shows a map and his
    /// arrow must point another way ([`facing`]).
    pub fn turn(&mut self, id: Id, yaw: f32) -> bool {
        let before = self.facing.get(&id).copied();
        let way = facing(yaw, before);
        if before == Some(way) {
            return false;
        }
        self.facing.insert(id, way);
        self.shown.contains_key(&id)
    }

    /// The way his arrow points.
    #[must_use]
    pub fn facing_of(&self, id: Id) -> Option<u8> {
        self.facing.get(&id).copied()
    }

    /// He is in no level (the office, a section, the lobby, gone): true when his header showed a
    /// map, which must be taken away.
    pub fn hide(&mut self, id: Id) -> bool {
        self.shown.remove(&id).is_some()
    }

    /// His map, if anything of it is open.
    #[must_use]
    pub fn of(&self, id: Id) -> Option<&Explored> {
        self.live.get(&id).filter(|e| !e.is_empty())
    }

    /// The union of the maps of `ids` (a party's view).
    #[must_use]
    pub fn party(&self, ids: &[Id]) -> Explored {
        ids.iter()
            .filter_map(|id| self.live.get(id))
            .fold(Explored::default(), |all, e| all.union(e))
    }

    /// A new run of his begins (a join): nothing is open.
    pub fn start(&mut self, id: Id) {
        self.forget(id);
    }

    /// He left alive and his seat was kept in `run`: his map goes with it.
    pub fn keep(&mut self, run: u64, id: Id) {
        self.last.remove(&id);
        self.facing.remove(&id);
        self.shown.remove(&id);
        let Some(map) = self.live.remove(&id).filter(|e| !e.is_empty()) else {
            return;
        };
        self.kept.insert((run, id), map);
        while self.kept.len() > MAX_KEPT {
            self.kept.pop_first();
        }
    }

    /// He went on with `run` (`/continue` took his seat): his map comes back. False when the run
    /// kept none for him (he starts with nothing open).
    pub fn resume(&mut self, run: u64, id: Id) -> bool {
        let Some(map) = self.kept.remove(&(run, id)) else {
            return false;
        };
        self.last.remove(&id);
        self.shown.remove(&id);
        self.live.insert(id, map);
        true
    }

    /// He left without a kept seat (dead, back to the lobby, the story finished): his map goes.
    pub fn forget(&mut self, id: Id) {
        self.live.remove(&id);
        self.facing.remove(&id);
        self.last.remove(&id);
        self.shown.remove(&id);
    }

    /// Drops the kept maps of every run `live` no longer knows.
    pub fn retain_runs(&mut self, live: &dyn Fn(u64) -> bool) {
        self.kept.retain(|(run, _), _| live(*run));
    }

    /// How many maps are kept.
    #[must_use]
    pub fn kept_len(&self) -> usize {
        self.kept.len()
    }

    /// The save: the header, then `<run><TAB><player><TAB><field>` per kept map.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = format!("{HEADER}\n");
        for ((run, id), map) in &self.kept {
            out.push_str(&format!("{run}\t{id:032x}\t{}\n", map.to_field()));
        }
        out
    }

    /// Reads a save of [`Self::to_text`] into the kept maps (nobody is online yet).
    ///
    /// # Errors
    /// Larger than [`MAX_FILE_BYTES`], another header, a bad line (its number), a map kept twice,
    /// or more than [`MAX_KEPT`] maps.
    pub fn from_text(text: &str) -> Result<Self, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err("the tab map file is too large".into());
        }
        let mut lines = text.lines();
        if lines.next().map(str::trim) != Some(HEADER) {
            return Err("not a tab map file".into());
        }
        let mut out = Self::default();
        for (n, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let bad = || format!("line {} is not valid", n + 2);
            let [run, id, field] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(bad());
            };
            let run: u64 = run.parse().map_err(|_| bad())?;
            if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(bad());
            }
            let id = Id::from_str_radix(id, 16).map_err(|_| bad())?;
            let map = Explored::from_field(field)
                .filter(|e| !e.is_empty())
                .ok_or_else(bad)?;
            if out.kept.insert((run, id), map).is_some() {
                return Err(bad());
            }
            if out.kept.len() > MAX_KEPT {
                return Err("too many kept tab maps".into());
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Id = 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef;
    const B: Id = 0xfedc_ba98_7654_3210_fedc_ba98_7654_3210;

    #[test]
    fn every_level_is_cut_into_cells_over_its_whole_area() {
        for level in Level::ALL {
            let [x1, z1, x2, z2] = level.area();
            let (columns, rows) = cells(level);
            assert_eq!(cell_of(level, x1, z1), Some((0, 0)), "{level:?}");
            assert_eq!(
                cell_of(level, x2, z2),
                Some((columns - 1, rows - 1)),
                "{level:?}"
            );
            assert_eq!(cell_of(level, x1 - 1, z1), None, "{level:?}");
            assert_eq!(cell_of(level, x1, z2 + 1), None, "{level:?}");
            assert_eq!(cell_of(level, x2 + 1, z2), None, "{level:?}");
            // Small enough to keep a map per player of every level.
            assert!(columns * rows <= 4_096, "{level:?}: {columns} x {rows}");
        }
        // Level 0 is its outskirts' box, not only its core (Level::area).
        assert_eq!(cells(Level::L0), (49, 49));
        assert_eq!(cell_of(Level::L0, -210, -112), Some((0, 0)));
        assert_eq!(cell_of(Level::L0, -203, -105), Some((0, 0)));
        assert_eq!(cell_of(Level::L0, -202, -112), Some((1, 0)));
    }

    #[test]
    fn a_cell_opens_once_where_he_stands_and_nowhere_else() {
        let mut e = Explored::default();
        assert!(e.is_empty());
        let [x1, z1, ..] = Level::L37.area();
        assert!(e.visit(Level::L37, x1 + 9, z1 + 17));
        assert!(!e.visit(Level::L37, x1 + 15, z1 + 23), "the same cell");
        assert!(e.is_open(Level::L37, 1, 2));
        assert!(!e.is_open(Level::L37, 2, 1));
        assert!(!e.is_open(Level::L4, 1, 2), "another level");
        assert_eq!(e.open_count(Level::L37), 1);
        assert_eq!(e.open_count(Level::L4), 0);
        assert!(
            !e.visit(Level::L37, x1 - 1, z1),
            "outside the level opens nothing"
        );
        assert!(e.visit(Level::L37, x1 + 16, z1 + 23));
        assert_eq!(e.open_count(Level::L37), 2);
        assert!(!e.is_empty());
    }

    #[test]
    fn a_partys_view_is_every_cell_any_member_opened() {
        let mut a = Explored::default();
        let mut b = Explored::default();
        let [x1, z1, ..] = Level::L4.area();
        a.visit(Level::L4, x1, z1);
        b.visit(Level::L4, x1 + 8, z1);
        b.visit(Level::L188, Level::L188.area()[0], Level::L188.area()[1]);
        let both = a.union(&b);
        assert!(both.is_open(Level::L4, 0, 0) && both.is_open(Level::L4, 1, 0));
        assert!(both.is_open(Level::L188, 0, 0));
        assert_eq!(both, b.union(&a));
        assert_eq!(a.open_count(Level::L4), 1, "his own map is untouched");
    }

    #[test]
    fn the_field_reads_back_and_refuses_what_it_did_not_write() {
        let mut e = Explored::default();
        assert_eq!(e.to_field(), "");
        assert_eq!(Explored::from_field(""), Some(Explored::default()));
        let [x1, z1, x2, z2] = Level::L0.area();
        e.visit(Level::L0, x1, z1);
        e.visit(Level::L0, x2, z2);
        e.visit(Level::L188, Level::L188.area()[2], Level::L188.area()[3]);
        let field = e.to_field();
        assert!(field.starts_with("level0="), "{field}");
        assert!(field.contains(" level188="), "{field}");
        assert!(!field.contains("level37"), "{field}");
        assert_eq!(Explored::from_field(&field), Some(e.clone()));

        let level0 = field.split(' ').next().unwrap();
        // Twice the same level, an unknown level, a short or long map, a bad digit.
        assert_eq!(Explored::from_field(&format!("{level0} {level0}")), None);
        assert_eq!(Explored::from_field("level9=00"), None);
        assert_eq!(Explored::from_field(&level0[..level0.len() - 2]), None);
        assert_eq!(Explored::from_field(&format!("{level0}00")), None);
        assert_eq!(Explored::from_field(&level0.replace('0', "g")), None);
        // A bit past Level 0's last cell (49 x 49 = 2401 cells: the last byte holds one).
        let mut past = level0.to_string();
        past.replace_range(past.len() - 2.., "03");
        assert_eq!(Explored::from_field(&past), None);
    }

    #[test]
    fn a_move_inside_his_last_cell_opens_nothing() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        assert!(m.moved(A, Level::L0, x1 + 3, z1 + 3));
        assert!(!m.moved(A, Level::L0, x1 + 4, z1 + 3));
        assert!(m.moved(A, Level::L0, x1 + 8, z1 + 3));
        assert!(
            !m.moved(A, Level::L0, x1 + 3, z1 + 3),
            "back into an open cell"
        );
        assert_eq!(m.of(A).unwrap().open_count(Level::L0), 2);
        assert!(m.of(B).is_none());
        assert!(!m.moved(B, Level::L0, x1 - 50, z1), "outside every cell");
        assert!(m.of(B).is_none());
    }

    #[test]
    fn friends_keep_their_own_maps_and_the_party_sees_both() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L37.area();
        m.moved(A, Level::L37, x1, z1);
        m.moved(B, Level::L37, x1 + 40, z1);
        assert!(!m.of(A).unwrap().is_open(Level::L37, 5, 0));
        let party = m.party(&[A, B]);
        assert!(party.is_open(Level::L37, 0, 0) && party.is_open(Level::L37, 5, 0));
    }

    #[test]
    fn a_kept_seat_keeps_his_map_and_continue_gives_it_back() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L4.area();
        m.moved(A, Level::L4, x1, z1);
        m.moved(B, Level::L4, x1 + 8, z1);
        let a_map = m.of(A).cloned().unwrap();
        m.keep(7, A);
        assert!(m.of(A).is_none(), "he is offline");
        assert_eq!(m.kept_len(), 1);
        // He joins again: a new run with nothing open, until /continue takes his seat.
        m.start(A);
        assert!(m.of(A).is_none());
        assert!(m.resume(7, A));
        assert_eq!(m.of(A), Some(&a_map));
        assert_eq!(m.kept_len(), 0, "taken with the seat");
        assert!(!m.resume(7, A), "only once");
        assert_eq!(
            m.of(A),
            Some(&a_map),
            "a resume with nothing kept leaves his map"
        );
        // The cell he stood in last is asked again after a resume.
        assert!(!m.moved(A, Level::L4, x1, z1));
        // B dies: nothing of his is kept.
        m.forget(B);
        assert!(m.of(B).is_none());
        assert_eq!(m.kept_len(), 0);
    }

    #[test]
    fn the_header_is_drawn_again_for_another_cell_or_another_level() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        assert!(m.update(A, Level::L0, x1, z1), "nothing shown yet");
        assert_eq!(m.here(A), Some((Level::L0, 0, 0)));
        assert!(!m.update(A, Level::L0, x1 + 1, z1), "the same cell");
        assert!(m.update(A, Level::L0, x1 + 8, z1), "a new cell");
        assert_eq!(m.here(A), Some((Level::L0, 1, 0)));
        // His marker moves with him, also through cells already open.
        assert!(
            m.update(A, Level::L0, x1, z1),
            "an open cell, his marker moves"
        );
        assert_eq!(m.here(A), Some((Level::L0, 0, 0)));
        assert!(!m.update(A, Level::L0, x1 + 3, z1 + 7));
        let [y1, w1, ..] = Level::L37.area();
        assert!(m.update(A, Level::L37, y1, w1), "another level");
        assert!(!m.update(A, Level::L37, y1, w1));
        // Out of the levels: taken away once; back in, shown again though nothing opened.
        assert!(m.hide(A));
        assert!(!m.hide(A));
        assert!(m.update(A, Level::L37, y1, w1));
        assert!(!m.hide(B), "never shown");
        // A new run, a resumed seat and a leave all draw it again at the next move.
        for change in [Maps::start as fn(&mut Maps, Id), Maps::forget] {
            change(&mut m, A);
            assert!(m.update(A, Level::L37, y1, w1));
        }
        m.keep(4, A);
        assert!(m.resume(4, A));
        assert!(m.update(A, Level::L37, y1, w1));
        // Outside the level's cells nothing is drawn again.
        assert!(!m.update(A, Level::L37, y1 - 1, w1));
    }

    #[test]
    fn a_new_run_forgets_the_last_one() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        m.moved(A, Level::L0, x1, z1);
        m.start(A);
        assert!(m.of(A).is_none());
        assert!(m.moved(A, Level::L0, x1, z1), "the same cell opens again");
    }

    #[test]
    fn an_ended_run_takes_its_maps_with_it() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        for (run, id) in [(1, A), (2, B)] {
            m.moved(id, Level::L0, x1, z1);
            m.keep(run, id);
        }
        m.retain_runs(&|run| run == 2);
        assert_eq!(m.kept_len(), 1);
        assert!(!m.resume(1, A));
        assert!(m.resume(2, B));
    }

    #[test]
    fn an_empty_map_is_not_kept() {
        let mut m = Maps::default();
        m.keep(3, A);
        assert_eq!(m.kept_len(), 0);
        assert_eq!(m.to_text(), format!("{HEADER}\n"));
    }

    #[test]
    fn the_oldest_runs_maps_go_first_past_the_limit() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        for run in 0..=MAX_KEPT as u64 {
            m.moved(A, Level::L0, x1, z1);
            m.keep(run, A);
        }
        assert_eq!(m.kept_len(), MAX_KEPT);
        assert!(!m.resume(0, A));
        assert!(m.resume(MAX_KEPT as u64, A));
    }

    #[test]
    fn the_save_reads_back_and_refuses_a_bad_file() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L37.area();
        m.moved(A, Level::L37, x1, z1);
        m.moved(A, Level::L4, Level::L4.area()[0], Level::L4.area()[1]);
        m.moved(B, Level::L37, x1 + 8, z1 + 8);
        let (a, b) = (m.of(A).cloned().unwrap(), m.of(B).cloned().unwrap());
        m.keep(12, A);
        m.keep(12, B);
        let text = m.to_text();
        assert!(
            text.starts_with(&format!("{HEADER}\n12\t{A:032x}\tlevel37=")),
            "{text}"
        );
        let mut back = Maps::from_text(&text).unwrap();
        assert_eq!(back.kept_len(), 2);
        assert!(back.resume(12, A) && back.resume(12, B));
        assert_eq!((back.of(A), back.of(B)), (Some(&a), Some(&b)));

        assert!(Maps::from_text("").is_err());
        assert!(Maps::from_text("backrooms tab-map 2\n").is_err());
        let line = text.lines().nth(1).unwrap();
        let twice = format!("{HEADER}\n{line}\n{line}\n");
        assert!(Maps::from_text(&twice).unwrap_err().contains("line 3"));
        for bad in [
            line.replacen("12", "x", 1),
            line.replacen(&format!("{A:032x}"), "zz", 1),
            line.replacen("level37=", "level37=0", 1),
            format!("{line}\textra"),
        ] {
            assert!(
                Maps::from_text(&format!("{HEADER}\n{bad}\n")).is_err(),
                "{bad}"
            );
        }
        assert!(
            Maps::from_text(&format!("{HEADER}\n\n"))
                .unwrap()
                .kept_len()
                == 0
        );
        let big = format!("{HEADER}\n{}", " ".repeat(MAX_FILE_BYTES));
        assert!(Maps::from_text(&big).unwrap_err().contains("too large"));
    }

    /// His arrow points the way he looks, in eight ways of 45 degrees.
    #[test]
    fn a_yaw_faces_one_of_eight_ways_on_the_map() {
        // Minecraft: yaw 0 looks south (down the map), 90 west, 180 north, -90 east.
        for (yaw, way) in [
            (180.0, 0),
            (-180.0, 0),
            (900.0, 0),
            (-135.0, 1),
            (-90.0, 2),
            (270.0, 2),
            (-45.0, 3),
            (0.0, 4),
            (360.0, 4),
            (45.0, 5),
            (90.0, 6),
            (135.0, 7),
            (157.0, 7),
            (158.0, 0),
            (-200.0, 0),
            (f32::NAN, 0),
        ] {
            assert_eq!(facing(yaw, None), way, "yaw {yaw}");
        }
        // A look held on the edge of two ways does not flip the arrow: it turns only 5 degrees
        // past the edge, either way.
        assert_eq!(facing(-155.0, Some(0)), 0);
        assert_eq!(facing(-152.0, Some(0)), 1);
        assert_eq!(facing(-160.0, Some(1)), 1);
        assert_eq!(facing(-163.0, Some(1)), 0);
        assert_eq!(facing(0.0, Some(0)), 4, "a whole turn is no edge");
        assert_eq!(facing(180.0, Some(9)), 0, "a bad way before is forgotten");
    }

    /// A turn to another way draws his header again; a small turn, or one while no map
    /// is shown, does not (and nothing is asked per tick).
    #[test]
    fn a_turn_to_another_way_draws_the_header_again_and_a_small_one_does_not() {
        let mut m = Maps::default();
        let [x1, z1, ..] = Level::L0.area();
        assert!(!m.turn(A, 180.0), "no map shown yet");
        assert_eq!(m.facing_of(A), Some(0));
        assert!(m.update(A, Level::L0, x1, z1));
        assert!(!m.turn(A, 180.0), "the same way");
        assert!(!m.turn(A, 200.0), "a small turn");
        assert!(!m.turn(A, 205.0), "on the edge, not past it");
        assert!(m.turn(A, -90.0), "east");
        assert_eq!(m.facing_of(A), Some(2));
        assert!(!m.turn(A, -80.0));
        assert!(m.turn(A, 0.0), "south");
        assert_eq!(m.facing_of(A), Some(4));
        // No map shown (the office): his way is kept, nothing is drawn.
        assert!(m.hide(A));
        assert!(!m.turn(A, 90.0));
        assert_eq!(m.facing_of(A), Some(6));
        assert!(m.update(A, Level::L0, x1, z1), "shown again, with his way");
        // He leaves: his way goes with him.
        m.forget(A);
        assert_eq!(m.facing_of(A), None);
        m.turn(B, 0.0);
        m.keep(3, B);
        assert_eq!(m.facing_of(B), None);
    }
}

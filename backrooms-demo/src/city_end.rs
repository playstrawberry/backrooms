//! Level 188's strange things and its end, the rules (`design/level-188.md`,
//! "The things on the tables", "The figures", "What a party does" 6; `design/game.md`, "The
//! beginning and the end"). Pure: the game makes the host calls (`game::city_end`).
//!
//! - **The things on the tables.** Six tables of the city hold household things, the map's display
//!   entities the same for everyone ([`things`]: `level188::table_things`). A right click on one
//!   (on its table, or on what a thing's display draws in his sight within reach, [`ray_thing`])
//!   takes [`THING_POINTS`] off the mind and makes the view swim for five seconds; again only
//!   after a pause of two seconds ([`Touches`]). No message.
//! - **The figures.** At the far end of five corridors a dark figure stands for each party: a
//!   player-shaped figure in the pack's watcher skin, made of packets by the market's npc-lite
//!   ([`figure_request`]) and shown to each player as his party's figure stands
//!   ([`figure_view_request`]). It is gone when a member comes within [`GONE_NEAR`] blocks or has
//!   looked at it for [`LOOK_TICKS`], and stands again when no member is within [`BACK_FAR`]
//!   ([`figure_next`]).
//! - **The circle.** In the world it is a hole over a shaft; a party sees and stands on wood
//!   until it has shut the four fronts. From then the first member who stands on it opens it for
//!   the party, for good, and whoever drops in falls; below [`level188::FALL_END_Y`] the story
//!   ends for him ([`circle_move`]), once per player and run ([`Ends`]).
//! - **The white screen.** There a Java player with the pack wears on his head, for the last
//!   seconds, an item that shows nothing but lays the pack's white picture over his screen
//!   (`level188::WHITE_SCREEN`), and reads his line on it in dark grey; anyone else reads it in
//!   white over the dark shaft ([`white_screen`], [`fell_out_colour`]).

use std::collections::{HashMap, HashSet};

use crate::build::Template;
use crate::build::level188::{
    self, FALL_END_Y, FIGURE_SKIN, FIGURE_YAW, FIGURES, STREET_Y, TABLES, TableThing,
};
use crate::data::Id;
use crate::edition::Edition;
use crate::palette;
use crate::props::{Look, rotate};

// ------------------------------------------------------------------ the things on the tables

/// What a touch takes off the mind.
pub const THING_POINTS: u8 = 6;
/// A touch counts again only this long after the last one (two seconds).
pub const THING_PAUSE: u64 = 40;
/// The view swims this long (five seconds).
pub const NAUSEA_TICKS: u32 = 100;
/// How far a hand reaches a thing (a survival player's block reach).
pub const REACH: f64 = 4.5;
/// The table whose thing is the alarm clock (the map's).
pub use level188::CLOCK_TABLE;
/// The clock is heard this close to its table.
pub const CLOCK_HEARD: f64 = 8.0;
/// How high the box of a table's things is, from the desk's top (every display of the map's
/// things is inside it, tested).
const THING_HEIGHT: f64 = 0.6;

/// Whether a block of the palette is one of the desks (a top dark oak trapdoor, four ways).
#[must_use]
pub const fn is_desk(block: u8) -> bool {
    block >= palette::DESK_N && block < palette::CHAIR_N
}

/// Whether table `i` runs east (its twin desk is the next block east) or south.
#[must_use]
pub fn runs_east(template: &Template, i: usize) -> bool {
    let (x, y, z) = TABLES[i];
    is_desk(template.block_at(x + 1, y, z))
}

/// The two desk blocks of table `i`.
#[must_use]
pub fn desks(template: &Template, i: usize) -> [(i32, i32, i32); 2] {
    let (x, y, z) = TABLES[i];
    if runs_east(template, i) {
        [(x, y, z), (x + 1, y, z)]
    } else {
        [(x, y, z), (x, y, z + 1)]
    }
}

/// The table whose desk this block is.
#[must_use]
pub fn table_at(template: &Template, pos: (i32, i32, i32)) -> Option<usize> {
    (0..TABLES.len()).find(|&i| desks(template, i).contains(&pos))
}

/// The box over table `i` where its things stand: its two desks' tops, [`THING_HEIGHT`] high. A
/// ray that does not enter it within reach meets none of its things.
#[must_use]
pub fn thing_box(template: &Template, i: usize) -> ((f64, f64, f64), (f64, f64, f64)) {
    let (x, y, z) = TABLES[i];
    let (dx, dz) = if runs_east(template, i) {
        (2.0, 1.0)
    } else {
        (1.0, 2.0)
    };
    let low = (f64::from(x), f64::from(y) + 1.0, f64::from(z));
    (low, (low.0 + dx, low.1 + THING_HEIGHT, low.2 + dz))
}

/// The direction a player looks, from his yaw and pitch in degrees (the game's: yaw 0 is south,
/// +Z; pitch 90 is straight down).
#[must_use]
pub fn look_dir(yaw: f32, pitch: f32) -> (f64, f64, f64) {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    (
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    )
}

/// Where a ray from `from` along `dir` (of length 1) enters a box, if it does at or after `from`.
#[must_use]
pub fn ray_box(
    from: (f64, f64, f64),
    dir: (f64, f64, f64),
    (low, high): ((f64, f64, f64), (f64, f64, f64)),
) -> Option<f64> {
    let mut near = 0.0_f64;
    let mut far = f64::INFINITY;
    for (o, d, a, b) in [
        (from.0, dir.0, low.0, high.0),
        (from.1, dir.1, low.1, high.1),
        (from.2, dir.2, low.2, high.2),
    ] {
        if d.abs() < 1e-12 {
            if o < a || o > b {
                return None;
            }
            continue;
        }
        let (t1, t2) = ((a - o) / d, (b - o) / d);
        near = near.max(t1.min(t2));
        far = far.min(t1.max(t2));
        if near > far {
            return None;
        }
    }
    Some(near)
}

/// Whether nothing a player cannot see through stands on the line from `from`, `length` along
/// `dir` (the template's blocks, every quarter block). `skip`: blocks that do not count.
#[must_use]
pub fn clear_line(
    template: &Template,
    from: (f64, f64, f64),
    dir: (f64, f64, f64),
    length: f64,
    skip: &[(i32, i32, i32)],
) -> bool {
    const STEP: f64 = 0.25;
    let mut t = 0.0;
    while t < length {
        let p = (from.0 + dir.0 * t, from.1 + dir.1 * t, from.2 + dir.2 * t);
        let b = crate::geom::block_of(p.0, p.1, p.2);
        if !skip.contains(&b) && !palette::passable(template.block_at(b.0, b.1, b.2)) {
            return false;
        }
        t += STEP;
    }
    true
}

/// The table whose thing a player touches with a right click: one whose desk he clicked, or else
/// the table of the nearest display his eye's ray meets ([`ray_thing`]) within [`REACH`] with
/// nothing in front of it.
#[must_use]
pub fn touched(
    template: &Template,
    clicked: Option<(i32, i32, i32)>,
    eye: (f64, f64, f64),
    dir: (f64, f64, f64),
) -> Option<usize> {
    if let Some(i) = clicked.and_then(|pos| table_at(template, pos)) {
        return Some(i);
    }
    let near: Vec<usize> = (0..TABLES.len())
        .filter(|&i| ray_box(eye, dir, thing_box(template, i)).is_some_and(|t| t <= REACH))
        .collect();
    things()
        .iter()
        .filter(|t| near.contains(&t.table))
        .filter_map(|t| {
            let at = ray_thing(eye, dir, t)?;
            (at <= REACH && clear_line(template, eye, dir, at, &desks(template, t.table)))
                .then_some((t.table, at))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// When each player last touched a thing.
#[derive(Debug, Default)]
pub struct Touches {
    last: HashMap<Id, u64>,
}

impl Touches {
    /// He touches a thing at `now`: whether it counts (the first, or [`THING_PAUSE`] after the
    /// last one that counted).
    pub fn touch(&mut self, id: Id, now: u64) -> bool {
        if self
            .last
            .get(&id)
            .is_some_and(|t| now < t.saturating_add(THING_PAUSE))
        {
            return false;
        }
        self.last.insert(id, now);
        true
    }

    /// He left the city or quit.
    pub fn forget(&mut self, id: Id) {
        self.last.remove(&id);
    }
}

/// The things on the tables, every display of them (the map's, `level188::table_things`), made
/// once.
#[must_use]
pub fn things() -> &'static [TableThing] {
    static THINGS: std::sync::OnceLock<Vec<TableThing>> = std::sync::OnceLock::new();
    THINGS.get_or_init(level188::table_things)
}

/// Where a ray from `from` along `dir` (of length 1) enters what display `t` draws
/// (`level188::thing_model_box` in the display's own frame, where `level188::thing_corners` puts
/// it in the world), if it does at or after `from`: the distance along the ray.
#[must_use]
pub fn ray_thing(from: (f64, f64, f64), dir: (f64, f64, f64), t: &TableThing) -> Option<f64> {
    let p = &t.piece;
    let s = p.scale.map(f64::from);
    if s.iter().any(|v| v.abs() < 1e-9) {
        return None;
    }
    let o = (
        p.origin.0 + f64::from(p.translation[0]),
        p.origin.1 + f64::from(p.translation[1]),
        p.origin.2 + f64::from(p.translation[2]),
    );
    // The display draws `o + q * (scale * v)`: back into `v`; a distance along the ray stays one.
    let q = p.rotation.map(f64::from);
    let back = [-q[0], -q[1], -q[2], q[3]];
    let f = rotate(back, (from.0 - o.0, from.1 - o.1, from.2 - o.2));
    let d = rotate(back, dir);
    ray_box(
        (f.0 / s[0], f.1 / s[1], f.2 / s[2]),
        (d.0 / s[0], d.1 / s[1], d.2 / s[2]),
        level188::thing_model_box(t),
    )
}

/// Where the alarm clock is heard from: the middle of what its display draws.
#[must_use]
pub fn clock_at() -> (f64, f64, f64) {
    things()
        .iter()
        .find(|t| t.table == CLOCK_TABLE && t.piece.look == Look::Item("minecraft:clock"))
        .map_or_else(
            || {
                let (x, y, z) = TABLES[CLOCK_TABLE];
                (f64::from(x) + 1.0, f64::from(y) + 1.2, f64::from(z) + 0.5)
            },
            |t| {
                let c = level188::thing_corners(t);
                let n = 8.0;
                (
                    c.iter().map(|v| v.0).sum::<f64>() / n,
                    c.iter().map(|v| v.1).sum::<f64>() / n,
                    c.iter().map(|v| v.2).sum::<f64>() / n,
                )
            },
        )
}

// ------------------------------------------------------------------ the figures

/// A figure is gone when a member of the party comes this close.
pub const GONE_NEAR: f64 = 12.0;
/// It stands again when no member is within this.
pub const BACK_FAR: f64 = 40.0;
/// It is gone when a member has looked at it this long (one second).
pub const LOOK_TICKS: u64 = 20;
/// A look is checked this often.
pub const LOOK_PERIOD: u64 = 5;
/// A figure is seen, and its displays stand, while a member is this close.
pub const SEEN_FAR: f64 = 64.0;
/// Within this angle of his look's middle he looks at it (degrees).
pub const LOOK_ANGLE: f64 = 8.0;

/// A figure for one party.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    Standing,
    Gone,
}

/// The figure's next state: `nearest` is the distance of the nearest member of the party in the
/// city (none: nobody of it is there), `looked` whether one has looked at it for [`LOOK_TICKS`].
#[must_use]
pub fn figure_next(state: Figure, nearest: Option<f64>, looked: bool) -> Figure {
    match state {
        Figure::Standing if looked || nearest.is_some_and(|d| d <= GONE_NEAR) => Figure::Gone,
        Figure::Gone if nearest.is_none_or(|d| d > BACK_FAR) => Figure::Standing,
        s => s,
    }
}

/// The middle of figure `i`'s body.
#[must_use]
pub fn figure_middle(i: usize) -> (f64, f64, f64) {
    let (x, y, z) = FIGURES[i];
    (f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5)
}

/// Whether an eye looking along `dir` looks at figure `i`: within [`LOOK_ANGLE`] of it and
/// [`SEEN_FAR`], nothing between.
#[must_use]
pub fn looks_at(template: &Template, eye: (f64, f64, f64), dir: (f64, f64, f64), i: usize) -> bool {
    let m = figure_middle(i);
    let v = (m.0 - eye.0, m.1 - eye.1, m.2 - eye.2);
    let d = (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
    if d < 1e-6 || d > SEEN_FAR {
        return false;
    }
    let cos = (v.0 * dir.0 + v.1 * dir.1 + v.2 * dir.2) / d;
    if cos < LOOK_ANGLE.to_radians().cos() {
        return false;
    }
    let to = (v.0 / d, v.1 / d, v.2 / d);
    clear_line(template, eye, to, d - 0.5, &[])
}

/// The plugin that draws the figures (as Level 0's dead man): each is sent as packets to the
/// players near it, never a server entity.
pub const NPC_PLUGIN: &str = "npc-lite";

/// Figure `i`'s key with npc-lite.
#[must_use]
pub fn figure_key(i: usize) -> String {
    format!("city_figure_{i}")
}

/// npc-lite's request for figure `i` in `world`: a player figure in the pack's watcher skin
/// ([`FIGURE_SKIN`], the wide arms), standing at its place and looking [`FIGURE_YAW`], no name, not
/// turning to anyone, never saved, sent to whoever is within [`SEEN_FAR`] of it (and not hidden
/// from him, [`figure_view_request`]). The same key replaces: a new load asks again.
#[must_use]
pub fn figure_request(world: &str, i: usize) -> String {
    let (x, y, z) = FIGURES[i];
    format!(
        r#"{{"op":"create","key":"{key}","spec":{{"place":{{"world":"{world}","x":{x},"y":{y},"z":{z},"yaw":{yaw},"pitch":0}},"type":"player","texture":"{FIGURE_SKIN}","model":"wide","look":false,"persist":false,"range":{range}}}}}"#,
        key = figure_key(i),
        x = f64::from(x) + 0.5,
        y = f64::from(y),
        z = f64::from(z) + 0.5,
        yaw = FIGURE_YAW[i],
        range = SEEN_FAR,
    )
}

/// npc-lite's request to take figure `i` away (the plugin unloads).
#[must_use]
pub fn figure_remove_request(i: usize) -> String {
    format!(r#"{{"op":"remove","key":"{}"}}"#, figure_key(i))
}

/// npc-lite's request that shows figure `i` to the player `uuid` (the `8-4-4-4-12` form) or hides
/// it from him: its plain `show`/`hide`, which names a plugin's figure `<plugin>.<key>`.
#[must_use]
pub fn figure_view_request(i: usize, uuid: &str, show: bool) -> String {
    let op = if show { "show" } else { "hide" };
    format!("{op} {}.{} {uuid}", crate::NAME, figure_key(i))
}

/// What npc-lite must be told now: of `wants` (figure, player, whether he must see it), the ones
/// it was not told (`told`) or told the other way. A player npc-lite was told nothing of sees a
/// figure, so the first word for him is always sent.
#[must_use]
pub fn figure_views(
    told: &HashMap<(usize, Id), bool>,
    wants: &[(usize, Id, bool)],
) -> Vec<(usize, Id, bool)> {
    wants
        .iter()
        .filter(|(i, id, show)| told.get(&(*i, *id)) != Some(show))
        .copied()
        .collect()
}

// ------------------------------------------------------------------ the circle and the fall

/// The fronts a party shuts before the circle gives way.
pub const FRONTS: u8 = 4;

/// Whether the circle gives way for a party with `shut` fronts shut.
#[must_use]
pub const fn gives_way(shut: u8) -> bool {
    shut >= FRONTS
}

/// The circle's blocks at the street's height: air in the world, wood for a party until it opens.
#[must_use]
pub fn circle_blocks() -> Vec<(i32, i32, i32)> {
    let (cx, cz) = (
        level188::CIRCLE.0 + level188::X0,
        level188::CIRCLE.1 + level188::Z0,
    );
    let mut out = Vec::new();
    for x in cx - 4..=cx + 4 {
        for z in cz - 4..=cz + 4 {
            if level188::circle(x, z) {
                out.push((x, STREET_Y, z));
            }
        }
    }
    out
}

/// A player's feet stand on the circle at this height; a little below it he sinks in.
const SURFACE: f64 = STREET_Y as f64 + 1.0;
const SINK: f64 = 0.05;

/// What a move of a living player over the circle means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircleMove {
    /// Not over the circle, or nothing happens.
    Nothing,
    /// He stands on it and his party has shut the four fronts: it gives way now.
    Opens,
    /// He sank into it before his party earned the fall: back on top.
    Hold,
    /// He falls down the shaft.
    Falls,
    /// He fell below the city: the end.
    End,
}

/// A move to `pos`: `may_fall` whether his party has shut the four fronts, `open` whether the
/// circle gave way for it already.
#[must_use]
pub fn circle_move(pos: (f64, f64, f64), may_fall: bool, open: bool) -> CircleMove {
    let (x, _, z) = crate::geom::block_of(pos.0, pos.1, pos.2);
    if !level188::circle(x, z) {
        return CircleMove::Nothing;
    }
    let y = pos.1;
    if y >= SURFACE - SINK {
        return if may_fall && !open && y < SURFACE + 0.5 {
            CircleMove::Opens
        } else {
            CircleMove::Nothing
        };
    }
    if open {
        if y < f64::from(FALL_END_Y) {
            CircleMove::End
        } else {
            CircleMove::Falls
        }
    } else if may_fall {
        CircleMove::Opens
    } else {
        CircleMove::Hold
    }
}

/// Where a player who sank into a circle that holds is put: on top of it, where he is.
#[must_use]
pub const fn on_top(pos: (f64, f64, f64)) -> (f64, f64, f64) {
    (pos.0, SURFACE, pos.2)
}

/// Whether a player who fell out gets the white screen: a Java client that did not report a pack
/// it will not have (the overlay is a picture of the pack; without it the client would draw the
/// missing texture over his whole screen). Bedrock has no camera overlay: the line alone.
#[must_use]
pub const fn white_screen(edition: Edition, refused_the_pack: bool) -> bool {
    matches!(edition, Edition::Java) && !refused_the_pack
}

/// The colour code of the line "You fell out.": dark grey on the white screen, white over the
/// dark shaft.
#[must_use]
pub const fn fell_out_colour(white: bool) -> &'static str {
    if white { "&8" } else { "&f" }
}

/// The players whose story ended in this run: the end is given once per player and run.
#[derive(Debug, Default)]
pub struct Ends {
    ended: HashSet<Id>,
}

impl Ends {
    /// His end: true the first time in this run.
    pub fn end(&mut self, id: Id) -> bool {
        self.ended.insert(id)
    }

    /// Whether his story ended in this run.
    #[must_use]
    pub fn ended(&self, id: Id) -> bool {
        self.ended.contains(&id)
    }

    /// His run is over (he left the game, the lobby, a new run): a later run may end again.
    pub fn forget(&mut self, id: Id) {
        self.ended.remove(&id);
    }
}

#[cfg(test)]
#[path = "city_end_tests.rs"]
mod tests;

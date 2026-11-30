//! The operator's level rebuild: the level is fenced, its players go back to the office, and every
//! block of the level's box (Y 56..76) that differs from the generated level is written back, a few
//! milliseconds per tick. Then the markers are checked: the level opens again, or stays fenced
//! until a restart. Each chunk also gets the biomes the generator sets (`chunkgen::biome_boxes`,
//! through the world's `fill-biome`), so a chunk made before the game's own biomes loses
//! vanilla's biome and its music.
//!
//! The plugin reads and writes only loaded chunks, so the rebuild goes chunk by chunk: each one
//! gets a plugin chunk ticket (Paper `World#addPluginChunkTicket`), which loads it off the tick, a
//! few chunks ahead of the one being repaired; the tick task polls `is-chunk-loaded`, repairs it,
//! checks its markers and removes the ticket. A chunk that does not load within 30 s is left as
//! saved and counted in the log line.

use std::time::{Duration, Instant};

use strawberry_plugin_api::Server;
use strawberry_plugin_api::wit::strawberry::plugin::common::BlockPos;
use strawberry_plugin_api::wit::strawberry::plugin::world::BlockFlags;

use super::{Game, LevelState, flow, host};
use crate::build::Grid;
use crate::data::Id;
use crate::geom::Level;
use crate::palette::WATER;

/// Plugin time a rebuild may take in one tick.
const BUDGET: Duration = Duration::from_millis(2);
/// Chunk tickets held at a time: the chunks after the one being repaired load meanwhile.
pub const AHEAD: usize = 8;
/// A chunk that is not loaded this long after it became the next one is left as saved.
pub const LOAD_TIMEOUT_TICKS: u64 = 20 * 30;

/// A chunk ticket to add or remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketOp {
    Add((i32, i32)),
    Remove((i32, i32)),
}

/// The chunks of a rebuild in order, with their tickets (pure: the caller makes the calls).
#[derive(Debug)]
pub struct Pipeline {
    order: Vec<(i32, i32)>,
    next_ticket: usize,
    current: usize,
    /// The tick the current chunk became the next one to repair.
    since: u64,
    /// The next column of the current chunk.
    column: usize,
    /// The current chunk's repair was called once already (it may have stopped on the budget
    /// before its first column, so `column == 0` does not say it was not).
    started: bool,
    /// The current chunk was not loaded when it came up.
    waiting: bool,
    /// Chunks that were not loaded when they came up and were loaded for the rebuild (or
    /// skipped).
    pub waited: usize,
    pub skipped: Vec<(i32, i32)>,
}

impl Pipeline {
    #[must_use]
    pub const fn new(order: Vec<(i32, i32)>, tick: u64) -> Self {
        Self {
            order,
            next_ticket: 0,
            current: 0,
            since: tick,
            column: 0,
            started: false,
            waiting: false,
            waited: 0,
            skipped: Vec::new(),
        }
    }

    #[must_use]
    pub const fn finished(&self) -> bool {
        self.current >= self.order.len()
    }

    /// One tick: tickets for the next [`AHEAD`] chunks (`ticket`), then the current chunk is
    /// repaired once `loaded` says it is, from its next column (`repair` answers whether it
    /// finished the chunk or ran out of time; its last argument is true on the one call that
    /// starts the chunk, whatever the ticks before it did), its ticket removed, and so on.
    pub fn step(
        &mut self,
        tick: u64,
        ticket: &mut dyn FnMut(TicketOp),
        loaded: &mut dyn FnMut((i32, i32)) -> bool,
        repair: &mut dyn FnMut((i32, i32), &mut usize, bool) -> bool,
    ) {
        loop {
            while self.next_ticket < self.order.len() && self.next_ticket < self.current + AHEAD {
                ticket(TicketOp::Add(self.order[self.next_ticket]));
                self.next_ticket += 1;
            }
            let Some(&chunk) = self.order.get(self.current) else {
                return;
            };
            if self.column == 0 && !loaded(chunk) {
                if !self.waiting {
                    self.waiting = true;
                    self.waited += 1;
                }
                if tick.saturating_sub(self.since) < LOAD_TIMEOUT_TICKS {
                    return;
                }
                self.skipped.push(chunk);
            } else {
                let first = !self.started;
                self.started = true;
                if !repair(chunk, &mut self.column, first) {
                    return;
                }
            }
            ticket(TicketOp::Remove(chunk));
            self.current += 1;
            self.column = 0;
            self.started = false;
            self.waiting = false;
            self.since = tick;
        }
    }
}

/// The chunks a level's box (world X `x0`, Z `z0`, `width` by `length` columns) overlaps, X
/// then Z.
#[must_use]
pub fn level_chunks(x0: i32, z0: i32, width: i32, length: i32) -> Vec<(i32, i32)> {
    let (cx0, cx1) = (x0 >> 4, (x0 + width - 1) >> 4);
    let (cz0, cz1) = (z0 >> 4, (z0 + length - 1) >> 4);
    (cx0..=cx1)
        .flat_map(|cx| (cz0..=cz1).map(move |cz| (cx, cz)))
        .collect()
}

/// The box's columns (world X, Z) inside one chunk.
#[must_use]
pub fn chunk_columns(
    x0: i32,
    z0: i32,
    width: i32,
    length: i32,
    (cx, cz): (i32, i32),
) -> Vec<(i32, i32)> {
    let xs = (cx * 16).max(x0)..=(cx * 16 + 15).min(x0 + width - 1);
    let zs = (cz * 16).max(z0)..=(cz * 16 + 15).min(z0 + length - 1);
    xs.flat_map(|x| zs.clone().map(move |z| (x, z))).collect()
}

pub struct Rebuild {
    level: Level,
    pipeline: Pipeline,
    written: u64,
    /// Biome cells the chunks' biome boxes changed.
    biome_cells: u64,
    /// Biome boxes the world refused (the first refusal is in the log).
    biome_errors: u32,
    /// Markers of the repaired chunks that do not hold their block.
    missing_markers: u32,
    started: Instant,
    /// The operator who asked, for the result line.
    by: Option<Id>,
}

/// `reset`: refuses while one runs; fences the level and sends its players to the office.
pub fn start(
    g: &mut Game,
    server: &Server,
    level: Level,
    by: Option<Id>,
) -> Result<(), &'static str> {
    if g.rebuild.is_some() || g.level_state(level) == LevelState::Resetting {
        return Err("backrooms.reset.busy");
    }
    g.levels[level.index()] = LevelState::Resetting;
    let inside: Vec<Id> = g
        .online
        .iter()
        .filter(|(_, o)| o.area.level() == Some(level))
        .map(|(k, _)| *k)
        .collect();
    for id in inside {
        // Party, the level's session, run-time state, items.
        g.story(id).reset_level_session(level);
        if let Some(p) = flow::player(server, id) {
            flow::exit(g, server, &p, id);
        }
    }
    let grid = g.template.level(level);
    let order = level_chunks(grid.origin_x, grid.origin_z, grid.width, grid.length);
    g.rebuild = Some(Rebuild {
        level,
        pipeline: Pipeline::new(order, g.tick),
        written: 0,
        biome_cells: 0,
        biome_errors: 0,
        missing_markers: 0,
        started: Instant::now(),
        by,
    });
    Ok(())
}

/// One tick's share of the rebuild.
pub fn step(g: &mut Game, server: &Server) {
    let Some(mut job) = g.rebuild.take() else {
        return;
    };
    // The game's own world, by name (in one server the first world is the lobby's).
    let Some(world) = server.get_world_by_name(&g.worlds.main) else {
        g.rebuild = Some(job);
        return;
    };
    let level = job.level;
    let grid = g.template.level(level);
    let (x0, z0, width, length) = (grid.origin_x, grid.origin_z, grid.width, grid.length);
    let markers = crate::build::markers(level);
    let start = Instant::now();
    let (states, tick) = (&g.states, g.tick);
    let (mut written, mut missing) = (0_u64, 0_u32);
    let (mut biome_cells, mut biome_errors) = (0_u64, 0_u32);
    let mut first_biome_error: Option<(&'static str, String)> = None;
    // The world's rows: a biome box covers all of them, as the generator's does.
    let bottom = world.get_min_y();
    let top = bottom.saturating_add(i32::try_from(world.get_height()).unwrap_or(i32::MAX)) - 1;
    job.pipeline.step(
        tick,
        &mut |op| {
            // A refused ticket (beyond the limits) leaves the chunk to load another way or
            // to time out; nothing else depends on it.
            let _ = match op {
                TicketOp::Add((x, z)) => world.add_plugin_chunk_ticket(x, z),
                TicketOp::Remove((x, z)) => world.remove_plugin_chunk_ticket(x, z),
            };
        },
        &mut |(x, z)| world.is_chunk_loaded(x, z),
        &mut |chunk, column, first| {
            if first {
                // The chunk may have been made before the game's own biomes: set what the
                // generator sets, once, before its first column.
                for b in crate::chunkgen::biome_boxes(chunk.0, chunk.1) {
                    let (bx, bz) = (chunk.0 * 16, chunk.1 * 16);
                    let from = BlockPos {
                        x: bx + i32::from(b.x0),
                        y: bottom,
                        z: bz + i32::from(b.z0),
                    };
                    let to = BlockPos {
                        x: bx + i32::from(b.x1),
                        y: top,
                        z: bz + i32::from(b.z1),
                    };
                    match world.fill_biome(from, to, b.biome) {
                        Ok(n) => biome_cells += u64::from(n),
                        Err(e) => {
                            biome_errors += 1;
                            first_biome_error.get_or_insert((b.biome, e));
                        }
                    }
                }
            }
            let columns = chunk_columns(x0, z0, width, length, chunk);
            while let Some(&(wx, wz)) = columns.get(*column) {
                if start.elapsed() >= BUDGET {
                    return false;
                }
                let (lx, lz) = (wx - x0, wz - z0);
                for y in layers(grid) {
                    let block = grid.get(lx, y, lz);
                    let want = states[usize::from(block)];
                    let pos = BlockPos { x: wx, y, z: wz };
                    if world.get_block_state_id(pos) != want {
                        // Bukkit's `setType(material, false)`: clients told, no neighbour updates;
                        // water with physics.
                        let flags = if block == WATER {
                            BlockFlags::NOTIFY_LISTENERS | BlockFlags::NOTIFY_NEIGHBORS
                        } else {
                            BlockFlags::NOTIFY_LISTENERS
                        };
                        world.set_block_state(pos, want, flags);
                        written += 1;
                    }
                }
                *column += 1;
            }
            // The chunk is repaired and still held: its markers are checked now.
            for &(mx, y, mz, block) in &markers {
                let (wx, wz) = (x0 + mx, z0 + mz);
                if (wx >> 4, wz >> 4) == chunk {
                    let state = world.get_block_state_id(BlockPos { x: wx, y, z: wz });
                    let found = states.iter().position(|s| *s == state).unwrap_or(0);
                    if crate::palette::kind(u8::try_from(found).unwrap_or(0))
                        != crate::palette::kind(block)
                    {
                        missing += 1;
                    }
                }
            }
            true
        },
    );
    job.written += written;
    job.missing_markers += missing;
    job.biome_cells += biome_cells;
    if let Some((biome, e)) = first_biome_error
        && job.biome_errors == 0
    {
        // Once per rebuild: the rest of the refusals are counted.
        strawberry_plugin_api::logging::log(
            strawberry_plugin_api::logging::LogLevel::Warn,
            &format!(
                "Backrooms Demo: rebuild of {}: the server refused the biome {biome}: {e} (the rebuild goes on)",
                level.id()
            ),
        );
    }
    job.biome_errors += biome_errors;
    if !job.pipeline.finished() {
        g.rebuild = Some(job);
        return;
    }
    let ok = job.missing_markers == 0;
    g.levels[level.index()] = if ok {
        LevelState::Ready
    } else {
        LevelState::Failed
    };
    let ms = job.started.elapsed().as_millis();
    strawberry_plugin_api::logging::log(
        strawberry_plugin_api::logging::LogLevel::Info,
        &format!(
            "Backrooms Demo: rebuilt {} ({} blocks written, {} biome cells set{}, {} chunks loaded for it, {} chunks did not load and were left as saved, {ms} ms){}",
            level.id(),
            job.written,
            job.biome_cells,
            if job.biome_errors == 0 {
                String::new()
            } else {
                format!(", {} biome boxes refused", job.biome_errors)
            },
            job.pipeline.waited - job.pipeline.skipped.len(),
            job.pipeline.skipped.len(),
            if ok {
                ""
            } else {
                "; a marker is missing, the level stays closed until a restart"
            }
        ),
    );
    if let Some(by) = job.by
        && let Some(p) = flow::player(server, by)
    {
        let (l, b, t) = (level.token(), job.written.to_string(), ms.to_string());
        let key = if ok {
            "backrooms.reset.complete"
        } else {
            "backrooms.reset.failed"
        };
        host::say(
            &p,
            g.lang(by),
            key,
            &[("level", l), ("blocks", &b), ("time", &t)],
        );
    }
}

/// The layers a column of `grid` is repaired over: all of its own, from its bottom to its top
/// (Level 37's grid is taller than the others: `geom::L37_TOP_Y`).
fn layers(grid: &Grid) -> std::ops::Range<i32> {
    grid.min_y..grid.min_y + grid.height
}

impl Game {
    /// The palette index of an engine state id (air for one the template never uses).
    #[must_use]
    pub fn state_palette(&self, state: u16) -> u8 {
        self.states
            .iter()
            .position(|s| *s == state)
            .and_then(|i| u8::try_from(i).ok())
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(n: i32) -> Vec<(i32, i32)> {
        (0..n).map(|x| (x, 0)).collect()
    }

    /// Runs the pipeline for `ticks` ticks; `loads_after` says how many ticks after its ticket a
    /// chunk is loaded (`None`: never). Returns the ticket calls in order and the chunks repaired.
    fn run(
        pipe: &mut Pipeline,
        ticks: u64,
        loads_after: &dyn Fn((i32, i32)) -> Option<u64>,
        columns_per_tick: usize,
    ) -> (Vec<TicketOp>, Vec<(i32, i32)>, usize) {
        let mut ops = Vec::new();
        let mut added: std::collections::HashMap<(i32, i32), u64> =
            std::collections::HashMap::new();
        let mut repaired = Vec::new();
        let mut most_held = 0;
        for tick in 0..ticks {
            let mut budget = columns_per_tick;
            let held_now = std::cell::RefCell::new(added.clone());
            let ops_now = std::cell::RefCell::new(Vec::new());
            pipe.step(
                tick,
                &mut |op| {
                    match op {
                        TicketOp::Add(c) => {
                            held_now.borrow_mut().insert(c, tick);
                        }
                        TicketOp::Remove(c) => {
                            held_now.borrow_mut().remove(&c);
                        }
                    }
                    ops_now.borrow_mut().push(op);
                },
                &mut |c| {
                    held_now
                        .borrow()
                        .get(&c)
                        .zip(loads_after(c))
                        .is_some_and(|(at, after)| tick >= at + after)
                },
                &mut |c, column, _first| {
                    while *column < 4 {
                        if budget == 0 {
                            return false;
                        }
                        budget -= 1;
                        *column += 1;
                    }
                    repaired.push(c);
                    true
                },
            );
            added = held_now.into_inner();
            most_held = most_held.max(added.len());
            ops.extend(ops_now.into_inner());
            if pipe.finished() {
                break;
            }
        }
        assert!(added.is_empty(), "every ticket is released: {added:?}");
        (ops, repaired, most_held)
    }

    /// Every chunk of the level gets a ticket, is repaired once it is loaded, and is released;
    /// at most [`AHEAD`] tickets are held at a time, so the chunks load in parallel on the
    /// server while the tick repairs the one before.
    #[test]
    fn every_chunk_is_loaded_repaired_and_released() {
        let mut pipe = Pipeline::new(chunks(20), 0);
        let (ops, repaired, most_held) = run(&mut pipe, 1_000, &|_| Some(3), 6);
        assert!(pipe.finished());
        assert_eq!(repaired, chunks(20), "in order, each once");
        assert!(pipe.skipped.is_empty());
        let adds = ops.iter().filter(|o| matches!(o, TicketOp::Add(_))).count();
        assert_eq!(adds, 20);
        assert!(most_held <= AHEAD, "held {most_held}");
        assert!(pipe.waited >= 1, "the first chunk was not loaded at once");
    }

    /// A chunk's biomes are set where its repair starts. A repair that runs out of
    /// time (before its first column, or in the middle of the chunk) is called again on the next
    /// ticks, and still reaches its start exactly once per chunk, with its columns all done.
    #[test]
    fn a_chunk_gets_its_biomes_once_even_when_its_repair_spans_ticks() {
        for stop_at in [0_usize, 1, 3] {
            let mut pipe = Pipeline::new(chunks(5), 0);
            let mut starts: Vec<(i32, i32)> = Vec::new();
            let mut done: Vec<(i32, i32)> = Vec::new();
            let mut ticks = 0_u64;
            while !pipe.finished() && ticks < 1_000 {
                // Each tick repairs up to `stop_at` columns of the four, then runs out of time
                // (with `stop_at` 0 the budget is gone before the first column).
                let mut budget = stop_at;
                pipe.step(
                    ticks,
                    &mut |_| {},
                    &mut |_| true,
                    &mut |c, column, first| {
                        if first {
                            starts.push(c);
                        }
                        while *column < 4 {
                            if budget == 0 {
                                return false;
                            }
                            budget -= 1;
                            *column += 1;
                        }
                        done.push(c);
                        true
                    },
                );
                ticks += 1;
                // With no budget at all nothing ever finishes: three ticks are enough to see it.
                if stop_at == 0 && ticks > 3 {
                    break;
                }
            }
            if stop_at == 0 {
                assert_eq!(starts, vec![(0, 0)], "the first chunk started once, over 3 ticks");
                assert!(done.is_empty());
                continue;
            }
            assert!(pipe.finished(), "stop_at {stop_at}");
            assert_eq!(starts, chunks(5), "each chunk starts once, in order: {stop_at}");
            assert_eq!(done, chunks(5), "{stop_at}");
        }
    }

    /// A chunk that does not load within the timeout is skipped (and counted), its ticket
    /// released, and the rebuild goes on with the next one.
    #[test]
    fn a_chunk_that_never_loads_is_skipped_after_the_timeout() {
        let mut pipe = Pipeline::new(chunks(3), 0);
        let never = |c: (i32, i32)| (c != (1, 0)).then_some(1);
        let (_, repaired, _) = run(&mut pipe, 10_000, &never, 100);
        assert!(pipe.finished());
        assert_eq!(repaired, vec![(0, 0), (2, 0)]);
        assert_eq!(pipe.skipped, vec![(1, 0)]);
        assert!(pipe.waited >= pipe.skipped.len());
    }

    /// The chunks of a level are those its box overlaps, and each one's columns are the box's
    /// columns inside it.
    #[test]
    fn the_chunks_and_columns_cover_the_box_exactly() {
        // A box from X 250 to 270 and Z 0 to 20 overlaps chunks X 15..16 and Z 0..1.
        let cs = level_chunks(250, 0, 21, 21);
        assert_eq!(cs, vec![(15, 0), (15, 1), (16, 0), (16, 1)]);
        let total: usize = cs
            .iter()
            .map(|c| chunk_columns(250, 0, 21, 21, *c).len())
            .sum();
        assert_eq!(total, 21 * 21);
        assert_eq!(chunk_columns(250, 0, 21, 21, (15, 0)).len(), 6 * 16);
    }

    /// A repair covers each level's whole grid, Level 37's halls up to its own top.
    #[test]
    fn a_repair_covers_every_layer_of_the_level() {
        let t = crate::build::Template::build();
        for level in Level::BUILT {
            let grid = t.level(level);
            let l = layers(grid);
            assert_eq!(l.start, crate::geom::BUILD_MIN_Y, "{level:?}");
            let top = if level == Level::L37 {
                crate::geom::L37_TOP_Y
            } else {
                crate::geom::BUILD_MAX_Y
            };
            assert_eq!(l.end - 1, top, "{level:?}");
        }
    }
}

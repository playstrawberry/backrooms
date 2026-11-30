//! The decoration job of `backrooms-demo` 0.1.2, kept only as the reference the kit's
//! [`creator_kit::decor::ChunkDecor`] is compared with (its own tests are the ones the game had).
//! The game's job is the kit's now ([`super::chunk_decor`]).

use std::collections::{BTreeMap, BTreeSet};

use super::{Decor, PROP_RADIUS, PROPS_PER_PASS, Place, chunk_of};

/// What the job needs of the world: the host's (`game::host`), or a test's.
pub trait Ground {
    /// Whether a chunk is loaded.
    fn loaded(&self, chunk: (i32, i32)) -> bool;
    /// Whether a chunk's marker says its decorations stand; `None` when it is not loaded.
    fn marked(&self, chunk: (i32, i32)) -> Option<bool>;
    /// Writes a chunk's marker.
    fn mark(&mut self, chunk: (i32, i32));
    /// Makes one decoration. A prop's display that finds an older one with its own number at its
    /// place (saved with the chunk while the marker was not) goes again and leaves that one.
    fn spawn(&mut self, decor: &Decor);
}

/// What one part of a chunk's spawn did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The chunk, or one a decoration needs beside it ([`crate::geom::spawn_chunks`]), is not
    /// loaded: nothing happened.
    NotLoaded,
    /// Spawned up to this index; the rest waits for the next tick.
    More(usize),
    /// Every decoration stands (now, or its marker said so) and the marker is written.
    Done,
}

/// Spawns `decor[from..]` of a chunk, at most `budget` of them, unless its marker says they stand
/// already; the marker is written after the last one. Never doubled: an interrupted chunk has no
/// marker, so it is spawned again from its start, and each prop's display that finds its older
/// self at its place gives way (`Ground::spawn`).
pub fn spawn_part(
    ground: &mut dyn Ground,
    chunk: (i32, i32),
    decor: &[Decor],
    from: usize,
    budget: usize,
) -> Part {
    match ground.marked(chunk) {
        None => return Part::NotLoaded,
        Some(true) => return Part::Done,
        Some(false) => {}
    }
    let near_loaded = decor.iter().all(|d| {
        crate::geom::spawn_chunks(d.pos.0, d.pos.2)
            .into_iter()
            .all(|c| ground.loaded(c))
    });
    if !near_loaded {
        return Part::NotLoaded;
    }
    let end = from.saturating_add(budget).min(decor.len());
    for d in decor.get(from..end).unwrap_or_default() {
        ground.spawn(d);
    }
    if end < decor.len() {
        return Part::More(end);
    }
    ground.mark(chunk);
    Part::Done
}

/// One pass of the job for Level 0's props (pure). The chunks of props left within
/// [`PROP_RADIUS`] of a player in Level 0 (`players`, their X and Z), nearest to one first, at most
/// [`PROPS_PER_PASS`] of them: those that are loaded with the chunks beside them now are `ready`
/// for the next pass, and those that were ready on the last pass too are due now.
pub fn props_due(
    left: &BTreeMap<(i32, i32), Vec<Decor>>,
    players: &[(f64, f64)],
    ready: &mut BTreeSet<(i32, i32)>,
    loaded: &dyn Fn((i32, i32)) -> bool,
) -> Vec<(i32, i32)> {
    let r = PROP_RADIUS;
    let mut near: BTreeMap<(i32, i32), i64> = BTreeMap::new();
    for &(x, z) in players {
        let (px, pz) = chunk_of((x, 0.0, z));
        for (&c, decor) in left.range((px - r, i32::MIN)..=(px + r, i32::MAX)) {
            if (c.1 - pz).abs() > r || decor.first().map(|d| d.place) != Some(Place::Level0) {
                continue;
            }
            let d2 = i64::from(c.0 - px).pow(2) + i64::from(c.1 - pz).pow(2);
            near.entry(c)
                .and_modify(|v| *v = (*v).min(d2))
                .or_insert(d2);
        }
    }
    let mut order: Vec<((i32, i32), i64)> = near.into_iter().collect();
    order.sort_by_key(|&(c, d2)| (d2, c));
    order.truncate(PROPS_PER_PASS);
    let mut now = BTreeSet::new();
    let mut due = Vec::new();
    for (c, _) in order {
        let all_loaded = loaded(c)
            && left[&c].iter().all(|d| {
                crate::geom::spawn_chunks(d.pos.0, d.pos.2)
                    .into_iter()
                    .all(loaded)
            });
        if all_loaded {
            if ready.contains(&c) {
                due.push(c);
            }
            now.insert(c);
        }
    }
    *ready = now;
    due
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::Template;
    use crate::decor::{SPAWN_PER_TICK, by_chunk, level0};

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    /// A world for the job: loaded chunks, their markers (kept with the chunk) and the entities
    /// (saved apart from it, as a server saves them), and how many spawns were asked for.
    #[derive(Default)]
    struct World {
        loaded: BTreeSet<(i32, i32)>,
        marked: BTreeSet<(i32, i32)>,
        entities: Vec<((f64, f64, f64), Option<u32>)>,
        asked: usize,
    }

    impl Ground for World {
        fn loaded(&self, chunk: (i32, i32)) -> bool {
            self.loaded.contains(&chunk)
        }
        fn marked(&self, chunk: (i32, i32)) -> Option<bool> {
            self.loaded
                .contains(&chunk)
                .then(|| self.marked.contains(&chunk))
        }
        fn mark(&mut self, chunk: (i32, i32)) {
            self.marked.insert(chunk);
        }
        /// As the host: a prop's display with an older one of its own number at its place goes
        /// again.
        fn spawn(&mut self, decor: &Decor) {
            self.asked += 1;
            let id = decor.id();
            let older = self.entities.iter().any(|(e, eid)| {
                (e.0 - decor.pos.0).abs() <= 0.25
                    && (e.1 - decor.pos.1).abs() <= 0.25
                    && (e.2 - decor.pos.2).abs() <= 0.25
                    && *eid == id
            });
            if !(older && id.is_some()) {
                self.entities.push((decor.pos, id));
            }
        }
    }

    /// Every chunk of Level 0's box loaded, then the job's passes until nothing is left.
    fn run(world: &mut World, players: &[(f64, f64)]) -> usize {
        let mut left = by_chunk(template());
        let [x1, z1, x2, z2] = crate::geom::Level::L0.area();
        for cx in (x1 >> 4) - 1..=(x2 >> 4) + 1 {
            for cz in (z1 >> 4) - 1..=(z2 >> 4) + 1 {
                world.loaded.insert((cx, cz));
            }
        }
        let mut ready = BTreeSet::new();
        let mut passes = 0;
        while passes < 2_000 {
            passes += 1;
            let loaded = world.loaded.clone();
            let due = props_due(&left, players, &mut ready, &|c| loaded.contains(&c));
            for c in due {
                // The ticks of one pass: at most the budget each.
                let mut from = 0;
                loop {
                    let asked = world.asked;
                    let part = spawn_part(world, c, &left[&c], from, SPAWN_PER_TICK);
                    assert!(world.asked - asked <= SPAWN_PER_TICK, "a tick's budget");
                    match part {
                        Part::More(next) => from = next,
                        Part::Done => {
                            left.remove(&c);
                            break;
                        }
                        Part::NotLoaded => break,
                    }
                }
            }
            if !left.values().any(|d| d[0].place == Place::Level0) {
                break;
            }
        }
        passes
    }

    /// A chunk's props come in parts of at most the budget, the marker only after the last; a chunk
    /// cut off half way (a restart lost the progress, no marker) is spawned again from its start
    /// and nothing is doubled.
    #[test]
    fn a_chunk_spawns_in_parts_and_a_cut_off_chunk_is_never_doubled() {
        let left = by_chunk(template());
        let (&chunk, decor) = left
            .iter()
            .filter(|(_, d)| d[0].place == Place::Level0)
            .max_by_key(|(_, d)| d.len())
            .expect("props");
        assert!(
            decor.len() > SPAWN_PER_TICK,
            "a chunk bigger than a tick's budget"
        );
        let mut world = World::default();
        for c in decor
            .iter()
            .flat_map(|d| crate::geom::spawn_chunks(d.pos.0, d.pos.2))
            .chain([chunk])
        {
            world.loaded.insert(c);
        }
        assert_eq!(
            spawn_part(&mut world, chunk, decor, 0, SPAWN_PER_TICK),
            Part::More(SPAWN_PER_TICK)
        );
        assert_eq!(world.asked, SPAWN_PER_TICK);
        assert!(!world.marked.contains(&chunk), "no marker yet");
        // Cut off: the next job starts the chunk again from its start.
        let mut from = 0;
        let mut ticks = 0;
        loop {
            ticks += 1;
            match spawn_part(&mut world, chunk, decor, from, SPAWN_PER_TICK) {
                Part::More(next) => from = next,
                Part::Done => break,
                Part::NotLoaded => panic!("loaded"),
            }
        }
        assert_eq!(ticks, decor.len().div_ceil(SPAWN_PER_TICK));
        assert!(world.marked.contains(&chunk));
        let props = decor.iter().filter(|d| d.id().is_some()).count();
        assert_eq!(
            world.entities.iter().filter(|e| e.1.is_some()).count(),
            props,
            "each prop once"
        );
        assert_eq!(
            spawn_part(&mut world, chunk, decor, 0, SPAWN_PER_TICK),
            Part::Done,
            "the marker says they stand"
        );
        assert_eq!(world.asked, SPAWN_PER_TICK + decor.len());
    }

    /// The players stand on a grid over the whole level, so every prop's chunk comes near one.
    fn everywhere() -> Vec<(f64, f64)> {
        let [x1, z1, x2, z2] = crate::geom::Level::L0.area();
        (x1..=x2)
            .step_by(64)
            .flat_map(|x| {
                (z1..=z2)
                    .step_by(64)
                    .map(move |z| (f64::from(x), f64::from(z)))
            })
            .collect()
    }

    /// No duplicate after a reload: the job spawns every prop once; after a restart (a new job,
    /// the same world) it spawns nothing, and after a crash that lost the markers but kept the
    /// entities each new display of Level 0 gives way to its older self.
    #[test]
    fn a_reload_never_doubles_a_prop() {
        let props = level0(template()).len();
        let mut world = World::default();
        run(&mut world, &everywhere());
        assert_eq!(world.entities.len(), props, "each prop once");
        assert_eq!(world.asked, props);
        run(&mut world, &everywhere());
        assert_eq!(world.entities.len(), props, "a restart spawns nothing more");
        assert_eq!(
            world.asked, props,
            "the markers say they stand: nothing is asked"
        );
        world.marked.clear();
        run(&mut world, &everywhere());
        assert_eq!(world.entities.len(), props, "a crash that lost the markers");
        assert_eq!(
            world.asked,
            2 * props,
            "each asked once more, and each gave way"
        );
        let mut seen = std::collections::HashSet::new();
        for e in world.entities.iter().filter(|e| e.1.is_some()) {
            assert!(seen.insert(format!("{e:?}")), "two at {e:?}");
        }
    }

    /// A chunk's props wait one pass after it is loaded (its entities come back meanwhile), go
    /// nearest first, at most a few chunks a pass, and only near a player in Level 0.
    #[test]
    fn props_wait_a_pass_and_go_nearest_first() {
        let left = by_chunk(template());
        let (x, _, z) = crate::geom::WORLD_SPAWN;
        let player = [(f64::from(x), f64::from(z))];
        let mut ready = BTreeSet::new();
        let all = |_: (i32, i32)| true;
        assert!(
            props_due(&left, &player, &mut ready, &all).is_empty(),
            "a pass first"
        );
        assert!(!ready.is_empty() && ready.len() <= PROPS_PER_PASS);
        let due = props_due(&left, &player, &mut ready, &all);
        assert_eq!(due.len(), ready.len());
        let (px, pz) = chunk_of((f64::from(x), 0.0, f64::from(z)));
        let d2 = |c: &(i32, i32)| (c.0 - px).pow(2) + (c.1 - pz).pow(2);
        let farthest_due = due.iter().map(d2).max().unwrap();
        for c in left.keys().filter(|c| left[*c][0].place == Place::Level0) {
            if !due.contains(c)
                && (c.0 - px).abs() <= PROP_RADIUS
                && (c.1 - pz).abs() <= PROP_RADIUS
            {
                assert!(d2(c) >= farthest_due, "{c:?} is nearer than a due one");
            }
            if (c.0 - px).abs() > PROP_RADIUS || (c.1 - pz).abs() > PROP_RADIUS {
                assert!(!due.contains(c));
            }
        }
        let none = |_: (i32, i32)| false;
        assert!(
            props_due(&left, &player, &mut ready, &none).is_empty(),
            "not loaded"
        );
        assert!(ready.is_empty());
        assert!(
            props_due(&left, &[], &mut ready, &all).is_empty(),
            "nobody in Level 0"
        );
    }
}

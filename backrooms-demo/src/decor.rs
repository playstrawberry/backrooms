//! The decorations that are entities: static, few and the same for every party.
//! The game spawns a chunk's decorations once, the first time a player is near while the chunk is
//! loaded, and writes a marker into the chunk's custom data so that they are never spawned twice.
//! This module is pure: what stands where, each decoration's number and the job's numbers
//! ([`PLAN`]). The job is the Creator Kit's ([`chunk_decor`]: `decor::ChunkDecor`, with the game's
//! own namespace and key in the world, `game::host::DECOR_TAG`); the game makes the calls.
//!
//! Level 0's props ([`crate::props`]) are decorations too: block and item displays, saved with
//! their chunk like every decoration; so are the Manila Room's table with its note and
//! the blood text under the hole. A reload never doubles one, in three ways:
//! - the chunk's marker, written in the same call as its decorations, says they stand already
//!   (a chunk unloaded and loaded again, a restart, a reload of the plugin);
//! - a prop is spawned only in a chunk that was loaded a pass before too, so the entities saved
//!   with it are back before the job looks at it (a server loads a chunk's entities apart from its
//!   blocks);
//! - each new decoration looks for an older one with its own number at its place and gives way to
//!   it (the marker was lost but the entities were saved, after a crash between the two saves); a
//!   chunk cut off half way goes on from the decoration it stopped at.

use std::collections::BTreeMap;

use creator_kit::decor::{ChunkDecor, Plan};

use crate::build::Template;

/// The key of the marker in a chunk's custom data, and of the tag on each decoration.
pub const MARKER: &str = "decor";
/// The language file key of the blood text under the hole.
pub const BLOOD_KEY: &str = "backrooms_demo.l0.blood";

/// What a decoration shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shows {
    /// One display of Level 0's props.
    Prop(crate::props::Piece),
    /// One display of Level 188's things on the tables: the map's piece, and
    /// the pack's look of its stack (a photograph's `item_model`).
    Thing(crate::build::level188::TableThing),
    /// A line from the pack's language files painted on a wall facing `yaw`: fixed, no background,
    /// no shadow, blood red (the text under the hole).
    Painted { key: &'static str, yaw: f32 },
}

/// Where a decoration belongs: the players who make it spawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// Level 0's props: a player in Level 0 near the chunk.
    Level0,
    /// Level 188's things on the tables: a player in Level 188 near the chunk.
    Level188,
    /// Level 4's things on its tables: a player in Level 4 near the chunk.
    Level4,
}

/// One decoration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decor {
    pub place: Place,
    pub pos: (f64, f64, f64),
    pub shows: Shows,
}

/// The chunk a position is in.
#[must_use]
pub fn chunk_of(pos: (f64, f64, f64)) -> (i32, i32) {
    #[allow(clippy::cast_possible_truncation)]
    let block = |v: f64| v.floor() as i32;
    (block(pos.0).div_euclid(16), block(pos.2).div_euclid(16))
}

/// Level 0's decorations by chunk.
#[must_use]
pub fn by_chunk(template: &Template) -> BTreeMap<(i32, i32), Vec<Decor>> {
    group(level0(template))
}

/// The decorations of each chunk that has any, the game's job: Level 0's, and Level 188's and Level
/// 4's things on the tables. The three levels share no chunk.
#[must_use]
pub fn every_chunk(template: &Template) -> BTreeMap<(i32, i32), Vec<Decor>> {
    let mut all = level0(template);
    all.extend(level188());
    all.extend(level4());
    group(all)
}

/// Level 4's things on its tables (`build::level4::table_things`): books,
/// eggs, apples, a slice of melon and a watermelon, seventeen displays the same for everyone.
#[must_use]
pub fn level4() -> Vec<Decor> {
    crate::build::level4::table_things()
        .into_iter()
        .map(|shows| Decor {
            place: Place::Level4,
            pos: match shows {
                Shows::Prop(p) => p.origin,
                Shows::Thing(t) => t.piece.origin,
                Shows::Painted { .. } => (0.0, 0.0, 0.0),
            },
            shows,
        })
        .collect()
}

fn group(decor: Vec<Decor>) -> BTreeMap<(i32, i32), Vec<Decor>> {
    let mut out: BTreeMap<(i32, i32), Vec<Decor>> = BTreeMap::new();
    for d in decor {
        out.entry(chunk_of(d.pos)).or_default().push(d);
    }
    out
}

/// Level 188's things on the tables (`level188::table_things`): item and block
/// displays the same for everyone, each at its thing's foot on its desk.
#[must_use]
pub fn level188() -> Vec<Decor> {
    crate::city_end::things()
        .iter()
        .map(|t| Decor {
            place: Place::Level188,
            pos: t.piece.origin,
            shows: Shows::Thing(*t),
        })
        .collect()
}

impl Decor {
    /// The number a Level 0 decoration is saved with, the same every time: a new one gives way to
    /// an older one with its number at its place.
    #[must_use]
    pub const fn id(&self) -> Option<u32> {
        match self.shows {
            Shows::Prop(p) => Some(p.id),
            Shows::Thing(t) => Some(t.piece.id),
            Shows::Painted { .. } => Some(0x4100_0000),
        }
    }
}

/// Level 0's decorations, each at its entity's place: every display of its props, the Manila
/// Room's table and the blood text under the hole.
#[must_use]
pub fn level0(template: &Template) -> Vec<Decor> {
    let mut out: Vec<Decor> = crate::props::pieces(template)
        .into_iter()
        .map(|p| Decor {
            place: Place::Level0,
            pos: p.origin,
            shows: Shows::Prop(p),
        })
        .collect();
    out.extend(crate::manila::pieces().into_iter().map(|p| Decor {
        place: Place::Level0,
        pos: p.origin,
        shows: Shows::Prop(p),
    }));
    out.push(Decor {
        place: Place::Level0,
        pos: crate::places::Hole::text_at(),
        shows: Shows::Painted {
            key: BLOOD_KEY,
            yaw: 90.0,
        },
    });
    out
}

/// At most this many decorations spawn in one tick, over all chunks: a hall's 6 chunks of up to 42
/// displays each come over about 16 ticks, not on one.
pub const SPAWN_PER_TICK: usize = 16;

/// Chunks with props this far (in chunks) round a player in Level 0 are looked at: further than a
/// client draws a display (64 blocks), so a prop stands before anyone can see it.
pub const PROP_RADIUS: i32 = 5;
/// At most this many such chunks are looked at in one pass (once a second), nearest first: the
/// job's work in a tick stays small when a player arrives among many.
pub const PROPS_PER_PASS: usize = 6;

/// The job's numbers for the kit's [`ChunkDecor`]: Level 0's chunks within [`PROP_RADIUS`] of a
/// player there, [`PROPS_PER_PASS`] a pass once a second, [`SPAWN_PER_TICK`] decorations a tick
/// over all chunks.
pub const PLAN: Plan = Plan {
    radius: PROP_RADIUS,
    chunks_per_pass: PROPS_PER_PASS,
    per_tick: SPAWN_PER_TICK,
};

impl Decor {
    /// The number the decoration is saved with: a Level 0 decoration's own ([`Decor::id`]), 1 for
    /// the rooms' (as 0.1.2 wrote them).
    #[must_use]
    pub const fn tag(&self) -> u32 {
        match self.id() {
            Some(id) => id,
            None => 1,
        }
    }
}

/// The decoration job: every chunk's decorations ([`by_chunk`]) in the kit's [`ChunkDecor`], each
/// with its number and with the chunks beside it that must be loaded before it is made
/// ([`crate::geom::spawn_chunks`]).
#[must_use]
pub fn chunk_decor(chunks: BTreeMap<(i32, i32), Vec<Decor>>) -> ChunkDecor<Decor, u32> {
    let mut out = ChunkDecor::new(PLAN);
    for (chunk, decor) in chunks {
        let needs: Vec<(i32, i32)> = decor
            .iter()
            .flat_map(|d| crate::geom::spawn_chunks(d.pos.0, d.pos.2))
            .collect();
        out.add(
            chunk,
            needs,
            decor.into_iter().map(|d| (d.tag(), d)).collect(),
        );
    }
    out
}

#[cfg(test)]
#[path = "decor_reference.rs"]
mod reference;

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, VecDeque};

    use creator_kit::decor::Spawned;

    use super::*;

    fn template() -> &'static Template {
        static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
        T.get_or_init(Template::build)
    }

    #[test]
    fn every_decoration_stands_in_one_chunk_group_and_inside_its_room() {
        let groups = every_chunk(template());
        let mut props = level0(template());
        props.extend(level188());
        props.extend(level4());
        assert!(!props.is_empty());
        assert_eq!(groups.values().map(Vec::len).sum::<usize>(), props.len());
        for group in groups.values() {
            let place = group[0].place;
            assert!(
                group.iter().all(|d| d.place == place),
                "one place per chunk"
            );
        }
        for d in props {
            #[allow(clippy::cast_possible_truncation)]
            let (x, z) = (d.pos.0.floor() as i32, d.pos.2.floor() as i32);
            match d.place {
                Place::Level0 => {
                    assert!(crate::geom::Level::L0.contains(x, z), "{d:?}");
                    assert!(
                        matches!(d.shows, Shows::Prop(_) | Shows::Painted { .. }),
                        "{d:?}"
                    );
                }
                Place::Level188 => {
                    assert!(crate::build::level188::contains(x, z), "{d:?}");
                    assert!(matches!(d.shows, Shows::Thing(_)), "{d:?}");
                }
                Place::Level4 => {
                    assert!(crate::geom::Level::L4.contains(x, z), "{d:?}");
                    assert!(matches!(d.shows, Shows::Prop(_) | Shows::Thing(_)), "{d:?}");
                }
            }
        }
    }

    /// A world for both jobs: loaded chunks, their markers (kept with the chunk), the entities with
    /// their numbers (saved apart from the chunk), and the places spawns were asked for, in order.
    #[derive(Default)]
    struct World {
        loaded: BTreeSet<(i32, i32)>,
        marked: BTreeSet<(i32, i32)>,
        entities: Vec<((f64, f64, f64), u32)>,
        asked: Vec<(f64, f64, f64)>,
    }

    impl World {
        fn older(&self, pos: (f64, f64, f64), tag: u32) -> bool {
            self.entities.iter().any(|(e, t)| {
                (e.0 - pos.0).abs() <= 0.25
                    && (e.1 - pos.1).abs() <= 0.25
                    && (e.2 - pos.2).abs() <= 0.25
                    && *t == tag
            })
        }
    }

    /// 0.1.2's host: a decoration is tagged with its number, or 1; only one with a number of its
    /// own gives way to an older one.
    impl reference::Ground for World {
        fn loaded(&self, chunk: (i32, i32)) -> bool {
            self.loaded.contains(&chunk)
        }
        fn marked(&self, chunk: (i32, i32)) -> Option<bool> {
            self.loaded(chunk).then(|| self.marked.contains(&chunk))
        }
        fn mark(&mut self, chunk: (i32, i32)) {
            self.marked.insert(chunk);
        }
        fn spawn(&mut self, d: &Decor) {
            self.asked.push(d.pos);
            if !(d.id().is_some() && self.older(d.pos, d.tag())) {
                self.entities.push((d.pos, d.tag()));
            }
        }
    }

    /// The kit's `WorldGround`: every piece gives way to an older one with its number.
    impl creator_kit::decor::Ground<Decor, u32> for World {
        fn loaded(&self, chunk: (i32, i32)) -> bool {
            self.loaded.contains(&chunk)
        }
        fn marked(&self, chunk: (i32, i32)) -> Option<bool> {
            self.loaded(chunk).then(|| self.marked.contains(&chunk))
        }
        fn mark(&mut self, chunk: (i32, i32)) {
            self.marked.insert(chunk);
        }
        fn spawn(&mut self, tag: u32, d: &Decor) -> Spawned {
            self.asked.push(d.pos);
            if self.older(d.pos, tag) {
                return Spawned::Kept;
            }
            self.entities.push((d.pos, tag));
            Spawned::New
        }
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn int(&mut self, lo: i32, hi: i32) -> i32 {
            let n = u64::try_from(hi - lo + 1).unwrap();
            lo + i32::try_from(self.next() % n).unwrap()
        }
    }

    /// 0.1.2's job as the game ran it: the queue with each chunk's next index, `decor_work`'s
    /// budget, `decor_tick`'s pass and rooms.
    struct OldJob {
        left: BTreeMap<(i32, i32), Vec<Decor>>,
        ready: BTreeSet<(i32, i32)>,
        queue: VecDeque<((i32, i32), usize)>,
    }

    impl OldJob {
        fn queue(&mut self, chunk: (i32, i32)) {
            if !self.queue.iter().any(|(c, _)| *c == chunk) {
                self.queue.push_back((chunk, 0));
            }
        }

        /// One tick's spawns. True when a chunk lost its progress (cut off half way, or nobody
        /// at its place): from then on the kit, which keeps it, may go another way.
        fn work(&mut self, w: &mut World, here: &dyn Fn(Place) -> bool) -> bool {
            use reference::Part;
            let mut lost = false;
            let mut budget = SPAWN_PER_TICK;
            while budget > 0 {
                let Some(&(chunk, from)) = self.queue.front() else {
                    break;
                };
                let place = self
                    .left
                    .get(&chunk)
                    .and_then(|d| d.first())
                    .map(|d| d.place);
                let Some(decor) = place.filter(|p| here(*p)).and(self.left.get(&chunk)) else {
                    lost |= self.left.contains_key(&chunk);
                    self.queue.pop_front();
                    continue;
                };
                let len = decor.len();
                match reference::spawn_part(w, chunk, decor, from, budget) {
                    Part::More(next) => {
                        budget -= next - from;
                        self.queue.front_mut().unwrap().1 = next;
                    }
                    Part::Done => {
                        budget -= len.saturating_sub(from).min(budget);
                        self.queue.pop_front();
                        self.left.remove(&chunk);
                    }
                    Part::NotLoaded => {
                        lost |= from > 0;
                        self.queue.pop_front();
                    }
                }
            }
            lost
        }
    }

    /// Who is where: the players in Level 0.
    struct Players {
        level0: Vec<(f64, f64)>,
    }

    impl Players {
        fn here(&self, place: Place) -> bool {
            match place {
                Place::Level0 => !self.level0.is_empty(),
                Place::Level188 | Place::Level4 => false,
            }
        }

        /// The chunks loaded: 6 round each player in Level 0.
        fn loaded(&self) -> BTreeSet<(i32, i32)> {
            let mut out = BTreeSet::new();
            let mut round = |(cx, cz): (i32, i32), r: i32| {
                for x in cx - r..=cx + r {
                    for z in cz - r..=cz + r {
                        out.insert((x, z));
                    }
                }
            };
            for &(x, z) in &self.level0 {
                round(chunk_of((x, 0.0, z)), 6);
            }
            out
        }
    }

    /// One tick of both jobs on their own worlds, as `decor_tick` runs them. True when the old one
    /// lost a chunk's progress.
    fn tick(
        t: u64,
        p: &Players,
        old: (&mut OldJob, &mut World),
        new: (&mut ChunkDecor<Decor, u32>, &mut World),
    ) -> bool {
        let lost = old.0.work(old.1, &|place| p.here(place));
        let worked = new.0.work(new.1);
        assert!(worked.new + worked.kept + worked.failed <= SPAWN_PER_TICK);
        if t.is_multiple_of(20) {
            let loaded = &old.1.loaded;
            if !old.0.left.is_empty() && !p.level0.is_empty() {
                let due = reference::props_due(&old.0.left, &p.level0, &mut old.0.ready, &|c| {
                    loaded.contains(&c)
                });
                for c in due {
                    old.0.queue(c);
                }
            }
            if new.0.chunks_left() > 0 && !p.level0.is_empty() {
                let points: Vec<(i32, i32)> = p
                    .level0
                    .iter()
                    .map(|&(x, z)| chunk_of((x, 0.0, z)))
                    .collect();
                let loaded = &new.1.loaded;
                new.0.pass(&points, |c| loaded.contains(&c));
            }
        }
        lost
    }

    /// Players on a grid over the whole of Level 0.
    fn everywhere() -> Players {
        let [x1, z1, x2, z2] = crate::geom::Level::L0.area();
        let level0 = (x1..=x2)
            .step_by(64)
            .flat_map(|x| {
                (z1..=z2)
                    .step_by(64)
                    .map(move |z| (f64::from(x), f64::from(z)))
            })
            .collect();
        Players { level0 }
    }

    /// Ticks both jobs with everybody everywhere until neither has a chunk left.
    fn finish(old: (&mut OldJob, &mut World), new: (&mut ChunkDecor<Decor, u32>, &mut World)) {
        let p = everywhere();
        let loaded = p.loaded();
        old.1.loaded.clone_from(&loaded);
        new.1.loaded = loaded;
        let mut t = 0;
        while !old.0.left.is_empty() || new.0.chunks_left() > 0 {
            t += 1;
            assert!(t < 40_000, "both finish");
            tick(
                t,
                &p,
                (&mut *old.0, &mut *old.1),
                (&mut *new.0, &mut *new.1),
            );
        }
    }

    fn sorted(w: &World) -> Vec<String> {
        let mut out: Vec<String> = w.entities.iter().map(|e| format!("{e:?}")).collect();
        out.sort_unstable();
        out
    }

    /// The kit's job, driven as `decor_tick` drives it, against 0.1.2's over random walks,
    /// and teleports: the same decorations asked for in the same order, the
    /// same entities and the same markers, tick for tick, until 0.1.2 loses a chunk's progress
    /// (cut off half way, or nobody left at its place; the kit keeps it and goes on from there);
    /// then, once everybody went everywhere, the same entities, each once, and the same markers.
    #[test]
    fn the_kits_job_spawns_what_0_1_2_spawned() {
        let (mut exact, mut lost_runs) = (0, 0);
        // The last run teleports often: chunks are cut off.
        for (seed, jump) in [(0xB19_u64, 500), (0x9E37_79B9, 500), (42, 12)] {
            let mut r = Rng(seed);
            let mut old = (
                OldJob {
                    left: by_chunk(template()),
                    ready: BTreeSet::new(),
                    queue: VecDeque::new(),
                },
                World::default(),
            );
            let mut new = (chunk_decor(by_chunk(template())), World::default());
            let [x1, z1, x2, z2] = crate::geom::Level::L0.area();
            let mut p = Players {
                level0: vec![(f64::from(x1 + 40), f64::from(z1 + 40)); 2],
            };
            let mut lost = false;
            for t in 1..=4_000_u64 {
                for (x, z) in &mut p.level0 {
                    if r.next().is_multiple_of(jump) {
                        *x = f64::from(r.int(x1, x2));
                        *z = f64::from(r.int(z1, z2));
                    } else {
                        *x = (*x + f64::from(r.int(-3, 3))).clamp(f64::from(x1), f64::from(x2));
                        *z = (*z + f64::from(r.int(-3, 3))).clamp(f64::from(z1), f64::from(z2));
                    }
                }
                let loaded = p.loaded();
                old.1.loaded.clone_from(&loaded);
                new.1.loaded = loaded;
                lost |= tick(t, &p, (&mut old.0, &mut old.1), (&mut new.0, &mut new.1));
                if !lost {
                    assert_eq!(old.1.asked, new.1.asked, "seed {seed:#x}, tick {t}");
                    assert_eq!(old.1.entities, new.1.entities, "seed {seed:#x}, tick {t}");
                    assert_eq!(old.1.marked, new.1.marked, "seed {seed:#x}, tick {t}");
                    exact = exact.max(new.1.entities.len());
                }
            }
            lost_runs += usize::from(lost);
            finish((&mut old.0, &mut old.1), (&mut new.0, &mut new.1));
            assert_eq!(sorted(&old.1), sorted(&new.1), "seed {seed:#x}");
            assert_eq!(old.1.marked, new.1.marked, "seed {seed:#x}");
            let all = sorted(&new.1);
            let once: BTreeSet<&String> = all.iter().collect();
            assert_eq!(once.len(), all.len(), "each decoration once");
            assert_eq!(
                all.len(),
                by_chunk(template()).values().map(Vec::len).sum::<usize>()
            );
        }
        assert!(
            exact > 300,
            "compared tick for tick up to {exact} decorations"
        );
        assert!(lost_runs > 0, "a run where 0.1.2 lost a chunk's progress");
    }

    /// A restart (a new job, the same world) asks for nothing: the markers say the decorations
    /// stand; after a crash that lost the markers but kept the entities each is asked for once more
    /// and gives way to its older self.
    #[test]
    fn a_restart_or_a_lost_marker_never_doubles_a_decoration() {
        let mut old = (
            OldJob {
                left: BTreeMap::new(),
                ready: BTreeSet::new(),
                queue: VecDeque::new(),
            },
            World::default(),
        );
        let total: usize = by_chunk(template()).values().map(Vec::len).sum();
        let mut world = World::default();
        for round in 0..3 {
            if round == 2 {
                world.marked.clear();
            }
            let mut job = chunk_decor(by_chunk(template()));
            finish((&mut old.0, &mut old.1), (&mut job, &mut world));
            assert_eq!(world.entities.len(), total, "round {round}");
            let asked = if round == 2 { 2 * total } else { total };
            assert_eq!(world.asked.len(), asked, "round {round}");
        }
    }

    /// Every number fits an Int, as 0.1.2 wrote it (the kit writes a Long only past it).
    #[test]
    fn the_numbers_are_ints() {
        for d in level0(template()) {
            assert!(i32::try_from(d.tag()).is_ok(), "{d:?}");
        }
    }

    /// A chunk cut off half way (its neighbour unloaded) leaves the queue and keeps its cursor:
    /// once it is ready again it goes on from there, nothing is doubled and its marker comes after
    /// its last decoration. 0.1.2 began such a chunk again from its start, each of those giving
    /// way to its older self: the same entities, fewer asked for.
    #[test]
    fn a_chunk_cut_off_half_way_goes_on_from_there() {
        let left = by_chunk(template());
        let (&chunk, decor) = left
            .iter()
            .filter(|(_, d)| d[0].place == Place::Level0)
            .max_by_key(|(_, d)| d.len())
            .expect("props");
        assert!(decor.len() > SPAWN_PER_TICK, "more than a tick's budget");
        let needs: BTreeSet<(i32, i32)> = decor
            .iter()
            .flat_map(|d| crate::geom::spawn_chunks(d.pos.0, d.pos.2))
            .chain([chunk])
            .collect();
        let neighbour = needs
            .iter()
            .copied()
            .find(|c| *c != chunk)
            .expect("a prop that reaches over the border");
        let mut job = chunk_decor(left.clone());
        let mut w = World {
            loaded: needs.clone(),
            ..World::default()
        };
        let here = [chunk];
        job.pass(&here, |c| needs.contains(&c));
        job.pass(&here, |c| needs.contains(&c));
        assert!(job.has_work(), "due after a pass");
        while job.cursor(chunk) == Some(0) {
            job.work(&mut w);
        }
        let cut = job.cursor(chunk).expect("not done");
        assert!(!w.marked.contains(&chunk), "no marker yet");
        w.loaded.remove(&neighbour);
        while job.has_work() {
            job.work(&mut w);
        }
        assert_eq!(job.cursor(chunk), Some(cut), "its cursor stays");
        w.loaded.insert(neighbour);
        let mut passes = 0;
        while !job.is_done(chunk) {
            passes += 1;
            assert!(passes < 100);
            job.pass(&here, |c| needs.contains(&c));
            while job.has_work() {
                job.work(&mut w);
            }
        }
        assert!(w.marked.contains(&chunk));
        let mine = |w: &World| {
            w.entities
                .iter()
                .filter(|e| crate::decor::chunk_of(e.0) == chunk)
                .count()
        };
        assert_eq!(mine(&w), decor.len(), "each once");
        let once: BTreeSet<String> = w.entities.iter().map(|e| format!("{e:?}")).collect();
        assert_eq!(once.len(), w.entities.len(), "nothing doubled");
    }
}

//! The vents: the tests their design asks of the build (`design/vents.md`, "Tests the
//! build must pass"), on the built world: the three grids and the city's function, read through
//! `Template::block_at`.

use std::collections::{HashMap, HashSet, VecDeque};

use super::vents::{Cell, Leads, Site, VENTS, Vent};
use super::*;
use crate::geom::{self, FLOOR_Y};
use crate::palette::*;

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

fn at((x, y, z): Cell) -> u8 {
    template().block_at(x, y, z)
}

/// A vent's cover: an iron trapdoor lying on the floor. A player walks over it: his feet are in
/// its block.
fn is_cover(b: u8) -> bool {
    kind(b) == IRON_TRAPDOOR
}

/// A block a player's body is in: air, water, or a cover under his feet.
fn free(c: Cell) -> bool {
    passable(at(c)) || kind(at(c)) == WATER || is_cover(at(c))
}

fn solid(c: Cell) -> bool {
    !free(c)
}

const SITES: [Site; 4] = [
    Site::Level(Level::L0),
    Site::Level(Level::L37),
    Site::Level(Level::L4),
    Site::City,
];

/// The box a site's walk stays in (world X and Z, both ends) and the highest feet.
fn bounds(site: Site) -> ([i32; 4], i32) {
    match site {
        Site::Level(l) => ([l.min_x(), l.min_z(), l.max_x(), l.max_z()], 200),
        // The Core's ground storey: the courtyard, its gates and the ring's corridor.
        Site::City => (
            [
                level188::X0 + 216,
                level188::Z0 + 168,
                level188::X0 + 295,
                level188::Z0 + 247,
            ],
            level188::STREET_Y + 2,
        ),
    }
}

/// Where a site's walk starts: the level's start; in Level 4 also the stair's foot, where a party
/// comes from an exit's dark lobby (the stair is sealed from the lower floor); in the city, the
/// Central Courtyard's west gate.
fn starts(site: Site) -> Vec<Cell> {
    let spawn = |l: Level| {
        let s = geom::level_spawn(l);
        #[allow(clippy::cast_possible_truncation)]
        (s.x.floor() as i32, s.y.floor() as i32, s.z.floor() as i32)
    };
    match site {
        Site::Level(Level::L4) => {
            let (x, y, z) = geom::L4_CHECKPOINTS[1];
            let l = Level::L4;
            vec![spawn(l), (l.min_x() + x, y, l.min_z() + z)]
        }
        Site::Level(l) => vec![spawn(l)],
        Site::City => vec![(
            level188::X0 + 228,
            level188::STREET_Y + 1,
            level188::Z0 + 207,
        )],
    }
}

/// A player is in this cell: air, water or a cover for his feet, air or water for his head, a
/// block or water under him.
fn stands((x, y, z): Cell) -> bool {
    let head = (x, y + 1, z);
    let under = at((x, y - 1, z));
    free((x, y, z)) && free(head) && !is_cover(at(head)) && !passable(under) && !is_cover(under)
}

/// Every cell a player reaches from `from` without a duct: a step or a jump one block up, a drop
/// of at most three, on foot or through water, never through a block, inside the site's box.
fn walk(site: Site, from: &[Cell]) -> HashSet<Cell> {
    let (b, top) = bounds(site);
    let mut seen: HashSet<Cell> = HashSet::new();
    let mut queue = VecDeque::new();
    for &c in from {
        assert!(stands(c), "nobody stands at {c:?}");
        if seen.insert(c) {
            queue.push_back(c);
        }
    }
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < b[0] || nz < b[1] || nx > b[2] || nz > b[3] {
                continue;
            }
            let next = (y - 3..=y + 1).rev().find(|&ny| {
                ny <= top
                    && stands((nx, ny, nz))
                    && if ny > y {
                        free((x, y + 2, z))
                    } else {
                        (ny..=y + 1).all(|c| free((nx, c, nz)))
                    }
            });
            if let Some(ny) = next
                && seen.insert((nx, ny, nz))
            {
                queue.push_back((nx, ny, nz));
            }
        }
    }
    seen
}

/// Where a player stands on a cover: his feet are in the trapdoor's block.
const fn on(cover: Cell) -> Cell {
    cover
}

/// What a site's party reaches on foot with no duct.
fn on_foot(site: Site) -> &'static HashSet<Cell> {
    static WALKS: std::sync::OnceLock<Vec<HashSet<Cell>>> = std::sync::OnceLock::new();
    let all = WALKS.get_or_init(|| SITES.iter().map(|&s| walk(s, &starts(s))).collect());
    &all[SITES.iter().position(|&s| s == site).unwrap()]
}

/// What a site's party reaches when it also crawls: whoever stands on one cover of a vent comes
/// out on the other.
fn crawling(site: Site) -> HashSet<Cell> {
    let mut reached = on_foot(site).clone();
    loop {
        let more: Vec<Cell> = VENTS
            .iter()
            .filter(|v| v.site == site)
            .flat_map(|v| [(&v.ends[0], &v.ends[1]), (&v.ends[1], &v.ends[0])])
            .filter(|(a, b)| reached.contains(&on(a.cover)) && !reached.contains(&on(b.cover)))
            .map(|(_, b)| on(b.cover))
            .collect();
        if more.is_empty() {
            return reached;
        }
        reached.extend(walk(site, &more));
    }
}

fn vents_of(site: Site) -> impl Iterator<Item = &'static Vent> {
    VENTS.iter().filter(move |v| v.site == site)
}

/// The blocks that give light.
fn lit(b: u8) -> bool {
    matches!(
        kind(b),
        OCHRE_FROGLIGHT
            | PEARLESCENT_FROGLIGHT
            | SEA_LANTERN
            | GLOWSTONE
            | SHROOMLIGHT
            | REDSTONE_LAMP
            | LANTERN
            | LANTERN_HANGING
            | MAGMA_BLOCK
            | LIGHT_7
            | RESPAWN_ANCHOR
    )
}

/// The table is the design's ten: two in Level 0, three in Level 4, one in Level 37, four in the
/// city; the Dark (a section) has none. Each name is its own, and what the table gives for a
/// block (`duct_at`, `cover_at`) is what its rows say.
#[test]
fn the_table_holds_the_designs_ten() {
    let count = |site: Site| vents_of(site).count();
    assert_eq!(VENTS.len(), 10);
    assert_eq!(count(Site::Level(Level::L0)), 2);
    assert_eq!(count(Site::Level(Level::L4)), 3);
    assert_eq!(count(Site::Level(Level::L37)), 1);
    assert_eq!(count(Site::City), 4);
    let names: HashSet<&str> = VENTS.iter().map(|v| v.name).collect();
    assert_eq!(names.len(), 10);
    let mut cells = HashSet::new();
    for v in &VENTS {
        for (x, y, z) in v.cells() {
            assert!(
                cells.insert((x, y, z)),
                "{}: two ducts share {x} {y} {z}",
                v.name
            );
            assert_eq!(vents::duct_at(x, y, z).map(|d| d.name), Some(v.name));
        }
        for e in &v.ends {
            let (x, y, z) = e.cover;
            let (found, end) = vents::cover_at(x, y, z).expect("a cover of the table");
            assert_eq!((found.name, end.mouth), (v.name, e.mouth));
            assert!(
                vents::duct_at(x, y, z).is_none(),
                "{}: a cover is no duct",
                v.name
            );
        }
    }
    assert!(vents::duct_at(0, 0, 0).is_none() && vents::cover_at(0, 0, 0).is_none());
}

/// Every mouth is one wide and one high, at the floor, in a wall: the wall stands beside it and
/// over it, on the cover's side too. In front of it the floor is the level's own, the same block
/// as the floor beside it, and on that floor lies the cover: an iron trapdoor, the lower half,
/// shut. There is room to stand on it, and it is reached on foot (a place that only a vent reaches
/// has its own test).
#[test]
fn every_mouth_is_a_hole_at_the_floor_with_its_cover_in_front() {
    for v in &VENTS {
        for e in &v.ends {
            let (x, y, z) = e.mouth;
            let (dx, dz) = (e.facing.dx(), e.facing.dz());
            assert_eq!(e.cover, (x + dx, y, z + dz), "{}", v.name);
            assert_eq!(at(e.mouth), AIR, "{}: the mouth is open", v.name);
            assert_eq!(
                at((x, y - 1, z)),
                VENT_DUCT,
                "{}: metal under the mouth",
                v.name
            );
            // One wide: the wall on both sides of the hole. One high: the wall over it.
            // (A duct that turns at its mouth comes in from one side.)
            for side in [(x + dz, y, z + dx), (x - dz, y, z - dx), (x, y + 1, z)] {
                let duct = vents::duct_at(side.0, side.1, side.2).is_some();
                assert!(duct || solid(side), "{}: no wall at {side:?}", v.name);
            }
            // The wall's face around the hole is the wall's, not metal.
            for face in [(x + dz, y, z + dx), (x - dz, y, z - dx), (x, y + 1, z)] {
                let seen = passable(at((face.0 + dx, face.1, face.2 + dz)));
                assert!(
                    !seen || at(face) != VENT_DUCT,
                    "{}: metal in a room at {face:?}",
                    v.name
                );
            }
            // The wall goes on above the hole: a wall, not a sill.
            assert!(solid((x, y + 2, z)), "{}: the wall is a sill", v.name);
            assert_eq!(at(e.cover), VENT_COVER, "{}: the cover", v.name);
            let (name, props) = describe(at(e.cover)).unwrap();
            let prop = |k: &str| {
                props
                    .iter()
                    .find(|(key, _)| key == k)
                    .map(|(_, v)| v.as_str())
            };
            assert_eq!(name, "minecraft:iron_trapdoor", "{}", v.name);
            assert_eq!(
                (prop("half"), prop("open")),
                (Some("bottom"), Some("false")),
                "{}: the cover lies shut on the floor",
                v.name
            );
            assert!(
                stands(on(e.cover)),
                "{}: nobody stands on the cover",
                v.name
            );
            // The floor under the cover is the level's own: the block the floor beside it is.
            let under = at((x + dx, y - 1, z + dz));
            assert!(!is_cover(under) && under != VENT_DUCT, "{}", v.name);
            let beside = [
                (x + dx + dz, y - 1, z + dz + dx),
                (x + dx - dz, y - 1, z + dz - dx),
                (x + 2 * dx, y - 1, z + 2 * dz),
            ];
            assert!(
                beside.iter().any(|&side| at(side) == under),
                "{}: the floor under the cover ({under}) is not the floor around it",
                v.name
            );
            for side in &beside[..2] {
                assert!(
                    solid(*side),
                    "{}: no floor beside the cover at {side:?}",
                    v.name
                );
            }
            if e.leads == Leads::Way {
                assert!(
                    on_foot(v.site).contains(&on(e.cover)),
                    "{}: the cover at {:?} is not reached on foot",
                    v.name,
                    e.cover
                );
            }
        }
    }
}

/// Every duct is one wide and one high, closed on every side, unlit and level, and joins exactly
/// its two ends: its cells are air in a row at one height, metal under each, a block over each,
/// and beside each nothing open but the duct itself and, at a mouth, the cover's side. A duct is
/// 6 to 24 blocks long; only Level 4's long duct is longer.
#[test]
fn every_duct_is_one_wide_one_high_closed_unlit_and_level() {
    for v in &VENTS {
        let cells = v.cells();
        let set: HashSet<Cell> = cells.iter().copied().collect();
        assert_eq!(set.len(), cells.len(), "{}: a cell twice", v.name);
        assert_eq!(cells[0], v.ends[0].mouth, "{}", v.name);
        assert_eq!(*cells.last().unwrap(), v.ends[1].mouth, "{}", v.name);
        for pair in cells.windows(2) {
            let ((x, y, z), (nx, ny, nz)) = (pair[0], pair[1]);
            assert_eq!(y, ny, "{}: level", v.name);
            assert_eq!(
                (x - nx).abs() + (z - nz).abs(),
                1,
                "{}: a gap at {x} {z}",
                v.name
            );
        }
        if v.name == "the long duct" {
            assert!(cells.len() >= 96, "{}: {} cells", v.name, cells.len());
        } else {
            assert!(
                (6..=24).contains(&cells.len()),
                "{}: {} cells",
                v.name,
                cells.len()
            );
        }
        let fronts: Vec<Cell> = v.ends.iter().map(|e| on(e.cover)).collect();
        for &(x, y, z) in &cells {
            assert_eq!(at((x, y, z)), AIR, "{}: {x} {y} {z}", v.name);
            assert_eq!(at((x, y - 1, z)), VENT_DUCT, "{}: floor at {x} {z}", v.name);
            assert!(solid((x, y + 1, z)), "{}: open over {x} {z}", v.name);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (x + dx, y, z + dz);
                if set.contains(&n) {
                    continue;
                }
                if fronts.contains(&n) {
                    assert!(
                        v.ends
                            .iter()
                            .any(|e| e.mouth == (x, y, z) && on(e.cover) == n),
                        "{}: {n:?} is open beside {x} {z}",
                        v.name
                    );
                    continue;
                }
                assert!(solid(n), "{}: open at {n:?}", v.name);
            }
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let n = (x + dx, y + dy, z + dz);
                        assert!(!lit(at(n)), "{}: a light at {n:?}", v.name);
                    }
                }
            }
        }
        // Exactly two ends: each cell has two neighbours in the duct, a mouth one.
        for (i, &(x, y, z)) in cells.iter().enumerate() {
            let joined = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|(dx, dz)| set.contains(&(x + dx, y, z + dz)))
                .count();
            let ends = usize::from(i == 0) + usize::from(i == cells.len() - 1);
            assert_eq!(joined, 2 - ends, "{}: {x} {z}", v.name);
        }
    }
}

/// The sheet metal is the ducts' only: every block of it in the world lies under, over or beside
/// a duct's cell, and no room sees it but through a mouth: no block of it touches the air a
/// player stands or walks in. Every iron trapdoor in the world is a cover of the table's: nothing
/// else in the maps is one, so nothing else wears the cover's look.
#[test]
fn the_metal_shows_only_inside_a_duct_and_every_cover_is_listed() {
    let t = template();
    let mut blocks: Vec<(Site, Cell, u8)> = Vec::new();
    for l in Level::BUILT {
        let g = t.level(l);
        for x in 0..g.width {
            for z in 0..g.length {
                for y in g.min_y..g.min_y + g.height {
                    blocks.push((
                        Site::Level(l),
                        (x + g.origin_x, y, z + g.origin_z),
                        g.get(x, y, z),
                    ));
                }
            }
        }
    }
    let (b, _) = bounds(Site::City);
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            for y in level188::GROUND_Y..=level188::STREET_Y + 6 {
                blocks.push((Site::City, (x, y, z), at((x, y, z))));
            }
        }
    }
    let mut rooms: Vec<Option<HashSet<Cell>>> = vec![None; SITES.len()];
    let (mut metal, mut found) = (0, 0);
    for (site, (x, y, z), block) in blocks {
        if is_cover(block) {
            assert!(
                vents::cover_at(x, y, z).is_some(),
                "an iron trapdoor that is no vent's cover at {x} {y} {z}"
            );
            found += 1;
        }
        if block != VENT_DUCT {
            continue;
        }
        metal += 1;
        let beside = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 0, 1),
            (0, 0, -1),
            (0, 1, 0),
            (0, -1, 0),
        ];
        assert!(
            beside
                .iter()
                .any(|(dx, dy, dz)| vents::duct_at(x + dx, y + dy, z + dz).is_some()),
            "metal away from a duct at {x} {y} {z}"
        );
        let walked = rooms[SITES.iter().position(|&s| s == site).unwrap()]
            .get_or_insert_with(|| crawling(site));
        for (dx, dy, dz) in beside {
            let n = (x + dx, y + dy, z + dz);
            if vents::duct_at(n.0, n.1, n.2).is_some() || !passable(at(n)) {
                continue;
            }
            // Air beside the metal: no room's. A room's air has a walker's feet under it.
            let room = (0..8).any(|down| {
                walked.contains(&(n.0, n.1 - down, n.2))
                    && (0..down).all(|d| passable(at((n.0, n.1 - d, n.2))))
            });
            assert!(!room, "a room sees the metal at {x} {y} {z} from {n:?}");
        }
    }
    assert_eq!(found, 20, "two covers to a vent");
    assert!(metal >= 300, "{metal} blocks of metal");
}

/// A place that only a vent reaches (the room with no door, the dead lift, the round chamber)
/// has a cover inside, in front of its mouth, and no other way in or out: a walk from that cover
/// stays in the place and never meets the party's walk.
#[test]
fn a_place_only_a_vent_reaches_has_a_cover_inside() {
    let mut places = Vec::new();
    for v in &VENTS {
        for e in v.ends.iter().filter(|e| e.leads == Leads::Place) {
            let inside = on(e.cover);
            assert_eq!(at(e.cover), VENT_COVER, "{}", v.name);
            assert!(stands(inside), "{}", v.name);
            assert!(
                !on_foot(v.site).contains(&inside),
                "{}: reached on foot",
                v.name
            );
            let place = walk(v.site, &[inside]);
            assert!(
                place.is_disjoint(on_foot(v.site)),
                "{}: the place has another way in",
                v.name
            );
            places.push((v.name, place.len()));
        }
    }
    // The room's 5 x 5 (a player steps onto its chair), the car's 3 x 2, the round chamber's 37
    // (he steps over the drain's cover).
    assert_eq!(
        places,
        [
            ("the room with no door", 25),
            ("the dead lift", 6),
            ("the dry duct", 37)
        ]
    );
}

/// No duct shortens the way past a lock. Both ends of a duct that is a second way are reached on
/// foot without it, and a party that also crawls reaches what it reached on foot and the three
/// places of the vents' own, nothing else: no locked door, gate or grate is passed.
#[test]
fn no_duct_shortens_the_way_past_a_lock() {
    for site in SITES {
        let foot = on_foot(site);
        let mut own = HashSet::new();
        for v in vents_of(site) {
            for e in &v.ends {
                match e.leads {
                    Leads::Way => assert!(foot.contains(&on(e.cover)), "{}", v.name),
                    Leads::Place => own.extend(walk(site, &[on(e.cover)])),
                }
            }
        }
        let crawl = crawling(site);
        let more: Vec<&Cell> = crawl
            .difference(foot)
            .filter(|c| !own.contains(c))
            .collect();
        assert!(
            more.is_empty(),
            "{site:?}: a duct opens {} cells: {:?}",
            more.len(),
            &more[..more.len().min(5)]
        );
        assert_eq!(crawl.len(), foot.len() + own.len(), "{site:?}");
    }
    // Level 0's locked room and Level 4's exits stay shut to the walk, with ducts or without.
    let l0 = crawling(Site::Level(Level::L0));
    let (dx, dz) = crate::places::DEAD_DOOR;
    assert!(
        !l0.iter().any(|&(x, _, z)| (x, z) == (dx, dz)),
        "the walk passes Level 0's locked door"
    );
}

/// The long duct lies behind the hall's west wall on the upper floor, for the hall's whole
/// length, and both its ends are on the upper floor. Between each of its cells and the window
/// stands the wall or a slit's bars, so the window never looks into it; the slits are bars at the
/// duct's height in the wall, one every 8 blocks, twelve of them, and nothing else is cut into
/// that wall.
#[test]
fn the_long_duct_lies_behind_the_halls_west_wall_and_has_its_slits() {
    let v = VENTS.iter().find(|v| v.name == "the long duct").unwrap();
    let l = Level::L4;
    let [hx, hz1, _, hz2] = geom::L4_HALL;
    let y = geom::L4_UPPER_FLOOR_Y + 1;
    for e in &v.ends {
        assert_eq!(e.mouth.1, y, "an end below the upper floor");
    }
    let (from, to, step) = vents::L4_SLITS;
    let slits: Vec<i32> = (from..=to)
        .step_by(usize::try_from(step).unwrap())
        .collect();
    assert_eq!(slits.len(), 12);
    let cells = v.cells();
    for z in hz1..=hz2 {
        let (wx, wz) = (l.min_x() + hx, l.min_z() + z);
        assert!(
            cells.contains(&(wx - 1, y, wz)),
            "no duct behind the wall at Z {z}"
        );
        let wall = at((wx, y, wz));
        if slits.contains(&z) {
            assert_eq!(wall, IRON_BARS_NS, "no slit at Z {z}");
            assert_eq!(at((wx + 1, y, wz)), AIR, "the slit at Z {z} is covered");
        } else {
            assert!(
                solid((wx, y, wz)) && kind(wall) != IRON_BARS,
                "Z {z}: {:?}",
                describe(wall)
            );
        }
        assert_ne!(wall, AIR);
        // Over the slit the wall is whole.
        assert!(solid((wx, y + 1, wz)) && kind(at((wx, y + 1, wz))) != IRON_BARS);
    }
    // Nowhere does a cell of the duct lie in the hall or east of its west wall but at the lobby.
    for &(x, _, z) in &cells {
        let (lx, lz) = (x - l.min_x(), z - l.min_z());
        assert!(
            lx < hx || lz < hz1 || lz > hz2,
            "the duct is in the hall at {lx} {lz}"
        );
    }
}

/// A chunk built alone (the generator's fills of that chunk only) equals the same chunk of the
/// whole, in every chunk a vent touches.
#[test]
fn a_chunk_with_a_vent_built_alone_equals_the_whole() {
    let t = template();
    let mut chunks = HashSet::new();
    for v in &VENTS {
        for (x, _, z) in v.cells() {
            for (dx, dz) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                chunks.insert(((x + dx).div_euclid(16), (z + dz).div_euclid(16)));
            }
        }
    }
    assert!(chunks.len() >= 20, "{} chunks", chunks.len());
    for (cx, cz) in chunks {
        let mut got = HashMap::new();
        for f in crate::chunkgen::chunk_fills(t, cx, cz) {
            for x in f.x0..=f.x1 {
                for z in f.z0..=f.z1 {
                    for y in f.y0..=f.y1 {
                        let old = got.insert((i32::from(x), y, i32::from(z)), f.block);
                        assert!(old.is_none(), "two fills at {x} {y} {z}");
                    }
                }
            }
        }
        for x in 0..16 {
            for z in 0..16 {
                for y in FLOOR_Y - 48..=FLOOR_Y + 80 {
                    let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                    assert_eq!(
                        got.remove(&(x, y, z)).unwrap_or(AIR),
                        t.block_at(wx, y, wz),
                        "{wx} {y} {wz}"
                    );
                }
            }
        }
    }
}

/// A plan of a level's layer, for placing things: `PLAN=<level>,<x1>,<z1>,<x2>,<z2>,<y>` (local).
#[test]
#[ignore = "a tool, not a check"]
fn plan() {
    let spec = std::env::var("PLAN").expect("PLAN=<level>,<x1>,<z1>,<x2>,<z2>,<y>");
    let v: Vec<i32> = spec.split(',').map(|s| s.parse().unwrap()).collect();
    let level = match v[0] {
        0 => Level::L0,
        37 => Level::L37,
        _ => Level::L4,
    };
    let g = template().level(level);
    for z in v[2]..=v[4] {
        let mut row = format!("{z:4} ");
        for x in v[1]..=v[3] {
            let (b, below) = (g.get(x, v[5], z), g.get(x, v[5] - 1, z));
            row.push(match (b, below) {
                (AIR, AIR) => ' ',
                (AIR, w) if kind(w) == WATER => '~',
                (c, _) if is_cover(c) => 'v',
                (AIR, _) => '.',
                (VENT_DUCT, _) => 'm',
                (w, _) if kind(w) == WATER => '~',
                (b, _) if RETEXTURES.iter().any(|r| r.block == b) => '#',
                _ => 'o',
            });
        }
        println!("{row}");
    }
}

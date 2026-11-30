//! Level 37, the pools: the tests its design asks of the build (`design/level-37.md`, "Tests the
//! build must pass"), on the built grid. The level is now its first version again,
//! mended, with the two huge halls and the five places that lead nowhere of the later rework.

use std::collections::{HashMap, HashSet, VecDeque};

use super::level37::{
    BOTTOM_GRID, DRAINED_GRID, FLOOR_PANELS, HAND_LANTERNS, LANE_STEP, LANES_X, LANES_Z, LIT_POOLS,
    MARBLE, NORTH_SIPHON_LIGHTS, OLD_ROOMS, RIBS, SHALLOWS_WINDOW_Y, SHALLOWS_WINDOW_Z,
    SIDE_LANTERNS, WINDOW_ROW_STEP, WINDOW_ROWS, WINDOW_X, WINDOW_Y, corridor_line, panels,
    room_grid,
};
use super::*;
use crate::geom::{
    self, BUILD_MIN_Y, CEILING_Y, FLOOR_Y, L37_BALCONY, L37_BALCONY_Y, L37_BASIN, L37_BRIDGE,
    L37_CHECKPOINTS, L37_CORRIDORS_H, L37_CORRIDORS_V, L37_DRAINED, L37_EAST_CORRIDORS_H,
    L37_EAST_CORRIDORS_V, L37_EAST_ROOMS, L37_FALL_IN, L37_GIANT_PILLARS, L37_GREAT_CEILING_Y,
    L37_HIGH_CEILING_Y, L37_JETTY, L37_LONG_BALCONY, L37_LONG_BALCONY_Y, L37_LONG_CEILING_Y,
    L37_LONG_LADDERS, L37_MOORINGS, L37_PASSAGES_H, L37_PASSAGES_V, L37_PIER, L37_PORTHOLE_Y,
    L37_PORTHOLES_Z, L37_ROOMS, L37_ROUND_POOL, L37_ROUND_ROOM, L37_SHAFT_BASES, L37_SHAFT_TOP_Y,
    L37_SHAFTS, L37_SIDE_ROOMS, L37_SPAWN, L37_STAIR_PILLAR, L37_STAIR_R2, L37_SUBMERGED,
    L37_TEETH_Z, L37_TOP_Y, L37_TUNNEL, L37_VENT_PLACE, L37_WET_LADDERS, Water, l37, l37_buttress,
    l37_ceiling_y, l37_column, l37_giant_pillar,
};
use crate::palette::*;

type Cell = (i32, i32, i32);

const N4: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const N6: [Cell; 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 0, 1),
    (0, 0, -1),
    (0, 1, 0),
    (0, -1, 0),
];

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

fn grid() -> &'static Grid {
    template().level(Level::L37)
}

fn at(x: i32, y: i32, z: i32) -> u8 {
    grid().get(x, y, z)
}

/// A block of the grid, `None` outside it.
fn get(x: i32, y: i32, z: i32) -> Option<u8> {
    let g = grid();
    (x >= 0 && z >= 0 && x < g.width && z < g.length && y >= g.min_y && y < g.min_y + g.height)
        .then(|| g.get(x, y, z))
}

/// Every cell of the grid: (local x, y, local z, block).
fn cells() -> impl Iterator<Item = (i32, i32, i32, u8)> {
    let g = grid();
    (0..g.width).flat_map(move |x| {
        (0..g.length).flat_map(move |z| {
            (g.min_y..g.min_y + g.height).map(move |y| (x, y, z, g.get(x, y, z)))
        })
    })
}

fn columns() -> impl Iterator<Item = (i32, i32)> {
    let g = grid();
    (0..g.width).flat_map(move |x| (0..g.length).map(move |z| (x, z)))
}

fn boxed(b: [i32; 4]) -> impl Iterator<Item = (i32, i32)> {
    (b[0]..=b[2]).flat_map(move |x| (b[1]..=b[3]).map(move |z| (x, z)))
}

fn within(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// A block that takes a player's room. A lever on a wall takes none, and a vent's cover (an iron
/// trapdoor lying on the floor) is walked over.
fn solid(b: u8) -> bool {
    b != AIR && b != WATER && kind(b) != LEVER_N && kind(b) != IRON_TRAPDOOR
}

/// Whether a column lies under the spiral stair: the ring of treads round its pillar.
fn stair_ring(x: i32, z: i32) -> bool {
    let (dx, dz) = (x - L37_STAIR_PILLAR.0, z - L37_STAIR_PILLAR.1);
    !l37_giant_pillar(x, z) && dx * dx + dz * dz <= L37_STAIR_R2
}

fn lights() -> Vec<Cell> {
    cells()
        .filter(|c| c.3 == SEA_LANTERN)
        .map(|(x, y, z, _)| (x, y, z))
        .collect()
}

/// The rooms and corridors by name, with the columns a player can be in.
fn halls() -> Vec<(&'static str, [i32; 4])> {
    let room = |r: [i32; 4]| [r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1];
    let h = |c: [i32; 4]| [c[0], c[1] + 1, c[2], c[3] - 1];
    let v = |c: [i32; 4]| [c[0] + 1, c[1], c[2] - 1, c[3]];
    vec![
        ("R1 the first room", room(L37_ROOMS[0])),
        ("C1", h(L37_CORRIDORS_H[0])),
        ("R2 the second room", room(L37_ROOMS[1])),
        ("C2", h(L37_CORRIDORS_H[1])),
        ("R3 the Great Basin", room(L37_ROOMS[2])),
        ("C3", v(L37_CORRIDORS_V[0])),
        ("R4 the Twin Pools", room(L37_ROOMS[3])),
        ("C4", h(L37_CORRIDORS_H[2])),
        ("R5 the Long Hall", room(L37_ROOMS[4])),
        ("C5", v(L37_CORRIDORS_V[1])),
        ("R6 the marble room", room(L37_ROOMS[5])),
        ("C6", h(L37_EAST_CORRIDORS_H[0])),
        ("R7 the Lane Hall", room(L37_EAST_ROOMS[0])),
        ("S1", v(L37_EAST_CORRIDORS_V[0])),
        ("S2", h(L37_EAST_CORRIDORS_H[1])),
        ("S3", v(L37_EAST_CORRIDORS_V[1])),
        ("S4", h(L37_EAST_CORRIDORS_H[2])),
        ("S5", v(L37_EAST_CORRIDORS_V[2])),
        ("R8 the south siphon", room(L37_EAST_ROOMS[1])),
        ("the dry way", v(L37_EAST_CORRIDORS_V[3])),
        ("R9 the north siphon", room(L37_EAST_ROOMS[2])),
        ("C8", v(L37_EAST_CORRIDORS_V[4])),
        ("R10 the Last Bath", room(L37_EAST_ROOMS[3])),
    ]
}

// ------------------------------------------------------------------ closed, and its holes

/// Closed to the void on every side but up the three holes: the air and the water a party is in
/// touch the outside of the grid nowhere else. Water has a block under it and beside it on every
/// side, no light is buried, no block floats, and nothing stands over a roof but the wall that
/// closes a higher neighbour's side.
#[test]
fn the_level_is_closed_but_for_its_three_holes() {
    let g = grid();
    assert_eq!((g.width, g.length), (248, 208));
    // The level has a top of its own: one over the Well's roof of glass.
    assert_eq!((g.min_y, g.min_y + g.height - 1), (BUILD_MIN_Y, L37_TOP_Y));
    assert_eq!(L37_TOP_Y, geom::L37_SIDE_CEILINGS[3] + 1);
    let maps = l37();
    for (x, y, z, b) in cells() {
        if b == WATER {
            for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)] {
                let n = get(x + dx, y + dy, z + dz);
                assert!(n.is_some_and(|n| n != AIR), "water leaks at {x} {y} {z}");
            }
        }
        if b == SEA_LANTERN {
            let open = N6
                .iter()
                .any(|(dx, dy, dz)| get(x + dx, y + dy, z + dz).is_none_or(|n| !solid(n)));
            assert!(open, "a light buried at {x} {y} {z}");
        }
        if solid(b) && y > FLOOR_Y {
            let alone = N6
                .iter()
                .all(|(dx, dy, dz)| get(x + dx, y + dy, z + dz).is_none_or(|n| n == AIR));
            assert!(!alone, "a floating block at {x} {y} {z}");
        }
        // Over a column's own ceiling stands nothing but the wall that closes a higher
        // neighbour's side (over a doorway, under a tooth of the Long Hall's roof).
        if maps.reachable(x, z) && y > l37_ceiling_y(x, z) && b != AIR {
            let beside = N4.iter().any(|(dx, dz)| y <= l37_ceiling_y(x + dx, z + dz));
            // The black behind a window of the Great Basin that lies over a doorway's roof.
            let window = b == BLACK_WOOL && N4.iter().any(|(dx, dz)| at(x + dx, y, z + dz) == AIR);
            // The dam stands over its dive up to the siphons' ceiling.
            let dam = within(L37_SUBMERGED, x, z) && y < L37_HIGH_CEILING_Y;
            assert!(beside || window || dam, "over the roof at {x} {y} {z}");
        }
    }
    // The open sky: the air over each column's highest block.
    let sky_from = |x: i32, z: i32| {
        (g.min_y..g.min_y + g.height)
            .rev()
            .find(|&y| g.get(x, y, z) != AIR)
            .map_or(g.min_y, |y| y + 1)
    };
    let start = (L37_SPAWN.0, FLOOR_Y + 1, L37_SPAWN.1);
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut out = HashSet::new();
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dy, dz) in N6 {
            let p = (x + dx, y + dy, z + dz);
            match get(p.0, p.1, p.2) {
                None => panic!("the air at {x} {y} {z} opens onto the void"),
                Some(AIR) if p.1 >= sky_from(p.0, p.2) => {
                    out.insert((p.0, p.2));
                    // Under a hole a walker goes on over the water.
                    if p.1 <= FLOOR_Y + 2 && seen.insert(p) {
                        queue.push_back(p);
                    }
                }
                Some(AIR | WATER) if seen.insert(p) => queue.push_back(p),
                _ => {}
            }
        }
    }
    assert!(seen.len() > 150_000, "{}", seen.len());
    let holes: HashSet<(i32, i32)> = L37_SHAFTS.iter().flat_map(|s| boxed(*s)).collect();
    let mut wrong: Vec<_> = out.symmetric_difference(&holes).collect();
    wrong.sort_unstable();
    assert!(
        wrong.is_empty(),
        "the sky is seen up the three holes and nowhere else: {} columns differ, as {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

/// The three holes: each is the open air of a ceiling one block thick, the sky straight over it,
/// with a rim of lanterns round it in that ceiling. The first is over the round pool's middle (it
/// was not), the second over the Twin Pools' clean pool where it was, the third over the Long
/// Hall's clean pool.
#[test]
fn each_hole_is_open_to_the_sky_and_has_its_rim_of_lanterns() {
    let maps = l37();
    let twice_middle = |b: [i32; 4]| (b[0] + b[2], b[1] + b[3]);
    assert_eq!(
        twice_middle(L37_SHAFTS[0]),
        (2 * L37_ROUND_POOL.0, 2 * L37_ROUND_POOL.1)
    );
    assert_eq!(
        L37_SHAFTS[1],
        [113, 119, 125, 129],
        "the Twin Pools' hole is where it was in the first version"
    );
    assert_eq!(
        twice_middle(L37_SHAFTS[2]),
        twice_middle([171, 154, 201, 174])
    );
    assert_eq!(
        L37_SHAFT_BASES,
        [L37_HIGH_CEILING_Y, L37_HIGH_CEILING_Y, L37_LONG_CEILING_Y]
    );
    assert_eq!(L37_SHAFT_TOP_Y, L37_HIGH_CEILING_Y);
    for (s, ceil) in L37_SHAFTS.into_iter().zip(L37_SHAFT_BASES) {
        for (x, z) in boxed(s) {
            assert_eq!(l37_ceiling_y(x, z), ceil, "{x} {z}");
            assert_eq!(maps.water(x, z), Some(Water::Clean), "clean water under it");
            for y in FLOOR_Y + 1..=L37_TOP_Y {
                assert_eq!(at(x, y, z), AIR, "the hole at {x} {y} {z}");
            }
        }
        for (x, z) in boxed([s[0] - 1, s[1] - 1, s[2] + 1, s[3] + 1]) {
            if within(s, x, z) {
                continue;
            }
            assert_eq!(at(x, ceil, z), SEA_LANTERN, "the rim at {x} {z}");
            for y in ceil + 1..=L37_TOP_Y {
                assert_eq!(at(x, y, z), AIR, "nothing stands on the rim at {x} {y} {z}");
            }
        }
    }
    // A party falls in over the round pool's middle.
    let (x, z) = L37_FALL_IN;
    assert!(within(L37_SHAFTS[0], x, z));
    assert_eq!(maps.depth(x, z), 2);
    for y in FLOOR_Y - 1..=FLOOR_Y {
        assert_eq!(at(x, y, z), WATER, "{y}");
    }
}

// ------------------------------------------------------------------ the rules of the place

/// What bounds a run of dry floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bound {
    Wall,
    Water,
}

/// The ledges are gone: no dry strip between water and a wall is one or two blocks wide, along X
/// or along Z, so no channel that needs a boat can be walked round. (A column counts as floor
/// here: it stands on a deck or in a pool and is no edge. A dry strip between two walls is a
/// corridor.) And where the first version had its ledges one block wide, the water now meets the
/// wall.
#[test]
fn no_ledge_beside_water_is_narrower_than_three() {
    let maps = l37();
    let class = |x: i32, z: i32| {
        if l37_column(x, z) {
            None
        } else if !maps.reachable(x, z) {
            Some(Bound::Wall)
        } else if maps.depth(x, z) > 0 {
            Some(Bound::Water)
        } else {
            None
        }
    };
    let mut narrow = Vec::new();
    for along_x in [true, false] {
        let (lines, len) = if along_x { (208, 248) } else { (248, 208) };
        for line in 0..lines {
            let mut run = 0;
            let mut before = Bound::Wall;
            for i in 0..=len {
                let (x, z) = if along_x { (i, line) } else { (line, i) };
                match class(x, z) {
                    None => run += 1,
                    Some(after) => {
                        if run > 0 && run < 3 && before != after {
                            narrow.push((x, z, along_x, run));
                        }
                        run = 0;
                        before = after;
                    }
                }
            }
        }
    }
    assert!(
        narrow.is_empty(),
        "{} narrow ledges: {:?}",
        narrow.len(),
        &narrow[..narrow.len().min(12)]
    );
    // The second room: its pool from wall to wall, east and west.
    for z in 23..=53 {
        assert_eq!(
            (maps.depth(49, z), maps.depth(75, z)),
            (2, 2),
            "R2 at Z {z}"
        );
    }
    // The Twin Pools: from wall to wall, and a south deck three deep (it was one).
    for z in 114..=144 {
        assert_eq!(
            (maps.depth(97, z), maps.depth(153, z)),
            (2, 3),
            "R4 at Z {z}"
        );
    }
    for x in 97..=153 {
        let dry: Vec<i32> = (140..=147).filter(|&z| maps.depth(x, z) == 0).collect();
        let column = l37_column(x, 144);
        assert_eq!(
            dry.len(),
            if column { 4 } else { 3 },
            "R4's south deck at X {x}"
        );
    }
    // The channels C3 and C5: from wall to wall.
    for z in 82..=108 {
        assert_eq!(
            (maps.depth(119, z), maps.depth(129, z)),
            (3, 3),
            "C3 at Z {z}"
        );
    }
    for z in 178..=190 {
        assert_eq!(
            (maps.depth(189, z), maps.depth(201, z)),
            (2, 2),
            "C5 at Z {z}"
        );
    }
    // The Long Hall's causeway is four wide, wall to wall.
    for x in 171..=201 {
        let dry: Vec<i32> = (115..=174)
            .filter(|&z| maps.reachable(x, z) && maps.depth(x, z) == 0)
            .collect();
        assert_eq!(dry, [150, 151, 152, 153], "the Long Hall at X {x}");
    }
}

/// The depths: wading 1, clean 2, murky 3, deep 4 (the east part's). The bed is raw prismarine
/// under clean water and dark under murky water, as in the first version (a lantern where a pool is
/// lit from below); the water stands from the bed to the deck's level with air over it.
#[test]
fn the_water_has_its_depths_and_its_beds() {
    let maps = l37();
    for (x, z, depth, water, what) in [
        (27, 27, 2, Water::Clean, "the round pool"),
        (44, 27, 2, Water::Clean, "C1"),
        (58, 40, 2, Water::Clean, "the second room"),
        (90, 45, 3, Water::Murky, "C2"),
        (130, 45, 3, Water::Murky, "the Great Basin"),
        (181, 13, 3, Water::Murky, "the Great Basin's far corner"),
        (190, 45, 3, Water::Murky, "the arch's tunnel"),
        (80, 112, 1, Water::Clean, "the Shallows"),
        (156, 96, 2, Water::Clean, "the Round Room"),
        (124, 100, 3, Water::Murky, "C3"),
        (105, 128, 2, Water::Clean, "the Twin Pools' clean pool"),
        (136, 128, 3, Water::Murky, "the Twin Pools' murky pool"),
        (162, 130, 3, Water::Murky, "C4"),
        (186, 132, 3, Water::Murky, "the Long Hall's murky water"),
        (186, 164, 2, Water::Clean, "the Long Hall's clean pool"),
        (195, 183, 2, Water::Clean, "C5"),
        (220, 160, 2, Water::Clean, "the Lane Hall"),
        (228, 90, 4, Water::Clean, "the south siphon"),
        (228, 79, 4, Water::Clean, "the dive"),
        (228, 70, 4, Water::Clean, "the north siphon"),
        (228, 48, 2, Water::Clean, "C8"),
        (228, 22, 2, Water::Murky, "the basin"),
    ] {
        assert_eq!(maps.depth(x, z), depth, "{what}");
        assert_eq!(maps.water(x, z), Some(water), "{what}");
    }
    let mut count = HashMap::new();
    for (x, z) in columns() {
        let depth = maps.depth(x, z);
        if depth == 0 {
            assert_ne!(at(x, FLOOR_Y, z), WATER, "{x} {z}");
            continue;
        }
        let bed = maps.bed_y(x, z);
        assert_eq!(bed, FLOOR_Y - depth, "{x} {z}");
        let block = at(x, bed, z);
        if depth == 3 {
            assert_eq!(block, DARK_PRISMARINE, "{x} {z}");
        } else {
            assert!(
                matches!(block, PRISMARINE | SEA_LANTERN),
                "{x} {z}: {:?}",
                describe(block)
            );
        }
        let dam = within(L37_SUBMERGED, x, z);
        let top = if dam { FLOOR_Y - 2 } else { FLOOR_Y };
        // A ladder of the Long Hall stands in its pool's water.
        let ladder = L37_WET_LADDERS.contains(&(x, z));
        for y in bed + 1..=top {
            let want = if ladder && y >= FLOOR_Y - 1 {
                LADDER_WET
            } else {
                WATER
            };
            assert_eq!(at(x, y, z), want, "{x} {y} {z}");
        }
        if !dam {
            // Over the water is air, but where the spiral stair's first treads lie on it.
            let over = at(x, FLOOR_Y + 1, z);
            let tread = stair_ring(x, z) && matches!(over, QUARTZ_SLAB_BOTTOM | QUARTZ_SLAB_TOP);
            assert!(over == AIR || tread, "{x} {z}");
        }
        *count.entry((depth == 3, depth)).or_insert(0) += 1;
    }
    let mut count: Vec<_> = count
        .into_iter()
        .map(|((murky, depth), n)| (murky, depth, n))
        .collect();
    count.sort_unstable();
    println!("water columns (murky, depth, columns): {count:?}");
}

/// The first version's rooms stand as they stood: the first room square under its high ceiling, the
/// second room low with its decks north and south and valve 1 on its south wall, the Twin Pools
/// high with the clean pool west of the murky one, the marble room low with its floor of quartz
/// bricks. Their columns stand where they stood and go down to the bed; the ribs cross the three
/// murky channels under the ceiling.
#[test]
fn the_rooms_of_2026_11_09_stand_as_they_stood() {
    let maps = l37();
    assert_eq!(L37_ROOMS[0], [10, 10, 44, 44]);
    assert_eq!(L37_ROOMS[1], [48, 14, 76, 58]);
    assert_eq!(L37_ROOMS[3], [96, 108, 154, 148]);
    assert_eq!(L37_ROOMS[5], [180, 190, 202, 202]);
    for (i, ceil) in [
        (0, L37_HIGH_CEILING_Y),
        (1, CEILING_Y),
        (3, L37_HIGH_CEILING_Y),
        (5, CEILING_Y),
    ] {
        let r = L37_ROOMS[i];
        for (x, z) in boxed([r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1]) {
            assert_eq!(l37_ceiling_y(x, z), ceil, "R{} at {x} {z}", i + 1);
            if !l37_column(x, z) {
                assert!(maps.reachable(x, z), "R{} at {x} {z}", i + 1);
            }
        }
        // Its four walls are tile from the deck to the ceiling, but where a way leads through.
        for (x, z) in boxed(r).filter(|&(x, z)| x == r[0] || x == r[2] || z == r[1] || z == r[3]) {
            if !maps.reachable(x, z) {
                for y in FLOOR_Y + 1..ceil {
                    assert_eq!(
                        at(x, y, z),
                        SMOOTH_QUARTZ,
                        "R{}'s wall at {x} {y} {z}",
                        i + 1
                    );
                }
            }
        }
    }
    // The second room's decks.
    for x in 49..=75 {
        for z in (15..=22).chain(54..=57) {
            if !l37_column(x, z) {
                assert_eq!(at(x, FLOOR_Y, z), QUARTZ_BLOCK, "R2's deck at {x} {z}");
            }
        }
    }
    let (lx, lz, sx, sz) = geom::valve_anchor("valve_1").unwrap();
    assert_eq!((lx, lz, sx, sz), (62, 57, 62, 58));
    // The Twin Pools: clean west of X 129, murky from there, one surface as it was.
    for z in 114..=144 {
        for x in 97..=153 {
            if l37_column(x, z) {
                continue;
            }
            let want = if x < 129 { Water::Clean } else { Water::Murky };
            assert_eq!(maps.water(x, z), Some(want), "R4 at {x} {z}");
        }
    }
    // The marble room: quartz bricks, and a lantern in its ceiling wherever (x + z) & 3 == 0.
    for (x, z) in boxed(MARBLE) {
        assert_eq!(
            at(x, FLOOR_Y, z),
            QUARTZ_BRICKS,
            "the marble floor at {x} {z}"
        );
        let want = if (x + z) & 3 == 0 || at(x, CEILING_Y, z) == SEA_LANTERN {
            SEA_LANTERN
        } else {
            SMOOTH_QUARTZ
        };
        assert_eq!(at(x, CEILING_Y, z), want, "the marble ceiling at {x} {z}");
        for y in FLOOR_Y + 1..CEILING_Y {
            assert_eq!(at(x, y, z), AIR, "{x} {y} {z}");
        }
    }
    // The columns: 8 in R1, 2 in R2, 10 in R4, tile from the bed to the ceiling.
    let all: Vec<(i32, i32)> = columns().filter(|&(x, z)| l37_column(x, z)).collect();
    assert_eq!(all.len(), 8 + 2 + 10);
    for (x, z) in all {
        assert!(!maps.reachable(x, z));
        let wet = N4.iter().any(|(dx, dz)| maps.depth(x + dx, z + dz) > 0);
        let from = if wet { FLOOR_Y - 2 } else { FLOOR_Y + 1 };
        for y in from..l37_ceiling_y(x + 1, z) {
            assert_eq!(at(x, y, z), SMOOTH_QUARTZ, "the column at {x} {y} {z}");
        }
    }
    // The ribs: a beam of tile under the low ceiling from wall to wall.
    let mut beams = 0;
    for (along_x, from, to, w1, w2, step) in RIBS {
        for at_ in (from..=to).step_by(step) {
            beams += 1;
            for across in w1..=w2 {
                let (x, z) = if along_x {
                    (at_, across)
                } else {
                    (across, at_)
                };
                assert_eq!(at(x, CEILING_Y - 1, z), SMOOTH_QUARTZ, "the rib at {x} {z}");
                if across > w1 && across < w2 {
                    assert_eq!(at(x, CEILING_Y - 2, z), AIR, "under the rib at {x} {z}");
                }
            }
        }
    }
    assert_eq!(beams, 4 + 3 + 3);
}

/// Every valve is a lever on a wall of tile, pulled from dry floor in front of it; every
/// checkpoint is dry floor with room to stand; the party's start is the first of them.
#[test]
fn the_valves_and_the_checkpoints_stand_on_dry_floor() {
    let maps = l37();
    let stand = |x: i32, z: i32, what: &str| {
        assert!(maps.reachable(x, z), "{what}");
        assert_eq!(maps.depth(x, z), 0, "{what}");
        assert!(solid(at(x, FLOOR_Y, z)), "{what}: floor");
        assert_eq!(at(x, FLOOR_Y + 1, z), AIR, "{what}: feet");
        assert_eq!(at(x, FLOOR_Y + 2, z), AIR, "{what}: head");
    };
    for (n, id) in Level::L37.nodes().iter().enumerate() {
        let (lx, lz, sx, sz) = geom::valve_anchor(id).unwrap();
        let face = geom::valve_facing(id);
        assert_eq!(
            at(lx, FLOOR_Y + 2, lz),
            LEVER_N + facing_offset(face),
            "{id}"
        );
        assert_eq!(at(sx, FLOOR_Y + 2, sz), SMOOTH_QUARTZ, "{id}: support");
        assert_eq!((lx - face.dx(), lz - face.dz()), (sx, sz), "{id}");
        let front = (lx + face.dx(), lz + face.dz());
        stand(front.0, front.1, id);
        assert_eq!(L37_CHECKPOINTS[n + 1], front, "{id}: its checkpoint");
    }
    for (x, z) in L37_CHECKPOINTS {
        stand(x, z, "a checkpoint");
    }
    let spawn = geom::level_spawn(Level::L37);
    #[allow(clippy::cast_possible_truncation)]
    let cell = (
        spawn.x.floor() as i32 - Level::L37.min_x(),
        spawn.z.floor() as i32,
    );
    assert_eq!(cell, L37_CHECKPOINTS[0]);
}

// ------------------------------------------------------------------ light

/// The lanterns are where they were. Every lantern is one of: a lantern set by hand in the ceiling
/// of R1, R2 or R4; a lantern by rule in an old room's ceiling (every 12 blocks) or on a
/// corridor's middle line (every 8); a hole's rim; the marble room's and the Last Bath's ceiling
/// (wherever `(x + z) & 3 == 0`); the Last Bath's basin, lit from its bottom; the Lane Hall's three
/// lines; the dive's bottom; the north siphon's two. The rework's places have theirs: the ceiling
/// lanterns of the Showers and the Drained Pool, the bottoms of the Long Hall's clean pool, the
/// Shallows and the Round Room's pool, the Drained Pool's dry bed. Murky water has none. The two
/// huge halls have no lantern in ceiling or wall: their light is the sky's, through the panels,
/// the roof of glass and the hole.
#[test]
fn every_lantern_is_where_it_was() {
    let maps = l37();
    let all = lights();
    let mut ruled: HashSet<(i32, i32)> = HashSet::new();
    for i in OLD_ROOMS {
        ruled.extend(room_grid(L37_ROOMS[i]));
    }
    ruled.extend(room_grid(L37_EAST_ROOMS[1]));
    for c in L37_CORRIDORS_H.iter().chain(&L37_EAST_CORRIDORS_H) {
        let z = (c[1] + c[3]) / 2;
        ruled.extend(corridor_line(c[0], c[2]).map(|x| (x, z)));
    }
    for c in L37_CORRIDORS_V.iter().chain(&L37_EAST_CORRIDORS_V) {
        let x = (c[0] + c[2]) / 2;
        ruled.extend(corridor_line(c[1], c[3]).map(|z| (x, z)));
    }
    let last_bath = L37_EAST_ROOMS[3];
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for &(x, y, z) in &all {
        let on_grid = |b: [i32; 4], step: i32| {
            let (mx, mz) = ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2);
            within(b, x, z) && (x - mx) % step == 0 && (z - mz) % step == 0
        };
        let rim = L37_SHAFTS.iter().zip(L37_SHAFT_BASES).any(|(s, ceil)| {
            y == ceil && within([s[0] - 1, s[1] - 1, s[2] + 1, s[3] + 1], x, z) && !within(*s, x, z)
        });
        let marble = y == CEILING_Y
            && (x + z) & 3 == 0
            && (within(MARBLE, x, z)
                || within(
                    [
                        last_bath[0] + 1,
                        last_bath[1] + 1,
                        last_bath[2] - 1,
                        last_bath[3] - 1,
                    ],
                    x,
                    z,
                ));
        let what = if rim {
            "a hole's rim"
        } else if marble {
            "the marble ceilings"
        } else if within(L37_DRAINED, x, z) && y < FLOOR_Y {
            assert_eq!(y, maps.bed_y(x, z), "{x} {z}");
            assert!(
                on_grid(L37_DRAINED, DRAINED_GRID),
                "a lantern off the Drained Pool's grid at {x} {z}"
            );
            "the Drained Pool's bed"
        } else if maps.reachable(x, z) && y == l37_ceiling_y(x, z) {
            if HAND_LANTERNS.contains(&(x, z)) {
                "set by hand"
            } else if NORTH_SIPHON_LIGHTS.contains(&(x, z)) {
                "the north siphon's two"
            } else if SIDE_LANTERNS.contains(&(x, z)) {
                "the Showers' and the Drained Pool's"
            } else {
                assert!(
                    ruled.contains(&(x, z)),
                    "a ceiling lantern off its rule at {x} {z}"
                );
                "by rule"
            }
        } else if maps.water(x, z).is_some() {
            assert_ne!(maps.depth(x, z), 3, "light under murky water at {x} {z}");
            let basin = within(L37_BASIN, x, z);
            let lane = LANES_X.contains(&x)
                && z >= LANES_Z.0
                && z <= LANES_Z.1
                && (z - LANES_Z.0) % i32::try_from(LANE_STEP).unwrap() == 0;
            let dive = within(L37_SUBMERGED, x, z) && (z - L37_SUBMERGED[1]) % 2 == 0;
            let pool = LIT_POOLS.iter().any(|p| on_grid(*p, BOTTOM_GRID));
            assert!(
                basin || lane || dive || pool,
                "a bottom lantern off its place at {x} {z}"
            );
            assert_eq!(y, maps.bed_y(x, z), "{x} {z}");
            if basin {
                "the basin"
            } else if lane {
                "the Lane Hall's lines"
            } else if dive {
                "the dive"
            } else {
                "a lit pool's bottom"
            }
        } else {
            panic!("a stray lantern at {x} {y} {z}");
        };
        *kinds.entry(what).or_insert(0) += 1;
    }
    // The other way round: the first version's places have their lanterns.
    for (x, z) in HAND_LANTERNS {
        let hole = L37_SHAFTS.iter().any(|s| within(*s, x, z));
        let want = if hole { AIR } else { SEA_LANTERN };
        assert_eq!(
            at(x, l37_ceiling_y(x, z), z),
            want,
            "set by hand at {x} {z}"
        );
    }
    assert_eq!(at(16, L37_HIGH_CEILING_Y, 16), SEA_LANTERN, "R1's grid");
    assert_eq!(at(54, CEILING_Y, 20), SEA_LANTERN, "R2's grid");
    assert_eq!(at(87, CEILING_Y, 45), SEA_LANTERN, "C2's line");
    assert_eq!(at(124, CEILING_Y, 93), SEA_LANTERN, "C3's line");
    assert_eq!(at(195, CEILING_Y, 181), SEA_LANTERN, "C5's line");
    for (x, z) in boxed(L37_BASIN) {
        assert_eq!(at(x, FLOOR_Y - 2, z), SEA_LANTERN, "the basin at {x} {z}");
    }
    assert_eq!(at(228, FLOOR_Y - 2, 167), SEA_LANTERN, "a lane");
    assert_eq!(
        at(228, FLOOR_Y - 2, 168),
        PRISMARINE,
        "between a lane's lanterns"
    );
    assert_eq!(at(228, FLOOR_Y, 175), QUARTZ_BLOCK, "the island");
    for p in LIT_POOLS {
        let (mx, mz) = ((p[0] + p[2]) / 2, (p[1] + p[3]) / 2);
        assert_eq!(
            at(mx, maps.bed_y(mx, mz), mz),
            SEA_LANTERN,
            "the middle of {p:?}"
        );
    }
    // The two huge halls: no lantern over the water line but the Long Hall's hole's rim.
    for hall in [L37_ROOMS[2], L37_ROOMS[4]] {
        let stray = all
            .iter()
            .find(|&&(x, y, z)| within(hall, x, z) && y > FLOOR_Y && y != L37_LONG_CEILING_Y);
        assert_eq!(stray, None, "a lantern in a huge hall");
    }
    // Every panel is 3 x 3 of white glass in its ceiling with the sky over it.
    for (mx, mz) in panels() {
        assert!(
            within(L37_ROOMS[2], mx, mz) || within(L37_ROOMS[4], mx, mz),
            "a panel outside the huge halls at {mx} {mz}"
        );
        for (x, z) in boxed([mx - 1, mz - 1, mx + 1, mz + 1]) {
            let ceil = l37_ceiling_y(x, z);
            assert_eq!(at(x, ceil, z), WHITE_GLASS, "the panel at {x} {z}");
            assert!(
                (ceil + 1..=L37_TOP_Y).all(|y| at(x, y, z) == AIR),
                "{x} {z}"
            );
        }
    }
    // The white glass is the panels', the Round Room's round window and the two panels in the
    // Great Basin's bridge and balcony, under a ceiling panel each.
    for (mx, mz) in FLOOR_PANELS {
        assert!(panels().contains(&(mx, mz)), "{mx} {mz}");
        for (x, z) in boxed([mx - 1, mz - 1, mx + 1, mz + 1]) {
            assert_eq!(
                at(x, L37_BALCONY_Y, z),
                WHITE_GLASS,
                "the floor panel at {x} {z}"
            );
        }
    }
    // And the nine of the round chamber's skylight (`vents`).
    let white = cells().filter(|c| c.3 == WHITE_GLASS).count();
    assert_eq!(
        white,
        (panels().len() + FLOOR_PANELS.len()) * 9 + 25 + 9,
        "white glass"
    );
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_unstable();
    println!("lanterns {}: {kinds:?}", all.len());
}

/// The light of every air and water block, as the game spreads it: 15 at a lantern and under the
/// open sky, one less each block.
fn light() -> HashMap<Cell, u8> {
    let g = grid();
    let mut level: HashMap<Cell, u8> = HashMap::new();
    let mut queue = VecDeque::new();
    // The sky's light falls through air and through glass.
    for (x, z) in columns() {
        for y in (g.min_y..g.min_y + g.height).rev() {
            match g.get(x, y, z) {
                AIR => {
                    level.insert((x, y, z), 15);
                    queue.push_back((x, y, z));
                }
                GLASS | WHITE_GLASS => {}
                _ => break,
            }
        }
    }
    for c in lights() {
        level.insert(c, 15);
        queue.push_back(c);
    }
    while let Some((x, y, z)) = queue.pop_front() {
        let here = level[&(x, y, z)];
        if here <= 1 {
            continue;
        }
        for (dx, dy, dz) in N6 {
            let p = (x + dx, y + dy, z + dz);
            if !matches!(get(p.0, p.1, p.2), Some(AIR | WATER)) {
                continue;
            }
            if level.get(&p).copied().unwrap_or(0) < here - 1 {
                level.insert(p, here - 1);
                queue.push_back(p);
            }
        }
    }
    level
}

/// No hall is left without light: every room and corridor has light of 8 or more somewhere at a
/// walker's feet, but the two corridors too short for a lantern of their own (the first version's
/// lanterns leave dark corners between them, as they did: that is the level's look). The two huge
/// halls have light in every column: a lantern 25 blocks up would light nothing, so theirs is the
/// sky's.
#[test]
fn every_hall_has_light() {
    let maps = l37();
    let light = light();
    let mut failed = Vec::new();
    for (name, b) in halls() {
        let own: Vec<(i32, i32)> = boxed(b)
            .filter(|&(x, z)| maps.reachable(x, z) && at(x, FLOOR_Y + 1, z) == AIR)
            .collect();
        let at_feet = |&(x, z): &(i32, i32)| light.get(&(x, FLOOR_Y + 1, z)).copied().unwrap_or(0);
        let levels: Vec<u8> = own.iter().map(at_feet).collect();
        let dark = levels.iter().filter(|&&l| l == 0).count();
        let (least, most) = (
            levels.iter().copied().min().unwrap_or(0),
            levels.iter().copied().max().unwrap_or(0),
        );
        let share = (dark * 100).div_ceil(levels.len());
        println!(
            "{name}: {} columns, light {least} to {most}, without light {dark} ({share} in a hundred)",
            levels.len()
        );
        let huge = ["R3 the Great Basin", "R5 the Long Hall"];
        // Too short for a lantern of their own by the first version's rule: lit from their ends.
        let short = ["C1", "the dry way"];
        if (most < 8 && !short.contains(&name)) || (huge.contains(&name) && least < HUGE_LIGHT) {
            failed.push((name, least, most, dark, share));
        }
    }
    assert!(
        failed.is_empty(),
        "dark halls (name, least, brightest, columns without light, in a hundred): {failed:?}"
    );
    // The arch's tunnel is dark at its end, and so is what lies behind every window.
    let [_, tz1, tx2, tz2] = L37_TUNNEL;
    for z in tz1 + 1..tz2 {
        let end = light.get(&(tx2, FLOOR_Y + 1, z)).copied().unwrap_or(0);
        assert!(end <= 2, "the tunnel's end at {z} has light {end}");
    }
}

/// The least light at a walker's feet in the Great Basin and the Long Hall.
const HUGE_LIGHT: u8 = 4;

// ------------------------------------------------------------------ the two waters

/// A 4 × 4 biome cell has one colour. At the Twin Pools and the first channel,
/// clean water keeps its colour even where the cell also covers deeper water.
#[test]
fn the_two_waters_have_their_biomes() {
    let maps = l37();
    let (mut clean, mut murky, mut mixed) = (0, 0, 0);
    for (x, z) in columns() {
        let biome = geom::water_biome_at(x + Level::L37.min_x(), z + Level::L37.min_z());
        assert_eq!(
            biome,
            geom::water_biome_at((x & !3) + Level::L37.min_x(), z & !3)
        );
        match maps.water(x, z) {
            Some(Water::Murky) => {
                murky += 1;
                let cell_has_clean = boxed([x & !3, z & !3, x | 3, z | 3])
                    .any(|(nx, nz)| maps.water(nx, nz) == Some(Water::Clean));
                let want = if cell_has_clean {
                    Water::Clean
                } else {
                    Water::Murky
                };
                mixed += usize::from(cell_has_clean);
                assert_eq!(biome, Some(want), "murky water at {x} {z}");
            }
            Some(Water::Clean) => {
                clean += 1;
                assert_eq!(biome, Some(Water::Clean), "clean water at {x} {z}");
            }
            None => {}
        }
    }
    assert_eq!(geom::water_biome_at(255, 0), None);
    assert_eq!(geom::water_biome_at(256 + 248, 0), None);
    assert_eq!(geom::water_biome_at(256, 208), None);
    assert!(mixed > 0);
    println!("water columns: clean {clean}, murky {murky} ({mixed} in a mixed cell)");
}

// ------------------------------------------------------------------ the walk

/// What a party reaches with `valves` turned, by the level's own rules on the built blocks: on
/// foot on dry floor and in clean water, by boat on any water (`boat`), under the dam by diving,
/// through no gate or grate that `geom::blocked_gate_local` keeps shut.
fn reach(valves: i32, boat: bool) -> HashSet<(i32, i32)> {
    let open = |x: i32, z: i32| {
        // A lever on the wall takes no room.
        let free = |y: i32| !solid(at(x, y, z)) && at(x, y, z) != WATER;
        let walk = solid(at(x, FLOOR_Y, z)) && free(FLOOR_Y + 1) && free(FLOOR_Y + 2);
        let float = at(x, FLOOR_Y, z) == WATER && at(x, FLOOR_Y + 1, z) == AIR;
        let dive = at(x, FLOOR_Y - 2, z) == WATER && at(x, FLOOR_Y - 3, z) == WATER;
        let murky = geom::is_l37_dangerous_water(x + Level::L37.min_x(), FLOOR_Y, z);
        (walk || float || dive) && (boat || !murky)
    };
    let mut seen = HashSet::from([L37_SPAWN]);
    let mut queue = VecDeque::from([L37_SPAWN]);
    while let Some((x, z)) = queue.pop_front() {
        for (dx, dz) in N4 {
            let (nx, nz) = (x + dx, z + dz);
            let c = |v: i32| f64::from(v) + 0.5;
            if open(nx, nz)
                && geom::blocked_gate_local(c(x), c(z), c(nx), c(nz), valves) == 0
                && seen.insert((nx, nz))
            {
                queue.push_back((nx, nz));
            }
        }
    }
    seen
}

/// A walk of the level by its own rules reaches every valve in order, the island, the dive's far
/// side and the basin; with no valve turned it reaches valve 1 and nothing behind gate 1; without
/// a boat nothing beyond the first murky water. With all five valves no place of the level is
/// left out.
#[test]
fn a_walk_reaches_every_valve_in_order_and_the_basin() {
    let maps = l37();
    let front = |n: usize| L37_CHECKPOINTS[n + 1];
    for valves in 0..=5usize {
        let seen = reach(i32::try_from(valves).unwrap(), true);
        for n in 0..5 {
            assert_eq!(
                seen.contains(&front(n)),
                n <= valves,
                "valve {} with {valves} turned",
                n + 1
            );
        }
        assert_eq!(
            seen.contains(&(227, 172)),
            valves >= 3,
            "the island with {valves}"
        );
        assert_eq!(
            seen.contains(&(228, 70)),
            valves >= 4,
            "the dive's far side with {valves}"
        );
        assert_eq!(
            seen.contains(&(228, 22)),
            valves >= 5,
            "the basin with {valves}"
        );
        for &(x, z) in &seen {
            assert!(
                usize::try_from(maps.required_valves(x, z)).unwrap() <= valves,
                "{x} {z} with {valves}"
            );
        }
        if valves == 0 {
            assert!(seen.iter().all(|&(x, _)| x < 78), "behind gate 1");
            assert!(seen.contains(&(77, 45)), "the water before gate 1");
        }
        if valves == 5 {
            // All of it, but the columns of the map where something stands or the floor is not
            // the deck's: the island's pillar, the spiral stair's lowest treads on the water, the
            // Drained Pool's bed (three under the deck), the posts of the two ladders' rails and
            // the two ladders to the Long Hall's balcony. `nobody_is_stuck_anywhere` walks those.
            // (A rib's beam is under the ceiling: one passes below it.)
            let own = |x: i32, z: i32| {
                (x, z) == (229, 175)
                    || stair_ring(x, z)
                    || within(L37_DRAINED, x, z)
                    || L37_WET_LADDERS
                        .iter()
                        .any(|&(lx, lz)| z == lz - 1 && (x - lx).abs() == 1)
                    || L37_LONG_LADDERS.contains(&(x, z))
            };
            for (x, z) in columns().filter(|&(x, z)| maps.reachable(x, z)) {
                assert!(
                    seen.contains(&(x, z)) || own(x, z),
                    "{x} {z} is not reached"
                );
            }
        }
    }
    let on_foot = reach(5, false);
    assert!(on_foot.contains(&front(0)), "valve 1 on foot");
    assert!(!on_foot.contains(&front(1)), "valve 2 needs the boat");
    assert!(on_foot.iter().all(|&(x, _)| x < 76), "murky water on foot");
}

/// The mooring places are water of the round pool, two deep, with air above, on the slot and
/// the four blocks beside it; the boats' water is never murky. That holds for the game's dock
/// grid (`boats::dock`) and for the jetty's eight slots
/// (`L37_MOORINGS`), which are two blocks apart, each one block of water from the jetty's side,
/// and north of the way out (the canal's Z 24..30).
#[test]
fn the_moorings_are_water_with_air_above() {
    let maps = l37();
    let (mx, mz, r2) = L37_ROUND_POOL;
    let old = (0..crate::boats::DOCK_SLOTS).map(|n| {
        let spot = crate::boats::dock(n);
        #[allow(clippy::cast_possible_truncation)]
        let cell = (
            spot.x.floor() as i32 - Level::L37.min_x(),
            spot.z.floor() as i32,
        );
        cell
    });
    assert!(L37_MOORINGS.len() >= 8);
    let [jx1, jz1, jx2, jz2] = L37_JETTY;
    for (i, &(x, z)) in L37_MOORINGS.iter().enumerate() {
        assert!(x == jx1 - 2 || x == jx2 + 2, "{x} {z}: beside the jetty");
        assert!(z > jz1 && z <= jz2 + 1, "{x} {z}: along the jetty");
        assert!(
            z + 1 < L37_CORRIDORS_H[0][1] + 1,
            "{x} {z}: off the way out"
        );
        for &(ox, oz) in &L37_MOORINGS[..i] {
            assert!(
                (x - ox).abs() >= 2 || (z - oz).abs() >= 2,
                "{x} {z} and {ox} {oz}"
            );
        }
        assert_eq!(
            geom::blocked_gate_local(0.0, 0.0, f64::from(x), f64::from(z), 0),
            0
        );
    }
    for (n, (x, z)) in old.chain(L37_MOORINGS).enumerate() {
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (bx, bz) = (x + dx, z + dz);
            assert!((bx - mx).pow(2) + (bz - mz).pow(2) <= r2, "{n}: {bx} {bz}");
            assert_eq!(maps.water(bx, bz), Some(Water::Clean), "{n}");
            assert_eq!(at(bx, FLOOR_Y, bz), WATER, "{n}: {bx} {bz}");
            assert_eq!(at(bx, FLOOR_Y + 1, bz), AIR, "{n}: {bx} {bz}");
            assert_eq!(at(bx, FLOOR_Y + 2, bz), AIR, "{n}: {bx} {bz}");
        }
    }
}

// ------------------------------------------------------------------ the same every time

/// The same build twice gives the same blocks, and a chunk built alone (the generator's fills of
/// that chunk only) equals the same chunk of the whole, in every chunk of the level.
#[test]
fn level37_builds_the_same_twice_and_chunk_by_chunk() {
    let t = template();
    let again = build_level(Level::L37);
    assert!(again.cells == grid().cells);
    let l = Level::L37;
    let mut chunks = 0;
    for cx in l.min_x().div_euclid(16)..=l.max_x().div_euclid(16) {
        for cz in l.min_z().div_euclid(16)..=l.max_z().div_euclid(16) {
            chunks += 1;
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
                    for y in BUILD_MIN_Y - 4..=L37_TOP_Y + 4 {
                        let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                        assert_eq!(
                            got.remove(&(x, y, z)).unwrap_or(AIR),
                            t.block_at(wx, y, wz),
                            "{wx} {y} {wz}"
                        );
                    }
                }
            }
            assert!(got.is_empty(), "blocks outside the heights: {got:?}");
        }
    }
    assert_eq!(chunks, 16 * 13);
}

// ------------------------------------------------------------------ the east part, as it was

/// The shape of the first version's east part (C6 onwards, local X 203..247, Y 56..76), from the
/// builder as it was: a hash of every block's class (air, water, a lever by its facing, anything
/// else) for each band of 16 along Z.
const EAST_SHAPE: [u64; 13] = [
    0x7ba4_ebb9_8f0a_e8d7,
    0x63f0_8598_87a2_1eaf,
    0xa34a_cbe1_c2ac_f00d,
    0xb259_4254_ea7d_e759,
    0x1e18_5385_c50c_56f9,
    0x199b_8c34_db53_2edb,
    0xcb60_e73c_ad09_aaa1,
    0x9bb0_9cd2_1ade_06a5,
    0x35d7_5f3c_2d4a_da87,
    0x4719_fa51_ea3f_55f9,
    0x04da_0baf_0c56_7198,
    0x80ac_8c20_619d_c4dd,
    0x3b97_cb51_291c_0295,
];

/// The Lane Hall, the corridor that doubles back, the siphons, the dam, the dry way and the Last
/// Bath stand where they stood in the first version, block for block: the same solid, water, air
/// and levers in every block, and their own blocks again (raw prismarine under their pools, the
/// lanterns of then, the Last Bath's quartz bricks and its lit basin).
#[test]
fn the_east_part_is_what_it_was() {
    let mut hashes = [0xcbf2_9ce4_8422_2325_u64; 13];
    let (mut solids, mut water, mut levers) = (0, 0, 0);
    for x in 203..248 {
        for z in 0..208 {
            for y in 56..=76 {
                let b = at(x, y, z);
                let class = match b {
                    AIR => 0,
                    WATER => 1,
                    _ if kind(b) == LEVER_N => b,
                    _ => 2,
                };
                solids += usize::from(class == 2);
                water += usize::from(class == 1);
                levers += usize::from(class > 2);
                let band = usize::try_from(z / 16).unwrap();
                hashes[band] = (hashes[band] ^ u64::from(class)).wrapping_mul(0x0100_0000_01b3);
            }
            for y in (BUILD_MIN_Y..56).chain(77..=L37_TOP_Y) {
                assert_eq!(at(x, y, z), AIR, "{x} {y} {z}");
            }
        }
    }
    assert_eq!((solids, water, levers), (59_694, 4_094, 2));
    for (band, (got, want)) in hashes.iter().zip(EAST_SHAPE).enumerate() {
        assert_eq!(
            *got,
            want,
            "the east part differs in Z {}..{}",
            band * 16,
            band * 16 + 15
        );
    }
    // Its blocks: the level's tiles, the Last Bath's own floor, prismarine beds, lanterns, levers.
    for (x, y, z, b) in cells().filter(|c| c.0 >= 203 && c.3 != AIR && c.3 != WATER) {
        let known = match b {
            SMOOTH_QUARTZ | QUARTZ_BLOCK | WHITE_CONCRETE | SEA_LANTERN => true,
            QUARTZ_BRICKS => within(L37_EAST_ROOMS[3], x, z) && y == FLOOR_Y,
            PRISMARINE => l37().depth(x, z) > 0 && y == l37().bed_y(x, z),
            _ => kind(b) == LEVER_N,
        };
        assert!(known, "{:?} at {x} {y} {z}", describe(b));
    }
    // The dam: water two high under solid tile, lit from its bottom at every second row.
    for (x, z) in boxed([226, 76, 230, 82]) {
        assert_eq!((at(x, 61, z), at(x, 62, z)), (WATER, WATER), "{x} {z}");
        let want = if (z - 76) % 2 == 0 {
            SEA_LANTERN
        } else {
            PRISMARINE
        };
        assert_eq!(at(x, 60, z), want, "the dive's bottom at {x} {z}");
        for y in 63..=75 {
            assert_eq!(at(x, y, z), SMOOTH_QUARTZ, "the dam at {x} {y} {z}");
        }
    }
    // The grated doorways are open in the world, three high, under a lintel.
    for (x1, x2, z, _) in geom::L37_GRATES {
        for x in x1..=x2 {
            for y in 65..=67 {
                assert_eq!(at(x, y, z), AIR, "doorway {x} {y} {z}");
            }
            assert_eq!(at(x, 68, z), SMOOTH_QUARTZ, "lintel {x} {z}");
        }
    }
    // The island's pillar holds valve 4 and goes to the ceiling.
    for y in 65..76 {
        assert_eq!(at(229, y, 175), SMOOTH_QUARTZ, "pillar at {y}");
    }
    // The Last Bath: quartz bricks round the basin, the lit ceiling of the marble rooms.
    let r = L37_EAST_ROOMS[3];
    for (x, z) in boxed([r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1]) {
        if !within(L37_BASIN, x, z) {
            assert_eq!(
                at(x, FLOOR_Y, z),
                QUARTZ_BRICKS,
                "the Last Bath's floor at {x} {z}"
            );
        }
        let want = if (x + z) & 3 == 0 {
            SEA_LANTERN
        } else {
            SMOOTH_QUARTZ
        };
        assert_eq!(
            at(x, CEILING_Y, z),
            want,
            "the Last Bath's ceiling at {x} {z}"
        );
    }
}

/// The level's blocks by kind, for `design/level-37.md`.
#[test]
#[ignore = "a tool, not a check"]
fn print_level37_counts() {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for (_, _, _, b) in cells().filter(|c| c.3 != AIR) {
        *count
            .entry(describe(kind(b)).map_or("?", |d| d.0))
            .or_insert(0) += 1;
    }
    let mut count: Vec<_> = count.into_iter().collect();
    count.sort_unstable();
    println!("{count:?}");
    println!("lanterns {}", lights().len());
}

/// What a party's Level 37 costs: the level is a world of each party, so each party pays its
/// generation. Counted and timed; the numbers are printed for the record and go nowhere a player or
/// a creator reads; the bounds are generous.
#[test]
fn level37_is_cheap_to_build_and_to_fill() {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let built = build_level(Level::L37);
    let build_time = start.elapsed();
    let g = grid();
    assert!(built.get(0, FLOOR_Y, 0) == g.get(0, FLOOR_Y, 0));
    let (mut blocks, mut water_columns, mut lights) = (0_usize, 0_usize, 0_usize);
    for (x, z) in columns() {
        let mut wet = false;
        for y in g.min_y..g.min_y + g.height {
            let b = g.get(x, y, z);
            blocks += usize::from(b != AIR);
            wet |= b == WATER;
            lights += usize::from(b == SEA_LANTERN || b == LIGHT_7);
        }
        water_columns += usize::from(wet);
    }
    let (x0, z0, x1, z1) = g.world_box();
    println!(
        "Level 37: box X {x0}..{x1}, Z {z0}..{z1}, Y {}..{}; {} bytes of grid",
        g.min_y,
        g.min_y + g.height - 1,
        g.width * g.length * g.height
    );
    println!(
        "Level 37: {blocks} blocks that are not air, {water_columns} water columns, {lights} light blocks"
    );
    let t = template();
    let (mut chunks, mut fills, mut worst_fills, mut worst_at) = (0_u32, 0_usize, 0_usize, (0, 0));
    let mut worst_time = Duration::ZERO;
    let start = Instant::now();
    for cx in x0.div_euclid(16)..=x1.div_euclid(16) {
        for cz in z0.div_euclid(16)..=z1.div_euclid(16) {
            let one = Instant::now();
            let n = crate::chunkgen::chunk_fills(t, cx, cz).len();
            worst_time = worst_time.max(one.elapsed());
            chunks += 1;
            fills += n;
            if n > worst_fills {
                (worst_fills, worst_at) = (n, (cx, cz));
            }
        }
    }
    let total = start.elapsed();
    println!("Level 37: its grid built in {build_time:?} (this build's profile)");
    println!(
        "Level 37: {chunks} chunks, {fills} fills, mean {:.1} a chunk, worst {worst_fills} at chunk {worst_at:?}",
        fills as f64 / f64::from(chunks)
    );
    println!(
        "Level 37: all chunks' fills in {total:?}, mean {:?} a chunk, worst {worst_time:?}",
        total / chunks
    );
    assert_eq!(chunks, 16 * 13);
    assert!(worst_fills <= 4000, "a chunk of {worst_fills} fills");
    assert!(total / chunks < Duration::from_millis(250));
    assert!(build_time < Duration::from_secs(20));
}

// ------------------------------------------------------------------ what is mended

/// The round pool is whole. Every column of its disc is water, two deep, but the jetty: the dry
/// rectangle of the first room (the first version laid a dry platform, the box X 13..22, Z 17..30,
/// over the pool's west part) cannot come back. The room round it is the square room it was, with a
/// deck on every side.
#[test]
fn the_round_pool_is_whole_in_its_square_room() {
    let maps = l37();
    let (mx, mz, pool) = L37_ROUND_POOL;
    let room = L37_ROOMS[0];
    assert_eq!((2 * mx, 2 * mz), (room[0] + room[2], room[1] + room[3]));
    let d2 = |x: i32, z: i32| (x - mx).pow(2) + (z - mz).pow(2);
    let (mut wet, mut deck) = (0, 0);
    for (x, z) in boxed([room[0] + 1, room[1] + 1, room[2] - 1, room[3] - 1]) {
        // The canal leaves the pool through the east deck, seven wide.
        let canal = x > mx + 12 && (24..=30).contains(&z);
        if canal {
            assert_eq!(maps.depth(x, z), 2, "the canal at {x} {z}");
        } else if d2(x, z) <= pool && !within(L37_JETTY, x, z) {
            wet += 1;
            assert_eq!(maps.depth(x, z), 2, "the round pool at {x} {z}");
            assert_eq!(maps.water(x, z), Some(Water::Clean));
            for y in FLOOR_Y - 1..=FLOOR_Y {
                assert_eq!(at(x, y, z), WATER, "{x} {y} {z}");
            }
            assert_eq!(at(x, FLOOR_Y - 2, z), PRISMARINE, "{x} {z}");
        } else if !l37_column(x, z) {
            deck += 1;
            assert_eq!(maps.depth(x, z), 0, "the deck at {x} {z}");
            assert_eq!(at(x, FLOOR_Y, z), QUARTZ_BLOCK, "{x} {z}");
        }
    }
    println!("the round pool: {wet} columns of water; the deck: {deck} columns");
    // Where the old dry rectangle lay, every column of the pool is water.
    let old_dry: Vec<(i32, i32)> = boxed([13, 17, 22, 30])
        .filter(|&(x, z)| d2(x, z) <= pool)
        .collect();
    assert!(old_dry.len() > 60, "{}", old_dry.len());
    assert!(old_dry.iter().all(|&(x, z)| at(x, FLOOR_Y, z) == WATER));
    // The pool is 25 across and the deck four wide at its narrowest, on all four sides.
    for (x, z) in [(mx - 12, mz), (mx + 12, mz), (mx, mz - 12), (mx, mz + 12)] {
        assert!(d2(x, z) <= pool, "{x} {z}");
    }
    for (x, z) in [(mx - 13, mz), (mx, mz - 13), (mx, mz + 13)] {
        assert_eq!(maps.depth(x, z), 0, "the deck at {x} {z}");
    }
    assert_eq!(room[2] - 1 - (mx + 12), 4, "the deck's width");
    // The jetty is deck three wide, from the north deck to before the hole.
    for (x, z) in boxed(L37_JETTY) {
        assert_eq!(at(x, FLOOR_Y, z), QUARTZ_BLOCK, "the jetty at {x} {z}");
        assert!(!within(
            [
                L37_SHAFTS[0][0] - 1,
                L37_SHAFTS[0][1] - 1,
                L37_SHAFTS[0][2] + 1,
                L37_SHAFTS[0][3] + 1
            ],
            x,
            z
        ));
    }
    assert_eq!(L37_JETTY[2] - L37_JETTY[0] + 1, 3);
    assert_eq!(
        maps.depth(mx, L37_JETTY[1] - 1),
        0,
        "the jetty meets the north deck"
    );
    assert_eq!(l37_ceiling_y(mx - 16, mz), L37_HIGH_CEILING_Y);
}

// ------------------------------------------------------------------ the rework

/// Where a player can stand in a column, in half blocks (a block's top at `2 * (y + 1)`, a lower
/// slab's at `2 * y + 1`): on a block, on a slab, on the water's surface, with two blocks free
/// above. Rails are no floor.
fn stands(x: i32, z: i32) -> Vec<i32> {
    let g = grid();
    let free = |y: i32| {
        let b = at(x, y, z);
        b == AIR || kind(b) == LEVER_N || b == LADDER || y >= g.min_y + g.height
    };
    let mut all = Vec::new();
    for y in g.min_y..g.min_y + g.height {
        let b = at(x, y, z);
        let top = match b {
            AIR | LADDER | LADDER_WET => continue,
            _ if kind(b) == LEVER_N || kind(b) == IRON_BARS => continue,
            QUARTZ_SLAB_BOTTOM => 2 * y + 1,
            _ => 2 * (y + 1),
        };
        if free(top.div_euclid(2) + top.rem_euclid(2))
            && free(top.div_euclid(2) + 1 + top.rem_euclid(2))
        {
            all.push(top);
        }
    }
    all
}

/// Where a player comes from a place by one step to a column beside it: up by at most `up` half
/// blocks (1 walks a stair, 2 jumps a block), down as far as the way is free, and up a ladder
/// he stands in to the floor at its top. Places are (x, z, height in half blocks).
fn steps(from: Cell, up: i32) -> Vec<Cell> {
    let (x, z, h) = from;
    let feet = h.div_euclid(2);
    // A ladder in the cell he stands in carries him to its top.
    let mut reach = h + up;
    if at(x, feet, z) == LADDER {
        let top = (feet..)
            .take_while(|&y| at(x, y, z) == LADDER)
            .last()
            .unwrap_or(feet);
        reach = reach.max(2 * (top + 1));
    }
    let mut all = Vec::new();
    for (dx, dz) in N4 {
        let (nx, nz) = (x + dx, z + dz);
        if get(nx, FLOOR_Y, nz).is_none() {
            continue;
        }
        for to in stands(nx, nz) {
            if to > reach {
                continue;
            }
            // The way between the two heights is free in the column he steps into.
            let high = h.max(to).div_euclid(2) + 1;
            let clear = (to.div_euclid(2) + to.rem_euclid(2)..=high).all(|y| {
                let b = at(nx, y, nz);
                b == AIR || kind(b) == LEVER_N || b == LADDER
            });
            if clear {
                all.push((nx, nz, to));
            }
        }
    }
    all
}

/// Everything a party reaches from where it stands, on foot, by swimming and by boat, jumping a
/// block and climbing ladders, in the west part (the east part is walked by its own rules in
/// `a_walk_reaches_every_valve_in_order_and_the_basin`), with every step taken.
fn wander() -> (HashSet<Cell>, Vec<(Cell, Cell)>) {
    let start = (L37_SPAWN.0, L37_SPAWN.1, 2 * (FLOOR_Y + 1));
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    let mut edges = Vec::new();
    while let Some(here) = queue.pop_front() {
        for next in steps(here, 2) {
            if next.0 >= 203 {
                continue;
            }
            edges.push((here, next));
            if seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    (seen, edges)
}

/// No place a player can reach and not leave: from everything a party reaches in the west part
/// (every water, the Drained Pool's bed, the stair, the balconies) there is a way back to where
/// it started: a shore at the water's level, a step, a stair or a ladder.
#[test]
fn nobody_is_stuck_anywhere() {
    let (seen, edges) = wander();
    let start = (L37_SPAWN.0, L37_SPAWN.1, 2 * (FLOOR_Y + 1));
    let mut back: HashMap<Cell, Vec<Cell>> = HashMap::new();
    for (from, to) in edges {
        back.entry(to).or_default().push(from);
    }
    let mut home = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some(here) = queue.pop_front() {
        for &from in back.get(&here).map_or(&[][..], Vec::as_slice) {
            if home.insert(from) {
                queue.push_back(from);
            }
        }
    }
    let stuck: Vec<&Cell> = seen.iter().filter(|c| !home.contains(c)).collect();
    assert!(
        stuck.is_empty(),
        "{} places with no way back, as {:?}",
        stuck.len(),
        &stuck[..stuck.len().min(8)]
    );
    // It reaches what the rework added, each at its own height.
    let deck = 2 * (FLOOR_Y + 1);
    for (place, what) in [
        (
            (143, 80, 2 * (L37_BALCONY_Y + 1)),
            "the Great Basin's balcony",
        ),
        (
            (186, 113, 2 * (L37_LONG_BALCONY_Y + 1)),
            "the Long Hall's balcony",
        ),
        ((116, 165, 2 * (FLOOR_Y - 2)), "the Drained Pool's bed"),
        ((30, 55, deck), "the Showers"),
        ((156, 90, deck), "the Round Room"),
        ((80, 112, deck), "the Shallows"),
        ((186, 99, deck), "the Well"),
        ((190, 45, deck), "the arch's tunnel"),
        ((27, 18, deck), "the jetty"),
        ((190, 196, deck), "the marble room"),
        ((143, 70, deck), "the pier"),
        ((108, 10, deck), "the Great Basin's north deck"),
    ] {
        assert!(seen.contains(&place), "{what} is not reached");
    }
    println!(
        "{} places reached in the west part, all with a way back",
        seen.len()
    );
}

/// The five places that lead nowhere: each is reached, each has one way in (a plain doorway from
/// a hall of the path, three or four wide) and no other, and none holds a valve, a checkpoint or
/// a gate. The Showers' west end keeps a free piece of wall at the floor for a vent.
#[test]
fn each_dead_end_is_reached_and_leads_nowhere() {
    let maps = l37();
    let (seen, _) = wander();
    let interior =
        |r: [i32; 4]| boxed([r[0] + 1, r[1] + 1, r[2] - 1, r[3] - 1]).collect::<Vec<_>>();
    let across = |c: [i32; 4]| boxed([c[0], c[1] + 1, c[2], c[3] - 1]).collect::<Vec<_>>();
    let along = |c: [i32; 4]| boxed([c[0] + 1, c[1], c[2] - 1, c[3]]).collect::<Vec<_>>();
    let (mx, mz, r2, _) = L37_ROUND_ROOM;
    let disc: Vec<(i32, i32)> = boxed([mx - 10, mz - 10, mx + 10, mz + 10])
        .filter(|&(x, z)| (x - mx).pow(2) + (z - mz).pow(2) <= r2)
        .collect();
    // (name, its room, its doorway or passage, the columns of the path in front of the doorway)
    let places: [(&str, Vec<(i32, i32)>, Vec<(i32, i32)>, [i32; 4]); 5] = [
        (
            "the Showers",
            interior(L37_SIDE_ROOMS[0]),
            across(L37_PASSAGES_H[0]),
            [49, 54, 49, 56],
        ),
        (
            "the Round Room",
            disc,
            along(L37_PASSAGES_V[0]),
            [155, 81, 157, 81],
        ),
        (
            "the Shallows",
            interior(L37_SIDE_ROOMS[1]),
            across(L37_PASSAGES_H[1]),
            [97, 109, 97, 111],
        ),
        (
            "the Drained Pool",
            interior(L37_SIDE_ROOMS[2]),
            along(L37_PASSAGES_V[1]),
            [114, 147, 117, 147],
        ),
        (
            "the Well",
            interior(L37_SIDE_ROOMS[3]),
            along(L37_PASSAGES_V[2]),
            [185, 111, 187, 111],
        ),
    ];
    let valves: Vec<(i32, i32)> = Level::L37
        .nodes()
        .iter()
        .filter_map(|id| geom::valve_anchor(id))
        .flat_map(|(lx, lz, sx, sz)| [(lx, lz), (sx, sz)])
        .collect();
    for (name, room, way, front) in places {
        let place: HashSet<(i32, i32)> = room
            .iter()
            .chain(&way)
            .copied()
            .filter(|&(x, z)| maps.reachable(x, z))
            .collect();
        assert!(place.len() > 60, "{name}: {} columns", place.len());
        let reached = place
            .iter()
            .filter(|&&(x, z)| seen.iter().any(|c| c.0 == x && c.1 == z))
            .count();
        assert_eq!(
            reached,
            place.len(),
            "{name}: every column of it is reached"
        );
        let outside: HashSet<(i32, i32)> = place
            .iter()
            .flat_map(|&(x, z)| N4.map(|(dx, dz)| (x + dx, z + dz)))
            .filter(|c| maps.reachable(c.0, c.1) && !place.contains(c))
            .collect();
        assert_eq!(
            outside,
            boxed(front).collect::<HashSet<_>>(),
            "{name}: one way in"
        );
        // The doorway is three high and plain.
        for &(x, z) in &way {
            for y in FLOOR_Y + 1..=FLOOR_Y + 3 {
                assert_eq!(at(x, y, z), AIR, "{name}: its doorway at {x} {y} {z}");
            }
        }
        let needs: HashSet<i32> = place
            .iter()
            .map(|&(x, z)| maps.required_valves(x, z))
            .collect();
        assert_eq!(needs.len(), 1, "{name}: no gate in it");
        for c in L37_CHECKPOINTS.iter().chain(&valves).chain(&L37_MOORINGS) {
            assert!(!place.contains(c), "{name} holds {c:?}");
        }
        assert!(
            !place.contains(&L37_FALL_IN) && !place.iter().any(|c| within(L37_BASIN, c.0, c.1))
        );
    }
    // The vent's place (`vents_tests`): three blocks of wall at the floor, the mouth
    // in the middle one; dry floor in front, the level's own, and on it before the mouth the
    // vent's cover: an iron trapdoor.
    let (x, z1, z2) = L37_VENT_PLACE;
    assert_eq!(x, L37_SIDE_ROOMS[0][0]);
    for z in z1..=z2 {
        let mouth = z == (z1 + z2) / 2;
        assert_eq!(
            at(x, FLOOR_Y + 1, z),
            if mouth { AIR } else { SMOOTH_QUARTZ },
            "the vent's wall at {z}"
        );
        assert_eq!(at(x + 1, FLOOR_Y, z), QUARTZ_BLOCK, "the floor at {z}");
        assert_eq!(
            at(x + 1, FLOOR_Y + 1, z),
            if mouth { VENT_COVER } else { AIR },
            "before the wall at {z}"
        );
        assert_eq!(maps.depth(x + 1, z), 0);
    }
    assert_eq!(z2 - z1 + 1, 3);
}

/// The two huge halls of the path. Both are 24 high or more over their deck in every column.
/// The Great Basin: six giant pillars, 9 across, of tile from the bed to the ceiling; a spiral
/// stair of half steps from the pier up to the balcony, which has a rail on every open edge; rows
/// of dark windows in the two long walls; the dark arch with its grate. The Long Hall: the
/// sawtooth roof of glass, the buttresses out of the water, the portholes, the balcony with its
/// ladders, the ladders into the pool.
#[test]
fn the_two_huge_halls_have_their_height_and_their_pieces() {
    let maps = l37();
    for (hall, name) in [
        (L37_ROOMS[2], "the Great Basin"),
        (L37_ROOMS[4], "the Long Hall"),
    ] {
        let inside = boxed([hall[0] + 1, hall[1] + 1, hall[2] - 1, hall[3] - 1]);
        let lowest = inside
            .filter(|&(x, z)| maps.reachable(x, z))
            .map(|(x, z)| l37_ceiling_y(x, z) - FLOOR_Y - 1)
            .min()
            .unwrap();
        assert!(lowest >= 24, "{name} is {lowest} high");
        let roof = at(
            hall[0] + 2,
            l37_ceiling_y(hall[0] + 2, hall[3] - 2),
            hall[3] - 2,
        );
        assert!(solid(roof), "{name} has a roof");
    }
    assert_eq!(
        (
            L37_GREAT_CEILING_Y - FLOOR_Y - 1,
            L37_LONG_CEILING_Y - FLOOR_Y - 1
        ),
        (25, 24)
    );
    // The giant pillars: a disc 9 across, 69 columns, tile from the murky bed to the ceiling.
    for (px, pz) in L37_GIANT_PILLARS {
        let disc: Vec<(i32, i32)> = boxed([px - 5, pz - 5, px + 5, pz + 5])
            .filter(|&(x, z)| l37_giant_pillar(x, z))
            .collect();
        assert_eq!(disc.len(), 69, "the pillar at {px} {pz}");
        assert!(disc.contains(&(px - 4, pz)) && !disc.contains(&(px - 5, pz)));
        for (x, z) in disc {
            assert!(!maps.reachable(x, z));
            for y in FLOOR_Y - 3..L37_GREAT_CEILING_Y {
                assert_eq!(at(x, y, z), SMOOTH_QUARTZ, "the pillar at {x} {y} {z}");
            }
            for (dx, dz) in N4 {
                let beside = (x + dx, z + dz);
                assert!(
                    l37_giant_pillar(beside.0, beside.1)
                        || maps.depth(beside.0, beside.1) == 3
                        || within(L37_PIER, beside.0, beside.1),
                    "the pillar at {x} {z} stands in the water"
                );
            }
        }
    }
    // The stair: walked by half steps alone (no jump), from the pier to the balcony.
    let foot = (L37_PIER[0] + 1, L37_PIER[3], 2 * (FLOOR_Y + 1));
    let top = 2 * (L37_BALCONY_Y + 1);
    let mut seen = HashSet::from([foot]);
    let mut queue = VecDeque::from([foot]);
    while let Some(here) = queue.pop_front() {
        for next in steps(here, 1) {
            let on_it = stair_ring(next.0, next.1)
                || within(L37_PIER, next.0, next.1)
                || within(L37_BRIDGE, next.0, next.1)
                || within(L37_BALCONY, next.0, next.1);
            if on_it && next.2 >= here.2 && seen.insert(next) {
                queue.push_back(next);
            }
        }
    }
    let heights: HashSet<i32> = seen.iter().map(|c| c.2).collect();
    assert_eq!(
        heights,
        (2 * (FLOOR_Y + 1)..=top).collect::<HashSet<_>>(),
        "a tread at every half block from the deck to the balcony"
    );
    assert!(
        seen.contains(&(L37_BALCONY[0] + 1, L37_BALCONY[3], top)),
        "the balcony's far end"
    );
    // The rail: from every place of the balcony, the bridge and the stair's landing, each side
    // is floor at the same height, a wall, a rail, or the stair's last tread half a step down.
    let floor: Vec<&Cell> = seen.iter().filter(|c| c.2 == top).collect();
    assert!(floor.len() > 100, "{}", floor.len());
    for &&(x, z, _) in &floor {
        for (dx, dz) in N4 {
            let (nx, nz) = (x + dx, z + dz);
            let (under, feet) = (at(nx, L37_BALCONY_Y, nz), at(nx, L37_BALCONY_Y + 1, nz));
            let same = (under == SMOOTH_QUARTZ || under == WHITE_GLASS) && feet == AIR;
            let shut = solid(feet);
            let tread = under == QUARTZ_SLAB_BOTTOM && feet == AIR;
            assert!(
                same || shut || tread,
                "no rail at {nx} {nz}, beside {x} {z}"
            );
        }
    }
    let rails = cells()
        .filter(|c| kind(c.3) == IRON_BARS && c.1 == L37_BALCONY_Y + 1)
        .count();
    assert_eq!(rails, 53, "the rail's blocks");
    // The windows: a hole one deep with black behind, in both long walls.
    let hall = L37_ROOMS[2];
    let mut windows = 0;
    for (wall, behind) in [(hall[1], hall[1] - 1), (hall[3], hall[3] + 1)] {
        for x in WINDOW_X.0..=WINDOW_X.1 {
            for y in WINDOW_Y..WINDOW_Y + WINDOW_ROWS * WINDOW_ROW_STEP {
                // A doorway's own air (C3, the Round Room's passage) is no window.
                let doorway = maps.reachable(x, wall) && y < l37_ceiling_y(x, wall);
                if at(x, y, wall) == AIR && !doorway {
                    windows += 1;
                    assert_eq!(at(x, y, behind), BLACK_WOOL, "behind the window at {x} {y}");
                } else {
                    assert_ne!(at(x, y, behind), BLACK_WOOL, "{x} {y} {behind}");
                }
            }
        }
    }
    assert_eq!(windows, 18 * 4 * 4 * 2 - 4 * 4 - 7 * 4, "window blocks");
    // The arch: on the channel's axis, 9 wide, 5 high at its top, the tunnel 18 long, bars and
    // black at its end.
    let [tx1, tz1, tx2, tz2] = L37_TUNNEL;
    assert_eq!((tx1, tz2 - tz1 - 1, tx2 - tx1 + 1), (hall[2], 9, 18));
    assert_eq!(
        (tz1 + tz2) / 2,
        (L37_CORRIDORS_H[1][1] + L37_CORRIDORS_H[1][3]) / 2
    );
    for z in tz1 + 1..tz2 {
        let vault = l37_ceiling_y(tx1, z);
        assert_eq!(at(tx1, vault, z), WHITE_CONCRETE);
        for y in FLOOR_Y + 1..vault {
            assert_eq!(at(tx1, y, z), AIR, "the arch at {y} {z}");
            assert_eq!(at(tx2 + 1, y, z), IRON_BARS_NS, "the grate at {y} {z}");
            assert_eq!(at(tx2 + 2, y, z), BLACK_WOOL, "behind the grate at {y} {z}");
        }
        for y in vault + 1..L37_GREAT_CEILING_Y {
            assert_eq!(
                at(tx1, y, z),
                SMOOTH_QUARTZ,
                "the wall over the arch at {y} {z}"
            );
        }
    }
    assert_eq!(l37_ceiling_y(tx1, (tz1 + tz2) / 2) - FLOOR_Y - 1, 5);

    // The Long Hall's roof: five teeth, each six steps of glass rising southwards.
    let long = L37_ROOMS[4];
    let mut glass = 0;
    for z in L37_TEETH_Z.0..=L37_TEETH_Z.1 {
        let step = (z - L37_TEETH_Z.0) % 8;
        for x in long[0] + 1..long[2] {
            let roof = l37_ceiling_y(x, z);
            if step <= 5 {
                assert_eq!(roof, L37_LONG_CEILING_Y + step);
                assert_eq!(at(x, roof, z), GLASS, "the roof at {x} {z}");
                assert!(
                    (roof + 1..=L37_TOP_Y).all(|y| at(x, y, z) == AIR),
                    "{x} {z}"
                );
                glass += 1;
            } else {
                assert_eq!(at(x, roof, z), WHITE_CONCRETE, "the roof at {x} {z}");
            }
        }
    }
    assert_eq!(glass, 5 * 6 * 31);
    // The buttresses: 2 x 4 at the bed, one block shorter every two blocks up, out of the water.
    let mut buttresses = 0;
    for (x, z) in boxed([long[0] + 1, long[1] + 1, long[2] - 1, long[3] - 1]) {
        let Some(top) = l37_buttress(x, z) else {
            continue;
        };
        buttresses += 1;
        assert!(!maps.reachable(x, z));
        for y in FLOOR_Y - 3..=top {
            assert_eq!(at(x, y, z), SMOOTH_QUARTZ, "the buttress at {x} {y} {z}");
        }
        for y in top + 1..l37_ceiling_y(x, z) {
            assert_eq!(at(x, y, z), AIR, "over the buttress at {x} {y} {z}");
        }
        let out = (x - long[0]).min(long[2] - x);
        assert_eq!(top, FLOOR_Y + 10 - 2 * out);
    }
    assert_eq!(
        buttresses,
        (4 + 6) * 8,
        "four pairs of columns on the west wall, six on the east"
    );
    // The portholes: one block of their own in the long walls, two above the water.
    let portholes: Vec<Cell> = cells()
        .filter(|c| c.3 == PORTHOLE)
        .map(|c| (c.0, c.1, c.2))
        .collect();
    assert_eq!(portholes.len(), 12 + 8);
    for (x, y, z) in portholes {
        assert!(
            (x == long[0] || x == long[2]) && y == L37_PORTHOLE_Y,
            "{x} {y} {z}"
        );
        assert!(L37_PORTHOLES_Z.contains(&z) && l37_buttress(x.clamp(171, 201), z).is_none());
    }
    // The balcony over the north deck: a floor, a rail towards the hall, two ladders up to it.
    let [bx1, bz1, bx2, bz2] = L37_LONG_BALCONY;
    for (x, z) in boxed(L37_LONG_BALCONY) {
        let want = if L37_LONG_LADDERS.contains(&(x, z)) {
            LADDER
        } else {
            SMOOTH_QUARTZ
        };
        assert_eq!(at(x, L37_LONG_BALCONY_Y, z), want, "the balcony at {x} {z}");
    }
    for x in bx1..=bx2 {
        assert_eq!(
            at(x, L37_LONG_BALCONY_Y + 1, bz2),
            IRON_BARS_EW,
            "its rail at {x}"
        );
    }
    assert_eq!((bx1, bx2, bz1), (long[0] + 1, long[2] - 1, long[1] + 1));
    for (x, z) in L37_LONG_LADDERS {
        for y in FLOOR_Y + 1..=L37_LONG_BALCONY_Y {
            assert_eq!(at(x, y, z), LADDER, "the ladder at {x} {y}");
        }
        assert_eq!(
            at(x, FLOOR_Y + 1, z - 1),
            SMOOTH_QUARTZ,
            "the wall it hangs on"
        );
    }
    for (x, z) in L37_WET_LADDERS {
        assert_eq!(at(x, FLOOR_Y, z - 1), QUARTZ_BLOCK, "the causeway's edge");
        assert_eq!(maps.water(x, z), Some(Water::Clean));
        for post in [x - 1, x + 1] {
            assert_eq!(at(post, FLOOR_Y + 1, z - 1), IRON_BARS);
            assert_eq!(at(post, FLOOR_Y + 2, z - 1), IRON_BARS);
        }
    }
    // The Shallows' windows are dark too.
    let wall = L37_SIDE_ROOMS[1][0];
    let dark = (SHALLOWS_WINDOW_Z.0..=SHALLOWS_WINDOW_Z.1)
        .filter(|&z| at(wall, SHALLOWS_WINDOW_Y, z) == AIR)
        .inspect(|&z| assert_eq!(at(wall - 1, SHALLOWS_WINDOW_Y, z), BLACK_WOOL))
        .count();
    assert_eq!(dark, 10);
}

/// The long sight lines: on each axis every block at eye height is air, from end to end, through
/// three rooms or more.
#[test]
fn the_long_sight_lines_are_open() {
    let eye = FLOOR_Y + 2;
    // Z 27: the first room's west deck, the round pool, C1, the second room to its east wall.
    for x in L37_SPAWN.0..L37_ROOMS[1][2] {
        assert_eq!(at(x, eye, 27), AIR, "the first line at X {x}");
    }
    // Z 45: the second room, C2, the Great Basin's lane between its pillars, the arch, the
    // tunnel to its grate.
    let from = L37_ROOMS[1][0] + 1;
    for x in from..=L37_TUNNEL[2] {
        assert_eq!(at(x, eye, 45), AIR, "the second line at X {x}");
    }
    assert_eq!(L37_TUNNEL[2] - from + 1, 151);
    assert_eq!(
        at(L37_TUNNEL[2] + 1, eye, 45),
        IRON_BARS_NS,
        "it ends at the grate"
    );
    // X 186: the Well, its passage, under the balcony, the whole Long Hall to its south deck.
    let well = L37_SIDE_ROOMS[3];
    for z in well[1] + 1..L37_ROOMS[4][3] {
        assert_eq!(at(186, eye, z), AIR, "the third line at Z {z}");
    }
    // X 115: the Twin Pools' north deck, over its clean pool, the doorway, the Drained Pool.
    for z in L37_ROOMS[3][1] + 1..L37_SIDE_ROOMS[2][3] {
        assert_eq!(at(115, eye, z), AIR, "the fourth line at Z {z}");
    }
}

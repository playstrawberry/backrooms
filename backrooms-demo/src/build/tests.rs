//! The levels against the original game: markers, probes and sample blocks at the coordinates the
//! original game wrote them.

use super::*;
use crate::geom::{self, FLOOR_Y};
use crate::palette::*;

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

fn at(level: Level, x: i32, y: i32, z: i32) -> u8 {
    template().level(level).get(x, y, z)
}

#[test]
fn every_java_marker_and_probe_is_in_place() {
    for level in Level::BUILT {
        for (x, y, z, block) in markers(level) {
            assert_eq!(
                kind(at(level, x, y, z)),
                kind(block),
                "{level:?} marker at {x} {y} {z}"
            );
        }
    }
}

#[test]
fn level0_shell_nodes_gate_and_spawn() {
    let l = Level::L0;
    assert_eq!(
        at(l, 0, FLOOR_Y, 0),
        YELLOW_CONCRETE,
        "the floor: its own block"
    );
    assert_eq!(java_block(l, at(l, 0, FLOOR_Y, 0)), YELLOW_TERRACOTTA);
    assert_eq!(
        at(l, 5, 72, 5),
        OCHRE_FROGLIGHT,
        "a light every 10 blocks at offset 5"
    );
    assert_eq!(at(l, 6, 72, 5), YELLOW_WOOL);
    assert_eq!(at(l, 0, 70, 50), YELLOW_TERRACOTTA, "outer wall");
    for (x, z) in geom::L0_JAVA_MARKERS {
        assert_eq!(
            at(l, x, 65, z),
            AIR,
            "the original game's marker place is plain floor"
        );
    }
    // No lodestone anywhere in Level 0; the hole in the wall where the gate stood.
    let grid = template().level(l);
    for x in 0..grid.width {
        for z in 0..grid.length {
            for y in FLOOR_Y + 1..geom::CEILING_Y {
                assert_ne!(at(l, x, y, z), LODESTONE, "a lodestone at {x} {y} {z}");
            }
        }
    }
    let hole = crate::places::Hole::MASS;
    for x in hole[0]..=hole[2] {
        for z in hole[1]..=hole[3] {
            for y in FLOOR_Y + 1..geom::CEILING_Y {
                let want = if crate::places::Hole::air(x, y, z) {
                    AIR
                } else {
                    YELLOW_TERRACOTTA
                };
                assert_eq!(at(l, x, y, z), want, "the hole's wall at {x} {y} {z}");
            }
        }
    }
    for (x, y, z) in [(164, 67, 23), (166, 68, 25), (165, 68, 24), (162, 66, 20)] {
        assert_eq!(
            at(l, x, y, z),
            AIR,
            "the old gate's place is open: {x} {y} {z}"
        );
    }
    for z in crate::places::Hole::Z.0..=crate::places::Hole::Z.1 {
        for y in FLOOR_Y + 1..crate::places::Hole::Y.0 {
            assert_eq!(
                at(l, crate::places::Hole::FACE_X, y, z),
                YELLOW_TERRACOTTA,
                "under the hole"
            );
        }
        for y in crate::places::Hole::Y.0..=crate::places::Hole::Y.1 {
            assert_eq!(at(l, crate::places::Hole::FACE_X, y, z), AIR, "the hole");
        }
    }
    let (x1, z1, x2, z2) = geom::level0_spawn_chamber();
    for y in 65..72 {
        assert_eq!(at(l, x1, y, z1), AIR);
        assert_eq!(at(l, x2, y, z2), AIR);
        assert_eq!(at(l, (x1 + x2) / 2, y, z1), AIR);
    }
    let spawn = geom::level_spawn(l);
    #[allow(clippy::cast_possible_truncation)]
    let (sx, sz) = (spawn.x as i32, spawn.z as i32);
    assert_eq!(at(l, sx, 65, sz), AIR);
    assert_eq!(at(l, sx, 66, sz), AIR);
}

/// Every event of Level 0 is reached on foot from the spawn (in the maze, never in a sealed
/// pocket), and so is the hole's use area. The walks of the story, in steps, are printed
/// (`--nocapture`): spawn, the Manila key, the lock, the dead man, the hole.
#[test]
fn every_event_is_reached_on_foot() {
    use std::collections::HashSet;
    let t = template();
    let s = geom::level_spawn(Level::L0);
    #[allow(clippy::cast_possible_truncation)]
    let spawn = (s.x.floor() as i32, s.z.floor() as i32);
    let mut legs = Vec::new();
    let mut here = spawn;
    for event in crate::places::Event::ALL {
        let (x, _, z) = event.spot();
        // The lock is reached at its door, from outside; the dead man from beside him (his room
        // is open once the lock is).
        let target = match event {
            crate::places::Event::Door => (x, z + 1),
            crate::places::Event::Body => (x, z - 1),
            _ => (x, z),
        };
        let blocked: HashSet<(i32, i32)> = if event == crate::places::Event::Body {
            HashSet::new()
        } else {
            (-190..-160)
                .flat_map(|x| (-90..-76).map(move |z| (x, z)))
                .filter(|&(x, z)| crate::places::behind_the_door(x, z))
                .collect()
        };
        let d = walk::distances(t, here, &blocked);
        let leg = d
            .get(&target)
            .copied()
            .or_else(|| walk::to_block(&d, target))
            .unwrap_or_else(|| panic!("{event:?} is not reached from {here:?}"));
        legs.push((event.id(), leg));
        here = target;
    }
    let hole = (crate::places::Hole::FACE_X - 2, crate::places::Hole::Z.0);
    assert!(crate::places::Hole::use_area(hole.0, hole.1));
    let last = walk::distances(t, here, &HashSet::new())[&hole];
    legs.push(("the hole", last));
    let total: u32 = legs.iter().map(|l| l.1).sum();
    println!("walks in steps: {legs:?}, {total} in all");
    assert!(
        legs.iter()
            .filter(|l| !["door", "body"].contains(&l.0))
            .all(|l| l.1 >= 150),
        "every leg to a task is a long walk: {legs:?}"
    );
}

/// The dead man's door stands in plain sight: its column is air in the world (the
/// fake-block layer draws each party's iron door there) and the corridor in front of it is floor.
#[test]
fn the_door_stands_in_the_open_corridor() {
    let t = template();
    let (x, z) = crate::places::DEAD_DOOR;
    assert_eq!(t.block_at(x, FLOOR_Y + 1, z), AIR);
    assert_eq!(t.block_at(x, FLOOR_Y + 2, z), AIR);
    for dz in 1..=5 {
        assert!(walk::free(t, x, z + dz), "the corridor {dz} in front");
    }
}

/// The Manila Room's doors lead back out: from inside the room every one of its four doors alone
/// reaches the outskirts round its box, and the table is reached from the floor beside it.
#[test]
fn the_manila_rooms_four_doors_lead_out() {
    use std::collections::HashSet;
    let t = template();
    let none = HashSet::new();
    let (mx, mz) = (crate::manila::DOOR_X, crate::manila::DOOR_Z);
    let room = crate::manila::ROOM;
    let inside = (mx, mz - 2);
    let doors = [(mx, room[1]), (mx, room[3]), (room[0], mz), (room[2], mz)];
    let out = (crate::manila::BOX[0] - 2, crate::manila::BOX[1] + 10);
    for door in doors {
        assert!(walk::free(t, door.0, door.1), "the door {door:?}");
        // Out through this door only: the others are closed for this walk.
        let others: HashSet<(i32, i32)> = doors.iter().copied().filter(|d| *d != door).collect();
        let d = walk::distances(t, inside, &others);
        assert!(d.contains_key(&door), "{door:?} from inside");
        assert!(
            d.contains_key(&out) || walk::to_block(&d, out).is_some(),
            "out through {door:?}"
        );
    }
    let d = walk::distances(t, inside, &none);
    let (cx, _, cz) = crate::manila::KEY_BLOCK;
    assert!(walk::to_block(&d, (cx, cz)).is_some());
}

#[test]
fn level0_partitions_keep_clear_of_the_nodes() {
    let l = Level::L0;
    // The partition at Z 28 from X 66 to 108 passes the spawn chamber area; its cells within 4 of
    // (80, 18) are protected (Z 28 is 10 away, so they are walls) and the line at Z 120 is a wall.
    assert_eq!(at(l, 70, 66, 28), YELLOW_TERRACOTTA);
    assert_eq!(at(l, 100, 66, 120), YELLOW_TERRACOTTA);
    // No partition cell within 4 of a node: the partition X 122 Z 10..48 skips Z 38..46.
    assert_eq!(at(l, 122, 66, 30), YELLOW_TERRACOTTA);
    assert_eq!(at(l, 122, 66, 42), AIR);
}

#[test]
fn level37_new_checkpoints_stand_on_dry_floor() {
    let l = Level::L37;
    for (x, z) in geom::L37_CHECKPOINTS {
        let floor = at(l, x, 64, z);
        assert!(floor != AIR && floor != WATER, "floor at {x} {z}");
        assert_eq!(at(l, x, 65, z), AIR, "feet at {x} {z}");
        assert_eq!(at(l, x, 66, z), AIR, "head at {x} {z}");
    }
}

#[test]
fn nothing_is_built_east_of_level37() {
    let g = template().level(Level::L37);
    assert_eq!((g.width, g.length), (248, 208));
    for z in 0..g.length {
        assert!(g.column(247, z).iter().all(|&b| b == AIR), "X 247, Z {z}");
    }
}

#[test]
fn level37_water_is_closed_on_every_side() {
    let g = template().level(Level::L37);
    for x in 0..g.width {
        for z in 0..g.length {
            for y in g.min_y..g.min_y + g.height {
                if g.get(x, y, z) != WATER {
                    continue;
                }
                assert_ne!(g.get(x, y - 1, z), AIR, "water over air at {x} {y} {z}");
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    assert_ne!(
                        g.get(x + dx, y, z + dz),
                        AIR,
                        "water beside air at {x} {y} {z}"
                    );
                }
            }
        }
    }
}

/// Reality is the office alone: its wrong wall, no desk, a free spawn, and nothing built east of it
/// (the second room is gone).
#[test]
fn the_office_has_its_wrong_wall_and_nothing_stands_beside_it() {
    let t = template();
    assert_eq!(t.block_at(80, 66, geom::OFFICE_MAX_Z), YELLOW_TERRACOTTA);
    assert_ne!(t.block_at(78, 66, geom::OFFICE_MAX_Z), YELLOW_TERRACOTTA);
    for x in geom::OFFICE_MAX_X + 1..=geom::OFFICE_MAX_X + 24 {
        for z in geom::OFFICE_MIN_Z..=geom::OFFICE_MAX_Z {
            for y in geom::OFFICE_FLOOR_Y..=geom::OFFICE_CEILING_Y {
                assert_eq!(t.block_at(x, y, z), AIR, "a block at {x} {y} {z}");
            }
        }
    }
    let desks = |x1: i32, x2: i32| {
        let mut n = 0;
        for x in x1..=x2 {
            for z in geom::OFFICE_MIN_Z..=geom::OFFICE_MAX_Z {
                for y in geom::OFFICE_FLOOR_Y..geom::OFFICE_CEILING_Y {
                    let desk = crate::palette::kind(t.block_at(x, y, z)) == crate::palette::DESK_N;
                    n += usize::from(desk);
                }
            }
        }
        n
    };
    assert_eq!(
        desks(geom::OFFICE_MIN_X, geom::OFFICE_MAX_X),
        0,
        "no desk in the office"
    );
    for s in [geom::office_spawn()] {
        #[allow(clippy::cast_possible_truncation)]
        let (x, y, z) = (s.x.floor() as i32, s.y.floor() as i32, s.z.floor() as i32);
        assert_eq!(t.block_at(x, y + 1, z), AIR, "head room at {x} {y} {z}");
        assert_ne!(
            t.block_at(x, geom::OFFICE_FLOOR_Y, z),
            AIR,
            "floor at {x} {z}"
        );
    }
}

#[test]
fn the_builds_are_deterministic() {
    for level in Level::BUILT {
        let (a, b) = (build_level(level), build_level(level));
        assert!(a.cells == b.cells, "{level:?}");
    }
}

/// Every cell of a grid, as (local x, y, local z, block).
fn cells(g: &Grid) -> impl Iterator<Item = (i32, i32, i32, u8)> + '_ {
    (0..g.width).flat_map(move |x| {
        (0..g.length).flat_map(move |z| {
            (g.min_y..g.min_y + g.height).map(move |y| (x, y, z, g.get(x, y, z)))
        })
    })
}

/// Level 0 is the original game's build block for block, once the demo's own block is mapped back
/// (its floor). Levels 4 and 37 are not the original game's any more:
/// `level4_tests` and `level37_tests` hold their designs.
#[test]
fn the_levels_equal_the_javas_through_the_block_mapping() {
    for level in [Level::L0] {
        // The vents are the demo's own (`vents_tests`): the original game has none.
        let demo = build_level_with(
            level,
            &Look {
                vents: false,
                ..Look::DEMO
            },
        );
        let java = build_level_with(level, &Look::JAVA);
        let mut mapped = 0;
        for ((x, y, z, d), (_, _, _, j)) in cells(&demo).zip(cells(&java)) {
            // The hole's wall mass and the old gate's frame differ from the original game's.
            let gate = level == Level::L0
                && (162..=174).contains(&x)
                && (20..=28).contains(&z)
                && y > FLOOR_Y
                && y < geom::CEILING_Y;
            if level == Level::L0
                && outskirts::core_door(x, z)
                && y > FLOOR_Y
                && y < geom::CEILING_Y
            {
                assert_eq!(j, YELLOW_TERRACOTTA, "the original game's wall at {x} {y} {z}");
                assert_eq!(d, AIR, "the door at {x} {y} {z}");
                continue;
            }
            if gate {
                assert!(
                    j == YELLOW_TERRACOTTA || j == LODESTONE || j == AIR,
                    "the gate at {x} {y} {z}"
                );
                assert!(
                    d == YELLOW_TERRACOTTA || d == AIR,
                    "the hole at {x} {y} {z}"
                );
                continue;
            }
            // The original game's markers: the demo's stand in the outskirts.
            if level == Level::L0 && y == FLOOR_Y + 1 && geom::L0_JAVA_MARKERS.contains(&(x, z)) {
                assert_eq!((j, d), (LODESTONE, AIR), "the marker place {x} {z}");
                continue;
            }
            assert_eq!(java_block(level, d), j, "{level:?} at {x} {y} {z}");
            if d != j {
                mapped += 1;
            }
        }
        match level {
            Level::L0 => assert_eq!(mapped, 176 * 176, "Level 0's whole floor"),
            Level::L37 | Level::L4 | Level::L188 => unreachable!("their own designs"),
        }
    }
}

/// Each of the twenty retextured blocks shows only where its look belongs: a level's in that level
/// and the sections that take its look, reality's in the office, and Level 0's wall also in the
/// office's wrong wall, a fair hint. Two of Level 4's are never built: the lit exit sign and the
/// blinds are shown to a party by packets only (the world never changes while people play).
#[test]
fn each_retextured_block_has_one_role() {
    let t = template();
    let owner = |b: u8| RETEXTURES.iter().find(|r| r.block == b).map(|r| r.owner);
    for level in Level::BUILT {
        let mut seen = std::collections::HashSet::new();
        for (x, y, z, b) in cells(t.level(level)) {
            if let Some(o) = owner(b) {
                // The ducts' metal is every level's (`vents_tests` holds it to the ducts).
                assert!(
                    o == Owner::Level(level) || o == Owner::Ducts,
                    "{:?} in {level:?} at {x} {y} {z}",
                    describe(b)
                );
                seen.insert(b);
            }
        }
        for r in RETEXTURES.iter().filter(|r| r.owner == Owner::Level(level)) {
            if matches!(r.block, EXIT_SIGN_LIT | BLINDS) {
                assert!(!seen.contains(&r.block), "{} is packets only", r.texture);
                continue;
            }
            assert!(
                seen.contains(&r.block),
                "{} never shows in {level:?}",
                r.texture
            );
        }
    }
    for g in t.grids() {
        for (x, y, z, b) in cells(g) {
            assert!(
                !matches!(b, EXIT_SIGN_LIT | BLINDS),
                "{:?} is built at {x} {y} {z}",
                describe(b)
            );
        }
    }
    let office = &t.office;
    let mut seen = std::collections::HashSet::new();
    for (x, y, z, b) in cells(office) {
        match owner(b) {
            None => {}
            Some(Owner::Reality) => {
                seen.insert(b);
            }
            Some(_) => {
                let wx = x + office.origin_x;
                let wz = z + office.origin_z;
                let wrong_wall = b == YELLOW_TERRACOTTA
                    && wz == geom::OFFICE_MAX_Z
                    && (geom::OFFICE_GLITCH_MIN_X..=geom::OFFICE_GLITCH_MAX_X).contains(&wx);
                assert!(
                    wrong_wall,
                    "{:?} in the office at {wx} {y} {wz}",
                    describe(b)
                );
            }
        }
    }
    assert_eq!(seen.len(), 3, "reality shows its three blocks");
    assert_eq!(
        RETEXTURES.len(),
        43,
        "twenty-two, the city's twenty and the ducts' metal"
    );
    assert!(
        Level::BUILT
            .iter()
            .all(|&l| cells(t.level(l)).any(|c| c.3 == VENT_DUCT)),
        "every level has a duct"
    );
    // A section shows only the blocks of the level it belongs to.
    for section in geom::Section::ALL {
        let level = section_look(section);
        for (x, y, z, b) in cells(t.section(section)) {
            if let Some(o) = owner(b) {
                assert_eq!(
                    o,
                    Owner::Level(level),
                    "{:?} in {section:?} at {x} {y} {z}",
                    describe(b)
                );
            }
        }
    }
}

/// The level whose look a section takes.
fn section_look(section: geom::Section) -> Level {
    match section {
        geom::Section::EchoMaze => Level::L0,
    }
}

/// Design 5.2: the Echo Maze in Level 0's blocks with no light; walls where the maze has
/// none. No lever any more, a pit is the way on.
#[test]
fn the_echo_maze_is_built_from_its_layout() {
    use crate::echo_maze::{BOX, Maze, pit_at, pit_lamp_at};
    let g = template().section(geom::Section::EchoMaze);
    assert_eq!(
        (g.origin_x, g.origin_z, g.width, g.length),
        (192, 80, 48, 48)
    );
    let maze = Maze::carve();
    for x in BOX[0]..=BOX[2] {
        for z in BOX[1]..=BOX[3] {
            let (lx, lz) = (x - g.origin_x, z - g.origin_z);
            // The floor is open over a pit, and the pit room's lamp is in the ceiling.
            let floor = if pit_at(x, z) { AIR } else { YELLOW_CONCRETE };
            let ceiling = if pit_lamp_at(x, z) {
                OCHRE_FROGLIGHT
            } else {
                YELLOW_WOOL
            };
            assert_eq!(g.get(lx, 64, lz), floor, "floor {x} {z}");
            assert_eq!(g.get(lx, 72, lz), ceiling, "ceiling {x} {z}");
            let want = if maze.open(x, z) {
                AIR
            } else {
                YELLOW_TERRACOTTA
            };
            assert_eq!(g.get(lx, 66, lz), want, "at {x} {z}");
        }
    }
    assert!(
        cells(g).all(|(_, _, _, b)| kind(b) != LEVER_N),
        "no lever in the Dark"
    );
    let lights = [OCHRE_FROGLIGHT, SEA_LANTERN, GLOWSTONE, REDSTONE_LAMP];
    assert!(
        cells(g).all(|(x, _, z, b)| !lights.contains(&b) || pit_lamp_at(x + 192, z + 80)),
        "no light but the pit room's lamp"
    );
}

/// A measurement: `cargo test --release --lib -- --ignored --nocapture measure_build`.
#[test]
#[ignore = "measurement, run by hand"]
fn measure_build() {
    let start = std::time::Instant::now();
    let t = Template::build();
    let built = start.elapsed();
    for level in Level::BUILT {
        println!("{level:?}: {} non-air blocks", t.level(level).solid_count());
    }
    println!("office: {} non-air blocks", t.office.solid_count());
    println!("build of all levels: {built:?}");
}

// ------------------------------------------------------------------ sight lines

/// The longest straight line along X and along Z of each grid, in blocks.
const SIGHT_LINES: [(&str, i32, i32); 5] = [
    ("the office", 13, 9),
    ("Level 0", 92, 174),
    ("the Echo Maze", 20, 20),
    ("Level 37", 152, 139),
    ("Level 4", 97, 97),
];

/// A block a player's eye sees through at head height: air, water and the thin or clear blocks.
fn see_through(block: u8) -> bool {
    let thin = matches!(
        kind(block),
        AIR | WATER
            | COBWEB
            | IRON_BARS
            | BLACK_STAINED_GLASS_PANE
            | BLACK_STAINED_GLASS
            | LIGHT_BLUE_STAINED_GLASS
            | GLASS
            | IRON_TRAPDOOR
            | QUARTZ_SLAB_BOTTOM
            | OAK_SLAB
            | CAULDRON
            | TABLE_TOP
            | PARTITION_TOP
            | WORKTOP
            | TASK_CHAIR_N
            | COMPUTER_N
    );
    // Levers, desks, chairs and white panes, whose palette entries run from the levers up.
    thin || (LEVER_N..IRON_BARS_EW).contains(&block)
}

/// Eye height over the floor every level and section shares.
const EYE_Y: i32 = FLOOR_Y + 2;

/// A cell a player can stand in and look along: clear at eye height, with something under and over
/// it, so that the void around a level does not count.
fn inside(g: &Grid, x: i32, z: i32) -> bool {
    let top = g.min_y + g.height;
    x >= 0
        && z >= 0
        && x < g.width
        && z < g.length
        && see_through(g.get(x, EYE_Y, z))
        && (EYE_Y + 1..top).any(|y| g.get(x, y, z) != AIR)
        && (g.min_y..EYE_Y).any(|y| g.get(x, y, z) != AIR)
}

/// The maximal straight runs of a grid along X (`along_x`) or Z, in world coordinates:
/// (the other coordinate, first block, last block).
fn runs(g: &Grid, along_x: bool) -> Vec<(i32, i32, i32)> {
    let (rows, length) = if along_x {
        (g.length, g.width)
    } else {
        (g.width, g.length)
    };
    let (row0, at0) = if along_x {
        (g.origin_z, g.origin_x)
    } else {
        (g.origin_x, g.origin_z)
    };
    let mut out = Vec::new();
    for row in 0..rows {
        let mut start = None;
        for at in 0..=length {
            let open = at < length
                && if along_x {
                    inside(g, at, row)
                } else {
                    inside(g, row, at)
                };
            match (open, start) {
                (true, None) => start = Some(at),
                (false, Some(s)) => {
                    out.push((row0 + row, at0 + s, at0 + at - 1));
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// Every grid with its name, in the order of the main path.
fn named_grids() -> Vec<(&'static str, &'static Grid)> {
    let t = template();
    vec![
        ("the office", &t.office),
        ("Level 0", t.level(Level::L0)),
        ("the Echo Maze", t.section(Section::EchoMaze)),
        ("Level 37", t.level(Level::L37)),
        ("Level 4", t.level(Level::L4)),
    ]
}

/// The longest straight sight line of each level and section along its axes, against the game
/// server's view distance: what lies further is not on the client, and nothing does at 11 chunks. Print the list with
/// `cargo test --lib -- --nocapture the_longest_straight_sight_lines`. A change of the geometry that
/// moves a number shows up here, on purpose.
#[test]
fn the_longest_straight_sight_lines() {
    const CHUNKS_5: i32 = 80;
    let mut table = Vec::new();
    for (name, g) in named_grids() {
        let longest = |along_x| {
            runs(g, along_x)
                .into_iter()
                .map(|(_, a, b)| b - a + 1)
                .max()
                .unwrap_or(0)
        };
        let (x, z) = (longest(true), longest(false));
        println!("{name}: longest along X {x} blocks, along Z {z} blocks");
        for (along_x, axis, other) in [(true, "X", "Z"), (false, "Z", "X")] {
            // Rows of one corridor with the same ends, together.
            let mut over: Vec<(i32, i32, i32, i32)> = Vec::new();
            let mut rows: Vec<_> = runs(g, along_x)
                .into_iter()
                .filter(|(_, a, b)| b - a + 1 > CHUNKS_5)
                .collect();
            rows.sort_by_key(|r| (r.1, r.2, r.0));
            for (row, a, b) in rows {
                match over.last_mut() {
                    Some(last) if last.1 == a && last.2 == b && last.3 + 1 == row => last.3 = row,
                    _ => over.push((row, a, b, row)),
                }
            }
            for (from, a, b, to) in over {
                println!(
                    "  over 80: {} blocks along {axis}, {axis} {a}..{b}, {other} {from}..{to}",
                    b - a + 1
                );
            }
        }
        table.push((name, x, z));
    }
    assert_eq!(table, SIGHT_LINES);
}

/// A measurement, any direction, not only along the axes:
/// `cargo test --release --lib -- --ignored --nocapture measure_sight_lines`.
#[test]
#[ignore = "measurement, run by hand"]
fn measure_sight_lines_any_direction() {
    for (name, g) in named_grids() {
        let (w, l) = (f64::from(g.width), f64::from(g.length));
        let reach = w.hypot(l);
        let mut best = (0.0_f64, 0_i32, (0.0, 0.0), (0.0, 0.0));
        for degrees in 0..180 {
            let (dz, dx) = f64::from(degrees).to_radians().sin_cos();
            // One ray per block across the box, sideways to its direction.
            let mut side = -reach;
            while side <= reach {
                let (cx, cz) = (w / 2.0 - dz * side, l / 2.0 + dx * side);
                let mut start = None;
                let mut t = -reach;
                while t <= reach {
                    let (x, z) = (cx + dx * t, cz + dz * t);
                    #[allow(clippy::cast_possible_truncation)]
                    let open = inside(g, x.floor() as i32, z.floor() as i32);
                    match (open, start) {
                        (true, None) => start = Some(t),
                        (false, Some(s)) => {
                            let length: f64 = t - s;
                            if length > best.0 {
                                let world = |at: f64| {
                                    (
                                        f64::from(g.origin_x) + cx + dx * at,
                                        f64::from(g.origin_z) + cz + dz * at,
                                    )
                                };
                                best = (length, degrees, world(s), world(t));
                            }
                            start = None;
                        }
                        _ => {}
                    }
                    t += 0.25;
                }
                side += 1.0;
            }
        }
        println!(
            "{name}: {:.0} blocks at {} degrees, from ({:.0}, {:.0}) to ({:.0}, {:.0})",
            best.0, best.1, best.2.0, best.2.1, best.3.0, best.3.1
        );
    }
}

/// The walkable map of the whole world, for tools that drive test players through the real
/// layout. Writes one line per Z to the file `BACKROOMS_GRID_OUT` names: `#` blocked at feet or
/// head height, `.` dry floor, `_` carpet, `w` clean water, `d` dirty water, a space nothing to
/// stand on. Then the blocks around Level 0's rift, by name.
#[test]
#[ignore = "a tool, not a check"]
fn dump_walk_grid() {
    let Ok(out) = std::env::var("BACKROOMS_GRID_OUT") else {
        return;
    };
    let t = template();
    let mut text = String::from("x0=-215 z0=-340 x1=759 z1=279\n");
    for z in -340..=279 {
        for x in -215..=759 {
            let (below, feet, head) = (
                kind(t.block_at(x, 64, z)),
                kind(t.block_at(x, 65, z)),
                kind(t.block_at(x, 66, z)),
            );
            // An open door (the Manila Room's) is walked through as air.
            let open = |b: u8| if passable(b) { AIR } else { b };
            text.push(match (below, open(feet), open(head)) {
                (WATER, AIR, AIR) if geom::is_l37_dangerous_water(x, 64, z) => 'd',
                (WATER, AIR, AIR) => 'w',
                (AIR, AIR, AIR) => ' ',
                (_, AIR, AIR) => '.',
                _ => '#',
            });
        }
        text.push('\n');
    }
    for y in 64..=72 {
        for z in 17..=31 {
            for x in 158..=170 {
                let name = describe(t.block_at(x, y, z)).map_or("?", |d| d.0);
                text.push_str(&format!("rift {x} {y} {z} {name}\n"));
            }
        }
    }
    std::fs::write(out, text).unwrap();
}

/// The block table: every block of every place, how many, and whether the server
/// pack draws it with one of the demo's textures. Print it with
/// `cargo test --lib -- --ignored --nocapture print_block_table`.
#[test]
#[ignore = "a tool, not a check"]
fn print_block_table() {
    for (name, g) in named_grids() {
        let mut counts = std::collections::BTreeMap::new();
        for (_, _, _, b) in cells(g) {
            if b != AIR {
                *counts.entry(kind(b)).or_insert(0_usize) += 1;
            }
        }
        let mut rows: Vec<_> = counts.into_iter().collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        println!("## {name}");
        for (b, n) in rows {
            let texture = RETEXTURES
                .iter()
                .find(|r| r.block == b)
                .map_or("vanilla", |r| r.texture);
            println!("| {} | {n} | {texture} |", describe(b).map_or("?", |d| d.0));
        }
    }
}

/// Reality (the office) has the custom look, like every level: its floor, walls
/// and ceiling are drawn with the pack's textures (reality's colours of Level 0's own), and only
/// the furniture and the lights are plain vanilla blocks.
#[test]
fn reality_has_the_custom_look() {
    let t = template();
    let furniture = [BOOKSHELF, DESK_N, CHAIR_N, SEA_LANTERN];
    for (x, y, z, b) in cells(&t.office) {
        if b == AIR || furniture.contains(&kind(b)) {
            continue;
        }
        assert!(
            RETEXTURES.iter().any(|r| r.block == b),
            "{:?} at {} {y} {} is plain vanilla",
            describe(b),
            x + t.office.origin_x,
            z + t.office.origin_z
        );
    }
}

/// Wherever a player stands at a place's start, the floor under him, the ceiling over him and the
/// walls around him are drawn with the pack's textures.
#[test]
fn every_start_stands_on_retextured_floor_under_a_retextured_ceiling() {
    let t = template();
    let retextured = |b: u8| RETEXTURES.iter().any(|r| r.block == b);
    let mut starts = vec![("the office", geom::office_spawn())];
    // Level 188 is no template: its spawn has its own test (`geom`).
    starts.extend(Level::BUILT.map(|l| ("a level", geom::level_spawn(l))));
    starts.extend(geom::Section::ALL.map(|s| ("a section", s.entry())));
    for (name, s) in starts {
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (s.x.floor() as i32, s.z.floor() as i32);
        let floor = (BUILD_MIN_Y..s.y.floor() as i32)
            .rev()
            .map(|y| t.block_at(x, y, z))
            .find(|b| *b != AIR)
            .unwrap();
        let ceiling = (s.y.floor() as i32 + 1..=BUILD_MAX_Y)
            .map(|y| t.block_at(x, y, z))
            .find(|b| *b != AIR)
            .unwrap();
        assert!(
            retextured(floor),
            "{name} {s:?}: floor {:?}",
            describe(floor)
        );
        assert!(
            retextured(ceiling)
                || kind(ceiling) == SEA_LANTERN
                || ceiling == OCHRE_FROGLIGHT
                || ceiling == PEARLESCENT_FROGLIGHT,
            "{name} {s:?}: ceiling {:?}",
            describe(ceiling)
        );
        // The walls around him, one each way; windows and furniture may stand in some of them.
        let walls: Vec<u8> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .filter_map(|(dx, dz)| {
                (1..60)
                    .map(|d| t.block_at(x + dx * d, s.y.floor() as i32 + 1, z + dz * d))
                    .find(|b| *b != AIR)
            })
            .collect();
        assert!(
            walls.iter().any(|b| retextured(*b)),
            "{name} {s:?}: walls {:?}",
            walls.iter().map(|b| describe(*b)).collect::<Vec<_>>()
        );
    }
}

/// The core (the original level) opens into the outskirts through doorways in its west, north and
/// south walls, the full height of the wall; the original game's build keeps them walled.
#[test]
fn the_core_opens_into_the_outskirts() {
    use super::outskirts::{CORE_DOORS, core_door};
    let demo = build_level(Level::L0);
    let java = build_level_with(Level::L0, &Look::JAVA);
    let mut doors = 0;
    for x in 0..176 {
        for z in 0..176 {
            if !core_door(x, z) {
                continue;
            }
            doors += 1;
            for y in FLOOR_Y + 1..geom::CEILING_Y {
                assert_eq!(demo.get(x, y, z), AIR, "the door at {x} {y} {z}");
                assert_eq!(
                    java.get(x, y, z),
                    YELLOW_TERRACOTTA,
                    "the original game's wall at {x} {y} {z}"
                );
            }
            assert_ne!(demo.get(x, FLOOR_Y, z), AIR);
        }
    }
    assert_eq!(doors, 3 * CORE_DOORS.len());
}

/// Every juice barrel stands where `juice::stations` says, on the floor of its stop, beside a floor
/// a player walks on, in a corner or a dead end: taking its block out of the walkable floor cuts no
/// other walkable block off. Level 4 has no barrels: its stations are the water coolers
/// (a cauldron) and the vending machines (their lower block).
#[test]
fn every_juice_barrel_is_reached_and_off_the_way() {
    use std::collections::{HashSet, VecDeque};
    let t = template();
    for s in crate::juice::stations() {
        let (x, y, z) = s.pos;
        if geom::level_at(x, z) == Some(Level::L4) {
            assert!(
                matches!(t.block_at(x, y, z), CAULDRON | VENDING_BOTTOM),
                "{s:?}"
            );
        } else {
            assert_eq!(t.block_at(x, y, z), BARREL, "{s:?}");
        }
        assert_ne!(t.block_at(x, y - 1, z), AIR, "{s:?} stands on the floor");
        // The floor of its stop round it, walked on foot or swum (Level 37's pools).
        let free = |x: i32, z: i32| {
            let feet = t.block_at(x, FLOOR_Y + 1, z);
            let below = t.block_at(x, FLOOR_Y, z);
            feet == AIR && t.block_at(x, FLOOR_Y + 2, z) == AIR && below != AIR
        };
        let start = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dz)| (x + dx, z + dz))
            .find(|&(nx, nz)| free(nx, nz) && t.block_at(nx, FLOOR_Y, nz) != WATER);
        let Some(start) = start else {
            panic!("{s:?}: no dry floor beside it");
        };
        let flood = |barrel: bool| {
            let mut seen = HashSet::from([start]);
            let mut queue = VecDeque::from([start]);
            while let Some((cx, cz)) = queue.pop_front() {
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let n = (cx + dx, cz + dz);
                    let blocked = barrel && n == (x, z);
                    if (cx - x).abs() <= 40
                        && (cz - z).abs() <= 40
                        && !blocked
                        && (free(n.0, n.1) || n == (x, z) && !barrel)
                        && seen.insert(n)
                    {
                        queue.push_back(n);
                    }
                }
            }
            seen
        };
        let (with, without) = (flood(true), flood(false));
        assert_eq!(with.len() + 1, without.len(), "{s:?} cuts a place off");
    }
}

/// Every boat dock slot is real water in the BUILT Level 37 (the Arrival Hall's round pool,
/// `geom::L37_ROUND_POOL`), with air above for the boat, on the slot and the four blocks beside it;
/// the builder and `geom`'s water map are the same map, so this and
/// `boats::tests::every_dock_slot_is_clean_water_with_room_for_a_boat` cannot differ.
#[test]
fn every_dock_slot_is_built_water_with_air_above() {
    let l = Level::L37;
    for n in 0..crate::boats::DOCK_SLOTS {
        let spot = crate::boats::dock(n);
        #[allow(clippy::cast_possible_truncation)]
        let (x, z) = (
            spot.x.floor() as i32 - l.min_x(),
            spot.z.floor() as i32 - l.min_z(),
        );
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (bx, bz) = (x + dx, z + dz);
            assert_eq!(at(l, bx, FLOOR_Y, bz), WATER, "{n}: {bx},{bz} surface");
            assert_eq!(at(l, bx, FLOOR_Y - 1, bz), WATER, "{n}: {bx},{bz} depth 2");
            assert_eq!(at(l, bx, FLOOR_Y + 1, bz), AIR, "{n}: {bx},{bz} room");
            assert_eq!(at(l, bx, FLOOR_Y + 2, bz), AIR, "{n}: {bx},{bz} room");
        }
    }
}

// ---------------------------------------------------------------- Level 0's changes

/// The pit room at the end of the Dark: nine pits of 2 x 2 in a grid of 3 x 3 with one
/// block of carpet between them and round them; a pit is open from the carpet's height down to
/// one above its bottom, far below the height a fall is caught at, and black from one block under
/// the carpet down; the room's one lamp is the only light of the Dark.
#[test]
fn the_pit_room_is_built_as_designed() {
    use crate::echo_maze::{
        BOX, PIT_BOTTOM_Y, PIT_LAMP, PIT_ROOM, PITS, in_pit_room, pit_at, pit_lamp_at,
    };
    let g = template().section(geom::Section::EchoMaze);
    let at = |x: i32, y: i32, z: i32| g.get(x - g.origin_x, y, z - g.origin_z);
    assert_eq!(
        g.min_y, PIT_BOTTOM_Y,
        "the Dark's grid reaches down to the pits' bottom"
    );
    assert_eq!(PIT_ROOM, [228, 116, BOX[2], BOX[3]]);
    let want: Vec<(i32, i32)> = [118, 121, 124]
        .into_iter()
        .flat_map(|z| [230, 233, 236].into_iter().map(move |x| (x, z)))
        .collect();
    assert_eq!(PITS.to_vec(), want);
    assert!(
        f64::from(PIT_BOTTOM_Y) + 8.0 <= geom::FALL_RESCUE_Y,
        "a fall never lands"
    );
    let mut pit_columns = 0;
    for x in PIT_ROOM[0] + 1..PIT_ROOM[2] {
        for z in PIT_ROOM[1] + 1..PIT_ROOM[3] {
            assert!(in_pit_room(x, z));
            if pit_at(x, z) {
                pit_columns += 1;
                assert_eq!(at(x, PIT_BOTTOM_Y, z), BLACK_WOOL, "bottom {x} {z}");
                for y in PIT_BOTTOM_Y + 1..geom::CEILING_Y {
                    assert_eq!(at(x, y, z), AIR, "the pit is open at {x} {y} {z}");
                }
            } else {
                assert_eq!(at(x, FLOOR_Y, z), YELLOW_CONCRETE, "carpet {x} {z}");
                for y in PIT_BOTTOM_Y..FLOOR_Y {
                    assert_eq!(at(x, y, z), BLACK_WOOL, "black at {x} {y} {z}");
                }
                assert_eq!(at(x, FLOOR_Y + 1, z), AIR, "{x} {z}");
            }
            let top = at(x, geom::CEILING_Y, z);
            if pit_lamp_at(x, z) {
                assert_eq!(top, OCHRE_FROGLIGHT, "lamp {x} {z}");
            } else {
                assert_eq!(top, YELLOW_WOOL, "ceiling {x} {z}");
            }
        }
    }
    assert_eq!(pit_columns, 36);
    assert_eq!(PIT_LAMP, (233, 121), "over the middle pit");
    // One block of carpet between two pits and round them: no pit touches a wall or another pit.
    for &(px, pz) in &PITS {
        for (dx, dz) in [(-1, 0), (2, 0), (0, -1), (0, 2), (-1, -1), (2, 2)] {
            let (x, z) = (px + dx, pz + dz);
            assert!(
                in_pit_room(x, z) && !pit_at(x, z),
                "{x} {z} beside the pit {px} {pz}"
            );
        }
    }
    // The room's east and south walls are the Dark's outer wall, whole.
    for i in PIT_ROOM[1]..=PIT_ROOM[3] {
        for y in FLOOR_Y + 1..geom::CEILING_Y {
            assert_eq!(at(PIT_ROOM[2], y, i), YELLOW_TERRACOTTA);
            assert_eq!(
                at(i - PIT_ROOM[1] + PIT_ROOM[0], y, PIT_ROOM[3]),
                YELLOW_TERRACOTTA
            );
        }
    }
    // The only light blocks of the Dark are the lamp's four.
    let lights = [
        OCHRE_FROGLIGHT,
        SEA_LANTERN,
        GLOWSTONE,
        REDSTONE_LAMP_LIT,
        LIGHT_7,
    ];
    assert_eq!(cells(g).filter(|c| lights.contains(&c.3)).count(), 4);
    // Under the floor a pit is closed in: its air touches nothing but black wool and the carpet
    // of its rim, so no light and no sky comes in from below or from the side.
    for &(px, pz) in &PITS {
        for x in px - 1..=px + 2 {
            for z in pz - 1..=pz + 2 {
                if pit_at(x, z) {
                    continue;
                }
                for y in PIT_BOTTOM_Y..=FLOOR_Y {
                    assert_ne!(at(x, y, z), AIR, "the pit {px} {pz} leaks at {x} {y} {z}");
                }
            }
        }
    }
}

/// On foot from the Dark's entry, every column of the maze and every carpet column of
/// the pit room is reached, no walk leaves the Dark, and the only way down is a pit.
#[test]
fn the_pit_room_is_reached_from_the_darks_entry() {
    use crate::echo_maze::{BOX, ENTRY, Maze, in_pit_room, pit_at};
    use std::collections::{HashSet, VecDeque};
    let g = template().section(geom::Section::EchoMaze);
    let at = |x: i32, y: i32, z: i32| g.get(x - g.origin_x, y, z - g.origin_z);
    let free = |x: i32, z: i32| {
        at(x, FLOOR_Y, z) != AIR
            && passable(kind_free(at(x, FLOOR_Y + 1, z)))
            && passable(kind_free(at(x, FLOOR_Y + 2, z)))
    };
    #[allow(clippy::cast_possible_truncation)]
    let start = (ENTRY.0.floor() as i32, ENTRY.2.floor() as i32);
    assert!(free(start.0, start.1));
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, z)) = queue.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (x + dx, z + dz);
            if free(n.0, n.1) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    let maze = Maze::carve();
    let (mut carpet, mut holes) = (0, 0);
    for x in BOX[0]..=BOX[2] {
        for z in BOX[1]..=BOX[3] {
            let edge = x == BOX[0] || x == BOX[2] || z == BOX[1] || z == BOX[3];
            if edge {
                assert!(!seen.contains(&(x, z)), "a walk leaves the Dark at {x} {z}");
                assert_eq!(
                    at(x, FLOOR_Y + 1, z),
                    YELLOW_TERRACOTTA,
                    "outer wall {x} {z}"
                );
                assert_eq!(
                    at(x, FLOOR_Y + 2, z),
                    YELLOW_TERRACOTTA,
                    "outer wall {x} {z}"
                );
            }
            if at(x, FLOOR_Y, z) == AIR {
                holes += 1;
                assert!(pit_at(x, z), "the floor is open at {x} {z}");
            } else if maze.open(x, z) && at(x, FLOOR_Y + 1, z) != BARREL {
                assert!(seen.contains(&(x, z)), "{x} {z} is not reached");
                carpet += usize::from(in_pit_room(x, z));
            }
        }
    }
    assert_eq!((carpet, holes), (64, 36));
}

/// A lever is in nobody's way (the test's walk goes past it as the game's players do).
fn kind_free(block: u8) -> u8 {
    if kind(block) == LEVER_N { AIR } else { block }
}

/// The Dark is the same every time it is built.
#[test]
fn the_dark_builds_the_same_twice() {
    let again = sections::build(geom::Section::EchoMaze);
    assert!(again.cells == template().section(geom::Section::EchoMaze).cells);
}

/// Every block of the pit room is a function of its position: a chunk built alone
/// (the generator's fills of that chunk only) holds exactly the blocks the whole build has there,
/// from under the pits' bottom to over the ceiling. So is every block of the two boxes of the
/// outskirts where the Arches and the Pillar Hall once stood.
#[test]
fn a_chunk_built_alone_equals_the_whole_in_the_new_places() {
    use crate::echo_maze::{PIT_BOTTOM_Y, PIT_ROOM};
    const ARCHES: [i32; 4] = [-161, 49, -133, 77];
    const PILLAR_HALL: [i32; 4] = [70, -105, 98, -77];
    let t = template();
    let mut chunks = 0;
    for b in [ARCHES, PILLAR_HALL, PIT_ROOM] {
        for cx in b[0].div_euclid(16)..=b[2].div_euclid(16) {
            for cz in b[1].div_euclid(16)..=b[3].div_euclid(16) {
                chunks += 1;
                let mut got = std::collections::HashMap::new();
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
                        for y in PIT_BOTTOM_Y - 4..=geom::BUILD_MAX_Y + 4 {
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
    }
    assert_eq!(chunks, 6 + 9 + 1);
}

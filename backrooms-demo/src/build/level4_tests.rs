//! Level 4, the office: the tests its design asks of the build (`design/level-4.md`,
//! "Tests the build must pass"), on the built grid.

use std::collections::{HashSet, VecDeque};

use super::level4::{CANTEEN_TABLES, COPY_ROOM_TABLE, CUBICLE_ROWS, CUBICLE_X, TABLE_SPAN};
use super::*;
use crate::geom::{
    self, FLOOR_Y, Face, L4_CEILING_Y, L4_EXITS, L4_HALL_FLOOR, L4_PLATE, L4_STAIR,
    L4_UPPER_CEILING_Y, L4_UPPER_FLOOR_Y,
};
use crate::palette::*;

type Cell = (i32, i32, i32);

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

fn grid() -> &'static Grid {
    template().level(Level::L4)
}

/// Every cell of the grid: (local x, y, local z, block).
fn cells(g: &Grid) -> impl Iterator<Item = (i32, i32, i32, u8)> + '_ {
    (0..g.width).flat_map(move |x| {
        (0..g.length).flat_map(move |z| {
            (g.min_y..g.min_y + g.height).map(move |y| (x, y, z, g.get(x, y, z)))
        })
    })
}

fn boxed(b: [i32; 4]) -> impl Iterator<Item = (i32, i32)> {
    (b[0]..=b[2]).flat_map(move |x| (b[1]..=b[3]).map(move |z| (x, z)))
}

fn within(b: [i32; 4], x: i32, z: i32) -> bool {
    x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3]
}

/// A player stands with his feet in this cell: a block under it, air for his body.
fn stands(g: &Grid, (x, y, z): Cell) -> bool {
    g.get(x, y - 1, z) != AIR && g.get(x, y, z) == AIR && g.get(x, y + 1, z) == AIR
}

/// Every cell a player reaches on foot from `start`: a step or a jump one block up, a drop of at
/// most three, never through a block.
fn walk(g: &Grid, start: Cell) -> HashSet<Cell> {
    assert!(stands(g, start), "nobody stands at {start:?}");
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            let next = (y - 3..=y + 1).rev().find(|&ny| {
                stands(g, (nx, ny, nz))
                    && if ny > y {
                        g.get(x, y + 2, z) == AIR
                    } else {
                        (ny..=y + 1).all(|c| g.get(nx, c, nz) == AIR)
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

/// The air joined to `start`, never leaving the grid's box.
fn air(g: &Grid, start: Cell) -> HashSet<Cell> {
    assert_eq!(g.get(start.0, start.1, start.2), AIR, "{start:?}");
    let top = g.min_y + g.height - 1;
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dy, dz) in [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let n = (x + dx, y + dy, z + dz);
            let inside = n.0 >= 0
                && n.0 < g.width
                && n.2 >= 0
                && n.2 < g.length
                && n.1 >= g.min_y
                && n.1 <= top;
            if inside && g.get(n.0, n.1, n.2) == AIR && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    seen
}

/// Whether an air cell lies on the grid's own side: past it is the void.
fn at_the_edge(g: &Grid, (x, y, z): Cell) -> bool {
    x == 0
        || z == 0
        || x == g.width - 1
        || z == g.length - 1
        || y == g.min_y
        || y == g.min_y + g.height - 1
}

fn lift() -> Cell {
    let s = geom::level_spawn(Level::L4);
    #[allow(clippy::cast_possible_truncation)]
    (
        s.x.floor() as i32 - Level::L4.min_x(),
        s.y.floor() as i32,
        s.z.floor() as i32 - Level::L4.min_z(),
    )
}

fn stair_foot() -> Cell {
    geom::L4_CHECKPOINTS[1]
}

fn from_the_lift() -> &'static HashSet<Cell> {
    static W: std::sync::OnceLock<HashSet<Cell>> = std::sync::OnceLock::new();
    W.get_or_init(|| walk(grid(), lift()))
}

fn from_the_stairs_foot() -> &'static HashSet<Cell> {
    static W: std::sync::OnceLock<HashSet<Cell>> = std::sync::OnceLock::new();
    W.get_or_init(|| walk(grid(), stair_foot()))
}

/// The nine cells of the skywalk's mouth.
fn mouth() -> HashSet<Cell> {
    let (z, y) = (geom::L4_MOUTH_Z, geom::L4_MOUTH_Y);
    (z[0]..=z[1])
        .flat_map(|z| (y[0]..=y[1]).map(move |y| (geom::L4_MOUTH_X, y, z)))
        .collect()
}

/// Closed to the void: no opening in floor, walls or ceiling except the skywalk's mouth. The air
/// of the lower floor touches the grid's side nowhere; neither does a dark lobby's; the air of the
/// stair and the upper floor does so in the mouth's nine cells only.
#[test]
fn level4_is_closed_to_the_void_but_for_the_skywalks_mouth() {
    let g = grid();
    let low = air(g, lift());
    assert!(
        !low.iter().any(|c| at_the_edge(g, *c)),
        "the lower floor leaks"
    );
    assert!(
        low.iter().all(|c| c.1 > FLOOR_Y && c.1 < L4_CEILING_Y),
        "the lower floor's air stays between its carpet and its ceiling"
    );
    for e in L4_EXITS {
        let lobby = air(g, (e.lobby[0], FLOOR_Y + 1, e.lobby[1]));
        assert_eq!(lobby.len(), 4 * 3 * 4, "{e:?}: a lobby is 4 by 3, 4 high");
        assert!(!lobby.iter().any(|c| at_the_edge(g, *c)), "{e:?} leaks");
    }
    let high = air(g, stair_foot());
    let edge: HashSet<Cell> = high
        .iter()
        .copied()
        .filter(|c| at_the_edge(g, *c))
        .collect();
    assert_eq!(edge, mouth(), "the only opening is the skywalk's mouth");
    assert!(
        low.is_disjoint(&high),
        "the stair is sealed from the lower floor"
    );
    // Nothing of the level stands outside its box's heights or under its carpet.
    for (x, y, z, b) in cells(g) {
        if b != AIR {
            assert!(
                (FLOOR_Y..=L4_UPPER_CEILING_Y).contains(&y),
                "{:?} at {x} {y} {z}",
                describe(b)
            );
        }
    }
}

/// From the lift, a walk on foot reaches every floor block of the lower floor outside the four dark
/// lobbies and the stair: no sealed room.
#[test]
fn level4_lower_floor_is_all_reached_on_foot_from_the_lift() {
    let g = grid();
    let reached = from_the_lift();
    let mut floor = 0;
    for x in 0..g.width {
        for z in 0..g.length {
            let cell = (x, FLOOR_Y + 1, z);
            if !stands(g, cell) {
                continue;
            }
            // The dead lift's car is reached by its vent only (`vents_tests`).
            let dark = within(L4_STAIR, x, z)
                || L4_EXITS.iter().any(|e| within(e.lobby, x, z))
                || within(vents::L4_CAR, x, z);
            assert_eq!(reached.contains(&cell), !dark, "floor at {x} {z}");
            floor += usize::from(!dark);
        }
    }
    assert!(floor > 30_000, "{floor} floor blocks");
    // Each part is among them: the lobby, the copy room, the ring, each arm's end, each field, the
    // camp's room.
    for (x, z) in [
        (112, 112),
        (112, 97),
        (93, 86),
        (17, 103),
        (202, 104),
        (111, 9),
        (112, 198),
        (41, 41),
        (170, 40),
        (40, 170),
        (150, 170),
        (155, 34),
    ] {
        assert!(reached.contains(&(x, FLOOR_Y + 1, z)), "{x} {z}");
    }
    assert!(
        reached.iter().all(|c| c.1 < L4_CEILING_Y),
        "nobody climbs out of the lower floor"
    );
}

/// Every juice station is what it looks like and has a free floor block beside it that the walk
/// from the lift reaches. No barrel anywhere.
#[test]
fn level4_every_station_has_a_reached_floor_block_beside_it() {
    let g = grid();
    let reached = from_the_lift();
    for (x, z, what) in geom::L4_STATIONS {
        let (lower, upper) = match what {
            geom::L4Station::Cooler => (CAULDRON, LIGHT_BLUE_STAINED_GLASS),
            geom::L4Station::Machine => (VENDING_BOTTOM, VENDING_TOP),
        };
        assert_eq!(g.get(x, FLOOR_Y + 1, z), lower, "{x} {z}");
        assert_eq!(g.get(x, FLOOR_Y + 2, z), upper, "{x} {z}");
        assert!(
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dz)| reached.contains(&(x + dx, FLOOR_Y + 1, z + dz))),
            "nobody reaches the station at {x} {z}"
        );
    }
    let coolers = geom::L4_STATIONS
        .iter()
        .filter(|s| s.2 == geom::L4Station::Cooler)
        .count();
    assert_eq!((coolers, geom::L4_STATIONS.len()), (6, 10));
    assert_eq!(cells(g).filter(|c| c.3 == VENDING_BOTTOM).count(), 4);
    assert_eq!(cells(g).filter(|c| c.3 == BARREL).count(), 0, "no barrel");
}

/// A block the eye sees through or over: air, glass, and the thin and low things.
fn clear(b: u8) -> bool {
    matches!(
        kind(b),
        AIR | GLASS
            | WHITE_PANE
            | PARTITION_TOP
            | LIGHT_BLUE_STAINED_GLASS
            | CHAIN
            | LADDER
            | DESK_N
            | CHAIR_N
            | WORKTOP
            | TASK_CHAIR_N
            | COMPUTER_N
            | TABLE_TOP
            | IRON_BARS
            | IRON_TRAPDOOR
            | QUARTZ_SLAB_BOTTOM
            | CAULDRON
            | DARK_OAK_FENCE
            | SPRUCE_SLAB
    )
}

/// Whether nothing but clear blocks lies on the straight line between two points.
fn sees(g: &Grid, from: [f64; 3], to: [f64; 3]) -> bool {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (length * 20.0).ceil() as u32;
    (1..steps).all(|i| {
        let t = f64::from(i) / f64::from(steps);
        #[allow(clippy::cast_possible_truncation)]
        let at = |k: usize| (from[k] + d[k] * t).floor() as i32;
        clear(g.get(at(0), at(1), at(2)))
    })
}

/// The eye of a player who stands on the lower floor's carpet in this column.
fn eye((x, z): (i32, i32)) -> [f64; 3] {
    [
        f64::from(x) + 0.5,
        f64::from(FLOOR_Y) + 1.0 + 1.62,
        f64::from(z) + 0.5,
    ]
}

/// Points on a sign block's face towards its arm: the middle and near each corner.
fn sign_points(e: &geom::L4Exit, (x, z): (i32, i32)) -> Vec<[f64; 3]> {
    let (cx, cy, cz) = (
        f64::from(x) + 0.5 - 0.52 * f64::from(e.face.dx()),
        f64::from(geom::L4_SIGN_Y) + 0.5,
        f64::from(z) + 0.5 - 0.52 * f64::from(e.face.dz()),
    );
    // The face's own axis: across the arm.
    let (ax, az) = (f64::from(e.face.dz().abs()), f64::from(e.face.dx().abs()));
    let mut out = vec![[cx, cy, cz]];
    for across in [-0.45, 0.45] {
        for up in [-0.45, 0.45] {
            out.push([cx + ax * across, cy + up, cz + az * across]);
        }
    }
    out
}

/// Exactly four exit doors, each shut, each under its dark sign; each sign is in straight, unbroken
/// sight from the ring end of its arm, at least 70 blocks away; no sign is in sight from the ring
/// end of another arm.
#[test]
fn level4_has_four_exit_doors_each_sign_seen_down_its_own_arm_only() {
    let g = grid();
    let name = |b: u8| describe(b).map_or("?", |d| d.0);
    let mut signs = HashSet::new();
    for e in L4_EXITS {
        for (i, (x, z)) in e.door.into_iter().enumerate() {
            // A double door, walked through the way the arm runs (`doors_tests`).
            let (lower, upper) = double_door(e.face, (x, z), e.door[1 - i]);
            assert_eq!(g.get(x, FLOOR_Y + 1, z), lower, "{e:?}");
            assert_eq!(g.get(x, FLOOR_Y + 2, z), upper, "{e:?}");
            assert_eq!(g.get(x, geom::L4_SIGN_Y, z), EXIT_SIGN_DARK, "{e:?}");
            signs.insert((x, geom::L4_SIGN_Y, z));
            for from in e.ring_end() {
                let far = (from.0 - x).abs() + (from.1 - z).abs();
                assert!(far >= 70, "{e:?}: the sign is {far} blocks from the ring");
                for to in sign_points(&e, (x, z)) {
                    assert!(
                        sees(g, eye(from), to),
                        "{e:?}: {from:?} does not see {to:?}"
                    );
                }
            }
            for other in L4_EXITS.iter().filter(|o| o.face != e.face) {
                for from in other.ring_end() {
                    for to in sign_points(&e, (x, z)) {
                        assert!(
                            !sees(g, eye(from), to),
                            "{e:?}: seen from {:?}'s ring end {from:?}",
                            other.face
                        );
                    }
                }
            }
        }
        // The arm is 4 wide and free from the ring to the door.
        for (x, z) in boxed(e.arm) {
            assert!(stands(g, (x, FLOOR_Y + 1, z)), "{e:?}: the arm at {x} {z}");
        }
    }
    // The world's own state: every sign dark, every door shut; the lit sign is never built.
    let built: HashSet<Cell> = cells(g)
        .filter(|c| c.3 == EXIT_SIGN_DARK)
        .map(|c| (c.0, c.1, c.2))
        .collect();
    assert_eq!(built, signs, "four signs of two blocks, nowhere else");
    assert_eq!(cells(g).filter(|c| c.3 == EXIT_SIGN_LIT).count(), 0);
    let doors = cells(g)
        .filter(|c| name(c.3) == "minecraft:iron_door")
        .count();
    assert_eq!(
        doors,
        4 * 4 + 2 * 4,
        "four exits and the two locked stair doors"
    );
    for (x, y, z, b) in cells(g) {
        if name(b) == "minecraft:iron_door" {
            let shut = describe(b)
                .unwrap()
                .1
                .contains(&("open".to_owned(), "false".to_owned()));
            assert!(shut, "the door at {x} {y} {z}");
        }
    }
}

/// The upper floor is reached only by the stair; from the stair's foot a walk reaches the hall, both
/// cords and the skywalk's mouth.
#[test]
fn level4_upper_floor_is_reached_by_the_stair_only() {
    let g = grid();
    let reached = from_the_stairs_foot();
    let up = L4_UPPER_FLOOR_Y + 1;
    for (x, z) in boxed(L4_HALL_FLOOR) {
        if stands(g, (x, up, z)) {
            assert!(reached.contains(&(x, up, z)), "the hall at {x} {z}");
        }
    }
    assert!(reached.contains(&(L4_HALL_FLOOR[0], up, L4_HALL_FLOOR[1])));
    assert!(reached.contains(&(L4_HALL_FLOOR[2], up, L4_HALL_FLOOR[3])));
    for (x, z) in geom::L4_CORDS {
        for y in geom::L4_CORD_Y[0]..=geom::L4_CORD_Y[1] {
            assert_eq!(g.get(x, y, z), CHAIN, "the cord at {x} {y} {z}");
        }
        assert_eq!(g.get(x, up, z), AIR, "a cord ends over the floor");
        assert!(within(L4_HALL_FLOOR, x, z), "a cord hangs in the hall");
        assert!(
            [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .any(|(dx, dz)| reached.contains(&(x + dx, up, z + dz))),
            "nobody reaches the cord at {x} {z}"
        );
    }
    for (x, y, z) in mouth() {
        assert_eq!(g.get(x, y, z), AIR, "the mouth at {x} {y} {z}");
        if y == up {
            assert!(reached.contains(&(x, y, z)), "the mouth's floor at {z}");
        }
    }
    assert_eq!(
        g.get(geom::L4_MOUTH_X, L4_UPPER_FLOOR_Y, geom::L4_MOUTH_MID_Z),
        GRAY_CONCRETE,
        "the skywalk's carpet starts in the mouth"
    );
    for (x, y, z) in geom::L4_CHECKPOINTS {
        let walk = if y > L4_CEILING_Y || within(L4_STAIR, x, z) {
            reached
        } else {
            from_the_lift()
        };
        assert!(walk.contains(&(x, y, z)), "the checkpoint at {x} {y} {z}");
    }
    // Only the stair: the walk from the lift stays downstairs, and the walk from the stair's foot
    // never comes to the lower floor outside the stair's box.
    assert!(from_the_lift().iter().all(|c| c.1 <= L4_CEILING_Y));
    for &(x, y, z) in reached {
        assert!(
            y > L4_CEILING_Y || within(L4_STAIR, x, z),
            "the stair leads to the lower floor at {x} {y} {z}"
        );
    }
    assert!(from_the_lift().is_disjoint(reached));
}

/// Every floor block of the hall has unbroken sight of the window, and the window is glass in the
/// world (the blinds are shown by packets, never built).
#[test]
fn level4_every_hall_block_sees_the_window() {
    let g = grid();
    let (wx, wz, wy) = (geom::L4_WINDOW_X, geom::L4_WINDOW_Z, geom::L4_WINDOW_Y);
    for z in wz[0]..=wz[1] {
        for y in wy[0]..=wy[1] {
            assert_eq!(g.get(wx, y, z), GLASS, "the window at {y} {z}");
        }
    }
    assert_eq!(cells(g).filter(|c| c.3 == BLINDS).count(), 0);
    let up = L4_UPPER_FLOOR_Y + 1;
    let mut standing = 0;
    for (x, z) in boxed(L4_HALL_FLOOR) {
        if !stands(g, (x, up, z)) {
            continue;
        }
        standing += 1;
        let eye = [f64::from(x) + 0.5, f64::from(up) + 1.62, f64::from(z) + 0.5];
        // The nearest part of the window first.
        let near = z.clamp(wz[0], wz[1]);
        let seen = std::iter::once(near).chain(wz[0]..=wz[1]).any(|z| {
            sees(
                g,
                eye,
                [
                    f64::from(wx) - 0.02,
                    f64::from(wy[0]) + 1.5,
                    f64::from(z) + 0.5,
                ],
            )
        });
        assert!(seen, "the hall at {x} {z} does not see the window");
    }
    assert!(standing > 1_500, "{standing} floor blocks in the hall");
    // The table: 80 long and 2 wide, its top a block over the carpet on legs (the table's own test
    // checks it), a chair every 2 blocks on both sides.
    let t = geom::L4_TABLE;
    assert_eq!(
        boxed(t)
            .filter(|&(x, z)| g.get(x, up + 1, z) == TABLE_TOP_NS)
            .count(),
        160
    );
    for (x, face) in [(t[0] - 1, Face::West), (t[2] + 1, Face::East)] {
        let chairs: Vec<i32> = (L4_HALL_FLOOR[1]..=L4_HALL_FLOOR[3])
            .filter(|&z| kind(g.get(x, up, z)) == CHAIR_N)
            .collect();
        assert_eq!(chairs, (t[1]..=t[3]).step_by(2).collect::<Vec<_>>());
        for z in chairs {
            assert_eq!(g.get(x, up, z), CHAIR_N + facing_offset(face));
        }
    }
}

/// Every window of the lower floor is the painted block: in the outer wall, 2 by 2, every 4 blocks;
/// no glass in that wall, and the painted block nowhere else.
#[test]
fn level4_every_lower_window_is_painted() {
    let g = grid();
    let [x1, z1, x2, z2] = L4_PLATE;
    let mut windows = 0;
    for (x, z) in boxed(L4_PLATE).filter(|&(x, z)| x == x1 || x == x2 || z == z1 || z == z2) {
        for y in FLOOR_Y + 1..L4_CEILING_Y {
            let b = g.get(x, y, z);
            let window = geom::l4_window(x, z) && (y == FLOOR_Y + 2 || y == FLOOR_Y + 3);
            assert_eq!(b == BLACK_TERRACOTTA, window, "{x} {y} {z}");
            assert_ne!(b, GLASS, "glass in the outer wall at {x} {y} {z}");
            assert_ne!(b, AIR, "a hole in the outer wall at {x} {y} {z}");
            windows += usize::from(window);
        }
    }
    assert_eq!(
        cells(g).filter(|c| c.3 == BLACK_TERRACOTTA).count(),
        windows,
        "painted windows only in the outer wall"
    );
    // 2 wide and 2 high, each: two columns of two.
    assert_eq!(windows % 4, 0);
    assert!(windows / 4 > 170, "{} windows", windows / 4);
    for z in z1..=z2 {
        if geom::l4_window(x1, z) {
            assert!(
                geom::l4_window(x1, z - 1) != geom::l4_window(x1, z + 1),
                "{z}"
            );
        }
    }
}

/// The lights: where the plan says and nowhere else; no two touch; in the fields one in six is
/// dead and is a plain ceiling tile; the hall has none.
#[test]
fn level4_lights_stand_on_their_grid_and_never_touch() {
    let g = grid();
    let light = PEARLESCENT_FROGLIGHT;
    let mut want: HashSet<Cell> = HashSet::new();
    let (mut field, mut dead) = (0, 0);
    for x in 0..g.width {
        for z in 0..g.length {
            match geom::l4_light(x, z) {
                Some(true) => {
                    want.insert((x, L4_CEILING_Y, z));
                    assert_eq!(
                        g.get(x, L4_CEILING_Y - 1, z),
                        AIR,
                        "a light over a wall at {x} {z}"
                    );
                }
                Some(false) => {
                    assert_eq!(g.get(x, L4_CEILING_Y, z), SMOOTH_STONE, "dead at {x} {z}");
                    assert!(
                        geom::l4_field(x, z),
                        "only a field's light is dead: {x} {z}"
                    );
                    dead += 1;
                }
                None => {}
            }
            if geom::l4_field(x, z) && geom::l4_light(x, z).is_some() {
                field += 1;
                assert!(x % 4 == 2 && z % 8 == 4, "the grid of 4 by 8 at {x} {z}");
            }
        }
    }
    want.insert(geom::L4_LIFT_LIGHT);
    want.insert(vents::L4_CAR_LIGHT);
    want.extend(
        geom::L4_UPPER_LIGHTS
            .iter()
            .map(|&(x, z)| (x, L4_UPPER_CEILING_Y, z)),
    );
    let built: HashSet<Cell> = cells(g)
        .filter(|c| c.3 == light)
        .map(|c| (c.0, c.1, c.2))
        .collect();
    assert_eq!(built, want);
    for &(x, y, z) in &built {
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if (dx, dy, dz) != (0, 0, 0) {
                        assert_ne!(g.get(x + dx, y + dy, z + dz), light, "{x} {y} {z}");
                    }
                }
            }
        }
    }
    // One in six, by a hash: between an eighth and a fifth of them.
    assert!(field > 600, "{field} lights' places in the fields");
    assert!(
        dead * 8 > field && dead * 5 < field,
        "{dead} of {field} dead"
    );
    assert_eq!(geom::l4_lobby_lights().len(), 9);
    for (x, y, z) in geom::l4_lobby_lights() {
        assert!(built.contains(&(x - Level::L4.min_x(), y, z - Level::L4.min_z())));
    }
    for (x, z) in boxed(geom::L4_HALL) {
        assert_ne!(
            g.get(x, L4_UPPER_CEILING_Y, z),
            light,
            "the hall has no light"
        );
    }
    // No other block of Level 4 gives light.
    for (x, y, z, b) in cells(g) {
        assert!(
            !matches!(
                kind(b),
                SEA_LANTERN | GLOWSTONE | OCHRE_FROGLIGHT | REDSTONE_LAMP
            ),
            "{:?} at {x} {y} {z}",
            describe(b)
        );
    }
}

/// The same build twice gives the same blocks, and a chunk built alone (the generator's fills of
/// that chunk only) equals the same chunk of the whole, in every chunk of the level.
#[test]
fn level4_builds_the_same_twice_and_chunk_by_chunk() {
    let t = template();
    let again = build_level(Level::L4);
    assert!(again.cells == grid().cells);
    let l = Level::L4;
    let mut chunks = 0;
    for cx in l.min_x().div_euclid(16)..=l.max_x().div_euclid(16) {
        for cz in l.min_z().div_euclid(16)..=l.max_z().div_euclid(16) {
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
                    for y in geom::BUILD_MIN_Y - 4..=geom::BUILD_MAX_Y + 4 {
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
    assert_eq!(chunks, 13 * 13);
}

/// The heights and the things of the design, and none of the old game's task blocks.
#[test]
fn level4_is_the_office_of_its_design() {
    let g = grid();
    // The lower floor: carpet, four blocks of air, the ceiling. The upper floor the same, 8 higher.
    let column = |x: i32, z: i32, floor: i32| -> Vec<u8> {
        (floor..=floor + 5).map(|y| g.get(x, y, z)).collect()
    };
    let open = [GRAY_CONCRETE, AIR, AIR, AIR, AIR, SMOOTH_STONE];
    assert_eq!(column(112, 113, FLOOR_Y), open, "the lift lobby");
    assert_eq!(column(40, 41, FLOOR_Y), open, "a field");
    assert_eq!(column(190, 100, L4_UPPER_FLOOR_Y), open, "the hall");
    assert_eq!(column(201, 60, L4_UPPER_FLOOR_Y), open, "the skywalk lobby");
    // A wall: the skirting row, then wall.
    assert_eq!(
        column(16, 9, FLOOR_Y),
        [
            GRAY_CONCRETE,
            GRAY_TERRACOTTA,
            LIGHT_GRAY_TERRACOTTA,
            LIGHT_GRAY_TERRACOTTA,
            LIGHT_GRAY_TERRACOTTA,
            SMOOTH_STONE
        ]
    );
    // The lift stands open, three are shut; the camp has its things.
    let (lx, lz) = (geom::L4_LIFT[2] + 1, geom::L4_LIFT[1]);
    assert_eq!(g.get(lx, FLOOR_Y + 1, lz), AIR, "the lift's doorway");
    for doors in geom::L4_DEAD_LIFTS {
        for (x, z) in doors {
            assert_eq!(
                g.get(x, FLOOR_Y + 2, z),
                IRON_BLOCK,
                "a dead lift at {x} {z}"
            );
        }
    }
    for (x, y, z) in geom::L4_NOTES {
        assert_eq!(g.get(x, y, z), NOTE_WALL, "a note's wall at {x}");
        assert!(
            from_the_lift().contains(&(x, FLOOR_Y + 1, z + 1)),
            "a reader at {x}"
        );
    }
    for (x, z) in geom::L4_CASES {
        assert_eq!(g.get(x, FLOOR_Y + 1, z), LODESTONE);
        assert!(geom::l4_field(x, z) && within(geom::L4_CAMP, x, z));
    }
    for (x, z) in geom::L4_COPIERS {
        assert_eq!(g.get(x, FLOOR_Y + 1, z), IRON_BLOCK, "a photocopier at {x}");
        assert_eq!(g.get(x, FLOOR_Y + 2, z), QUARTZ_SLAB_BOTTOM);
    }
    assert!(geom::L4_COPIERS.contains(&geom::L4_HUMMING_COPIER));
    // Nothing of the old tasks, and nothing that was against the sources.
    for (x, y, z, b) in cells(g) {
        assert!(
            !matches!(
                kind(b),
                LEVER_N
                    | REDSTONE_LAMP
                    | RESPAWN_ANCHOR
                    | BARREL
                    | BOOKSHELF
                    | COBWEB
                    | POLISHED_TUFF
                    | QUARTZ_BRICKS
                    | CALCITE
                    | LIGHT_GRAY_CONCRETE
            ),
            "{:?} at {x} {y} {z}",
            describe(b)
        );
    }
}

/// The cubicles (`design/level-4.md`, "The cubicles"). A panel is thin and a block and a
/// half high: a lower and an upper block of pane, the same joins in both, joined to each other and
/// to nothing else, never a post standing alone. A desk is two worktops and a drawer pedestal in a
/// row along a spine, the spine's panel behind all three. A chair stands at a desk's worktop, its
/// back to the bay's open side.
#[test]
fn level4_cubicles_are_panels_desks_and_chairs() {
    let g = grid();
    let low = FLOOR_Y + 1;
    let (mut panels, mut desks, mut worktops, mut chairs, mut computers) = (0, 0, 0, 0, 0);
    // No column stands in or against a cubicle; the rows lie between two
    // lines of columns with a row of open carpet on each side.
    for row in CUBICLE_ROWS {
        for z in row - 3..=row + 3 {
            for x in CUBICLE_X[0] - 1..=CUBICLE_X[1] + 4 {
                assert!(
                    !geom::l4_column(x, z),
                    "a column in the cubicles at {x} {z}"
                );
            }
        }
    }
    for (x, y, z, b) in cells(g) {
        let k = kind(b);
        if k == COMPUTER_N {
            computers += 1;
            assert_eq!(y, low + 1, "a computer at {x} {y} {z}");
            assert_eq!(
                g.get(x, low, z),
                WORKTOP,
                "the worktop under the computer at {x} {z}"
            );
            // Its screen looks away from the spine, to the bay's open side and its chair.
            let row = CUBICLE_ROWS
                .into_iter()
                .find(|r| (z - r).abs() == 1)
                .unwrap_or_else(|| panic!("a computer off its spine at {x} {z}"));
            let face = if z < row { Face::North } else { Face::South };
            assert_eq!(
                b,
                COMPUTER_N + facing_offset(face),
                "the computer at {x} {z}"
            );
            assert_eq!(
                kind(g.get(x, low, row)),
                PARTITION,
                "the panel behind {x} {z}"
            );
        }
        assert!(
            (k != WHITE_PANE && b != LIGHT_GRAY_WOOL && k != DESK_N) || y > L4_CEILING_Y,
            "the old cubicles' {:?} at {x} {y} {z}",
            describe(b)
        );
        if k == PARTITION || k == PARTITION_TOP {
            let (base, y0) = if k == PARTITION {
                (PARTITION, low)
            } else {
                (PARTITION_TOP, low + 1)
            };
            assert_eq!(y, y0, "a panel's block at {x} {y} {z}");
            let mask = b - base;
            assert_ne!(mask, 0, "a post standing alone at {x} {y} {z}");
            let joins = |dx: i32, dz: i32| kind(g.get(x + dx, y, z + dz)) == k;
            assert_eq!(mask & PANE_NORTH != 0, joins(0, -1), "{x} {y} {z}");
            assert_eq!(mask & PANE_SOUTH != 0, joins(0, 1), "{x} {y} {z}");
            assert_eq!(mask & PANE_EAST != 0, joins(1, 0), "{x} {y} {z}");
            assert_eq!(mask & PANE_WEST != 0, joins(-1, 0), "{x} {y} {z}");
            if k == PARTITION {
                panels += 1;
                assert_eq!(
                    g.get(x, y + 1, z),
                    PARTITION_TOP + mask,
                    "the panel's top at {x} {z}"
                );
            } else {
                assert_eq!(
                    g.get(x, y - 1, z),
                    PARTITION + mask,
                    "the panel under {x} {z}"
                );
            }
        }
        if b == WORKTOP {
            assert_eq!(y, low, "a worktop at {x} {y} {z}");
            worktops += 1;
        }
        if b == PEDESTAL {
            assert_eq!(y, low, "a pedestal at {x} {y} {z}");
            desks += 1;
            let east = g.get(x + 1, y, z) == WORKTOP && g.get(x + 2, y, z) == WORKTOP;
            let west = g.get(x - 1, y, z) == WORKTOP && g.get(x - 2, y, z) == WORKTOP;
            assert!(east != west, "the desk of the pedestal at {x} {z}");
            let row = CUBICLE_ROWS
                .into_iter()
                .find(|r| (z - r).abs() == 1)
                .unwrap_or_else(|| panic!("a desk off its spine at {x} {z}"));
            let run = if east { x..=x + 2 } else { x - 2..=x };
            for rx in run {
                assert_eq!(
                    kind(g.get(rx, low, row)),
                    PARTITION,
                    "the panel behind {rx} {z}"
                );
            }
        }
        if kind(b) == TASK_CHAIR_N {
            assert_eq!(y, low, "a chair at {x} {y} {z}");
            chairs += 1;
            let back = if b == TASK_CHAIR_N + facing_offset(Face::South) {
                -1
            } else {
                assert_eq!(b, TASK_CHAIR_N + facing_offset(Face::North), "{x} {z}");
                1
            };
            // The desk is on the side away from the chair's back.
            assert_eq!(
                g.get(x, y, z + back),
                WORKTOP,
                "the desk of the chair at {x} {z}"
            );
        }
    }
    assert_eq!(worktops, 2 * desks, "every worktop is a desk's");
    assert!(panels > 150, "{panels} panels left");
    // Every bay is a workstation: a desk and a computer.
    let bays = (CUBICLE_X[0]..=CUBICLE_X[1] - 3)
        .filter(|x| x % 4 == 2)
        .count()
        * 2
        * CUBICLE_ROWS.len();
    assert_eq!(desks, bays, "a desk in every bay");
    assert_eq!(computers, desks, "a computer on every desk");
    assert!(
        chairs * 2 >= desks && chairs < desks,
        "{chairs} chairs at {desks} desks"
    );
}

/// The places the game reads beside its own tables: the landing in the open lift, and the level's
/// end, the skywalk lobby, reached from the stair's foot (where the open exit leads) and
/// not from the lift.
#[test]
fn level4_places_of_the_game_are_real() {
    let g = grid();
    let l = Level::L4;
    assert!(within(geom::L4_LIFT, lift().0, lift().2) && stands(g, lift()));
    let spot = crate::level4::stair_foot(0.0, 0.0);
    #[allow(clippy::cast_possible_truncation)]
    let foot = (
        spot.x.floor() as i32 - l.min_x(),
        spot.y.floor() as i32,
        spot.z.floor() as i32,
    );
    assert_eq!(foot, stair_foot());
    assert!(within(geom::L4_STAIR_FOOT, foot.0, foot.2));
    let mut room = 0;
    for &(x, y, z) in from_the_stairs_foot() {
        let (wx, wz) = (f64::from(l.min_x() + x) + 0.5, f64::from(z) + 0.5);
        if geom::is_l4_completion_room(wx, f64::from(y), wz) {
            room += 1;
            assert!(within(geom::L4_SKYWALK_LOBBY_FLOOR, x, z));
        }
    }
    assert_eq!(room, 10 * 7, "the whole floor of the skywalk lobby");
    assert!(!from_the_lift().iter().any(|&(x, y, z)| {
        geom::is_l4_completion_room(
            f64::from(l.min_x() + x) + 0.5,
            f64::from(y),
            f64::from(z) + 0.5,
        )
    }));
}

/// Level 4's tables stand on legs: the
/// canteen's eight, the copy room's and the hall's. Each top is a block over the carpet, whole and
/// of the tables' own laminate; a thin metal leg stands under each corner and never more than
/// `TABLE_SPAN` blocks from the next along a long side; every other block under the top is air; no
/// table blocks a station or a photocopier, and the floor round each table is walked on.
#[test]
fn level4_tables_stand_on_legs() {
    let g = grid();
    let reached = from_the_lift();
    let low = FLOOR_Y + 1;
    let up = L4_UPPER_FLOOR_Y + 1;
    let tables: Vec<([i32; 4], i32, u8)> = CANTEEN_TABLES
        .iter()
        .map(|&(x, z)| ([x, z, x + 3, z + 1], low, TABLE_TOP))
        .chain([
            (COPY_ROOM_TABLE, low, TABLE_TOP),
            (geom::L4_TABLE, up, TABLE_TOP_NS),
        ])
        .collect();
    let mut legs_seen = 0;
    for (b, floor, top) in &tables {
        let (b, floor, top) = (*b, *floor, *top);
        for (x, z) in boxed(b) {
            assert_eq!(g.get(x, floor + 1, z), top, "the top at {x} {z}");
            assert_eq!(g.get(x, floor + 2, z), AIR, "above the top at {x} {z}");
            assert_ne!(g.get(x, floor - 1, z), AIR, "the floor under {x} {z}");
            let under = g.get(x, floor, z);
            assert!(
                under == AIR || under == IRON_BARS,
                "under the top at {x} {z}: {under}"
            );
            legs_seen += usize::from(under == IRON_BARS);
        }
        for (x, z) in [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])] {
            assert_eq!(g.get(x, floor, z), IRON_BARS, "a corner's leg at {x} {z}");
        }
        // Along each long side, never more than TABLE_SPAN blocks without a leg.
        let along_x = b[2] - b[0] >= b[3] - b[1];
        for side in if along_x { [b[1], b[3]] } else { [b[0], b[2]] } {
            let line: Vec<i32> = if along_x {
                (b[0]..=b[2]).collect()
            } else {
                (b[1]..=b[3]).collect()
            };
            let legs: Vec<i32> = line
                .into_iter()
                .filter(|&a| {
                    let (x, z) = if along_x { (a, side) } else { (side, a) };
                    g.get(x, floor, z) == IRON_BARS
                })
                .collect();
            assert!(
                legs.windows(2).all(|w| w[1] - w[0] <= TABLE_SPAN as i32),
                "legs too far apart on {b:?}: {legs:?}"
            );
        }
        // Somebody walks beside every side of a table on the lower floor.
        if floor == low {
            let beside = boxed([b[0] - 1, b[1] - 1, b[2] + 1, b[3] + 1])
                .filter(|&(x, z)| !within(b, x, z))
                .filter(|&(x, z)| reached.contains(&(x, low, z)))
                .count();
            assert!(beside >= 8, "{beside} reached blocks round the table {b:?}");
        }
    }
    // Eight canteen tables and the copy room's: four legs each; the hall's: 22.
    assert_eq!(legs_seen, 9 * 4 + 22);
    // No table is where a station or a photocopier stands, or in front of one.
    for (x, z, _) in geom::L4_STATIONS {
        for (b, _, _) in &tables {
            assert!(
                !within([b[0] - 1, b[1] - 1, b[2] + 1, b[3] + 1], x, z),
                "a table at the station {x} {z}"
            );
        }
    }
}

/// Each of the camp's notes is a sheet pinned to the wall, a block of its own the pack
/// draws (`broomsl4_note`), and no other block of Level 4 is one.
#[test]
fn level4_the_camps_notes_are_pinned_to_its_wall() {
    let g = grid();
    let built: HashSet<Cell> = cells(g)
        .filter(|c| c.3 == NOTE_WALL)
        .map(|c| (c.0, c.1, c.2))
        .collect();
    let want: HashSet<Cell> = geom::L4_NOTES.iter().copied().collect();
    assert_eq!(built, want);
    for (x, y, z) in geom::L4_NOTES {
        assert_eq!(
            g.get(x, y, z + 1),
            AIR,
            "the note's face is open to the camp at {x}"
        );
        assert_eq!(
            g.get(x, y + 1, z),
            LIGHT_GRAY_TERRACOTTA,
            "the wall over the note at {x}"
        );
    }
    assert!(
        RETEXTURES
            .iter()
            .any(|r| r.block == NOTE_WALL && r.texture == "broomsl4_note")
    );
}

/// The light a palette block gives, as the renderer (and the game) count it.
fn light_of(block: u8) -> u8 {
    let (name, props) = describe(block).unwrap();
    super::render::emission(name.trim_start_matches("minecraft:"), &props)
}

/// The hall has dark fittings in its ceiling, at `geom::L4_HALL_LIGHTS` and nowhere else,
/// over its floor with nothing between; with the blinds up nothing in the hall gives light (it is
/// lit red by the city alone); the block the code shows in their place under the blinds is the
/// level's own ceiling light.
#[test]
fn level4_the_halls_fittings_are_dark_until_the_blinds_come_down() {
    let g = grid();
    let built: HashSet<Cell> = cells(g)
        .filter(|c| c.3 == HALL_LIGHT_OFF)
        .map(|c| (c.0, c.1, c.2))
        .collect();
    let want: HashSet<Cell> = geom::L4_HALL_LIGHTS
        .iter()
        .map(|&(x, z)| (x, L4_UPPER_CEILING_Y, z))
        .collect();
    assert_eq!(built, want);
    assert!(geom::L4_HALL_LIGHTS.len() >= 16);
    let [x1, z1, x2, z2] = geom::L4_HALL_FLOOR;
    for (x, z) in geom::L4_HALL_LIGHTS {
        assert!(
            (x1..=x2).contains(&x) && (z1..=z2).contains(&z),
            "over the floor: {x} {z}"
        );
        assert_eq!(
            g.get(x, L4_UPPER_FLOOR_Y, z),
            GRAY_CONCRETE,
            "the floor under {x} {z}"
        );
        for y in L4_UPPER_FLOOR_Y + 1..L4_UPPER_CEILING_Y {
            assert_eq!(g.get(x, y, z), AIR, "open under the fitting at {x} {y} {z}");
        }
    }
    assert_eq!(light_of(HALL_LIGHT_OFF), 0);
    assert_eq!(light_of(geom::L4_HALL_LIGHT_LIT), 15);
    let [hx1, hz1, hx2, hz2] = geom::L4_HALL;
    for x in hx1..=hx2 {
        for z in hz1..=hz2 {
            for y in L4_UPPER_FLOOR_Y..=L4_UPPER_CEILING_Y {
                let b = g.get(x, y, z);
                assert_eq!(
                    light_of(b),
                    0,
                    "{:?} gives light at {x} {y} {z}",
                    describe(b)
                );
            }
        }
    }
}

/// Things on some of the tables, few (no more than twenty displays), each
/// standing on a table's top, the fruit lying flat or on its side, the books Level 188's models.
#[test]
fn level4_tables_hold_books_and_fruit() {
    use crate::decor::Shows;
    let g = grid();
    let things = super::level4::table_things();
    assert!(
        (12..=20).contains(&things.len()),
        "{} things on the tables",
        things.len()
    );
    let l = Level::L4;
    let mut ids = HashSet::new();
    let (mut books, mut fruit) = (0, 0);
    for t in &things {
        let piece = match t {
            Shows::Prop(p) => {
                fruit += 1;
                *p
            }
            Shows::Thing(th) => {
                books += 1;
                let model = th.item_model.expect("a book's model");
                assert!(
                    super::level188::THING_MODELS
                        .iter()
                        .any(|m| m.model == model),
                    "{model}"
                );
                th.piece
            }
            Shows::Painted { .. } => panic!("a painted line on a table"),
        };
        assert!(ids.insert(piece.id), "id {}", piece.id);
        assert!((super::level4::THING_ID..super::level4::THING_ID + 64).contains(&piece.id));
        // Its foot on a table's top: a table's trapdoor under it, three sixteenths over its block.
        #[allow(clippy::cast_possible_truncation)]
        let (x, y, z) = (
            piece.origin.0.floor() as i32 - l.min_x(),
            piece.origin.1.floor() as i32,
            piece.origin.2.floor() as i32 - l.min_z(),
        );
        assert_eq!(
            kind(g.get(x, y, z)),
            TABLE_TOP,
            "a thing off its table at {x} {y} {z}"
        );
        assert!((piece.origin.1 - f64::from(y) - 3.0 / 16.0).abs() < 1e-9);
    }
    assert!(books >= 6 && fruit >= 6, "{books} books, {fruit} fruit");
}

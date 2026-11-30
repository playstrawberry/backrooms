//! Level 188, the city: the tests its design asks of the build (`design/level-188.md`,
//! "Tests the build must pass"), on the function and on the chunks it fills.

use std::collections::{HashMap, HashSet, VecDeque};

use super::level188::{self as city, *};
use super::*;
use crate::geom::{self, L4_UPPER_FLOOR_Y};
use crate::palette::*;

type Cell = (i32, i32, i32);

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

/// The world's block: Level 4's grid west of the border, the city east of it.
fn b(x: i32, y: i32, z: i32) -> u8 {
    template().block_at(x, y, z)
}

/// The city's block at city coordinates.
fn c(u: i32, y: i32, v: i32) -> u8 {
    city::block(u + X0, y, v + Z0)
}

fn within(b: [i32; 4], u: i32, v: i32) -> bool {
    u >= b[0] && u <= b[2] && v >= b[1] && v <= b[3]
}

/// A player stands with his feet in this cell: a block under it, air for his body.
fn stands((x, y, z): Cell) -> bool {
    b(x, y - 1, z) != AIR && b(x, y, z) == AIR && b(x, y + 1, z) == AIR
}

/// Every cell a player reaches on foot from `start` inside `keep`: a step or a jump one block up,
/// a drop of at most three, never through a block.
fn walk(start: Cell, keep: &dyn Fn(Cell) -> bool) -> HashSet<Cell> {
    assert!(stands(start), "nobody stands at {start:?}");
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            let next = (y - 3..=y + 1).rev().find(|&ny| {
                stands((nx, ny, nz))
                    && if ny > y {
                        b(x, y + 2, z) == AIR
                    } else {
                        (ny..=y + 1).all(|h| b(nx, h, nz) == AIR)
                    }
            });
            if let Some(ny) = next
                && keep((nx, ny, nz))
                && seen.insert((nx, ny, nz))
            {
                queue.push_back((nx, ny, nz));
            }
        }
    }
    seen
}

/// The walk of a party: from Level 4's skywalk lobby east, over the part of the city its path runs
/// through (the boulevard, the arrival tower, the street, the Core).
fn party() -> &'static HashSet<Cell> {
    static W: std::sync::OnceLock<HashSet<Cell>> = std::sync::OnceLock::new();
    W.get_or_init(|| {
        let start = geom::l4_world(geom::L4_CHECKPOINTS[2]);
        let lobby = geom::l4_world((geom::L4_SKYWALK_LOBBY_FLOOR[0], 0, 0)).0;
        walk(start, &|(x, _, z)| {
            x >= lobby && x <= X0 + 300 && z >= Z0 + 100 && z <= Z0 + 310
        })
    })
}

fn reached(u: i32, y: i32, v: i32) -> bool {
    party().contains(&world(u, y, v))
}

/// A world cell beside this one (or the cell itself) that the party's walk reaches.
fn reached_beside((x, y, z): Cell) -> bool {
    [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .any(|&(dx, dz)| party().contains(&(x + dx, y, z + dz)))
}

/// The four walls and the ground have no gap; the only way out is the skywalk's mouth, and the
/// hall's window of Level 4 closes the strip the west wall leaves for it.
#[test]
fn level188_is_closed_but_for_the_skywalks_mouth() {
    assert_eq!((BOX, WIDTH, LENGTH), ([720, -96, 1183, 319], 464, 416));
    let l4 = Level::L4.min_x();
    let mouth = |v: i32, y: i32| {
        (geom::L4_MOUTH_Z[0]..=geom::L4_MOUTH_Z[1]).contains(&(v + Z0))
            && (geom::L4_MOUTH_Y[0]..=geom::L4_MOUTH_Y[1]).contains(&y)
    };
    let (mut open, mut window) = (0, 0);
    for y in GROUND_Y..=TOP_Y {
        for v in 0..LENGTH {
            for u in [0, WIDTH - 1] {
                if c(u, y, v) != AIR {
                    continue;
                }
                assert_eq!(u, 0, "a gap in the east wall at {v} {y}");
                if mouth(v, y) {
                    open += 1;
                    assert_eq!(b(X0 - 1, y, v + Z0), AIR, "Level 4's mouth at {v} {y}");
                } else {
                    window += 1;
                    assert_eq!(
                        b(X0 - 1, y, v + Z0),
                        GLASS,
                        "a gap in the west wall at {v} {y}"
                    );
                    assert_eq!(
                        (X0 - 1 - l4, y),
                        (
                            geom::L4_WINDOW_X,
                            y.clamp(geom::L4_WINDOW_Y[0], geom::L4_WINDOW_Y[1])
                        )
                    );
                    assert!(
                        (geom::L4_WINDOW_Z[0]..=geom::L4_WINDOW_Z[1]).contains(&(v + Z0)),
                        "{v}"
                    );
                }
            }
        }
        for u in 0..WIDTH {
            for v in [0, LENGTH - 1] {
                assert_ne!(c(u, y, v), AIR, "a gap in a wall at {u} {y} {v}");
            }
        }
    }
    assert_eq!(open, 9, "the mouth is three by three");
    assert_eq!(window, 88 * 3, "the hall's window, all of it");
    // The ground: a block under every column, but in the circle; nothing under the ground but
    // the shaft, and the shaft is closed.
    for u in 0..WIDTH {
        for v in 0..LENGTH {
            let wall = u == 0 || v == 0 || u == WIDTH - 1 || v == LENGTH - 1;
            if in_circle(u, v) {
                for y in SHAFT_FLOOR_Y + 1..=STREET_Y {
                    assert_eq!(c(u, y, v), AIR, "the shaft at {u} {y} {v}");
                    for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        assert!(
                            in_circle(u + du, v + dv) || c(u + du, y, v + dv) != AIR,
                            "the shaft leaks at {u} {y} {v}"
                        );
                    }
                }
                assert_eq!(c(u, SHAFT_FLOOR_Y, v), BLACK_WOOL);
                continue;
            }
            assert_ne!(c(u, GROUND_Y, v), AIR, "a hole in the ground at {u} {v}");
            if !wall {
                for y in [SHAFT_FLOOR_Y - 3, SHAFT_FLOOR_Y, -20, 0, GROUND_Y - 1] {
                    let shaft = (u - CIRCLE.0).pow(2) + (v - CIRCLE.1).pow(2) <= 21;
                    assert_eq!(
                        c(u, y, v) != AIR,
                        shaft && y >= SHAFT_FLOOR_Y,
                        "under the ground at {u} {y} {v}"
                    );
                }
            }
        }
    }
    // Nothing above the top of the world, nothing west of the border.
    for (u, v) in [(0, 0), (300, 360), (463, 415), (256, 208)] {
        assert_eq!(c(u, TOP_Y + 1, v), AIR);
        assert_eq!(c(u, SHAFT_FLOOR_Y - 1, v), AIR);
    }
    for z in Z0 - 2..=Z0 + LENGTH + 1 {
        assert!(city::column(X0 - 1, z).is_empty());
        assert!(city::column(X0 + WIDTH, z).is_empty());
        for y in [GROUND_Y, STREET_Y, 73, 200] {
            assert_eq!(city::block(X0 - 1, y, z), AIR);
        }
    }
    for x in X0 - 2..=X0 + WIDTH + 1 {
        assert!(city::column(x, Z0 - 1).is_empty());
        assert!(city::column(x, Z0 + LENGTH).is_empty());
    }
}

/// The skywalk leaves Level 4 block for block: its floor at the carpet's height, its three free
/// blocks in the mouth, glass around them, and a walk from Level 4's lobby comes to the tower.
#[test]
fn the_skywalk_meets_level_4() {
    assert_eq!(BORDER_X, Level::L4.max_x() + 1);
    assert_eq!(SKYWALK_Z, geom::L4_MOUTH_MID_Z);
    assert_eq!(SKYWALK_FLOOR_Y, L4_UPPER_FLOOR_Y);
    assert_eq!(floor_y(10), L4_UPPER_FLOOR_Y);
    assert_eq!(SKYWALK_END_X, 779);
    for x in X0..=SKYWALK_END_X {
        for z in 58..=62 {
            let side = z == 58 || z == 62;
            assert_ne!(city::block(x, 72, z), AIR, "the floor at {x} {z}");
            assert_ne!(city::block(x, 76, z), AIR, "the roof at {x} {z}");
            for y in 73..=75 {
                let got = city::block(x, y, z);
                if side {
                    assert!(
                        matches!(got, GLASS | TOWER_CONCRETE),
                        "the side at {x} {y} {z}"
                    );
                } else {
                    assert_eq!(got, AIR, "inside at {x} {y} {z}");
                }
            }
        }
    }
    // Level 4's frame and the skywalk's first ring are the same shape.
    for z in 58..=62 {
        for y in 72..=76 {
            assert_eq!(
                b(X0 - 1, y, z) == AIR,
                city::block(X0, y, z) == AIR,
                "the seam at {y} {z}"
            );
        }
    }
    assert_eq!(city::block(X0, 74, 58), GLASS);
    let glass = (X0..=SKYWALK_END_X)
        .filter(|&x| city::block(x, 74, 58) == GLASS)
        .count();
    assert_eq!(glass, 52, "glass, a rib every eight blocks");
    // The walk.
    let lobby = geom::l4_world(geom::L4_CHECKPOINTS[2]);
    assert!(party().contains(&lobby));
    for x in X0 - 1..=SKYWALK_END_X + 12 {
        assert!(party().contains(&(x, 73, 60)), "the skywalk at {x}");
    }
    assert!(party().contains(&CHECKPOINTS[0]), "the tower's floor");
}

/// From the skywalk a walk on foot reaches everything the design names.
#[test]
fn the_walk_reaches_every_place_of_the_path() {
    // The survey's station on the arrival storey.
    assert!(reached(74, floor_y(10) + 1, 181), "the station");
    for (x, y, z) in JUICE {
        assert_eq!(b(x, y, z), LODESTONE, "a case at {x} {y} {z}");
        assert!(reached_beside((x, y, z)), "the case at {x} {y} {z}");
    }
    assert_eq!(b(NOTICE.0, NOTICE.1, NOTICE.2), CITY_WALL);
    assert!(party().contains(&(NOTICE.0 + 1, NOTICE.1 - 1, NOTICE.2)));
    // Down the arrival tower: its storeys 10, 7, 3 and 0, and no other.
    let a2 = &TOWERS[ARRIVAL];
    assert_eq!((a2.name, a2.b, a2.storeys), ("A2", [60, 116, 139, 195], 20));
    let storeys: HashSet<i32> = party()
        .iter()
        .filter(|&&(x, y, z)| {
            within(a2.b, x - X0, z - Z0)
                && !WELLS[..3]
                    .iter()
                    .any(|w| within([w.u0 - 1, w.v0 - 1, w.u0 + 6, w.v0 + 6], x - X0, z - Z0))
                && y > STREET_Y
        })
        .map(|c| (c.1 - STREET_Y - 1).div_euclid(STOREY))
        .collect();
    assert_eq!(storeys, HashSet::from([0, 3, 7, 10]));
    // The courtyard, the ground door, the street, the gate, the hall.
    assert_eq!(A2_COURT, [77, 133, 122, 178]);
    assert!(reached(100, STREET_Y + 1, 150), "the arrival courtyard");
    assert!(reached(139, STREET_Y + 1, 155), "the arrival tower's door");
    assert!(reached(152, STREET_Y + 1, 190), "the street");
    assert!(reached(164, STREET_Y + 1, 207), "the Core's west gate");
    assert_eq!(WEST_HALL, [164, 205, 219, 210]);
    for u in 164..=223 {
        for v in 206..=209 {
            let thing = matches!(c(u, STREET_Y + 1, v), LODESTONE | DESK_N);
            assert!(thing || reached(u, STREET_Y + 1, v), "the hall at {u} {v}");
        }
        assert_ne!(
            c(u, STREET_Y + 4, 207),
            AIR,
            "the hall is three high at {u}"
        );
    }
    // Every storey of the inner ring, all the way round.
    for k in 0..=5 {
        let y = floor_y(k) + 1;
        for (u, v) in [(222, 208), (256, 174), (289, 208), (256, 241)] {
            assert!(reached(u, y, v), "the ring's storey {k} at {u} {v}");
        }
    }
    assert!(
        !party()
            .iter()
            .any(|&(x, y, z)| { within(CORE, x - X0, z - Z0) && y > COURT_CEILING_Y })
    );
    // The four rooms with a cord, the courtyard, the circle.
    for f in &FRONTS {
        let y = floor_y(f.storey) + 1;
        for u in f.room[0]..=f.room[2] {
            for v in f.room[1]..=f.room[3] {
                assert!(
                    (u, v) == f.cord || reached(u, y, v),
                    "the room of {:?} at {u} {v}",
                    f.side
                );
            }
        }
        for (u, v) in f.door {
            assert!(reached(u, y, v), "the door of {:?}", f.side);
        }
        for u in f.gate[0]..=f.gate[2] {
            for v in f.gate[1]..=f.gate[3] {
                assert!(reached(u, STREET_Y + 1, v), "the gate of {:?}", f.side);
            }
        }
    }
    assert!(reached(240, STREET_Y + 1, 208), "the Central Courtyard");
    let rim: Vec<(i32, i32)> = (COURT[0]..=COURT[2])
        .flat_map(|u| (COURT[1]..=COURT[3]).map(move |v| (u, v)))
        .filter(|&(u, v)| {
            !in_circle(u, v)
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(du, dv)| in_circle(u + du, v + dv))
        })
        .collect();
    assert!(!rim.is_empty());
    for (u, v) in rim {
        assert!(reached(u, STREET_Y + 1, v), "the circle's rim at {u} {v}");
    }
    for p in CHECKPOINTS {
        assert!(party().contains(&p), "the checkpoint at {p:?}");
    }
    for p in FIGURES {
        assert!(party().contains(&p), "the figure's place at {p:?}");
    }
    for (x, y, z) in TABLES {
        assert_eq!(b(x, y, z), DESK_N, "the table at {x} {y} {z}");
        assert_eq!(b(x, y + 1, z), AIR);
        assert!(
            b(x + 1, y, z) == DESK_N || b(x, y, z + 1) == DESK_N,
            "a table is two blocks"
        );
        assert!(reached_beside((x, y, z)), "the table at {x} {y} {z}");
    }
    // Nothing the walk reaches lies above the arrival storey.
    for &(x, y, z) in party() {
        // (One block more: on top of the survey's cases.)
        assert!(
            x < X0 || y <= floor_y(10) + 2,
            "the walk climbs to {x} {y} {z}"
        );
    }
}

/// The cells of a stairwell a walk inside it reaches from its lowest door.
fn climb(w: &Well) -> HashSet<Cell> {
    let door = w.door();
    let inside = [w.u0 - 1, w.v0 - 1, w.u0 + 6, w.v0 + 6];
    walk(world(door[0].0, floor_y(w.lo) + 1, door[0].1), &|(
        x,
        _,
        z,
    )| {
        within(inside, x - X0, z - Z0)
    })
}

/// Stairwells join exactly the storeys the design names.
#[test]
fn every_stairwell_climbs_and_joins_its_storeys() {
    let named: [(i32, i32, i32, &[i32]); 7] = [
        (74, 122, 10, &[7, 10]),
        (74, 122, 3, &[0, 3]),
        (120, 184, 7, &[3, 7]),
        (225, 177, 2, &[0, 1, 2]),
        (281, 177, 3, &[2, 3]),
        (281, 233, 5, &[3, 4, 5]),
        (225, 233, 1, &[0, 1]),
    ];
    for (w, (u0, v0, hi, doors)) in WELLS.iter().zip(named) {
        assert_eq!((w.u0, w.v0, w.hi, w.doors), (u0, v0, hi, doors));
        assert_eq!(w.lo, doors[0]);
        let got = climb(w);
        let door = w.door();
        // Every wall block of the well is closed but for the doors of the named storeys.
        for y in floor_y(w.lo)..=floor_y(w.hi) + 4 {
            for u in w.u0 - 1..=w.u0 + 6 {
                for v in w.v0 - 1..=w.v0 + 6 {
                    let wall = u < w.u0 || u > w.u0 + 5 || v < w.v0 || v > w.v0 + 5;
                    if !wall {
                        continue;
                    }
                    let k = (y - STREET_Y).div_euclid(STOREY);
                    let r = (y - STREET_Y).rem_euclid(STOREY);
                    let open =
                        door.contains(&(u, v)) && w.doors.contains(&k) && (1..=3).contains(&r);
                    assert_eq!(c(u, y, v) == AIR, open, "the well's wall at {u} {y} {v}");
                }
            }
        }
        for &k in w.doors {
            for (u, v) in door {
                assert!(
                    got.contains(&world(u, floor_y(k) + 1, v)),
                    "the well at {u0} {v0} reaches storey {k}"
                );
                assert!(reached(u, floor_y(k) + 1, v), "the party at storey {k}");
            }
        }
        // And down again: from the highest door the lowest is reached.
        let inside = [w.u0 - 1, w.v0 - 1, w.u0 + 6, w.v0 + 6];
        let down =
            walk(
                world(door[0].0, floor_y(w.hi) + 1, door[0].1),
                &|(x, _, z)| within(inside, x - X0, z - Z0),
            );
        assert!(down.contains(&world(door[0].0, floor_y(w.lo) + 1, door[0].1)));
        // Closed above and below.
        for u in w.u0..=w.u0 + 5 {
            for v in w.v0..=w.v0 + 5 {
                assert_ne!(c(u, floor_y(w.lo), v), AIR);
                assert_ne!(c(u, floor_y(w.hi) + 4, v), AIR);
            }
        }
    }
    // The arrival tower's two never go all the way: nothing open between storeys 3 and 7 in the
    // north-west one, and the south-east one ends at 3 and 7.
    for y in floor_y(3) + 5..floor_y(7) {
        for u in 74..=79 {
            for v in 122..=127 {
                assert_ne!(c(u, y, v), AIR, "{u} {y} {v}");
            }
        }
    }
}

/// Every tower but the arrival tower is closed but for the rooms behind its street doors:
/// above its ground storey there is no air behind a front, and a walk from the street gets no
/// deeper into it than those rooms.
#[test]
fn every_other_tower_is_closed() {
    let design = [
        ("A1", 28),
        ("A2", 20),
        ("A3", 36),
        ("A4", 16),
        ("B1", 44),
        ("B4", 22),
        ("C1", 24),
        ("C4", 56),
        ("D1", 52),
        ("D2", 30),
        ("D3", 18),
        ("D4", 40),
    ];
    let (us, vs) = ([60, 164, 268, 372], [12, 116, 220, 324]);
    for (t, (name, storeys)) in TOWERS.iter().zip(design) {
        assert_eq!((t.name, t.storeys), (name, storeys));
        let (col, row) = (name.as_bytes()[0] - b'A', name.as_bytes()[1] - b'1');
        let (u, v) = (us[usize::from(col)], vs[usize::from(row)]);
        assert_eq!(t.b, [u, v, u + 79, v + 79], "{name}");
        // The roof, and the sky over it.
        let (mu, mv) = (u + 40, v + 40);
        if name != "A2" {
            assert_eq!(c(mu, floor_y(storeys), mv), TOWER_CONCRETE, "{name}'s roof");
        }
        assert_eq!(c(mu, floor_y(storeys) + 1, mv), AIR, "over {name}");
        assert_eq!(c(u, floor_y(storeys), v), TOWER_CONCRETE, "{name}'s corner");
        assert_eq!(c(u, floor_y(storeys) + 1, v), AIR, "over {name}'s corner");
        if name == "A2" {
            continue;
        }
        // One block behind the front nothing is open above the ground storey (on it: the passage
        // behind each street door, `every_door_of_the_city_opens_into_a_room`).
        for y in STREET_Y + 5..=floor_y(storeys) {
            for a in 1..79 {
                for (pu, pv) in [
                    (u + 1, v + a),
                    (u + 78, v + a),
                    (u + a, v + 1),
                    (u + a, v + 78),
                ] {
                    assert_ne!(c(pu, y, pv), AIR, "{name} is open at {pu} {y} {pv}");
                }
            }
        }
        for a in (2..78).step_by(5) {
            for d in (2..78).step_by(5) {
                for y in (STREET_Y + 7..floor_y(storeys)).step_by(7) {
                    assert_eq!(c(u + a, y, v + d), TOWER_CONCRETE, "{name}'s inside");
                }
            }
        }
    }
    assert_eq!(
        (CORE, CORE_STOREYS, floor_y(CORE_STOREYS)),
        ([164, 116, 347, 299], 12, 82)
    );
    let corners: Vec<i32> = CORE_TOWERS.iter().map(|t| t.storeys).collect();
    assert_eq!(corners, [34, 48, 26, 40]);
    for t in &CORE_TOWERS {
        let (u, v) = ((t.b[0] + t.b[2]) / 2, (t.b[1] + t.b[3]) / 2);
        assert_eq!(c(u, floor_y(t.storeys), v), TOWER_CONCRETE);
        assert_eq!(c(u, floor_y(t.storeys) + 1, v), AIR);
        assert!(within(
            [CORE[0] + 8, CORE[1] + 8, CORE[2] - 8, CORE[3] - 8],
            t.b[0],
            t.b[1]
        ));
    }
    assert_eq!(c(256, floor_y(12), 150), TOWER_CONCRETE, "the Core's roof");
    assert_eq!(c(256, floor_y(12) + 1, 150), AIR);
    // The tallest tower ends at Y 302; the storeys run from 12 to 56.
    let tallest = TOWERS.iter().map(|t| t.storeys).max().unwrap();
    assert_eq!((tallest, floor_y(tallest)), (56, 302));
    assert!(floor_y(tallest) < TOP_Y);
    // A walk from the street gets inside a closed tower only on its ground storey, into the
    // rooms behind its doors: on their floor, or up on the survey's case a room may hold,
    // and never deeper than nine blocks behind a front.
    for &(x, y, z) in party() {
        let (u, v) = (x - X0, z - Z0);
        for (i, t) in TOWERS.iter().enumerate() {
            let inside = within([t.b[0] + 1, t.b[1] + 1, t.b[2] - 1, t.b[3] - 1], u, v);
            let deep = within([t.b[0] + 10, t.b[1] + 10, t.b[2] - 10, t.b[3] - 10], u, v);
            let in_room = y == STREET_Y + 1 || (y == STREET_Y + 2 && b(x, y - 1, z) == LODESTONE);
            assert!(
                i == ARRIVAL || !inside || (in_room && !deep),
                "the walk is inside {} at {u} {y} {v}",
                t.name
            );
        }
    }
}

/// The grid of streets: 24 wide between the blocks, the boulevard along the west wall (60 with the
/// wall's own block), a lane of 11 along the other three walls.
#[test]
fn the_streets_have_their_widths() {
    let free = |u: i32, v: i32| stands(world(u, STREET_Y + 1, v));
    let runs = |cells: Vec<bool>| {
        let mut out = Vec::new();
        let mut start = None;
        for (i, f) in cells.iter().copied().chain([false]).enumerate() {
            match (f, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    out.push((s, i - 1));
                    start = None;
                }
                _ => {}
            }
        }
        out
    };
    // Along a line that crosses the Core's row, the streets right through are those at the edges
    // and beside the Core; along a row of towers all five.
    let across = runs((0..WIDTH).map(|u| free(u, 100)).collect());
    assert_eq!(across, [(1, 463 - 1)], "the street between rows 1 and 2");
    let across = runs((0..WIDTH).map(|u| free(u, 50)).collect());
    assert_eq!(
        across,
        [(1, 59), (140, 163), (244, 267), (348, 371), (452, 462)]
    );
    let down = runs((0..LENGTH).map(|v| free(150, v)).collect());
    assert_eq!(down, [(1, 415 - 1)], "the street between columns A and B");
    let down = runs((0..LENGTH).map(|v| free(100, v)).collect());
    assert_eq!(
        down.iter().filter(|r| r.1 - r.0 + 1 == 24).count(),
        3,
        "{down:?}"
    );
    assert_eq!((down[0], down[down.len() - 1]), ((1, 11), (404, 414)));
    // The street of the path across: a pavement three wide along each front, a kerb, the road.
    for u in 140..=163 {
        let want = match u {
            140..=142 | 161..=163 => [PAVEMENT].as_slice(),
            143 | 160 => &[KERB],
            _ => &[ROAD, ROAD_WORN],
        };
        assert!(want.contains(&c(u, STREET_Y, 150)), "the street at {u}");
    }
    // A lamp every six blocks along each pavement of the street of the path, the two sides
    // staggered by three, each a lantern on an iron post beside the kerb; under the low skywalk the
    // lantern hangs from it.
    let lamp = |u: i32, v: i32| {
        c(u, STREET_Y + 5, v) == LAMP_HEAD
            && (STREET_Y + 1..STREET_Y + 5).all(|y| c(u, y, v) == IRON_BARS)
    };
    for v in [120, 126, 132, 138, 144, 150, 156, 162, 168, 174, 186, 192] {
        assert!(lamp(142, v), "the lamp at 142 {v}");
    }
    for v in [123, 129, 135, 141, 147, 153, 159, 165, 171, 183, 189] {
        assert!(lamp(161, v), "the lamp at 161 {v}");
    }
    assert!(!lamp(161, 177) && !lamp(142, 180), "under the low skywalk");
    for (u, v) in [(161, 177), (142, 180)] {
        assert_eq!(
            c(u, STREET_Y + 4, v),
            LANTERN_HANGING,
            "a lantern hangs under it at {u} {v}"
        );
    }
    assert!(
        lamp(city::BOULEVARD_LAMPS_U, 99),
        "the boulevard's middle row"
    );
    // Seven skywalks between storeys 1 and 30; two run into the painted sky; one can be entered.
    assert_eq!(SKYWALKS.len(), 7);
    assert_eq!(SKYWALKS.iter().filter(|s| s.enter).count(), 1);
    assert!(SKYWALKS.iter().all(|s| (1..=30).contains(&s.storey)));
    let into_sky = SKYWALKS
        .iter()
        .filter(|s| s.along_x && (s.from == 0 || s.to == WIDTH - 2))
        .count();
    assert_eq!(into_sky, 2);
    for s in SKYWALKS.iter().filter(|s| !s.enter) {
        // Closed at both ends: a front, or the sky.
        let y = floor_y(s.storey) + 2;
        for end in [s.from - 1, s.to + 1] {
            let (u, v) = if s.along_x {
                (end, s.mid)
            } else {
                (s.mid, end)
            };
            assert_ne!(c(u, y, v), AIR, "a skywalk's end at {u} {y} {v}");
        }
    }
    // Eight canopies at the crossings.
    let canopies = (0..WIDTH)
        .flat_map(|u| (0..LENGTH).map(move |v| (u, v)))
        .filter(|&(u, v)| !within(CORE, u, v) && !TOWERS.iter().any(|t| within(t.b, u, v)))
        .filter(|&(u, v)| c(u, STREET_Y + 5, v) == TOWER_CONCRETE && free(u, v))
        .count();
    assert_eq!(
        canopies,
        8 * (16 * 16 - 4) + 24 * 5,
        "and the low skywalk's floor"
    );
}

/// The Central Courtyard: 48 x 48 less two corners, thirty high, forty windows on each front, a
/// room with a cord and a window behind each, the five-sided path, the circle and its shaft.
/// The Central Courtyard's windows, dark glass while a front sees, have
/// rooms behind them, two in three lit; invisible light hangs in front of them; tufts of grass
/// stand on its lawn.
#[test]
fn the_central_courtyards_windows_have_rooms_behind_and_light_before() {
    let (mut windows, mut roomed, mut lights, mut tufts) = (0, 0, 0, 0);
    for u in COURT[0] - 8..=COURT[2] + 8 {
        for v in COURT[1] - 8..=COURT[3] + 8 {
            for y in STREET_Y..=COURT_CEILING_Y {
                let b = c(u, y, v);
                if b == LIGHT_11 {
                    lights += 1;
                    assert!(in_court(u, v), "light out of the courtyard at {u} {y} {v}");
                }
                if b == GRASS_TUFT {
                    tufts += 1;
                    assert_eq!(y, STREET_Y + 1, "a tuft at {u} {y} {v}");
                    assert!(
                        matches!(c(u, STREET_Y, v), LAWN | LAWN_THIN),
                        "a tuft off the lawn at {u} {v}"
                    );
                }
                if !city::court_window_at(u + X0, y, v + Z0) {
                    continue;
                }
                windows += 1;
                assert!(
                    matches!(b, WINDOW_SHUT | GLASS),
                    "a window of the courtyard at {u} {y} {v}"
                );
                // The block behind it, away from the courtyard.
                let (du, dv) = if in_court(u + 1, v) {
                    (-1, 0)
                } else if in_court(u - 1, v) {
                    (1, 0)
                } else if in_court(u, v + 1) {
                    (0, -1)
                } else {
                    (0, 1)
                };
                if c(u + du, y, v + dv) == AIR {
                    roomed += 1;
                }
            }
        }
    }
    assert_eq!(windows, 4 * 160, "the windows of the four fronts");
    // All but those of the rooms that a room with a cord takes on its storey (16 blocks a front,
    // of which its own 8 glass blocks look into the room with the cord).
    assert_eq!(roomed, 4 * (160 - 8), "a room behind each window");
    assert_eq!(lights, 4 * 8 * 5, "a light before each pair of windows");
    assert!(tufts > 300, "{tufts} tufts of grass");
}

#[test]
fn the_central_courtyard_is_the_designs() {
    assert_eq!(COURT, [232, 184, 279, 231]);
    let cells: Vec<(i32, i32)> = (COURT[0]..=COURT[2])
        .flat_map(|u| (COURT[1]..=COURT[3]).map(move |v| (u, v)))
        .filter(|&(u, v)| in_court(u, v))
        .collect();
    assert_eq!(cells.len(), 48 * 48 - 2 * 12 * 12);
    assert!(!in_court(279, 184) && !in_court(268, 195) && in_court(267, 195));
    assert!(!in_court(232, 231) && !in_court(243, 220) && in_court(244, 220));
    assert!(in_court(232, 184) && in_court(279, 231));
    assert_eq!(COURT_CEILING_Y - STREET_Y - 1, 30);
    // Open from the floor to the ceiling but for the ten lamp posts (the four pillars of the first
    // build are gone since the rework) and the invisible light in front of the windows.
    for &(u, v) in &cells {
        assert_ne!(c(u, COURT_CEILING_Y, v), AIR, "the ceiling at {u} {v}");
        assert_eq!(
            c(u, STREET_Y, v) == AIR,
            in_circle(u, v),
            "the floor at {u} {v}"
        );
        for y in STREET_Y + 4..COURT_CEILING_Y {
            let post = COURT_LAMPS.contains(&(u, v)) && y <= STREET_Y + 5;
            let b = c(u, y, v);
            assert_eq!(!matches!(b, AIR | LIGHT_11 | LIGHT_15), post, "{u} {y} {v}");
        }
    }
    let lights = cells
        .iter()
        .filter(|&&(u, v)| c(u, COURT_CEILING_Y, v) == PEARLESCENT_FROGLIGHT)
        .count();
    assert_eq!(
        lights,
        12 * 12 - 2 * 9,
        "a grid of lights, one every four blocks"
    );
    // The walls around it are closed but for the four gates and the windows.
    for &(u, v) in &cells {
        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (wu, wv) = (u + du, v + dv);
            if in_court(wu, wv) {
                continue;
            }
            for y in STREET_Y..=COURT_CEILING_Y {
                let gate = FRONTS.iter().any(|f| within(f.gate, wu, wv))
                    && (STREET_Y + 1..=STREET_Y + 3).contains(&y);
                // The mouth of a front's vent (`vents_tests`).
                let mouth = vents::duct_at(wu + X0, y, wv + Z0).is_some();
                assert_eq!(
                    c(wu, y, wv) == AIR,
                    gate || mouth,
                    "the wall at {wu} {y} {wv}"
                );
            }
        }
    }
    // Forty windows on each front: storeys 1 to 5, eight a storey, each two by two.
    let named = [
        (Side::West, 2),
        (Side::South, 1),
        (Side::East, 3),
        (Side::North, 5),
    ];
    for (f, (side, storey)) in FRONTS.iter().zip(named) {
        assert_eq!((f.side, f.storey), (side, storey));
        assert_eq!(f.to - f.from + 1, 36);
        let at = |along: i32| match f.side {
            Side::West | Side::East => (f.line, along),
            Side::North | Side::South => (along, f.line),
        };
        let mut windows = 0;
        for k in 0..=5 {
            for along in f.from..f.to {
                let ((u, v), (u2, v2)) = (at(along), at(along + 1));
                let y = floor_y(k) + 2;
                let pane = |u: i32, y: i32, v: i32| matches!(c(u, y, v), WINDOW_SHUT | GLASS);
                let before = at(along - 1);
                if pane(u, y, v) && !pane(before.0, y, before.1) {
                    assert!(k >= 1, "no window on the ground storey");
                    assert!(pane(u2, y, v2) && pane(u, y + 1, v) && pane(u2, y + 1, v2));
                    assert!(!pane(u, y - 1, v) && !pane(u, y + 2, v));
                    windows += 1;
                }
            }
        }
        assert_eq!(windows, 40, "the {:?} front", f.side);
        let blocks = (f.from..=f.to)
            .flat_map(|a| (STREET_Y..=COURT_CEILING_Y).map(move |y| (a, y)))
            .filter(|&(a, y)| matches!(c(at(a).0, y, at(a).1), WINDOW_SHUT | GLASS))
            .count();
        assert_eq!(blocks, 160);
        // The room: 6 x 8, three high, white, its window glass, its cord hanging.
        let (w, l) = (f.room[2] - f.room[0] + 1, f.room[3] - f.room[1] + 1);
        assert_eq!((w.min(l), w.max(l)), (6, 8), "the room of {:?}", f.side);
        let y = floor_y(f.storey);
        for u in f.room[0]..=f.room[2] {
            for v in f.room[1]..=f.room[3] {
                assert_eq!(c(u, y, v), CITY_FLOOR);
                assert!(matches!(
                    c(u, y + 4, v),
                    CITY_CEILING | PEARLESCENT_FROGLIGHT
                ));
            }
        }
        let glass = front_glass(f);
        assert_eq!(
            glass.len(),
            8,
            "two windows of glass in the room of {:?}",
            f.side
        );
        for (x, gy, z) in glass {
            assert!(
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| within(f.room, x + dx - X0, z + dz - Z0)),
                "the glass at {x} {gy} {z} is the room's"
            );
            assert!(
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| in_court(x + dx - X0, z + dz - Z0)),
                "the glass at {x} {gy} {z} looks onto the courtyard"
            );
        }
        let cord = front_cord(f);
        assert_eq!(cord.len(), 2);
        for (x, cy, z) in cord {
            assert_eq!(b(x, cy, z), CHAIN, "the cord of {:?}", f.side);
            assert!(within(f.room, x - X0, z - Z0));
        }
        assert_ne!(b(cord[1].0, cord[1].1 + 1, cord[1].2), AIR, "it hangs");
        assert_eq!(
            b(cord[0].0, cord[0].1 - 1, cord[0].2),
            AIR,
            "a hand reaches it"
        );
        // The one open door of its front on its storey: every other block of the ring's room
        // side is closed there, as a party sees it (the doors of the rooms behind the windows
        // are open in the world and shut for a party until it opens them).
        let open = (0..64)
            .flat_map(|a| {
                [
                    (224, 176 + a),
                    (287, 176 + a),
                    (224 + a, 176),
                    (224 + a, 239),
                ]
            })
            .filter(|&(u, v)| c(u, y + 1, v) == AIR && door_leaf(u + X0, y + 1, v + Z0).is_none())
            .filter(|&(u, v)| !WELLS[3..].iter().any(|w| w.door().contains(&(u, v))))
            .collect::<HashSet<_>>();
        let mut want: HashSet<(i32, i32)> = f.door.into_iter().collect();
        want.extend(
            FRONTS
                .iter()
                .filter(|g| g.storey == f.storey && g.side != f.side)
                .flat_map(|g| g.door),
        );
        if f.storey == 0 {
            unreachable!("no room with a cord on the ground storey");
        }
        assert_eq!(open, want, "the doors of storey {}", f.storey);
    }
    // The circle: seven across in the middle, a hole in the world, the shaft under it.
    assert_eq!(CIRCLE, (256, 208));
    let circle: Vec<(i32, i32)> = cells
        .iter()
        .copied()
        .filter(|&(u, v)| in_circle(u, v))
        .collect();
    assert_eq!(circle.len(), 37);
    assert_eq!(circle.iter().filter(|c| c.1 == 208).count(), 7);
    assert_eq!(circle.iter().filter(|c| c.0 == 256).count(), 7);
    for &(u, v) in &circle {
        assert!(city::circle(u + X0, v + Z0));
        for y in -60..=STREET_Y + 3 {
            assert_eq!(c(u, y, v), AIR, "the shaft at {u} {y} {v}");
        }
        assert_eq!(c(u, -61, v), BLACK_WOOL, "the shaft's floor");
    }
    assert_eq!((SHAFT_FLOOR_Y, FALL_END_Y > SHAFT_FLOOR_Y + 8), (-61, true));
    assert!(!city::circle(X0 + 252, Z0 + 208) && !city::circle(0, 0));
    // The five-sided path: paved, closed around the circle, about 28 across, a road from each gate.
    let paved = |u: i32, v: i32| matches!(c(u, STREET_Y, v), PAVING | PAVING_WORN);
    // No light in the floor: lamps on ten posts and in the walls light it (the
    // walls' lamps are invisible light before the wall), the ceiling's light does
    // not come down thirty blocks. Every cell of the floor is within thirteen blocks (along the
    // ground) of a lamp, the reach the first build held its floor lights to.
    let lamps: Vec<(i32, i32)> = (COURT[0] - 1..=COURT[2] + 1)
        .flat_map(|u| (COURT[1] - 1..=COURT[3] + 1).map(move |v| (u, v)))
        .filter(|&(u, v)| {
            (STREET_Y + 1..=STREET_Y + 5).any(|y| matches!(c(u, y, v), LIGHT_15 | LAMP_HEAD))
        })
        .collect();
    assert_eq!(
        lamps.len(),
        10 + 23,
        "ten posts and the walls' lamps: {lamps:?}"
    );
    for (u, v) in COURT_LAMPS {
        assert!(
            in_court(u, v) && !in_circle(u, v) && !paved(u, v),
            "the post at {u} {v}"
        );
        assert_eq!(c(u, STREET_Y + 5, v), LAMP_HEAD);
    }
    for &(u, v) in &cells {
        let near = lamps
            .iter()
            .any(|&(lu, lv)| (lu - u).abs() + (lv - v).abs() <= 13);
        assert!(near || in_circle(u, v), "no lamp near {u} {v}");
    }
    let path: Vec<(i32, i32)> = cells
        .iter()
        .copied()
        .filter(|&(u, v)| paved(u, v) && (u - 256).pow(2) + (v - 208).pow(2) > 25)
        .collect();
    // Its width, measured off the four roads.
    let off_road = |p: &&(i32, i32)| !(206..=209).contains(&p.1) && !(254..=257).contains(&p.0);
    let (u1, u2) = (
        path.iter().filter(off_road).map(|p| p.0).min().unwrap(),
        path.iter().filter(off_road).map(|p| p.0).max().unwrap(),
    );
    assert!(
        (26..=30).contains(&(u2 - u1 + 1)),
        "the path is {} across",
        u2 - u1 + 1
    );
    // The lawn cannot be crossed from the circle to a wall without stepping on the path.
    let mut seen = HashSet::from([(252, 208)]);
    let mut queue = VecDeque::from([(252, 208)]);
    while let Some((u, v)) = queue.pop_front() {
        for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (u + du, v + dv);
            if in_court(n.0, n.1) && !path.contains(&n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    assert!(seen.len() < 500, "the path closes around the circle");
    assert!(
        seen.iter()
            .all(|&(u, v)| (u - 256).abs() <= 14 && (v - 208).abs() <= 14)
    );
    for f in &FRONTS {
        let (u, v) = ((f.gate[0] + f.gate[2]) / 2, (f.gate[1] + f.gate[3]) / 2);
        let (du, dv) = (
            (256 - u).signum() * i32::from((u - 256).abs() > 8),
            (208 - v).signum() * i32::from((v - 208).abs() > 8),
        );
        let (mut pu, mut pv) = (u, v);
        while in_court(pu + du, pv + dv) || !in_court(pu, pv) {
            pu += du;
            pv += dv;
            if in_court(pu, pv) && seen.contains(&(pu, pv)) {
                break;
            }
            assert!(
                !in_court(pu, pv) || paved(pu, pv),
                "the road from the {:?} gate at {pu} {pv}",
                f.side
            );
        }
        assert!(
            seen.contains(&(pu, pv)),
            "the road of {:?} ends inside the path",
            f.side
        );
    }
    let lawn = cells
        .iter()
        .filter(|&&(u, v)| matches!(c(u, STREET_Y, v), LAWN | LAWN_THIN | EARTH))
        .count();
    assert!(lawn > 1000, "lawn between: {lawn}");
    // The raised walkway along the north front with its glass rail.
    let rail = (232..=267)
        .filter(|&u| c(u, STREET_Y + 2, 186) == GLASS)
        .count();
    assert!(rail >= 20, "{rail}");
    assert!(reached(236, STREET_Y + 2, 185), "the walkway");
    // A table beside the circle.
    let (x, y, z) = TABLES[5];
    assert!(in_court(x - X0, z - Z0) && y == STREET_Y + 1);
    assert!((x - X0 - 256).abs() <= 7 && (z - Z0 - 208).abs() <= 7);
}

/// "Seen here?" is false under every arcade, canopy and skywalk, in a shop's front and indoors, true
/// on open street and open courtyard, and true under glass. No door has a hood any more.
#[test]
fn cover_is_what_the_rule_says() {
    let seen = |u: i32, y: i32, v: i32| seen_here(u + X0, y, v + Z0);
    let feet = STREET_Y + 1;
    let (mut open, mut covered) = (0, 0);
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            if !stands(world(u, feet, v)) {
                continue;
            }
            // What is over this place, read from the blocks themselves.
            let over = (feet + 2..=feet + 7).any(|y| !matches!(c(u, y, v), AIR | GLASS));
            assert_eq!(seen(u, feet, v), !over, "at {u} {v}");
            let street = !within(CORE, u, v) && !TOWERS.iter().any(|t| within(t.b, u, v));
            if street {
                // In the street only a canopy or a skywalk covers.
                let canopy = c(u, STREET_Y + 5, v) == TOWER_CONCRETE;
                let skywalk = (feet + 2..=feet + 7).any(|y| c(u, y, v) != AIR) && !canopy;
                assert_eq!(
                    seen(u, feet, v),
                    !canopy && !skywalk,
                    "the street at {u} {v}"
                );
                assert!(!skywalk || (140..=163).contains(&u) && (176..=180).contains(&v));
                open += usize::from(seen(u, feet, v));
                covered += usize::from(!seen(u, feet, v));
            }
        }
    }
    assert!(open > 60_000, "open street: {open}");
    assert_eq!(
        covered,
        8 * (16 * 16 - 4) + 24 * 5,
        "canopies and the low skywalk"
    );
    // The arrival tower: its arcade covers, its courtyard does not; its door covers.
    for u in 73..=126 {
        for v in 129..=182 {
            if within(A2_COURT, u, v) {
                let free = stands(world(u, feet, v));
                assert!(!free || seen(u, feet, v), "the courtyard at {u} {v}");
            } else if stands(world(u, feet, v)) {
                assert!(!seen(u, feet, v), "the arcade at {u} {v}");
            }
        }
    }
    for u in A2_DOOR[0]..=A2_DOOR[2] {
        assert!(!seen(u, feet, 156), "the door's passage at {u}");
    }
    assert!(seen(140, feet, 156), "the street before the door");
    // The Central Courtyard is open ground: its ceiling is thirty blocks up.
    assert!(seen(240, feet, 208) && seen(256, feet, 196) && seen(250, feet, 208));
    assert!(!seen(228, feet, 207), "the west gate");
    assert!(!seen(200, feet, 207), "the west hall");
    // Indoors: every corridor and room the walk reaches above the ground.
    for &(x, y, z) in party() {
        let (u, v) = (x - X0, z - Z0);
        if u >= 60 && y > feet + 1 && !in_court(u, v) && !within(A2_COURT, u, v) {
            assert!(!seen_here(x, y, z), "indoors at {u} {y} {v}");
        }
    }
    // Under glass: the skywalk between its ribs, and a room with a cord is not hidden by its
    // window (that is the code's rule; the map says the window is glass).
    assert!(seen(20, floor_y(10) + 1, 156), "glass hides nothing");
    assert!(!seen(26, floor_y(10) + 1, 156), "a rib is concrete");
    assert!(!seen_here(X0 - 5, 73, 60), "Level 4 is not the city");
    assert!(
        !seen_here(X0 + 10, STREET_Y, 60),
        "nobody stands in the ground"
    );
}

/// On the street between the arrival tower's door and the Core's gate there is a way on which no
/// stretch of open ground is longer than 14 blocks between two places of cover.
#[test]
fn the_street_can_be_crossed_between_two_waves() {
    let feet = STREET_Y + 1;
    let (from, to) = ((139, 155), (164, 207));
    assert!(stands(world(from.0, feet, from.1)) && stands(world(to.0, feet, to.1)));
    let crossing = |limit: i32| {
        let mut best: HashMap<(i32, i32), i32> = HashMap::from([(from, 0)]);
        let mut queue = VecDeque::from([(from, 0)]);
        while let Some(((u, v), run)) = queue.pop_front() {
            if best.get(&(u, v)).is_some_and(|&r| r < run) {
                continue;
            }
            for (du, dv) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (u + du, v + dv);
                if !within([139, 116, 164, 299], n.0, n.1) || !stands(world(n.0, feet, n.1)) {
                    continue;
                }
                let next = if seen_here(n.0 + X0, feet, n.1 + Z0) {
                    run + 1
                } else {
                    0
                };
                if next > limit || best.get(&n).is_some_and(|&r| r <= next) {
                    continue;
                }
                best.insert(n, next);
                queue.push_back((n, next));
            }
        }
        best.contains_key(&to)
    };
    assert!(crossing(14), "a way with no open stretch longer than 14");
    assert!(!crossing(4), "and it is a crossing: cover does not join up");
}

/// Windows that see are exactly those of storeys 1 to 4 along the streets and of the two
/// courtyards; the map lists them by zone; each is in one zone; no zone has more than 640 blocks.
#[test]
fn the_windows_that_see_are_listed_by_zone() {
    let zones = zones();
    assert_eq!(zones.len(), ZONES);
    let mut listed: HashMap<Cell, usize> = HashMap::new();
    for (i, zone) in zones.iter().enumerate() {
        assert!(!zone.windows.is_empty(), "{}", zone.name);
        assert!(
            zone.windows.len() <= 640,
            "{}: {}",
            zone.name,
            zone.windows.len()
        );
        assert_eq!(zone.windows.len() % 4, 0, "{}: whole windows", zone.name);
        for &w in &zone.windows {
            assert!(listed.insert(w, i).is_none(), "{w:?} is in two zones");
        }
        let (x, y, z) = zone.music;
        assert!(
            stands((x, y, z)),
            "the music of {} at {x} {y} {z}",
            zone.name
        );
        assert_eq!(y, STREET_Y + 1);
        for &(wx, _, wz) in &zone.windows {
            assert!(
                (wx - x).abs() <= 100 && (wz - z).abs() <= 100,
                "{}: a window far from its music",
                zone.name
            );
        }
    }
    // Every shut window of storeys 1 to 4 (to 5 around the Central Courtyard) and no other.
    let mut found = 0;
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            for y in floor_y(1)..floor_y(6) {
                let (x, _, z) = world(u, y, v);
                let k = (y - STREET_Y).div_euclid(STOREY);
                let central = (-1..=1).any(|du| (-1..=1).any(|dv| in_court(u + du, v + dv)));
                let want = c(u, y, v) == WINDOW_SHUT && (k <= 4 || central);
                assert_eq!(sees(x, y, z), want, "the window at {u} {y} {v}");
                assert_eq!(window_zone(x, y, z), listed.get(&(x, y, z)).copied());
                found += usize::from(want);
            }
        }
    }
    assert_eq!(found, listed.len());
    assert!(
        !sees(X0 + 60, floor_y(6) + 2, Z0 + 14),
        "a high window never sees"
    );
    // The numbers: a tower's front 19 windows a storey, the arrival courtyard 11, the Central
    // Courtyard 8 less the room's two.
    assert_eq!(zones[0].windows.len(), 19 * 4 * 4);
    assert_eq!(zones[ARRIVAL_ZONES].windows.len(), 11 * 4 * 4);
    for (i, f) in FRONTS.iter().enumerate() {
        let zone = &zones[CENTRAL_ZONES + i];
        assert_eq!(zone.windows.len(), 160 - 8, "{}", zone.name);
        assert!(zone.name.ends_with(&format!("{:?}", f.side)));
        let (x, _, z) = zone.music;
        assert!(in_court(x - X0, z - Z0));
    }
    for zone in &zones[ARRIVAL_ZONES..CENTRAL_ZONES] {
        let (x, _, z) = zone.music;
        assert!(within(A2_COURT, x - X0, z - Z0), "{}", zone.name);
    }
    assert!(MUSIC_REACH >= 24);
    // From storey 9 up one window in five is a picture, the same every time; none lower.
    let (mut pictures, mut high) = (0, 0);
    for t in TOWERS.iter() {
        for y in floor_y(1)..floor_y(t.storeys) {
            for a in 0..80 {
                let lit = match c(t.b[0], y, t.b[1] + a) {
                    WINDOW_LIT => true,
                    WINDOW_SHUT => false,
                    _ => continue,
                };
                let k = (y - STREET_Y).div_euclid(STOREY);
                assert!(!lit || k >= 9, "a picture on storey {k}");
                if k >= 9 {
                    high += 1;
                    pictures += usize::from(lit);
                }
            }
        }
    }
    let share = pictures as f64 / high as f64;
    assert!((0.17..0.23).contains(&share), "pictures: {share}");
}

/// Light: white indoors from a light every four blocks, none dead; red lamps outdoors.
#[test]
fn every_corridor_has_its_lights() {
    let mut cells = 0;
    for &(x, y, z) in party() {
        let (u, v) = (x - X0, z - Z0);
        // The arrival tower's ground storey is an arcade and a doorway: no white light outdoors.
        // The rooms behind the Central Courtyard's windows are walked into now, and one
        // in three of them is dark, as it was built.
        let indoors = u >= 60
            && !city::behind_court_window(x, y, z)
            && y > STREET_Y + 1
            && !(within(TOWERS[ARRIVAL].b, u, v) && y < floor_y(1))
            && !within(A2_COURT, u, v)
            && !in_court(u, v)
            && !WELLS
                .iter()
                .any(|w| within([w.u0 - 1, w.v0 - 1, w.u0 + 6, w.v0 + 6], u, v));
        if !indoors {
            continue;
        }
        cells += 1;
        let lit = (-4..=4).any(|du| {
            (-4..=4)
                .any(|dv| (y + 1..=y + 3).any(|h| c(u + du, h, v + dv) == PEARLESCENT_FROGLIGHT))
        });
        assert!(lit, "no light near {u} {y} {v}");
    }
    assert!(cells > 3000, "{cells}");
    for w in WELLS.iter() {
        let lights = (floor_y(w.lo)..=floor_y(w.hi) + 4)
            .flat_map(|y| (w.u0 - 1..=w.u0 + 6).map(move |u| (u, y)))
            .flat_map(|(u, y)| (w.v0 - 1..=w.v0 + 6).map(move |v| (u, y, v)))
            .filter(|&(u, y, v)| c(u, y, v) == PEARLESCENT_FROGLIGHT)
            .count();
        assert!(
            lights > usize::try_from(w.hi - w.lo).unwrap(),
            "a light a storey"
        );
    }
}

/// The city retextures only its own twenty blocks and is built of nothing another level retextures.
#[test]
fn the_city_is_built_of_its_own_blocks() {
    let mut seen = HashSet::new();
    for (u, v) in [
        (0, 150),
        (70, 125),
        (100, 150),
        (130, 150),
        (150, 180),
        (230, 200),
        // The west front's vent.
        (220, 184),
        (256, 208),
        (300, 60),
        (460, 410),
    ] {
        for du in 0..16 {
            for dv in 0..16 {
                for y in SHAFT_FLOOR_Y..=120 {
                    seen.insert(c(u + du, y, v + dv));
                }
            }
        }
    }
    // The shops' shutters stand in some bays of the towers' fronts, one block back.
    for t in &TOWERS {
        for u in t.b[0]..=t.b[2] {
            for v in [t.b[1], t.b[1] + 1, t.b[3] - 1, t.b[3]] {
                seen.insert(c(u, STREET_Y + 1, v));
            }
        }
    }
    for &block in &seen {
        if let Some(r) = RETEXTURES.iter().find(|r| r.block == block) {
            assert!(
                r.owner == Owner::City || r.owner == Owner::Ducts,
                "{:?} is another level's",
                describe(block)
            );
        }
    }
    for r in RETEXTURES.iter().filter(|r| r.owner == Owner::City) {
        assert!(seen.contains(&r.block), "{} never shows", r.texture);
    }
    for block in [
        LIGHT_15, LAMP_HEAD, WINDOW_LIT, ANDESITE, IRON_BARS, CHAIN, GLASS,
    ] {
        assert!(seen.contains(&block), "{:?}", describe(block));
    }
    // The circle's wood is packets only: in the world the circle is a hole.
    assert!(!seen.contains(&STRIPPED_BIRCH_WOOD));
    assert_eq!(
        describe(STRIPPED_BIRCH_WOOD).unwrap().0,
        "minecraft:stripped_birch_wood"
    );
}

/// The light a palette block gives, as the renderer (and the game) count it.
fn light_of(block: u8) -> u8 {
    let (name, props) = describe(block).unwrap();
    super::render::emission(name.trim_start_matches("minecraft:"), &props)
}

/// The rework of the look: no surface a player walks on or walks beside on the
/// path through the city is a vanilla block drawn as a stand-in; every one is a picture of the
/// pack's. What is left are things, not surfaces, each named here with why.
#[test]
fn no_vanilla_stand_in_is_a_ground_or_wall_of_the_path() {
    let retextured = |b: u8| RETEXTURES.iter().any(|r| r.block == b);
    let mut left = std::collections::BTreeMap::new();
    let desk = |(x, y, z): Cell| {
        [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .any(|&(dx, dz)| {
                describe(b(x + dx, y, z + dz))
                    .is_some_and(|(n, _)| n == "minecraft:dark_oak_trapdoor")
            })
    };
    for &(x, y, z) in party() {
        if !city::contains(x, z) {
            continue;
        }
        let mut look = vec![(x, y - 1, z)];
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            look.push((x + dx, y, z + dz));
            look.push((x + dx, y + 1, z + dz));
        }
        for (x, y, z) in look {
            let block = b(x, y, z);
            if block != AIR && !retextured(block) {
                let name = describe(block).unwrap().0;
                // The chair of a room behind the courtyard's windows stands at its desk,
                // and the party walks into those rooms.
                if name == "minecraft:dark_oak_stairs" {
                    assert!(desk((x, y, z)), "a chair without a desk at {x} {y} {z}");
                }
                *left.entry(name).or_insert(0_u32) += 1;
            }
        }
    }
    let things = [
        // Glass: the rails, the rooms' windows onto the courtyard, the skywalk.
        // The shops' lit windows: the city's lit window, as in the fronts above.
        "minecraft:redstone_lamp",
        // The lamps' lanterns.
        "minecraft:lantern",
        "minecraft:glass",
        // Doors and the vents' covers (the pack draws both by the game's own names), the stairs.
        "minecraft:iron_door",
        "minecraft:iron_trapdoor",
        "minecraft:polished_andesite_stairs",
        // The lamps (lanterns on iron posts) and the stairwells' rails, the cords, the props: the
        // tables' desks, the cases, the fence and the observer of the arrival storey.
        "minecraft:iron_bars",
        "minecraft:iron_chain",
        "minecraft:dark_oak_trapdoor",
        // The chairs at those desks (checked above to stand at one).
        "minecraft:dark_oak_stairs",
        "minecraft:lodestone",
        "minecraft:dark_oak_fence",
        "minecraft:observer",
        // The lawns' tufts of grass: the pack draws short dry grass (Java).
        "minecraft:short_dry_grass",
    ];
    let wrong: Vec<_> = left.keys().filter(|n| !things.contains(n)).collect();
    assert!(
        wrong.is_empty(),
        "stand-ins on the path: {wrong:?} of {left:?}"
    );
}

/// No light is set in a courtyard's floor: the Central Courtyard's floor lights of the first build
/// are gone (they spoiled the floor's look).
#[test]
fn the_courtyards_have_no_light_in_their_floor() {
    let mut cells = 0;
    for u in 0..WIDTH {
        for v in 0..LENGTH {
            if in_court(u, v) || within(A2_COURT, u, v) {
                cells += 1;
                let floor = c(u, STREET_Y, v);
                assert_eq!(light_of(floor), 0, "{:?} at {u} {v}", describe(floor));
            }
        }
    }
    assert!(cells > 3000, "{cells}");
}

/// Every column has a base and a head, carries something, and is at most six times as high as it
/// is wide; no free-standing shaft stands in a courtyard.
#[test]
fn every_column_has_a_base_and_a_head_and_carries_something() {
    let (mut columns, mut shafts) = (0, 0);
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            for y in STREET_Y + 1..=STREET_Y + 6 {
                if c(u, y, v) == COLUMN {
                    shafts += 1;
                }
                let base = c(u, y, v) == COLUMN_CAP && c(u, y + 1, v) == COLUMN;
                if !base {
                    continue;
                }
                let under = c(u, y - 1, v);
                assert!(
                    !matches!(under, AIR | COLUMN | COLUMN_CAP),
                    "a column stands on nothing at {u} {y} {v}"
                );
                let mut top = y + 1;
                while c(u, top, v) == COLUMN {
                    top += 1;
                }
                assert_eq!(c(u, top, v), COLUMN_CAP, "the head at {u} {top} {v}");
                assert_ne!(c(u, top + 1, v), AIR, "carries nothing at {u} {v}");
                let high = top - y + 1;
                assert!(high <= 6, "{high} high at {u} {v}");
                shafts -= high - 2;
                columns += 1;
            }
        }
    }
    assert_eq!(shafts, 0, "a shaft without its base and head");
    // The canopies' corner posts and the arrival courtyard's arcade.
    assert!(columns >= 8 * 4 + 40, "{columns} columns");
    for u in 0..WIDTH {
        for v in 0..LENGTH {
            if in_court(u, v) {
                for y in STREET_Y + 6..COURT_CEILING_Y {
                    assert!(
                        matches!(c(u, y, v), AIR | LIGHT_11 | LIGHT_15),
                        "a shaft in the courtyard at {u} {y} {v}"
                    );
                }
            } else if within(A2_COURT, u, v) {
                for y in STREET_Y + 6..=TOP_Y {
                    assert_eq!(
                        c(u, y, v),
                        AIR,
                        "a shaft in the arrival courtyard at {u} {y} {v}"
                    );
                }
            }
        }
    }
}

/// The street lamps stand at their distance: a post four high with its light on top, on the
/// pavement beside the kerb (three from the front, so two blocks of pavement stay free before every
/// door and shop) or in the boulevard's middle row; six apart along a front; nothing low over them
/// (a skywalk may cross high over a post). Under a canopy or the low skywalk the lantern hangs from
/// it instead, one block under, with air down to the ground.
#[test]
fn the_lamp_posts_stand_at_their_distance() {
    let masses: Vec<[i32; 4]> = std::iter::once(CORE)
        .chain(TOWERS.iter().map(|t| t.b))
        .collect();
    let reach = |b: [i32; 4], u: i32, v: i32| (b[0] - u).max(u - b[2]).max(b[1] - v).max(v - b[3]);
    let mut rows: HashMap<(bool, i32), Vec<i32>> = HashMap::new();
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            if in_court(u, v) || within(A2_COURT, u, v) || c(u, STREET_Y + 5, v) != LAMP_HEAD {
                continue;
            }
            assert!(
                (STREET_Y + 1..STREET_Y + 5).all(|y| c(u, y, v) == IRON_BARS),
                "the post at {u} {v}"
            );
            assert!(
                (STREET_Y + 6..=STREET_Y + city::LAMP_CLEAR).all(|y| c(u, y, v) == AIR),
                "something over the lamp at {u} {v}"
            );
            let d = masses.iter().map(|&b| reach(b, u, v)).min().unwrap();
            if u == city::BOULEVARD_LAMPS_U {
                assert!(matches!(c(u, STREET_Y, v), ROAD | ROAD_WORN), "{u} {v}");
                rows.entry((true, u)).or_default().push(v);
                continue;
            }
            assert_eq!(d, city::PAVEMENT_WIDTH, "the lamp at {u} {v}");
            assert_eq!(c(u, STREET_Y, v), PAVEMENT, "the lamp at {u} {v}");
            // Its row: the line it stands on along the front.
            let along_v = masses
                .iter()
                .any(|&b| reach(b, u, v) == d && v >= b[1] && v <= b[3]);
            if along_v {
                rows.entry((true, u)).or_default().push(v);
            } else {
                rows.entry((false, v)).or_default().push(u);
            }
        }
    }
    let lamps: usize = rows.values().map(Vec::len).sum();
    assert!(lamps > 800, "{lamps} lamps");
    let mut hanging = 0;
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            if in_court(u, v) || c(u, STREET_Y + 4, v) != LANTERN_HANGING {
                continue;
            }
            assert_ne!(
                c(u, STREET_Y + 5, v),
                AIR,
                "the lantern at {u} {v} hangs from nothing"
            );
            assert!(
                (STREET_Y + 1..STREET_Y + 4).all(|y| c(u, y, v) == AIR),
                "under the lantern at {u} {v}"
            );
            hanging += 1;
        }
    }
    assert!(hanging > 8 * 4, "{hanging} lanterns hanging");
    for (row, places) in &rows {
        for pair in places.windows(2) {
            assert_eq!(
                (pair[1] - pair[0]).rem_euclid(city::LAMP_SPACING),
                0,
                "lamps of the row {row:?} at {pair:?}"
            );
        }
    }
}

/// Nothing in the city shows cyan or pink: every block of the streets and courtyards up to six over
/// the ground, and every block of the sample chunks from the shafts' floor up, is drawn by the pack
/// (its picture's mean colour) or by the game (its flat stand-in colour), and neither colour is a
/// strong cyan or a strong pink.
#[test]
fn nothing_in_the_city_is_cyan_or_pink() {
    let mut seen = HashSet::new();
    for u in 0..WIDTH {
        for v in 0..LENGTH {
            for y in STREET_Y..=STREET_Y + 6 {
                seen.insert(c(u, y, v));
            }
        }
    }
    for (u, v) in [
        (70, 125),
        (100, 150),
        (150, 180),
        (230, 200),
        (256, 208),
        (460, 410),
    ] {
        for du in 0..16 {
            for dv in 0..16 {
                for y in SHAFT_FLOOR_Y..=120 {
                    seen.insert(c(u + du, y, v + dv));
                }
            }
        }
    }
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pack/textures/block");
    let colour = |block: u8| -> [f32; 3] {
        if let Some(r) = RETEXTURES.iter().find(|r| r.block == block) {
            let bytes = std::fs::read(folder.join(format!("{}.png", r.texture))).unwrap();
            return super::render::decode_png(&bytes).unwrap().mean();
        }
        let (name, _) = describe(block).unwrap();
        let (flat, _) = super::render::stand_in(name.trim_start_matches("minecraft:"));
        flat.map(|c| f32::from(c) / 255.0)
    };
    let mut checked = 0;
    for &block in &seen {
        if block == AIR {
            continue;
        }
        let [r, g, b] = colour(block);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let strong = high > 0.3 && (high - low) / high > 0.4;
        // Cyan: green and blue high, red low; pink: red and blue high, green low.
        let cyan = strong && r == low && g > 0.6 * high && b > 0.6 * high;
        let pink = strong && g == low && r > 0.6 * high && b > 0.5 * high;
        assert!(
            !cyan && !pink,
            "{:?} shows {:?}",
            describe(block),
            [r, g, b]
        );
        checked += 1;
    }
    assert!(checked > 40, "{checked} kinds of block");
}

/// The shops light the street and give it cover: in each bay of a front's ground storey, between
/// two doors, a shop five wide set one block back, three high, the front's plinth over it; at its
/// back two lit windows with a pier between them, or its shutter down with a lit window on each
/// side. Every block of a front's ground storey along a street is at most four from a lit window,
/// and a player who stands in a shop is under cover.
#[test]
fn the_shops_light_the_street() {
    let masses: Vec<[i32; 4]> = std::iter::once(CORE)
        .chain(TOWERS.iter().map(|t| t.b))
        .collect();
    let street = |u: i32, v: i32| {
        !masses.iter().any(|&b| within(b, u, v)) && !in_court(u, v) && c(u, STREET_Y, v) != AIR
    };
    // The city as a party sees it before it opens a door: a shop is a gap in the front
    // a party sees, a doorway is a shut door.
    let seen =
        |u: i32, y: i32, v: i32| door_leaf(u + X0, y, v + Z0).unwrap_or_else(|| c(u, y, v));
    let (mut lit, mut shops, mut far) = (0, 0, Vec::new());
    for &b in &masses {
        // Each front: its first block, the way along it, the way out, its length.
        let fronts = [
            ((b[0], b[1]), (0, 1), (-1, 0), b[3] - b[1] + 1),
            ((b[2], b[1]), (0, 1), (1, 0), b[3] - b[1] + 1),
            ((b[0], b[1]), (1, 0), (0, -1), b[2] - b[0] + 1),
            ((b[0], b[3]), (1, 0), (0, 1), b[2] - b[0] + 1),
        ];
        for ((u0, v0), (au, av), (ou, ov), len) in fronts {
            let at = |t: i32| (u0 + au * t, v0 + av * t);
            let window = |t: i32| {
                let (u, v) = at(t);
                (STREET_Y + 1..=STREET_Y + 3).all(|y| c(u - ou, y, v - ov) == WINDOW_LIT)
            };
            // Off the corners, where the front's ends turn.
            for t in 5..len - 5 {
                let (u, v) = at(t);
                if !street(u + ou, v + ov) || !street(u + ou + au, v + ov + av) {
                    continue;
                }
                if seen(u, STREET_Y + 1, v) == AIR && seen(u, STREET_Y + 4, v) == PLINTH {
                    shops += 1;
                    assert!(
                        (STREET_Y + 1..=STREET_Y + 3).all(|y| seen(u, y, v) == AIR),
                        "the shop at {u} {v}"
                    );
                    assert!(
                        !seen_here(u + X0, STREET_Y + 1, v + Z0),
                        "in the shop at {u} {v}"
                    );
                }
                lit += usize::from(window(t));
                if !(-4..=4).any(|d| (0..len).contains(&(t + d)) && window(t + d)) {
                    far.push((u, v));
                }
            }
        }
    }
    assert!(lit > 1000, "{lit} lit shop windows");
    assert!(shops > 1500, "{shops} blocks of shops");
    assert!(
        far.len() <= 40,
        "{} fronts' blocks far from a shop's light: {:?}",
        far.len(),
        &far[..far.len().min(20)]
    );
}

/// A street door: two leaves two high in the front's plane, exactly two blocks of lintel over them
/// (one row, the doors' width), the front's own plinth over that, and nothing at all before it over
/// the pavement.
#[test]
fn a_street_door_has_two_blocks_over_it_and_nothing_before_it() {
    let masses: Vec<[i32; 4]> = std::iter::once(CORE)
        .chain(TOWERS.iter().map(|t| t.b))
        .collect();
    let is_door = |b: u8| b != AIR && describe(b).is_some_and(|(n, _)| n.ends_with("_door"));
    // The city as a party sees it before it opens a door (the world has the doorway).
    let c = |u: i32, y: i32, v: i32| {
        let (x, y, z) = world(u, y, v);
        door_leaf(x, y, z).unwrap_or_else(|| b(x, y, z))
    };
    let mut doors = 0;
    for u in 1..WIDTH - 1 {
        for v in 1..LENGTH - 1 {
            if !is_door(c(u, STREET_Y + 1, v)) || !masses.iter().any(|&b| within(b, u, v)) {
                continue;
            }
            // The street before it.
            let out = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .into_iter()
                .find(|&(du, dv)| {
                    let (nu, nv) = (u + du, v + dv);
                    !masses.iter().any(|&b| within(b, nu, nv))
                        && !in_court(nu, nv)
                        && !within(A2_COURT, nu, nv)
                });
            let Some((du, dv)) = out else { continue };
            doors += 1;
            assert!(is_door(c(u, STREET_Y + 2, v)), "the door's top at {u} {v}");
            assert_eq!(
                c(u, STREET_Y + 3, v),
                TOWER_CONCRETE,
                "the lintel at {u} {v}"
            );
            assert_eq!(c(u, STREET_Y + 4, v), PLINTH, "over the lintel at {u} {v}");
            for y in STREET_Y + 1..=STREET_Y + 4 {
                assert_eq!(c(u + du, y, v + dv), AIR, "before the door at {u} {y} {v}");
            }
            // Beside it in the front's plane: its other leaf or the wall, never a shop's opening.
            for side in [-1, 1] {
                let beside = c(u + dv * side, STREET_Y + 1, v + du * side);
                assert!(beside != AIR, "a shop beside the door at {u} {v}");
            }
        }
    }
    assert!(doors > 16 * 4 * 5 * 2, "{doors} doors' leaves");
}

/// Every door of the city opens into a room. The world has an open doorway where a party
/// sees the door; a player stands before it and behind it; from behind it a walk that passes no
/// door reaches a room and nothing else: at least twelve places, at most sixty, all within ten
/// blocks of the door.
#[test]
fn every_door_of_the_city_opens_into_a_room() {
    let doors = doors();
    assert!(doors.len() > 350, "{} doors", doors.len());
    let leaves: HashSet<Cell> = doors.iter().flat_map(|d| d.leaves).collect();
    assert_eq!(leaves.len(), 2 * doors.len(), "no leaf is two doors'");
    for (i, d) in doors.iter().enumerate() {
        let [a, o] = d.leaves;
        assert_eq!(
            (o.0 - a.0, o.1 - a.1, o.2 - a.2),
            (d.through.dz().abs(), 0, d.through.dx().abs()),
            "door {i}: its leaves stand side by side across the way through"
        );
        for (x, y, z) in d.leaves {
            for h in [y, y + 1] {
                assert_eq!(b(x, h, z), AIR, "door {i}: the world's doorway at {x} {h} {z}");
                let shown = door_leaf(x, h, z).expect("a shut door for a party");
                assert_eq!(iron_door_through(shown), Some(d.through), "door {i}");
                assert_eq!(door_at(x, h, z), Some(i));
            }
            assert_ne!(b(x, y + 2, z), AIR, "door {i}: the wall closes over it");
            let before = (x - d.through.dx(), y, z - d.through.dz());
            let behind = (x + d.through.dx(), y, z + d.through.dz());
            assert!(stands(before), "door {i}: nobody stands before it at {before:?}");
            assert!(stands(behind), "door {i}: nobody stands behind it at {behind:?}");
            assert!(stands((x, y, z)), "door {i}: its threshold");
        }
        let start = (a.0 + d.through.dx(), a.1, a.2 + d.through.dz());
        let room = walk(start, &|c| !leaves.contains(&c));
        assert!(
            (12..=60).contains(&room.len()),
            "door {i} at {a:?}: {} places behind it",
            room.len()
        );
        for &(x, _, z) in &room {
            assert!(
                (x - a.0).abs() <= 10 && (z - a.2).abs() <= 10,
                "door {i} at {a:?}: its room runs on to {x} {z}"
            );
        }
        if let Some(case) = d.case {
            assert_eq!(b(case.0, case.1, case.2), LODESTONE, "door {i}: its case");
            assert!(
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|&(dx, dz)| room.contains(&(case.0 + dx, case.1, case.2 + dz))),
                "door {i}: its case is reached in its room"
            );
            assert_eq!(case_at(case.0, case.1, case.2), Some(i));
        }
    }
    assert_eq!(door_at(X0 + 5, STREET_Y + 1, Z0 + 5), None);
    // The three kinds: the streets', the arrival tower's corridors', the ring's.
    let on = |y: i32| doors.iter().filter(|d| d.leaves[0].1 == y).count();
    assert!(on(STREET_Y + 1) > 300, "{} street doors", on(STREET_Y + 1));
    for k in [3, 7, 10] {
        assert!(on(floor_y(k) + 1) >= 4, "the arrival tower's storey {k}");
    }
    for k in 1..=5 {
        assert!(on(floor_y(k) + 1) >= 4, "the ring's storey {k}");
    }
}

/// A case of the survey stands in about one room in six behind the street doors and the
/// arrival tower's corridor doors, and some stand on the party's way: behind a door of the arrival
/// tower's corridors, and along the street from its door to the Core's gate.
#[test]
fn a_case_stands_in_one_room_in_six() {
    let doors = doors();
    let ring: usize = (1..=5)
        .map(|k| doors.iter().filter(|d| d.leaves[0].1 == floor_y(k) + 1 && within(CORE, d.leaves[0].0 - X0, d.leaves[0].2 - Z0)).count())
        .sum();
    let rooms = doors.len() - ring;
    let cases: Vec<Cell> = doors.iter().filter_map(|d| d.case).collect();
    let unique: HashSet<Cell> = cases.iter().copied().collect();
    assert_eq!(unique.len(), cases.len(), "a case is one door's");
    assert!(
        cases.len() * 10 >= rooms && cases.len() * 4 <= rooms,
        "{} cases in {rooms} rooms",
        cases.len()
    );
    // None is one of the survey's own three, and each is a block the city's code can tell.
    for c in &cases {
        assert!(!JUICE.contains(c));
    }
    // On the way, whatever the chance says: behind the arrival tower's street door next to its way
    // out and the Core's next to its west gate, and behind one corridor door on storeys 7 and 3 of
    // the way down. Each stands at its room's back wall.
    for way in [
        world(134, STREET_Y + 1, 148),
        world(169, STREET_Y + 1, 196),
        world(131, floor_y(7) + 1, 167),
        world(111, floor_y(3) + 1, 187),
    ] {
        assert!(cases.contains(&way), "no case at {way:?}");
    }
}

/// The fills of a chunk, laid out; no two overlap.
fn filled(cx: i32, cz: i32) -> HashMap<Cell, u8> {
    let mut got = HashMap::new();
    for f in crate::chunkgen::chunk_fills(template(), cx, cz) {
        for x in f.x0..=f.x1 {
            for z in f.z0..=f.z1 {
                for y in f.y0..=f.y1 {
                    let old = got.insert((i32::from(x), y, i32::from(z)), f.block);
                    assert!(old.is_none(), "two fills at {x} {y} {z} of chunk {cx} {cz}");
                }
            }
        }
    }
    got
}

/// The chunk that holds the city's (u, v).
const fn chunk_of(u: i32, v: i32) -> (i32, i32) {
    ((X0 + u).div_euclid(16), (Z0 + v).div_euclid(16))
}

/// The same position gives the same block every time, and a chunk filled alone equals the
/// function block for block, on chunks of every kind: tower, front, street, lamp and canopy,
/// courtyard, stairwell, circle, sky wall, skywalk, and the seam with Level 4.
#[test]
fn the_city_is_a_pure_function_and_its_chunks_equal_it() {
    let kinds = [
        ("the sky's north-west corner", (0, 0)),
        ("the seam with Level 4 and the mouth", (0, 150)),
        ("the seam under the hall's window", (0, 200)),
        ("the skywalk and the arrival tower's front", (50, 150)),
        ("the north-west stairwell", (70, 125)),
        ("the arrival courtyard", (85, 150)),
        ("the south-east stairwell", (120, 185)),
        ("the arrival tower's door", (130, 150)),
        ("the low skywalk over the street", (150, 180)),
        ("a canopy and lamps", (150, 210)),
        ("the Core's west gate", (165, 210)),
        ("the ring's north-west corner", (225, 180)),
        ("the Central Courtyard's west side", (240, 210)),
        ("the circle and the shaft", (256, 208)),
        ("the east room with a cord", (280, 200)),
        ("a closed tower's inside", (310, 360)),
        ("the tallest tower's corner", (268, 324)),
        ("a street", (360, 100)),
        ("a skywalk along Z", (410, 210)),
        ("a skywalk into the sky", (455, 50)),
        ("the sky's south-east corner", (463, 415)),
    ];
    let mut chunks = HashSet::new();
    for (name, (u, v)) in kinds {
        let (cx, cz) = chunk_of(u, v);
        chunks.insert((cx, cz));
        let mut got = filled(cx, cz);
        let again = filled(cx, cz);
        assert_eq!(got, again, "{name}: twice the same");
        let mut blocks = 0;
        for x in 0..16 {
            for z in 0..16 {
                let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                for y in -64..=TOP_Y + 1 {
                    let want = city::block(wx, y, wz);
                    assert_eq!(want, city::block(wx, y, wz));
                    assert_eq!(want, b(wx, y, wz), "the template's answer at {wx} {y} {wz}");
                    assert_eq!(
                        got.remove(&(x, y, z)).unwrap_or(AIR),
                        want,
                        "{name}: {wx} {y} {wz}"
                    );
                    blocks += usize::from(want != AIR);
                }
            }
        }
        assert!(got.is_empty(), "{name}: blocks outside the heights");
        assert!(blocks > 0, "{name}");
    }
    assert_eq!(chunks.len(), kinds.len(), "each kind its own chunk");
    // Level 4's last chunks are Level 4's alone: nothing of the city west of the border.
    let g = template().level(Level::L4);
    for cz in [3, 4, 9] {
        let cx = (X0 - 1).div_euclid(16);
        let got = filled(cx, cz);
        for x in 0..16 {
            for z in 0..16 {
                for y in -64..=TOP_Y {
                    let (wx, wz) = (cx * 16 + x, cz * 16 + z);
                    assert_eq!(
                        got.get(&(x, y, z)).copied().unwrap_or(AIR),
                        g.get(wx - g.origin_x, y, wz - g.origin_z),
                        "Level 4 at {wx} {y} {wz}"
                    );
                }
            }
        }
    }
    assert_eq!(chunk_of(0, 0), (45, -6));
    assert!(crate::chunkgen::chunk_fills(template(), 74, 0).is_empty());
    assert!(crate::chunkgen::chunk_fills(template(), 50, 20).is_empty());
    assert!(crate::chunkgen::chunk_fills(template(), 50, -7).is_empty());
}

/// What generating the city costs: the fills of every one of its chunks, counted and timed. The
/// numbers are printed for the record; the bounds are generous.
#[test]
fn the_citys_chunks_are_cheap_to_fill() {
    let t = template();
    let ((cx1, cz1), (cx2, cz2)) = (chunk_of(0, 0), chunk_of(WIDTH - 1, LENGTH - 1));
    let (mut chunks, mut fills, mut worst_fills, mut worst_at) = (0_u32, 0, 0, (0, 0));
    let mut worst_time = std::time::Duration::ZERO;
    let start = std::time::Instant::now();
    for cx in cx1..=cx2 {
        for cz in cz1..=cz2 {
            let one = std::time::Instant::now();
            let n = crate::chunkgen::chunk_fills(t, cx, cz).len();
            worst_time = worst_time.max(one.elapsed());
            assert!(n > 0, "an empty chunk in the city at {cx} {cz}");
            chunks += 1;
            fills += n;
            if n > worst_fills {
                (worst_fills, worst_at) = (n, (cx, cz));
            }
        }
    }
    let total = start.elapsed();
    println!(
        "Level 188: {chunks} chunks, {fills} fills, mean {:.1} a chunk, worst {worst_fills} at chunk {worst_at:?}",
        fills as f64 / f64::from(chunks)
    );
    println!(
        "Level 188: all chunks in {total:?}, mean {:?} a chunk, worst {worst_time:?} (this build's profile)",
        total / chunks
    );
    assert_eq!(chunks, 29 * 26);
    assert!(worst_fills <= 4000, "a chunk of {worst_fills} fills");
    assert!(total / chunks < std::time::Duration::from_millis(250));
}

/// The street of the path is lit evenly (soft, even light, no dark gaps; from the shops' lit
/// windows). At a player's feet, the game's block light, line by line along the street (a line
/// keeps its distance from the fronts): between the arrival tower's front and the Core's, under the
/// low skywalk too, both pavements stay at [`LIT_PAVEMENT`] or more and every line but the one
/// along the shops varies by at most [`LIT_SPREAD`]; on from there to the Core's gate, under the
/// crossing's canopy, the Core's pavement does the same. The line along the shops is brighter
/// before a window than before a door, as a shop's light is.
#[test]
fn the_street_of_the_path_is_lit_evenly() {
    use super::render::Stage;
    const LIT_PAVEMENT: u8 = 6;
    const LIT_SPREAD: u8 = 4;
    const LIT_SPREAD_SHOPS: u8 = 7;
    let feet = STREET_Y + 1;
    let stage = Stage::new(
        &|x, y, z| c(x - X0, y, z - Z0),
        [
            X0 + 136,
            STREET_Y - 1,
            Z0 + 134,
            X0 + 167,
            STREET_Y + 12,
            Z0 + 228,
        ],
    );
    let mut report = Vec::new();
    // (the lines, from v, to v): between the two fronts; then the Core's pavement to its gate.
    for (lines, vs, ve) in [(140..=163, 150, 195), (161..=163, 196, 212)] {
        for u in lines {
            let levels: Vec<u8> = (vs..=ve)
                .filter(|&v| c(u, feet, v) == AIR && c(u, STREET_Y, v) != AIR)
                .map(|v| stage.block_light(u + X0, feet, v + Z0))
                .collect();
            let (low, high) = (*levels.iter().min().unwrap(), *levels.iter().max().unwrap());
            report.push(format!("{u}/{vs}:{low}-{high}"));
            let pavement = matches!(u, 140..=142 | 161..=163);
            assert!(
                !pavement || low >= LIT_PAVEMENT,
                "the pavement's line at {u} from {vs}: {low} (lines: {report:?})"
            );
            let along_shops = matches!(u, 140..=142 | 161..=163);
            assert!(
                high - low
                    <= if along_shops {
                        LIT_SPREAD_SHOPS
                    } else {
                        LIT_SPREAD
                    },
                "the line at {u} from {vs}: {low} to {high} (lines: {report:?})"
            );
        }
    }
    eprintln!("light along the street's lines: {report:?}");
}

// ---------------------------------------------------------------------------------------------
// The things on the tables, the figure and the white screen.

/// The pack's description, where the things' pictures and the skins are named.
const PACK: &str = include_str!("../../pack/backrooms-demo-pack.json");

/// The desk top of a table: its two blocks' tops, `[x1, z1, x2, z2]` and its height.
fn desk_top(i: usize) -> ([f64; 4], f64) {
    let (x, y, z) = city::TABLES[i];
    let (x, z) = (f64::from(x), f64::from(z));
    let east = city::TABLE_FRONTS[i].1 != 0;
    let top = f64::from(y + 1);
    if east {
        ([x, z, x + 2.0, z + 1.0], top)
    } else {
        ([x, z, x + 1.0, z + 2.0], top)
    }
}

/// The lowest and highest corners of a display's drawn box, in the world.
fn bounds(t: &TableThing) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for c in city::thing_corners(t) {
        for (k, v) in [c.0, c.1, c.2].into_iter().enumerate() {
            lo[k] = lo[k].min(v);
            hi[k] = hi[k].max(v);
        }
    }
    (lo, hi)
}

/// Every table carries things; the alarm clock is on the table whose ticking the code plays, the
/// gramophone on the one where the code plays the Central Courtyard's music, and nowhere else.
#[test]
fn every_table_carries_its_things() {
    let things = city::table_things();
    for i in 0..city::TABLES.len() {
        let n = things
            .iter()
            .filter(|t| t.table == i)
            .map(|t| t.thing)
            .collect::<HashSet<_>>();
        assert!((2..=4).contains(&n.len()), "table {i}: {} things", n.len());
    }
    let on = |model: &'static str| -> Vec<usize> {
        things
            .iter()
            .filter(|t| t.item_model == Some(model))
            .map(|t| t.table)
            .collect()
    };
    assert_eq!(on(city::CLOCK_MODEL), vec![city::CLOCK_TABLE]);
    assert_eq!(on(city::GRAMOPHONE_MODEL), vec![city::GRAMOPHONE_TABLE]);
    assert_eq!(city::CLOCK_TABLE, crate::city_end::CLOCK_TABLE);
    let (x, y, z) = city::TABLES[city::GRAMOPHONE_TABLE];
    assert_eq!(
        crate::city_waves::court_music(),
        (f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5),
        "the courtyard's music comes from the gramophone's table"
    );
}

/// A table's front looks into the room: its back is against a wall or open, its front open for
/// two blocks, and the desk runs along the front.
#[test]
fn every_tables_front_is_open() {
    for (i, &(x, y, z)) in city::TABLES.iter().enumerate() {
        let (fx, fz) = city::TABLE_FRONTS[i];
        let (ax, az) = (fz.abs(), fx.abs());
        assert_eq!(b(x, y, z), DESK_N, "table {i}");
        assert_eq!(
            b(x + ax, y, z + az),
            DESK_N,
            "table {i}'s twin along its front"
        );
        for half in 0..2 {
            for k in 1..=2 {
                let (cx, cz) = (x + ax * half + fx * k, z + az * half + fz * k);
                assert_eq!(b(cx, y, cz), AIR, "table {i}: in front at {cx} {cz}");
                assert_eq!(b(cx, y + 1, cz), AIR, "table {i}: in front at {cx} {cz}");
            }
        }
    }
}

/// Each display stands on its desk: inside the desk's top, nothing in the desk, no higher than the
/// code's box of the things (0.6 over the top); each thing's lowest point on the top, and each
/// display of a thing touching another (nothing floats).
#[test]
fn every_thing_stands_on_its_desk() {
    let things = city::table_things();
    for t in &things {
        let ([x1, z1, x2, z2], top) = desk_top(t.table);
        let (lo, hi) = bounds(t);
        let id = t.piece.id;
        assert!(
            lo[0] >= x1 + 0.03 && hi[0] <= x2 - 0.03,
            "{id:#x}: x {lo:?} {hi:?}"
        );
        assert!(
            lo[2] >= z1 + 0.03 && hi[2] <= z2 - 0.03,
            "{id:#x}: z {lo:?} {hi:?}"
        );
        assert!(
            lo[1] >= top - 1e-6,
            "{id:#x} sinks into the desk: {} < {top}",
            lo[1]
        );
        assert!(
            hi[1] <= top + 0.6,
            "{id:#x} is higher than the box: {}",
            hi[1] - top
        );
        let (o, k) = (t.piece.origin, t.piece.origin.1 - top);
        assert!(k.abs() < 1e-9, "{id:#x}: its origin is on the top");
        let (bx, bz) = (o.0.floor(), o.2.floor());
        assert!((x1..x2).contains(&bx) && (z1..z2).contains(&bz), "{id:#x}");
    }
    let groups: HashSet<usize> = things.iter().map(|t| t.thing).collect();
    for g in groups {
        let parts: Vec<_> = things.iter().filter(|t| t.thing == g).collect();
        let top = desk_top(parts[0].table).1;
        let lowest = parts
            .iter()
            .map(|t| bounds(t).0[1])
            .fold(f64::INFINITY, f64::min);
        assert!(
            (lowest - top).abs() < 0.002,
            "thing {g} floats: {}",
            lowest - top
        );
        for p in &parts {
            if (bounds(p).0[1] - top).abs() < 0.002 {
                continue;
            }
            let (lo, hi) = bounds(p);
            let rests = parts.iter().any(|q| {
                let (qlo, qhi) = bounds(q);
                q.piece.id != p.piece.id
                    && (0..3).all(|k| lo[k] <= qhi[k] + 0.002 && hi[k] >= qlo[k] - 0.002)
            });
            assert!(rests, "{:#x} of thing {g} floats", p.piece.id);
        }
    }
}

/// The displays' ids are their own: one each, from the things' first id on.
#[test]
fn the_things_ids_are_unique() {
    let things = city::table_things();
    let ids: HashSet<u32> = things.iter().map(|t| t.piece.id).collect();
    assert_eq!(ids.len(), things.len());
    assert_eq!(
        things.len(),
        18,
        "the design names 18 things, one display each"
    );
    assert!(
        ids.iter()
            .all(|&id| (city::THING_ID..city::THING_ID + 64).contains(&id))
    );
}

/// Every thing is an item display of [`city::THING_BASE`] whose look is one of
/// [`city::THING_MODELS`], and every model stands on some table. Each model is an item of the pack
/// (a Java model with one picture of its own, so the pack tool also makes it a Bedrock
/// attachable): its model file's boxes, turned as the game turns them and half round as an item
/// display draws them, fill exactly the box [`city::THING_MODELS`] names; every box stays within
/// the model's -16..32, turns about one axis by at most 45 degrees, and draws each face with the
/// picture (`#0`), a square PNG of 16 to 1024 pixels.
#[test]
fn every_thing_is_a_model_of_the_pack() {
    use super::render::{Json, decode_png};
    let things = city::table_things();
    for t in &things {
        assert_eq!(t.piece.look, crate::props::Look::Item(city::THING_BASE));
        assert!(city::thing_model(t).is_some(), "{:?}", t.item_model);
    }
    for m in city::THING_MODELS {
        assert!(
            things.iter().any(|t| t.item_model == Some(m.model)),
            "{} is on no table",
            m.model
        );
        let name = m
            .model
            .strip_prefix("backrooms_demo:")
            .expect("the pack's namespace");
        let entry = format!(
            "{{\"name\": \"{name}\", \"base\": \"{}\", \"model\": \"models/item/{name}.json\", \
             \"textures\": [{{\"texture\": \"{name}\", \"file\": \"textures/item/{name}.png\"}}], ",
            city::THING_BASE
        );
        assert!(PACK.contains(&entry), "{entry}");
        let dir = format!("{}/pack", env!("CARGO_MANIFEST_DIR"));
        let png = std::fs::read(format!("{dir}/textures/item/{name}.png")).expect(name);
        let picture = decode_png(&png).expect(name);
        assert!(
            picture.w == picture.h
                && picture.w.is_power_of_two()
                && (16..=1024).contains(&picture.w),
            "{name}: {} x {}",
            picture.w,
            picture.h
        );
        let text = std::fs::read_to_string(format!("{dir}/models/item/{name}.json")).expect(name);
        let json = Json::parse(&text).expect(name);
        let textures = json.get("textures").expect(name);
        assert_eq!(textures.get("0").and_then(Json::str), Some(name));
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for e in json.get("elements").map_or(&[][..], Json::arr) {
            let v = |key: &str| -> [f64; 3] {
                let a = e.get(key).map_or(&[][..], Json::arr);
                [0, 1, 2].map(|k| a.get(k).and_then(Json::num).expect(key))
            };
            let (from, to) = (v("from"), v("to"));
            assert!(
                from.iter().chain(&to).all(|c| (-16.0..=32.0).contains(c)),
                "{name}: {from:?} {to:?}"
            );
            let turn = e.get("rotation").map(|r| {
                let angle = r.get("angle").and_then(Json::num).expect("an angle");
                assert!(angle.abs() <= 45.0, "{name}: {angle}");
                let axis = r.get("axis").and_then(Json::str).expect("an axis");
                let o = r.get("origin").map_or(&[][..], Json::arr);
                let o = [0, 1, 2].map(|k| o.get(k).and_then(Json::num).expect("an origin"));
                (axis.to_owned(), angle, o)
            });
            for f in e.get("faces").map_or(&[][..], Json::entries) {
                assert_eq!(f.1.get("texture").and_then(Json::str), Some("#0"), "{name}");
            }
            for k in 0..8 {
                let c = [
                    if k & 1 == 0 { from[0] } else { to[0] },
                    if k & 2 == 0 { from[1] } else { to[1] },
                    if k & 4 == 0 { from[2] } else { to[2] },
                ];
                let c = match &turn {
                    Some((axis, angle, o)) => super::render::turn_point(c, axis, *angle, *o),
                    None => c,
                };
                // Half round about the model's middle: the frame of the thing.
                let f = [8.0 - c[0], c[1], 8.0 - c[2]];
                for a in 0..3 {
                    lo[a] = lo[a].min(f[a]);
                    hi[a] = hi[a].max(f[a]);
                }
            }
        }
        let want = [m.lo.0, m.lo.1, m.lo.2, m.hi.0, m.hi.1, m.hi.2];
        let got = [lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]];
        for (w, g) in want.iter().zip(&got) {
            assert!((w - g).abs() < 0.01, "{name}: {got:?} is not {want:?}");
        }
    }
}

/// The figure wears the pack's own dark faceless skin, the lobby's watcher; each looks down an
/// open corridor (at a corner, between its two), at least twelve blocks long, so a player sees it
/// before it goes.
#[test]
fn the_figures_wear_the_watcher_and_look_down_their_corridors() {
    assert_eq!(city::FIGURE_SKIN, "backrooms_demo:entity/watcher");
    assert!(PACK.contains(r#"{"name": "entity/watcher", "file": "textures/entity/watcher.png"}"#));
    for (i, &(x, y, z)) in city::FIGURES.iter().enumerate() {
        let yaw = f64::from(city::FIGURE_YAW[i]).to_radians();
        let (dx, dz) = (-yaw.sin(), yaw.cos());
        let steps: Vec<(i32, i32)> = [(dx.round() as i32, 0), (0, dz.round() as i32)]
            .into_iter()
            .filter(|&(a, c)| a != 0 || c != 0)
            .collect();
        assert!(!steps.is_empty(), "figure {i}");
        for (sx, sz) in steps {
            let open = (1..=12).all(|k| {
                b(x + sx * k, y, z + sz * k) == AIR && b(x + sx * k, y + 1, z + sz * k) == AIR
            });
            assert!(open, "figure {i} looks at a wall towards {sx} {sz}");
        }
    }
}

/// The white screen at the end of the fall is a skin of the pack: a 64 x 64 PNG, opaque white,
/// Java only (a camera overlay names `assets/<namespace>/textures/<path>.png`).
#[test]
fn the_white_screen_is_an_opaque_white_skin() {
    assert_eq!(city::WHITE_SCREEN, "backrooms_demo:entity/white_screen");
    assert!(PACK.contains(
        r#"{"name": "entity/white_screen", "file": "textures/entity/white_screen.png"}"#
    ));
    let png = std::fs::read(format!(
        "{}/pack/textures/entity/white_screen.png",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("the white screen");
    let t = super::render::decode_png(&png).expect("a PNG");
    assert_eq!((t.w, t.h), (64, 64));
    assert!(
        t.rgba.iter().all(|p| *p == [255, 255, 255, 255]),
        "opaque white"
    );
}

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::*;
use crate::build::walk;

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

fn props() -> &'static [Prop] {
    static P: std::sync::OnceLock<Vec<Prop>> = std::sync::OnceLock::new();
    P.get_or_init(|| all(template()))
}

fn singles_of() -> Vec<&'static Prop> {
    props()
        .iter()
        .filter(|p| matches!(p.surface, Surface::Wall { .. } | Surface::Floor))
        .collect()
}

const STEPS: u8 = 8;

/// A lattice of the prop's box, every eighth of it on each axis, corners included.
fn lattice(p: &Prop) -> impl Iterator<Item = V3> + '_ {
    let f = |i: u8| f64::from(i) / f64::from(STEPS);
    (0..=STEPS).flat_map(move |a| {
        (0..=STEPS).flat_map(move |b| (0..=STEPS).map(move |c| p.point((f(a), f(b), f(c)))))
    })
}

fn block_at(p: V3) -> u8 {
    level0_block(
        template(),
        block_floor(p.0),
        block_floor(p.1),
        block_floor(p.2),
    )
}

/// How far a point is out of a single prop's surface into the room (negative: inside the wall or
/// the floor).
fn out_of_surface(p: &Prop, v: V3) -> f64 {
    match p.surface {
        Surface::Wall { out, .. } => {
            let (ox, oz) = (block_floor(p.origin.0), block_floor(p.origin.2));
            if out.dx() != 0 {
                let face = f64::from(ox) + if out.dx() > 0 { 0.0 } else { 1.0 };
                (v.0 - face) * f64::from(out.dx())
            } else {
                let face = f64::from(oz) + if out.dz() > 0 { 0.0 } else { 1.0 };
                (v.2 - face) * f64::from(out.dz())
            }
        }
        _ => v.1 - f64::from(FLOOR_Y + 1),
    }
}

/// The singles are sparse and spread over the whole level: at most one per lot, in the core and in
/// the outskirts, in each of the 16 squares of Level 0's box (4 by 4), many kinds, on walls (low and
/// high) and on the floor, never in one of the rooms of `places`. Every kind of single thing stands
/// somewhere in Level 0, alone or in a heap: a row takes a lot's single and leaves the
/// thin things, a sign among them, to the heaps.
#[test]
fn the_singles_are_sparse_and_spread_over_the_whole_level() {
    let all = singles_of();
    println!("{} singles", all.len());
    assert!((110..=260).contains(&all.len()), "{} singles", all.len());
    let [x1, z1, x2, z2] = Level::L0.area();
    let lots = ((x2 - x1 + 1) / LOT + 1) * ((z2 - z1 + 1) / LOT + 1);
    assert!(i32::try_from(all.len()).unwrap() <= lots);
    let column = |p: &Prop| (block_floor(p.origin.0), block_floor(p.origin.2));
    let core = all
        .iter()
        .filter(|p| outskirts::in_core(column(p).0, column(p).1))
        .count();
    assert!(core >= 15 && all.len() - core >= 70, "{core} in the core");
    let side = (x2 - x1 + 4) / 4;
    let mut squares: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for p in &all {
        let (x, z) = column(p);
        *squares
            .entry(((x - x1) / side, (z - z1) / side))
            .or_default() += 1;
        assert!(places::room_at(x, z).is_none(), "{p:?} in a room");
    }
    for sx in 0..4 {
        for sz in 0..4 {
            assert!(
                squares.contains_key(&(sx, sz)),
                "no prop in square {sx} {sz}"
            );
        }
    }
    let mut kinds: BTreeMap<Kind, usize> = BTreeMap::new();
    for p in &all {
        *kinds.entry(p.kind).or_default() += 1;
    }
    println!("singles by kind: {kinds:?}");
    assert!(kinds.len() >= 22, "many kinds: {kinds:?}");
    let anywhere: BTreeSet<Kind> = props().iter().map(|p| p.kind).collect();
    for (kind, _, _) in Kind::SINGLES {
        assert!(anywhere.contains(&kind), "{kind:?} never stands");
    }
    let floor = all.iter().filter(|p| p.surface == Surface::Floor).count();
    let low = all
        .iter()
        .filter(|p| matches!(p.surface, Surface::Wall { low: true, .. }))
        .count();
    let high = all.len() - floor - low;
    assert!(floor * 6 >= all.len() && low * 6 >= all.len() && high * 8 >= all.len());
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let d = (a.centre.0 - b.centre.0).hypot(a.centre.2 - b.centre.2);
            assert!(d >= 6.0, "{a:?} and {b:?} are {d:.1} apart");
        }
    }
}

/// The same props for everyone, every day and after every restart; the counts of the plan.
#[test]
fn the_props_are_the_same_every_time() {
    let again = all(&Template::build());
    assert_eq!(props(), &again[..]);
    let displays = pieces(template()).len();
    println!(
        "{} props, {} displays ({} singles)",
        props().len(),
        displays,
        singles_of().len()
    );
    assert_eq!(props().len(), PROP_COUNT);
    assert_eq!(displays, DISPLAY_COUNT);
}

/// The counts for the newer outskirts partitions. Rows retain their placements, and
/// singles fit the updated walls and floor.
const PROP_COUNT: usize = 289;
const DISPLAY_COUNT: usize = 500;

/// The props, as JSON:
/// `BACKROOMS_PROPS_OUT=props.json cargo test --lib -- --ignored dump_props`.
#[test]
#[ignore = "a tool, not a check"]
fn dump_props() {
    let Ok(out) = std::env::var("BACKROOMS_PROPS_OUT") else {
        return;
    };
    let rows: Vec<String> = props()
        .iter()
        .enumerate()
        .flat_map(|(i, p)| {
            p.pieces(i).into_iter().map(move |piece| {
                let look = match piece.look {
                    Look::Block(b) => palette::describe(b).map_or("?", |d| d.0),
                    Look::Item(key) => key,
                };
                let (surface, face) = match p.surface {
                    Surface::Wall { out, .. } => ("wall", out.name()),
                    Surface::Floor => ("floor", ""),
                    Surface::Row { out, .. } => ("row", out.name()),
                    Surface::Giant => ("giant", ""),
                    Surface::Pile { .. } => ("pile", ""),
                };
                let o = piece.origin;
                let (t, s, q) = (piece.translation, piece.scale, piece.rotation);
                format!(
                    "{{\"kind\":\"{:?}\",\"look\":\"{look}\",\"surface\":\"{surface}\",\"out\":\"{face}\",\"origin\":[{},{},{}],\"translation\":[{},{},{}],\"scale\":[{},{},{}],\"rotation\":[{},{},{},{}],\"id\":{},\"chunk\":[{},{}]}}",
                    p.kind,
                    o.0,
                    o.1,
                    o.2,
                    t[0],
                    t[1],
                    t[2],
                    s[0],
                    s[1],
                    s[2],
                    q[0],
                    q[1],
                    q[2],
                    q[3],
                    piece.id,
                    crate::decor::chunk_of(o).0,
                    crate::decor::chunk_of(o).1
                )
            })
        })
        .collect();
    std::fs::write(out, format!("[\n{}\n]\n", rows.join(",\n"))).unwrap();
}

/// Turned to its surface: a single wall prop's front comes out of its wall (within 20 degrees),
/// whichever way the wall faces, and every way occurs; a floor prop stands upright within 20
/// degrees. Every single is tilted by at least 3 degrees, so no face of it lies flat against the
/// wall or the floor (nothing flickers where two faces would meet).
#[test]
fn every_single_is_turned_to_its_surface() {
    let cos = |deg: f64| deg.to_radians().cos();
    let mut faces = HashSet::new();
    for p in singles_of() {
        let (f, u) = (p.front(), p.up());
        match p.surface {
            Surface::Wall { out, .. } => {
                faces.insert(out.name());
                let along = f.0 * f64::from(out.dx()) + f.2 * f64::from(out.dz());
                assert!(along >= cos(20.0), "{p:?}: front {f:?}");
            }
            _ => assert!(u.1 >= cos(20.0), "{p:?}: up {u:?}"),
        }
        assert!(u.1 <= cos(3.0), "{p:?} is not tilted");
        let q = p.rotation;
        let norm = q.iter().map(|v| v * v).sum::<f64>();
        assert!((norm - 1.0).abs() < 1e-9, "a unit rotation");
    }
    assert_eq!(faces.len(), 4, "walls facing every way: {faces:?}");
}

/// Buried, and the cut stays inside: every point of a single's box (a lattice every eighth of it)
/// is either in the room's air on the room's side of its surface, or inside the wall or the floor
/// it sinks into (that block, never one behind the wall, under the floor, a light or a marker).
/// Part of the box is buried, and its deepest point stays inside the one block of the wall (walls
/// are one block thick) or of the floor.
#[test]
fn every_single_is_partly_buried_and_never_through() {
    for p in singles_of() {
        let (mut inside, mut shown) = (0_u32, 0_u32);
        for v in lattice(p) {
            let s = out_of_surface(p, v);
            let block = block_at(v);
            if block == palette::AIR {
                assert!(s >= -1e-9, "{p:?}: {v:?} is air behind the surface");
                shown += 1;
            } else {
                let floor = v.1 < f64::from(FLOOR_Y + 1);
                let wanted = if floor {
                    outskirts::FLOOR
                } else {
                    outskirts::WALL
                };
                assert_eq!(block, wanted, "{p:?}: {v:?} is in {block}");
                assert!(v.1 >= f64::from(FLOOR_Y), "{p:?}: {v:?} under the floor");
                let in_wall = matches!(p.surface, Surface::Wall { .. }) && !floor;
                assert!(
                    !in_wall || s <= 1e-9,
                    "{p:?}: {v:?} is in a wall in front of its own"
                );
                inside += 1;
            }
        }
        let share = f64::from(inside) / f64::from(inside + shown);
        let deepest = p
            .corners()
            .iter()
            .map(|c| out_of_surface(p, *c))
            .fold(f64::INFINITY, f64::min);
        match p.surface {
            Surface::Wall { .. } => {
                assert!((0.08..=0.75).contains(&share), "{p:?}: {share:.2} buried");
                assert!((-0.9..=-0.25).contains(&deepest), "{p:?}: {deepest:.2}");
            }
            _ => {
                assert!((0.02..=0.5).contains(&share), "{p:?}: {share:.2} buried");
                assert!((-0.6..=-0.05).contains(&deepest), "{p:?}: {deepest:.2}");
            }
        }
    }
}

/// The lowest point touches the floor: a floor single's lowest point is inside the floor block; a
/// wall single low on the wall touches the floor's top (a hair into it, no gap); a high one is well
/// above the floor. None reaches the ceiling.
#[test]
fn the_lowest_point_touches_the_floor() {
    let top = f64::from(FLOOR_Y + 1);
    for p in singles_of() {
        let (y0, y1) = min_max(p.corners().iter().map(|c| c.1));
        match p.surface {
            Surface::Wall { low: true, .. } => {
                assert!((top - 0.05..=top + 1e-9).contains(&y0), "{p:?}: {y0}");
            }
            Surface::Wall { low: false, .. } => assert!(y0 >= top + 1.0, "{p:?}: {y0}"),
            _ => assert!(y0 > top - 1.0 && y0 < top - 0.04, "{p:?}: {y0}"),
        }
        assert!(y1 < f64::from(CEILING_Y) - 0.3, "{p:?}: {y1}");
    }
}

/// The rows:
/// - three or four copies of one object (the landmark row four armchairs);
/// - all of one size and one turn, square to their wall and upright on the floor;
/// - side by side along the wall, never touching;
/// - the first clear of the wall, each next one deeper in it, the last most of the way and never
///   through it.
///
/// Rows are of many kinds, anvils among them. They stand in lots all over the level (not too rare)
/// and in every hall with a row.
#[test]
fn rows_are_a_few_copies_of_one_size_and_turn_each_deeper_in_its_wall() {
    // The rows copy by copy, as they were made: a row begins at its copy 0.
    let mut rows: Vec<Vec<&Prop>> = Vec::new();
    for p in props() {
        if let Surface::Row { index, .. } = p.surface {
            if index == 0 {
                rows.push(Vec::new());
            }
            rows.last_mut().expect("a row begins at 0").push(p);
        }
    }
    let top = f64::from(FLOOR_Y + 1);
    let mut kinds: BTreeMap<Kind, usize> = BTreeMap::new();
    let (mut in_halls, mut landmarks) = (0, 0);
    for row in &rows {
        let Surface::Row { out, landmark, .. } = row[0].surface else {
            unreachable!()
        };
        if landmark {
            landmarks += 1;
            assert_eq!(row.len(), LANDMARK_ROW);
            assert_eq!(row[0].kind, Kind::Armchair);
        } else {
            assert!((ROW_COPIES.0..=ROW_COPIES.1).contains(&row.len()), "{}", row.len());
        }
        let (ox, oz) = (block_floor(row[0].origin.0), block_floor(row[0].origin.2));
        if places::room_at(ox, oz).is_some() {
            in_halls += 1;
        }
        *kinds.entry(row[0].kind).or_default() += 1;
        let along_x = out.dx() != 0;
        let step = f64::from(out.dx() + out.dz());
        let face = f64::from(if along_x { ox } else { oz }) + if step > 0.0 { 0.0 } else { 1.0 };
        let mut before = f64::NEG_INFINITY;
        for (k, p) in row.iter().enumerate() {
            assert!(
                matches!(p.surface, Surface::Row { index, out: o, .. } if usize::from(index) == k && o == out),
                "{p:?}"
            );
            assert_eq!(p.kind, row[0].kind, "one object");
            assert!((p.scale - 1.0).abs() < 1e-12, "one size: {p:?}");
            assert_eq!(p.rotation, row[0].rotation, "one turn");
            assert!((p.up().1 - 1.0).abs() < 1e-9, "upright: {p:?}");
            // Square to its wall: its front out of it, or along it for a thing longer than wide.
            let f = p.front();
            let across = f.0 * f64::from(out.dx()) + f.2 * f64::from(out.dz());
            assert!(
                f.1.abs() < 1e-9 && ((across - 1.0).abs() < 1e-9 || across.abs() < 1e-9),
                "square to its wall: {p:?}"
            );
            assert!(
                across.abs() < 1e-9 || p.kind.size().2 <= p.kind.size().0 + 0.05,
                "the shorter side into the wall: {p:?}"
            );
            let (y0, _) = p.y_range();
            assert!((top - 0.05..=top).contains(&y0), "on the floor: {p:?}");
            let inside = p
                .corners()
                .iter()
                .map(|c| (face - if along_x { c.0 } else { c.2 }) * step)
                .fold(f64::NEG_INFINITY, f64::max);
            if k == 0 {
                assert!(inside < 0.0, "the first clear of its wall: {p:?}");
            } else {
                assert!(inside > before + 0.1, "deeper than the one before: {p:?}");
            }
            assert!(inside <= 0.85, "never through: {p:?}");
            before = inside;
            for v in lattice(p) {
                let b = block_at(v);
                assert!(
                    b == palette::AIR || b == outskirts::WALL || b == outskirts::FLOOR,
                    "{p:?} in block {b}"
                );
            }
        }
        assert!(before >= 0.5, "the last mostly in the wall: {before}");
        let lat = |p: &Prop| min_max(p.corners().iter().map(|c| if along_x { c.2 } else { c.0 }));
        for w in row.windows(2) {
            let (a, b) = (lat(w[0]), lat(w[1]));
            let gap = (b.0 - a.1).max(a.0 - b.1);
            assert!(gap > 0.1, "apart: {gap}");
        }
    }
    let halls_with_rows = places::rooms()
        .filter_map(|r| match r.kind {
            RoomKind::Hall(h) => Some(usize::from(h.row) + usize::from(h.landmark_row)),
            _ => None,
        })
        .sum::<usize>();
    println!("{} rows, {in_halls} in halls, by kind {kinds:?}", rows.len());
    assert_eq!(landmarks, 1, "the landmark row");
    assert_eq!(in_halls, halls_with_rows, "every hall with a row has it");
    assert!(rows.len() - in_halls >= 15, "rows in the lots, not rare");
    assert!(kinds.len() >= 8, "many kinds: {kinds:?}");
    assert!(
        kinds
            .keys()
            .any(|k| matches!(k, Kind::LongAnvil | Kind::TallAnvil | Kind::FlatAnvil)),
        "anvils too: {kinds:?}"
    );
}

/// Giants: 3 to 4 times their size, rare (only in halls with a giant), axis-aligned, standing on
/// the floor inside their hall's collision, away from its doors.
#[test]
fn giants_are_big_rare_and_inside_their_collision() {
    let giants: Vec<&Prop> = props()
        .iter()
        .filter(|p| p.surface == Surface::Giant)
        .collect();
    assert!((3..=6).contains(&giants.len()), "{}", giants.len());
    let top = f64::from(FLOOR_Y + 1);
    for p in giants {
        assert!(
            (GIANT_SCALE.0 - 1e-9..=GIANT_SCALE.1 + 1e-9).contains(&p.scale),
            "{p:?}"
        );
        let room = places::room_at(block_floor(p.centre.0), block_floor(p.centre.2)).unwrap();
        assert!(matches!(
            room.kind,
            places::Kind::Hall(places::Hall {
                centre: Centre::Giant | Centre::GiantSet,
                ..
            })
        ));
        let (y0, y1) = p.y_range();
        assert!(
            (top - 0.05..=top).contains(&y0) && y1 < f64::from(CEILING_Y),
            "{p:?}"
        );
        inside_collision(p);
    }
}

/// Every point of a prop's box at a body's height is over a barrier column: nobody walks through it.
fn inside_collision(p: &Prop) {
    for v in lattice(p) {
        if v.1 < f64::from(FLOOR_Y + 1) + 1.9 && v.1 >= f64::from(FLOOR_Y + 1) {
            assert!(
                places::barrier_column(block_floor(v.0), block_floor(v.2)),
                "{p:?}: {v:?} outside its collision"
            );
        }
    }
}

/// Piles: 8 to 15 mixed objects (the landmark pile 18), rare (two halls and the landmark), a heap
/// (some on the floor, some on others), inside their collision; the landmark pile's barrel lies on the landmark
/// pile's barrel, a block above the floor, on the pile's edge, and nothing lies on it.
#[test]
fn piles_are_heaps_inside_their_collision() {
    let mut piles: BTreeMap<bool, Vec<&Prop>> = BTreeMap::new();
    let mut decor_piles: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for p in props() {
        if let Surface::Pile { landmark } = p.surface {
            piles.entry(landmark).or_default().push(p);
            inside_collision(p);
            if !landmark {
                let room =
                    places::room_at(block_floor(p.centre.0), block_floor(p.centre.2)).unwrap();
                *decor_piles
                    .entry((room.bounds[0], room.bounds[1]))
                    .or_default() += 1;
            }
        }
    }
    assert_eq!(piles[&true].len(), LANDMARK_PILE_OBJECTS);
    assert_eq!(decor_piles.len(), 2, "{decor_piles:?}");
    for n in decor_piles.values() {
        assert!((PILE_OBJECTS.0..=PILE_OBJECTS.1).contains(n), "{n}");
    }
    let top = f64::from(FLOOR_Y + 1);
    for heap in piles.values() {
        let on_floor = heap.iter().filter(|p| p.y_range().0 <= top + 0.05).count();
        assert!(
            on_floor >= 3 && on_floor < heap.len(),
            "a heap: {on_floor} of {}",
            heap.len()
        );
        let kinds: HashSet<Kind> = heap.iter().map(|p| p.kind).collect();
        assert!(kinds.len() >= 4, "mixed: {kinds:?}");
    }
    let key = (
        f64::from(places::LANDMARK_BARREL.0) + 0.5,
        f64::from(places::LANDMARK_BARREL.1) + 0.06,
        f64::from(places::LANDMARK_BARREL.2) + 0.5,
    );
    let barrel = piles[&true][0];
    assert_eq!(barrel.kind, Kind::Barrel);
    assert!(
        (barrel.y_range().1 - key.1).abs() < 0.1,
        "the barrel's top is a block above the floor"
    );
    for p in &piles[&true][1..] {
        let e = half_extents(p.rotation, p.size());
        let over = (p.centre.0 - key.0).abs() < e.0 && (p.centre.2 - key.2).abs() < e.2;
        assert!(!over || p.y_range().1 < key.1, "{p:?} covers the barrel");
    }
}

/// The halls' collision: barriers from the floor to the ceiling over each footprint (the same for
/// everyone, in the generated world), nowhere else, never at a hall's door.
#[test]
fn collision_is_barriers_over_the_footprints_only() {
    let mut columns = 0;
    for room in places::rooms() {
        let b = room.bounds;
        for x in b[0]..=b[2] {
            for z in b[1]..=b[3] {
                let fp = room
                    .footprint()
                    .is_some_and(|f| x >= f[0] && x <= f[2] && z >= f[1] && z <= f[3]);
                for y in FLOOR_Y + 1..CEILING_Y {
                    let barrier = outskirts::block(x, y, z) == palette::BARRIER;
                    // The Manila Room's table is barriers one high.
                    let table = room.kind == places::Kind::Manila
                        && y == FLOOR_Y + 1
                        && crate::manila::table(x, z);
                    assert_eq!(barrier, fp || table, "{} {x} {y} {z}", room.name);
                }
                if fp {
                    columns += 1;
                    assert!(!room.door(x, z));
                    let (lx, lz) = room.local(x, z);
                    assert!(
                        (3..=25).contains(&lx) && (3..=25).contains(&lz),
                        "away from the doors"
                    );
                }
            }
        }
    }
    println!("{columns} barrier columns");
    assert!(columns > 0);
}

/// Never on the walking path: with every column a prop's box stands in at a body's height taken as
/// solid, every walkable column of Level 0 is still reached from the spawn, the events and the
/// hole's use area are reached, and every walk of the story is as short as without them.
#[test]
fn no_prop_is_on_the_walking_path() {
    let t = template();
    let mut blocked = HashSet::new();
    for p in props() {
        for v in lattice(p) {
            if v.1 >= f64::from(FLOOR_Y + 1) && v.1 < f64::from(FLOOR_Y + 1) + 1.8 {
                let c = (block_floor(v.0), block_floor(v.2));
                if walk::free(t, c.0, c.1) {
                    blocked.insert(c);
                }
            }
        }
    }
    let none = HashSet::new();
    let s = geom::level_spawn(Level::L0);
    let spawn = (block_floor(s.x), block_floor(s.z));
    let with = walk::distances(t, spawn, &blocked);
    let without = walk::distances(t, spawn, &none);
    assert_eq!(with.len() + blocked.len(), without.len(), "a room cut off");
    let mut stops: Vec<(i32, i32)> = vec![spawn];
    for e in places::Event::ALL {
        let (x, _, z) = e.spot();
        stops.push((x, z));
    }
    stops.push((places::Hole::FACE_X - 2, places::Hole::Z.0));
    for leg in stops.windows(2) {
        let (a, b) = (
            walk::distances(t, leg[0], &blocked),
            walk::distances(t, leg[0], &none),
        );
        // The stop's own column or any side of it, whichever is nearer.
        let to = |d: &std::collections::HashMap<(i32, i32), u32>| {
            [d.get(&leg[1]).copied(), walk::to_block(d, leg[1])]
                .into_iter()
                .flatten()
                .min()
        };
        assert!(to(&b).is_some(), "the walk {leg:?} exists");
        assert_eq!(to(&a), to(&b), "the walk {leg:?}");
    }
}

/// Lit by its room: every display's entity stands in the middle of an air block of the room the
/// prop comes out into, or of a hall's barrier, which lets light through (the plugin never gives
/// a display a brightness of its own), so the ceiling's lights light it and lights out darkens it.
#[test]
fn every_prop_takes_the_light_of_its_room() {
    for p in props() {
        let o = p.origin;
        let b = block_at(o);
        assert!(b == palette::AIR || b == palette::BARRIER, "{p:?}");
        assert!((o.0.fract().abs() - 0.5).abs() < 1e-9 && (o.1.fract() - 0.5).abs() < 1e-9);
        if matches!(p.surface, Surface::Wall { .. } | Surface::Floor) {
            assert!(
                room_column(template(), block_floor(o.0), block_floor(o.2)),
                "{p:?}"
            );
            assert!(out_of_surface(p, o) > 0.0, "{p:?}: on the room's side");
        }
        // A display drawn far from its entity is culled when its entity leaves the screen.
        let corners = p.corners();
        let far = corners
            .iter()
            .map(|c| ((c.0 - o.0).powi(2) + (c.1 - o.1).powi(2) + (c.2 - o.2).powi(2)).sqrt())
            .fold(0.0, f64::max);
        assert!(far < 8.5, "{p:?}");
    }
    let host = include_str!("../game/host.rs");
    assert!(
        !host.contains("set_brightness"),
        "a prop's display never gets a brightness of its own"
    );
}

/// The displays' transformations put each part where the prop is: the client draws a block
/// model's corner `v` (0 or 1 on each axis) or an item model's (-0.5 or 0.5) at
/// `origin + translation + rotation(scale * v)` (in single precision).
#[test]
fn the_transformations_put_each_part_where_the_prop_is() {
    for (i, p) in props().iter().enumerate() {
        let pieces = p.pieces(i);
        let parts = p.kind.parts();
        assert_eq!(pieces.len(), parts.len());
        for (piece, part) in pieces.iter().zip(&parts) {
            let q = piece.rotation.map(f64::from);
            let s = piece.scale.map(f64::from);
            let shift = match piece.look {
                Look::Block(_) => 0.0,
                Look::Item(_) => -0.5,
            };
            for k in 0..8_u8 {
                let v = (
                    f64::from(k & 1) + shift,
                    f64::from((k >> 1) & 1) + shift,
                    f64::from((k >> 2) & 1) + shift,
                );
                let r = rotate(q, (v.0 * s[0], v.1 * s[1], v.2 * s[2]));
                let drawn = (
                    piece.origin.0 + f64::from(piece.translation[0]) + r.0,
                    piece.origin.1 + f64::from(piece.translation[1]) + r.1,
                    piece.origin.2 + f64::from(piece.translation[2]) + r.2,
                );
                let own = (
                    part.at.0 + part.size.0 * (v.0 - shift),
                    part.at.1 + part.size.1 * (v.1 - shift),
                    part.at.2 + part.size.2 * (v.2 - shift),
                );
                let want = p.world(own);
                let off =
                    (drawn.0 - want.0).abs() + (drawn.1 - want.1).abs() + (drawn.2 - want.2).abs();
                assert!(off < 1e-3, "{p:?}: part {part:?} corner {k} {off}");
            }
        }
        let size = p.kind.size();
        for part in &parts {
            let end = plus(part.at, part.size);
            assert!(end.0 <= size.0 + 1e-9 && end.1 <= size.1 + 1e-9 && end.2 <= size.2 + 1e-9);
        }
    }
    // The turn about Y: a quarter turn takes the model's north to the west, as the client's.
    let west = rotate(axis_angle(Y, 90.0), (0.0, 0.0, -1.0));
    assert!(
        (west.0 + 1.0).abs() < 1e-12 && west.2.abs() < 1e-12,
        "{west:?}"
    );
    let ids: HashSet<u32> = pieces(template()).iter().map(|p| p.id).collect();
    assert_eq!(
        ids.len(),
        pieces(template()).len(),
        "every display has its own id"
    );
}

/// Every object is made of vanilla displays only: blocks of the palette that the pack does not
/// retexture (so a prop never borrows a level's wall or floor look) and vanilla items.
#[test]
fn every_part_is_a_plain_vanilla_block_or_item() {
    for kind in Kind::ALL {
        for part in kind.parts() {
            match part.look {
                Look::Block(b) => {
                    assert!(palette::describe(b).is_some());
                    assert!(
                        !palette::RETEXTURES.iter().any(|r| r.block == b),
                        "{kind:?} uses a retextured block"
                    );
                }
                Look::Item(key) => assert!(key.starts_with("minecraft:"), "{key}"),
            }
        }
    }
}

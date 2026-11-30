//! Tests only: declared under #[cfg(test)] in city_end.rs.

use super::*;
use crate::build::level188::{CIRCLE, SHAFT_FLOOR_Y, X0, Z0};

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

/// The map's tables: two desks each, air over both for the thing; a click on either desk is a
/// touch of that table's thing.
#[test]
fn each_table_is_two_desks_with_air_over_them() {
    let t = template();
    for i in 0..TABLES.len() {
        let pair = desks(t, i);
        for (x, y, z) in pair {
            assert!(is_desk(t.block_at(x, y, z)), "table {i} at {:?}", (x, y, z));
            assert_eq!(t.block_at(x, y + 1, z), palette::AIR, "table {i}");
            assert_eq!(table_at(t, (x, y, z)), Some(i));
            assert!(level188::contains(x, z));
        }
        assert_eq!(table_at(t, (pair[0].0, pair[0].1 + 1, pair[0].2)), None);
        let ((x0, y0, z0), (x1, y1, z1)) = thing_box(t, i);
        assert_eq!(y0, f64::from(TABLES[i].1) + 1.0, "on the desk's top");
        assert!((x1 - x0) * (z1 - z0) - 2.0 < 1e-9 && y1 > y0);
    }
    assert_eq!(table_at(t, (0, 0, 0)), None);
}

/// The middle of what a display draws.
fn middle(t: &TableThing) -> (f64, f64, f64) {
    let c = level188::thing_corners(t);
    (
        c.iter().map(|v| v.0).sum::<f64>() / 8.0,
        c.iter().map(|v| v.1).sum::<f64>() / 8.0,
        c.iter().map(|v| v.2).sum::<f64>() / 8.0,
    )
}

/// A right click on a thing: on its desk, or on what one of its displays draws, from above or
/// from beside the table; not when he looks away, nor from beyond his reach.
#[test]
fn a_thing_is_touched_on_its_table_or_in_sight_within_reach() {
    let t = template();
    for i in 0..TABLES.len() {
        let [first, _] = desks(t, i);
        assert_eq!(
            touched(t, Some(first), (0.0, 0.0, 0.0), (0.0, 1.0, 0.0)),
            Some(i)
        );
    }
    let down = look_dir(0.0, 90.0);
    for thing in things() {
        let m = middle(thing);
        // His eye a block over the thing (a storey has three of air), looking straight down.
        let over = (m.0, m.1 + 1.0, m.2);
        assert_eq!(touched(t, None, over, down), Some(thing.table), "{thing:?}");
        assert_eq!(
            touched(t, None, over, look_dir(0.0, -90.0)),
            None,
            "looking up"
        );
        // From in front of its table (`level188::TABLE_FRONTS`), at a standing eye's height over
        // the thing: within his reach this thing or another of its table in front of it; beyond
        // his reach (the table is a block deep), none.
        let (fx, fz) = level188::TABLE_FRONTS[thing.table];
        let (fx, fz) = (f64::from(fx), f64::from(fz));
        let back = (-fx, 0.0, -fz);
        let front = |d: f64| (m.0 + fx * d, m.1, m.2 + fz * d);
        assert_eq!(
            touched(t, None, front(1.5), back),
            Some(thing.table),
            "{thing:?}"
        );
        assert_eq!(
            touched(t, None, front(REACH + 1.5), back),
            None,
            "{thing:?}"
        );
    }
}

/// A click meets a thing by what its display draws (`level188::thing_model_box` where
/// `level188::thing_corners` puts it), not by the box over the whole table: a ray at a display's
/// middle meets it, one that passes beside what it draws does not.
#[test]
fn a_click_meets_what_a_display_draws() {
    let down = look_dir(0.0, 90.0);
    for thing in things() {
        let m = middle(thing);
        let hit = ray_thing((m.0, m.1 + 1.0, m.2), down, thing);
        assert!(
            hit.is_some_and(|d| d > 0.0 && d <= 1.0),
            "{thing:?}: {hit:?}"
        );
        let c = level188::thing_corners(thing);
        let east = c.iter().map(|v| v.0).fold(f64::NEG_INFINITY, f64::max);
        let beside = (east + 0.02, m.1 + 1.0, m.2);
        assert_eq!(ray_thing(beside, down, thing), None, "{thing:?}");
    }
    // A ray straight across a desk's top, under every thing's middle but over the desk, meets the
    // displays it passes through and nothing above them.
    let high = things()
        .iter()
        .map(|t| {
            level188::thing_corners(t)
                .iter()
                .map(|v| v.1)
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .fold(f64::NEG_INFINITY, f64::max);
    let t0 = &things()[0];
    assert_eq!(
        ray_thing(
            (middle(t0).0, high + 0.5, middle(t0).2),
            look_dir(-90.0, 0.0),
            t0
        ),
        None,
        "over it"
    );
}

/// The ray: south is +Z and straight down is -Y; a box behind the eye is never met.
#[test]
fn the_look_and_the_ray() {
    let s = look_dir(0.0, 0.0);
    assert!(s.2 > 0.999 && s.0.abs() < 1e-9);
    let w = look_dir(90.0, 0.0);
    assert!(w.0 < -0.999, "yaw 90 is west");
    let unit = ((0.0, 0.0, 0.0), (1.0, 1.0, 1.0));
    assert_eq!(ray_box((0.5, 0.5, -2.0), s, unit), Some(2.0));
    assert_eq!(ray_box((0.5, 0.5, 2.0), s, unit), None);
    assert_eq!(ray_box((3.5, 0.5, -2.0), s, unit), None);
}

/// A click costs six points once, and again only after a pause of two seconds.
#[test]
fn a_touch_counts_once_per_click_with_two_seconds_between() {
    let mut touches = Touches::default();
    assert!(touches.touch(1, 100));
    assert!(
        !touches.touch(1, 101),
        "the second hand's copy, or a double click"
    );
    assert!(!touches.touch(1, 100 + THING_PAUSE - 1));
    assert!(touches.touch(2, 101), "his own pause");
    assert!(touches.touch(1, 100 + THING_PAUSE));
    touches.forget(1);
    assert!(touches.touch(1, 100 + THING_PAUSE + 1), "a new visit");
    assert_eq!(THING_POINTS, 6);
    assert_eq!(crate::game::city::mind_after(20, THING_POINTS), 14);
    assert_eq!(NAUSEA_TICKS, 5 * 20);
}

/// The things are the map's (`level188::table_things`): every display stands inside the
/// box over its table that a click looks in first, each has a number of its own from the map's
/// first, the alarm clock ticks at its table and the gramophone is on the courtyard's table.
#[test]
fn the_things_are_the_maps_and_stand_on_their_tables() {
    let t = template();
    assert_eq!(things(), level188::table_things().as_slice());
    assert_eq!(things().len(), 18);
    let mut ids = HashSet::new();
    for thing in things() {
        assert!(ids.insert(thing.piece.id), "{thing:?}");
        assert!(thing.piece.id >= level188::THING_ID);
        let (low, high) = thing_box(t, thing.table);
        for c in level188::thing_corners(thing) {
            assert!(
                c.0 >= low.0 - 1e-6
                    && c.0 <= high.0 + 1e-6
                    && c.1 >= low.1 - 1e-6
                    && c.1 <= high.1 + 1e-6
                    && c.2 >= low.2 - 1e-6
                    && c.2 <= high.2 + 1e-6,
                "{thing:?} at {c:?} out of {:?}",
                (low, high)
            );
        }
        let (x, _, z) = TABLES[thing.table];
        assert!(level188::contains(x, z));
    }
    for i in 0..TABLES.len() {
        assert!(
            things().iter().any(|t| t.table == i),
            "table {i} holds something"
        );
    }
    assert_eq!(CLOCK_TABLE, level188::CLOCK_TABLE);
    let clock = clock_at();
    let ((x0, y0, z0), (x1, y1, z1)) = thing_box(t, CLOCK_TABLE);
    assert!(clock.0 > x0 && clock.0 < x1 && clock.2 > z0 && clock.2 < z1);
    assert!(clock.1 > y0 && clock.1 < y1);
    // The gramophone is the map's own model (one item display a thing), on its table.
    let gramophone: Vec<usize> = things()
        .iter()
        .filter(|t| t.item_model == Some(level188::GRAMOPHONE_MODEL))
        .map(|t| t.table)
        .collect();
    assert_eq!(gramophone, vec![level188::GRAMOPHONE_TABLE]);
    assert_eq!(level188::GRAMOPHONE_TABLE, 5);
}

/// A figure goes when a member comes within 12 blocks or has looked at it for one
/// second, and stands again only when no member is within 40.
#[test]
fn a_figure_goes_two_ways_and_comes_back_when_nobody_is_near() {
    use Figure::{Gone, Standing};
    assert_eq!(figure_next(Standing, None, false), Standing);
    assert_eq!(figure_next(Standing, Some(30.0), false), Standing);
    assert_eq!(figure_next(Standing, Some(12.0), false), Gone, "too close");
    assert_eq!(figure_next(Standing, Some(30.0), true), Gone, "looked at");
    assert_eq!(figure_next(Gone, Some(30.0), false), Gone, "still near");
    assert_eq!(figure_next(Gone, Some(40.0), false), Gone);
    assert_eq!(
        figure_next(Gone, Some(40.5), false),
        Standing,
        "nobody within 40"
    );
    assert_eq!(
        figure_next(Gone, None, false),
        Standing,
        "nobody in the city"
    );
    assert_eq!(LOOK_TICKS, 20);
    assert_eq!(LOOK_TICKS % LOOK_PERIOD, 0);
}

/// The figures stand at the ends of corridors and look down them ([`FIGURE_YAW`]): from 12
/// blocks down the corridor (each way a figure at a corner looks) a member who looks at it sees
/// it, one who looks back the other way does not; it never stands in a wall.
#[test]
fn a_figure_is_seen_down_its_corridor() {
    let t = template();
    for i in 0..FIGURES.len() {
        let (x, y, z) = FIGURES[i];
        assert!(level188::contains(x, z));
        assert!(palette::passable(t.block_at(x, y, z)), "figure {i}: feet");
        assert!(
            palette::passable(t.block_at(x, y + 1, z)),
            "figure {i}: head"
        );
        assert!(
            !palette::passable(t.block_at(x, y - 1, z)),
            "figure {i}: floor"
        );
        let yaw = f64::from(FIGURE_YAW[i]).to_radians();
        let (dx, dz) = (-yaw.sin(), yaw.cos());
        #[allow(clippy::cast_possible_truncation)]
        let steps: Vec<(i32, i32)> = [(dx.round() as i32, 0), (0, dz.round() as i32)]
            .into_iter()
            .filter(|&(a, c)| a != 0 || c != 0)
            .collect();
        assert!(!steps.is_empty(), "figure {i}");
        for (sx, sz) in steps {
            let k = 12.0;
            let eye = (
                f64::from(x) + 0.5 + f64::from(sx) * k,
                f64::from(y) + 1.62,
                f64::from(z) + 0.5 + f64::from(sz) * k,
            );
            let m = figure_middle(i);
            let d = ((m.0 - eye.0).powi(2) + (m.1 - eye.1).powi(2) + (m.2 - eye.2).powi(2)).sqrt();
            let to = ((m.0 - eye.0) / d, (m.1 - eye.1) / d, (m.2 - eye.2) / d);
            assert!(looks_at(t, eye, to, i), "figure {i} from {eye:?}");
            assert!(
                !looks_at(t, eye, (-to.0, -to.1, -to.2), i),
                "figure {i}: the other way"
            );
        }
    }
}

/// Each figure is npc-lite's player figure in the pack's watcher skin, at its place and
/// looking its way, no name, never saved, sent within the distance it is seen from; its key is its
/// own, and it is shown or hidden per player by its `<plugin>.<key>`.
#[test]
fn a_figure_is_npc_lites_watcher() {
    let mut keys = HashSet::new();
    for i in 0..FIGURES.len() {
        let r = figure_request("world", i);
        let (x, y, z) = FIGURES[i];
        assert!(keys.insert(figure_key(i)));
        assert!(
            r.starts_with(&format!(
                r#"{{"op":"create","key":"city_figure_{i}","spec":{{"#
            )),
            "{r}"
        );
        assert!(
            r.contains(&format!(
                r#""place":{{"world":"world","x":{},"y":{y},"z":{},"yaw":{},"pitch":0}}"#,
                f64::from(x) + 0.5,
                f64::from(z) + 0.5,
                FIGURE_YAW[i]
            )),
            "{r}"
        );
        assert!(
            r.contains(
                r#""type":"player","texture":"backrooms_demo:entity/watcher","model":"wide""#
            ),
            "{r}"
        );
        assert!(
            r.contains(r#""persist":false"#) && r.contains(r#""look":false"#),
            "{r}"
        );
        assert!(r.contains(r#""range":64}"#), "{r}");
        assert!(!r.contains("name"), "no name: {r}");
        assert_eq!(
            figure_remove_request(i),
            format!(r#"{{"op":"remove","key":"city_figure_{i}"}}"#)
        );
    }
    assert_eq!(FIGURE_SKIN, "backrooms_demo:entity/watcher");
    let uuid = "00000000-0000-0000-0000-000000000007";
    assert_eq!(
        figure_view_request(2, uuid, false),
        format!("hide backrooms-demo.city_figure_2 {uuid}")
    );
    assert_eq!(
        figure_view_request(0, uuid, true),
        format!("show backrooms-demo.city_figure_0 {uuid}")
    );
}

/// Npc-lite is told only what changed: a player it was told nothing of always gets the
/// first word (it sends a figure to everyone near it unless told otherwise).
#[test]
fn a_figure_is_shown_or_hidden_only_on_a_change() {
    let mut told = HashMap::new();
    let wants = [(0, 1, true), (0, 2, false), (1, 1, false)];
    let first = figure_views(&told, &wants);
    assert_eq!(first, wants.to_vec(), "the first word, shown or hidden");
    for (i, id, show) in first {
        told.insert((i, id), show);
    }
    assert!(figure_views(&told, &wants).is_empty());
    assert_eq!(
        figure_views(&told, &[(0, 1, false), (0, 2, false)]),
        vec![(0, 1, false)]
    );
}

/// The white screen is a Java client's with the pack; the line is dark grey on it and
/// white over the dark shaft.
#[test]
fn the_white_screen_is_for_java_with_the_pack() {
    assert!(white_screen(Edition::Java, false));
    assert!(!white_screen(Edition::Java, true), "the missing texture");
    assert!(!white_screen(Edition::Bedrock, false), "no camera overlay");
    assert_eq!(fell_out_colour(true), "&8");
    assert_eq!(fell_out_colour(false), "&f");
}

/// The circle is 37 blocks of air at the street's height over a shaft that is free
/// down past the end of the fall, to its floor.
#[test]
fn the_circle_is_a_hole_over_a_shaft() {
    let t = template();
    let blocks = circle_blocks();
    assert_eq!(blocks.len(), 37);
    let middle = (CIRCLE.0 + X0, STREET_Y, CIRCLE.1 + Z0);
    assert!(blocks.contains(&middle));
    for &(x, y, z) in &blocks {
        assert_eq!(y, STREET_Y);
        for yy in (FALL_END_Y - 2)..=STREET_Y {
            assert_eq!(t.block_at(x, yy, z), palette::AIR, "{:?}", (x, yy, z));
        }
    }
    assert!(
        SHAFT_FLOOR_Y < FALL_END_Y - 2,
        "the fall ends well above the floor"
    );
}

/// With three fronts shut the circle holds a party (back on top when he sinks in); with
/// four it opens under the first who stands on it; then he falls, and below the city it ends.
#[test]
fn the_circle_holds_three_fronts_and_opens_with_four() {
    let (x, z) = (
        f64::from(CIRCLE.0 + X0) + 0.5,
        f64::from(CIRCLE.1 + Z0) + 0.5,
    );
    let on = (x, f64::from(STREET_Y) + 1.0, z);
    let sunk = (x, f64::from(STREET_Y) + 0.6, z);
    let deep = (x, f64::from(FALL_END_Y) + 3.0, z);
    let below = (x, f64::from(FALL_END_Y) - 0.5, z);
    for shut in 0..FRONTS {
        assert!(!gives_way(shut));
        assert_eq!(circle_move(on, gives_way(shut), false), CircleMove::Nothing);
        assert_eq!(circle_move(sunk, gives_way(shut), false), CircleMove::Hold);
        assert_eq!(circle_move(deep, gives_way(shut), false), CircleMove::Hold);
    }
    assert_eq!(on_top(sunk), on);
    assert!(gives_way(FRONTS));
    assert_eq!(circle_move(on, true, false), CircleMove::Opens);
    assert_eq!(
        circle_move((x, on.1 + 3.0, z), true, false),
        CircleMove::Nothing,
        "a jump over it opens nothing"
    );
    assert_eq!(circle_move(sunk, true, false), CircleMove::Opens);
    assert_eq!(
        circle_move(on, true, true),
        CircleMove::Nothing,
        "open already"
    );
    assert_eq!(circle_move(sunk, true, true), CircleMove::Falls);
    assert_eq!(circle_move(deep, true, true), CircleMove::Falls);
    assert_eq!(circle_move(below, true, true), CircleMove::End);
    // Beside the circle, on the paved rim, nothing.
    let rim = (x + 4.0, f64::from(STREET_Y) + 1.0, z);
    assert_eq!(circle_move(rim, true, false), CircleMove::Nothing);
}

/// The end is given once per player and run.
#[test]
fn the_end_comes_once_per_player_and_run() {
    let mut ends = Ends::default();
    assert!(!ends.ended(1));
    assert!(ends.end(1));
    assert!(!ends.end(1), "his moves after it end nothing");
    assert!(ends.end(2), "each member his own");
    assert!(ends.ended(1));
    ends.forget(1);
    assert!(ends.end(1), "a new run");
}

//! The pictures of each level, made with `build::render`: one ignored test a level, each a
//! [`Stage`] (the box of the world it shows), a list of top views and a list of walking views.
//!
//! ```text
//! BACKROOMS_PICTURES_OUT=$PWD/design/pictures/level-0 \
//!   cargo test -p backrooms-demo --lib -- --ignored pictures_level_0
//! ```
//!
//! A new level gets its own test here: build its world function, make a `Stage` of its box, and
//! hand `take` its tops and shots. A new picture of a level is one more line in its list.

use super::Template;
use super::render::{OUT, Shot, Stage, Top, take};
use crate::geom::{CEILING_Y, FLOOR_Y};

const fn shot(name: &'static str, at: (f64, f64, f64), yaw: f32, pitch: f32) -> Shot {
    Shot {
        name,
        at,
        yaw,
        pitch,
    }
}

const fn top(name: &'static str, bounds: [i32; 4], from_y: i32, to_y: i32, scale: usize) -> Top {
    Top {
        name,
        bounds,
        from_y,
        to_y,
        scale,
        reach: None,
    }
}

/// Level 0: the core, the outskirts and the Dark.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_level_0() {
    use crate::echo_maze::{ENTRY, PIT_BOTTOM_Y};
    if std::env::var(OUT).is_err() {
        println!("set {OUT} to the folder the pictures go into");
        return;
    }
    let t = Template::build();
    // The whole level with two blocks of the open air round it, from under the pits to over the
    // ceiling, so that the sky's light is where the game has it.
    let stage = Stage::new(
        &|x, y, z| t.block_at(x, y, z),
        [-213, PIT_BOTTOM_Y - 2, -115, 242, CEILING_Y + 6, 276],
    );
    let cut = CEILING_Y - 1;
    // Low over the carpet, so that a plan shows where one walks.
    let low = FLOOR_Y + 3;
    let feet = f64::from(FLOOR_Y + 1);
    #[allow(clippy::cast_possible_truncation)]
    let entry = (ENTRY.0.floor() as i32, FLOOR_Y + 1, ENTRY.2.floor() as i32);
    let tops = [
        top("top-level-0", [-211, -113, 240, 274], cut, FLOOR_Y - 8, 3),
        top("top-pit-room", [222, 110, 240, 128], cut, PIT_BOTTOM_Y, 24),
        Top {
            reach: Some((80, FLOOR_Y + 1, 19)),
            ..top("reach-level-0", [-211, -113, 240, 274], low, FLOOR_Y - 8, 3)
        },
        top(
            "top-outskirts-west",
            [-205, 34, -140, 101],
            cut,
            FLOOR_Y - 8,
            5,
        ),
        top(
            "top-outskirts-north",
            [-170, -106, -89, -35],
            cut,
            FLOOR_Y - 8,
            5,
        ),
        top(
            "top-outskirts-south",
            [45, 184, 120, 259],
            cut,
            FLOOR_Y - 8,
            5,
        ),
        Top {
            reach: Some(entry),
            ..top("reach-the-dark", [191, 79, 240, 128], low, PIT_BOTTOM_Y, 14)
        },
    ];
    let shots = [
        shot("walk-landing-room", (80.5, feet, 19.5), 55.0, 4.0),
        shot(
            "walk-outskirts-long-look",
            (-144.5, feet, -66.5),
            135.0,
            2.0,
        ),
        shot(
            "walk-pit-room-from-its-corner",
            (229.5, feet, 117.5),
            -45.0,
            18.0,
        ),
        shot(
            "walk-pit-room-into-a-pit",
            (232.5, feet, 120.5),
            -45.0,
            62.0,
        ),
        shot("walk-manila-room-door", (157.5, feet, 247.5), 0.0, 2.0),
        shot("walk-red-zone-doorway", (28.5, feet, -83.5), -90.0, 2.0),
    ];
    take(&stage, &tops, &shots);
}

/// Level 4, the office: both storeys, the walk from the lift and from the stair's foot,
/// the walking views, and a sheet of the textures drawn for it.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_level_4() {
    use super::render::{Image, decode_png};
    use crate::geom::{
        L4_CEILING_Y, L4_EXITS, L4_UPPER_CEILING_Y, L4_UPPER_FLOOR_Y, Level, level_spawn,
    };
    use crate::palette::{EXIT_SIGN_DARK, EXIT_SIGN_LIT};
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return;
    };
    let t = Template::build();
    let l = Level::L4;
    let (ox, oz) = (l.min_x(), l.min_z());
    // The level's box with two blocks round it. Outside is the void in this picture:
    // a night without stars, so that the hall is as dark as its window leaves it.
    let bounds = [
        ox - 2,
        FLOOR_Y - 2,
        oz - 2,
        l.max_x() + 2,
        L4_UPPER_CEILING_Y + 3,
        l.max_z() + 2,
    ];
    let night = |mut stage: Stage| {
        stage.sky = 0.22;
        stage.sky_colour = [0.03, 0.02, 0.03];
        stage.fog = [0.03, 0.02, 0.03];
        stage
    };
    let stage = night(Stage::new(&|x, y, z| t.block_at(x, y, z), bounds));
    // The same world as a party sees it whose lit exit is the west one: the sign's two blocks are
    // shown as the lit block (packets in the game; the world keeps the dark one).
    let west_door = L4_EXITS[0].door[0].0 + ox;
    let lit = night(Stage::new(
        &|x, y, z| {
            let b = t.block_at(x, y, z);
            if b == EXIT_SIGN_DARK && x == west_door {
                EXIT_SIGN_LIT
            } else {
                b
            }
        },
        bounds,
    ));
    let (low, high) = (f64::from(FLOOR_Y + 1), f64::from(L4_UPPER_FLOOR_Y + 1));
    let at = |x: f64, y: f64, z: f64| (f64::from(ox) + x, y, f64::from(oz) + z);
    let lower = [ox + 10, oz + 2, ox + 207, oz + 205];
    let strip = [ox + 134, oz + 50, ox + 207, oz + 184];
    let spawn = level_spawn(l);
    #[allow(clippy::cast_possible_truncation)]
    let lift = (spawn.x.floor() as i32, FLOOR_Y + 1, spawn.z.floor() as i32);
    let foot = crate::geom::l4_world(crate::geom::L4_CHECKPOINTS[1]);
    let tops = [
        top("top-lower-floor", lower, L4_CEILING_Y - 1, FLOOR_Y - 1, 5),
        // The cubicles from above, near: no column among them.
        top(
            "top-cubicles",
            [ox + 20, oz + 18, ox + 92, oz + 70],
            L4_CEILING_Y - 1,
            FLOOR_Y - 1,
            12,
        ),
        top(
            "top-upper-floor",
            strip,
            L4_UPPER_CEILING_Y - 1,
            L4_CEILING_Y,
            9,
        ),
        Top {
            reach: Some(lift),
            ..top(
                "reach-from-the-lift",
                lower,
                L4_CEILING_Y - 1,
                FLOOR_Y - 1,
                5,
            )
        },
        Top {
            reach: Some(foot),
            ..top(
                "reach-from-the-stairs-foot",
                strip,
                L4_UPPER_CEILING_Y - 1,
                L4_UPPER_FLOOR_Y,
                9,
            )
        },
    ];
    let shots = [
        shot("walk-01-out-of-the-lift", at(103.5, low, 109.0), -90.0, 2.0),
        shot("walk-02-ring-north-side", at(94.0, low, 86.0), -90.0, 2.0),
        shot(
            "walk-03-west-arm-from-the-ring-sign-dark",
            at(93.5, low, 104.0),
            90.0,
            0.0,
        ),
        shot(
            "walk-05-west-exit-door-sign-dark",
            at(27.0, low, 104.0),
            90.0,
            -4.0,
        ),
        // Down the aisle between the first two rows of cubicles.
        shot("walk-07-cubicle-field", at(25.5, low, 36.5), -72.0, 4.0),
        // A cubicle near: the panels, a desk of two worktops and its pedestal, the
        // computer on it, a chair.
        shot("walk-07b-a-cubicle", at(45.6, low, 31.7), 155.0, 24.0),
        shot("walk-08-survey-camp", at(156.0, low, 44.5), 180.0, 2.0),
        shot(
            "walk-09-survey-camp-inside",
            at(159.5, low, 36.5),
            125.0,
            4.0,
        ),
        // The camp's three notes on its north wall.
        shot("walk-09b-the-camps-notes", at(156.5, low, 33.2), 180.0, 8.0),
        shot("walk-10-photocopiers", at(24.5, low, 195.5), -90.0, 6.0),
        shot("walk-11-canteen", at(139.5, low, 137.4), -58.0, 10.0),
        // A canteen table near, on its legs.
        shot("walk-11b-canteen-table", at(136.2, low, 136.6), -40.0, 22.0),
        shot("walk-12-vending-machines", at(189.5, low, 157.5), 0.0, 0.0),
        shot("walk-13-painted-window", at(19.5, low, 63.0), 90.0, 0.0),
        shot(
            "walk-14-stair-from-its-foot",
            at(188.0, low, 165.6),
            0.0,
            -14.0,
        ),
        shot(
            "walk-15-stair-top-landing",
            at(197.5, high, 166.5),
            105.0,
            4.0,
        ),
        shot("walk-18-skywalk-lobby", at(198.5, high, 60.5), -90.0, 0.0),
    ];
    take(&stage, &tops, &shots);
    let lit_shots = [
        shot(
            "walk-04-west-arm-from-the-ring-sign-lit",
            at(93.5, low, 104.0),
            90.0,
            0.0,
        ),
        shot(
            "walk-06-west-exit-door-sign-lit",
            at(27.0, low, 104.0),
            90.0,
            -4.0,
        ),
    ];
    take(&lit, &[], &lit_shots);
    // The hall has no light of its own: what it has comes through the window from the city.
    // Its two views are taken in the city's night with the city outside: the hall, the
    // boulevard under the window and the towers' fronts across it.
    let mut glow = night(Stage::new(
        &|x, y, z| t.block_at(x, y, z),
        [
            ox + 130,
            20,
            super::level188::Z0,
            super::level188::X0 + 270,
            230,
            super::level188::Z0 + super::level188::LENGTH - 1,
        ],
    ));
    glow.sky_colour = [0.050, 0.012, 0.014];
    glow.fog = [0.085, 0.018, 0.018];
    glow.sky_light_colour = NIGHT_188.sky_light;
    glow.far = 330.0;
    let hall_shots = [
        shot(
            "walk-16-hall-from-its-south-door",
            at(191.5, high, 157.5),
            -172.0,
            2.0,
        ),
        shot("walk-17-hall-window", at(199.5, high, 110.5), -90.0, 0.0),
    ];
    // The same hall as a party sees it while its blinds are down: the blinds over the
    // window and the hall's fittings lit, both by packets in the game.
    let blinds = |x: i32, y: i32, z: i32| {
        let b = t.block_at(x, y, z);
        let (wx, wz, wy) = (
            crate::geom::L4_WINDOW_X + ox,
            crate::geom::L4_WINDOW_Z,
            crate::geom::L4_WINDOW_Y,
        );
        if b == crate::palette::HALL_LIGHT_OFF {
            crate::geom::L4_HALL_LIGHT_LIT
        } else if x == wx && (wz[0] + oz..=wz[1] + oz).contains(&z) && (wy[0]..=wy[1]).contains(&y)
        {
            crate::palette::BLINDS
        } else {
            b
        }
    };
    let mut down = night(Stage::new(
        &blinds,
        [
            ox + 130,
            20,
            super::level188::Z0,
            super::level188::X0 + 270,
            230,
            super::level188::Z0 + super::level188::LENGTH - 1,
        ],
    ));
    down.sky_colour = glow.sky_colour;
    down.fog = glow.fog;
    down.sky_light_colour = glow.sky_light_colour;
    down.far = glow.far;
    let down_shots = [
        shot(
            "walk-16b-hall-under-the-blinds",
            at(191.5, high, 157.5),
            -172.0,
            2.0,
        ),
        shot(
            "walk-17b-hall-window-under-the-blinds",
            at(199.5, high, 110.5),
            -90.0,
            0.0,
        ),
    ];
    if std::env::var("BACKROOMS_PICTURES_ONLY").is_ok_and(|only| only == "hall") {
        take(&glow, &[], &hall_shots);
        take(&down, &[], &down_shots);
        return;
    }
    take(&glow, &[], &hall_shots);
    take(&down, &[], &down_shots);
    // The textures drawn for Level 4 (`pack/level4-textures.cjs`), 6 pixels a pixel.
    let names = [
        ("broomsl4_ceiling", "ceiling tile"),
        ("broomsl4_light", "ceiling light"),
        ("broomsl4_wall_trim", "wall skirting row"),
        ("broomsl4_window", "painted window"),
        ("broomsl4_exit_dark", "exit sign dark"),
        ("broomsl4_exit_lit", "exit sign lit"),
        ("broomsl4_vending_top", "vending machine top"),
        ("broomsl4_vending_bottom", "vending machine bottom"),
        ("broomsl4_blinds", "blinds"),
        ("broomsl4_note", "camp note"),
        ("broomsl4_light_off", "hall light off"),
        ("broomsl4_wall", "wall as before"),
    ];
    let (scale, gap, per_row) = (6_usize, 12_usize, 5_usize);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pack/textures/block");
    let cell = 32 * scale + gap;
    let rows = names.len().div_ceil(per_row);
    let mut sheet = Image::new(gap + per_row * cell, gap + rows * (cell + 14), [24, 24, 28]);
    for (i, (file, label)) in names.iter().enumerate() {
        let bytes = std::fs::read(folder.join(format!("{file}.png"))).unwrap();
        let texture = decode_png(&bytes).unwrap_or_else(|| panic!("{file} is not read"));
        let (x0, y0) = (gap + i % per_row * cell, gap + i / per_row * (cell + 14));
        for y in 0..texture.h {
            for x in 0..texture.w {
                let p = texture.rgba[y * texture.w + x];
                sheet.rect(
                    (x0 + x * scale) as i64,
                    (y0 + y * scale) as i64,
                    scale as i64,
                    scale as i64,
                    [p[0], p[1], p[2]],
                );
            }
        }
        sheet.text(
            x0 as i64,
            (y0 + texture.h * scale + 4) as i64,
            1,
            label,
            [230, 230, 230],
        );
    }
    let path = std::path::PathBuf::from(out).join("textures.png");
    sheet.save(&path);
    println!("{}", path.display());
}

/// Level 37, the pools: the whole level from above with its water in the two colours
/// the biomes give it, the walk from the rotunda's deck, the rotunda and the two huge halls from
/// above, a cutaway through every hall, and the walking views: the path's halls, the five places
/// that lead nowhere, the long sight lines.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_level_37() {
    use super::render::Cut;
    use crate::geom::{
        BUILD_MIN_Y, L37_BALCONY_Y, L37_LONG_BALCONY_Y, L37_SPAWN, L37_TOP_Y, Level, l37_ceiling_y,
    };
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return;
    };
    let t = Template::build();
    let l = Level::L37;
    let ox = l.min_x();
    // The level's box with two blocks of the open air round it and over its holes, so that the
    // daylight comes down them and through the roofs of glass as in the game. The water is drawn
    // in the one blue the game gives it today (its two colours come later).
    let stage = Stage::new(
        &|x, y, z| t.block_at(x, y, z),
        [
            ox - 2,
            BUILD_MIN_Y - 2,
            l.min_z() - 2,
            l.max_x() + 2,
            L37_TOP_Y + 2,
            l.max_z() + 2,
        ],
    );
    let whole = [ox, l.min_z(), l.max_x(), l.max_z()];
    // The views from above are of the level with its roofs lifted off: every column a player can
    // be in ends under its own ceiling (the halls are 4 to 31 high, one cut would not do), and
    // every wall, pillar and buttress (and the dam over its dive) is drawn up to the top, so that
    // it reads as a wall and a walk cannot stand on it. The top is over the Great Basin's balcony.
    let lid = L37_BALCONY_Y + 2;
    let maps = crate::geom::l37();
    let local = |wx: i32, wz: i32| {
        let inside = wx >= ox && wx <= l.max_x() && wz >= l.min_z() && wz <= l.max_z();
        inside.then_some((wx - ox, wz))
    };
    let wall: std::collections::HashSet<(i32, i32)> = (ox..=l.max_x())
        .flat_map(|wx| (l.min_z()..=l.max_z()).map(move |wz| (wx, wz)))
        .filter(|&(wx, wz)| {
            let tile = t.block_at(wx, FLOOR_Y + 1, wz) == crate::palette::SMOOTH_QUARTZ;
            (tile || !maps.reachable(wx - ox, wz))
                && (FLOOR_Y + 1..=L37_TOP_Y).any(|y| t.block_at(wx, y, wz) != crate::palette::AIR)
        })
        .collect();
    let open = Stage::new(
        &|wx, y, wz| match local(wx, wz) {
            Some(_) if y > FLOOR_Y && wall.contains(&(wx, wz)) => crate::palette::SMOOTH_QUARTZ,
            Some((lx, lz)) if maps.reachable(lx, lz) && y >= l37_ceiling_y(lx, lz) => {
                crate::palette::AIR
            }
            _ => t.block_at(wx, y, wz),
        },
        [
            ox - 2,
            BUILD_MIN_Y - 2,
            l.min_z() - 2,
            l.max_x() + 2,
            lid,
            l.max_z() + 2,
        ],
    );
    let tops = [
        top("top-level-37", whole, lid, BUILD_MIN_Y, 5),
        Top {
            reach: Some((ox + L37_SPAWN.0, FLOOR_Y + 1, L37_SPAWN.1)),
            ..top("reach-level-37", whole, lid, BUILD_MIN_Y, 5)
        },
        top(
            "top-first-and-second-room",
            [ox + 8, 8, ox + 78, 60],
            lid,
            BUILD_MIN_Y,
            18,
        ),
        top(
            "top-great-basin",
            [ox + 100, 4, ox + 204, 108],
            lid,
            BUILD_MIN_Y,
            9,
        ),
        top(
            "top-long-hall",
            [ox + 150, 90, ox + 206, 182],
            lid,
            BUILD_MIN_Y,
            9,
        ),
    ];
    let feet = f64::from(FLOOR_Y + 1);
    // Standing in wading water, and afloat in deeper water with the eyes just over the surface.
    let (wading, afloat) = (f64::from(FLOOR_Y), f64::from(FLOOR_Y) - 0.4);
    let x = |local: f64| f64::from(ox) + local;
    let shots = [
        // The first room.
        shot(
            "walk-01-first-room-from-its-deck",
            (x(12.5), feet, 27.5),
            -90.0,
            -8.0,
        ),
        shot(
            "walk-02-first-room-jetty-and-moorings",
            (x(27.5), feet, 12.5),
            0.0,
            10.0,
        ),
        shot(
            "walk-03-first-room-up-the-hole",
            (x(27.5), feet, 20.5),
            0.0,
            -48.0,
        ),
        shot(
            "walk-04-second-room-from-its-north-deck",
            (x(62.5), feet, 16.5),
            0.0,
            4.0,
        ),
        shot(
            "walk-05-second-room-valve-1-on-its-south-deck",
            (x(54.5), feet, 55.5),
            -70.0,
            2.0,
        ),
        // The Great Basin.
        shot(
            "walk-06-great-basin-from-its-door",
            (x(104.5), afloat, 45.5),
            -90.0,
            -10.0,
        ),
        shot(
            "walk-07-great-basin-from-its-north-deck",
            (x(106.5), feet, 10.5),
            -52.0,
            -12.0,
        ),
        shot(
            "walk-08-great-basin-spiral-stair",
            (x(121.5), feet, 79.5),
            -128.0,
            -16.0,
        ),
        shot(
            "walk-09-great-basin-dark-arch",
            (x(158.5), afloat, 45.5),
            -90.0,
            -5.0,
        ),
        shot(
            "walk-10-great-basin-from-its-balcony",
            (x(143.5), f64::from(L37_BALCONY_Y + 1), 79.5),
            180.0,
            6.0,
        ),
        shot(
            "walk-11-twin-pools-from-the-south-deck",
            (x(115.5), feet, 146.5),
            180.0,
            -8.0,
        ),
        // The Long Hall.
        shot(
            "walk-12-long-hall-under-its-skylights",
            (x(186.5), feet, 118.5),
            0.0,
            -14.0,
        ),
        shot(
            "walk-13-long-hall-buttresses-and-portholes",
            (x(173.5), feet, 152.5),
            -138.0,
            -6.0,
        ),
        shot(
            "walk-14-long-hall-from-its-balcony",
            (x(186.5), f64::from(L37_LONG_BALCONY_Y + 1), 115.7),
            0.0,
            16.0,
        ),
        shot(
            "walk-15-long-hall-ladders-into-the-pool",
            (x(186.5), feet, 176.5),
            180.0,
            -10.0,
        ),
        shot("walk-16-marble-room", (x(199.5), feet, 196.5), 90.0, 6.0),
        // The east part, as it was.
        shot("walk-17-lane-hall", (x(214.5), feet, 198.5), -150.0, 8.0),
        shot(
            "walk-18-south-siphon-and-the-dam",
            (x(240.5), feet, 100.5),
            150.0,
            3.0,
        ),
        shot(
            "walk-19-north-siphon-and-valve-5",
            (x(228.5), afloat, 72.5),
            -148.0,
            -4.0,
        ),
        shot(
            "walk-20-last-bath-and-its-basin",
            (x(228.5), feet, 38.5),
            180.0,
            5.0,
        ),
        // The five places that lead nowhere.
        shot("side-1-showers", (x(46.5), feet, 55.5), 90.0, 2.0),
        shot("side-2-round-room", (x(156.5), feet, 86.5), 0.0, -6.0),
        shot("side-3-shallows", (x(94.5), wading, 110.5), 90.0, 0.0),
        shot("side-4-drained-pool", (x(116.5), feet, 153.5), 0.0, 12.0),
        shot("side-5-well", (x(186.5), feet, 102.5), 180.0, -50.0),
        // The long sight lines.
        shot(
            "line-2-second-room-to-the-tunnel",
            (x(50.5), afloat, 44.5),
            -90.0,
            0.0,
        ),
        shot(
            "line-3-well-through-the-long-hall",
            (x(186.5), feet, 96.5),
            0.0,
            0.0,
        ),
        shot(
            "line-4-twin-pools-to-the-drained-pool",
            (x(115.5), feet, 110.5),
            0.0,
            0.0,
        ),
    ];
    take(&open, &tops, &[]);
    take(&stage, &[], &shots);
    let c = |name: &'static str, from: (i32, i32), to: (i32, i32)| Cut {
        name,
        from: (ox + from.0, from.1),
        to: (ox + to.0, to.1),
    };
    let rows: [&[Cut]; 4] = [
        &[
            c("R1 the first room, C1, R2", (8, 27), (78, 27)),
            c("R2, C2 (gate 1)", (46, 45), (104, 45)),
        ],
        &[
            c(
                "R3 the Great Basin: the lane, the arch, the tunnel",
                (100, 45),
                (204, 45),
            ),
            c(
                "R3 across: pillars, stair, bridge, balcony",
                (143, 4),
                (143, 86),
            ),
        ],
        &[
            c("R4, C4, R5 the Long Hall across", (94, 130), (204, 130)),
            c(
                "the Well, R5 the Long Hall along: balcony, roof, pool",
                (186, 92),
                (186, 180),
            ),
        ],
        &[c(
            "R10 the Last Bath, C8, R9, the dam and its dive, R8, S, R7 the Lane Hall",
            (228, 4),
            (228, 206),
        )],
    ];
    let path = std::path::PathBuf::from(out).join("cut-level-37.png");
    stage
        .section(
            "Level 37 cut through its halls",
            &rows,
            (BUILD_MIN_Y - 1, L37_TOP_Y + 1),
            4,
            5,
        )
        .save(&path);
    println!("{}", path.display());
}

/// A walk drawn over a top view that was made with `scale` pixels a block: straight lines from
/// column to column.
fn draw_walk(
    image: &mut super::render::Image,
    bounds: [i32; 4],
    scale: usize,
    points: &[(i32, i32)],
    colour: [u8; 3],
) {
    // `Stage::top` leaves this margin left of and above its blocks.
    let (left, head, s) = (34.0, 12.0, scale as f64);
    for pair in points.windows(2) {
        let ((x1, z1), (x2, z2)) = (pair[0], pair[1]);
        let steps = (x2 - x1).abs().max((z2 - z1).abs()).max(1) * scale as i32;
        for i in 0..=steps {
            let f = f64::from(i) / f64::from(steps);
            let x = f64::from(x1) + f64::from(x2 - x1) * f - f64::from(bounds[0]) + 0.5;
            let z = f64::from(z1) + f64::from(z2 - z1) * f - f64::from(bounds[1]) + 0.5;
            #[allow(clippy::cast_possible_truncation)]
            image.rect(
                (left + x * s) as i64 - 1,
                (head + z * s) as i64 - 1,
                3,
                3,
                colour,
            );
        }
    }
}

/// The night of Level 188 as the pictures draw it: a dark sky, a dark red haze, and the sky's light
/// red, so that the red is the light's and the materials keep their own pale colours. In the game
/// these are the city's biome (`design/level-188.md`): its sky, fog and sky light colours.
pub(crate) struct Night {
    pub sky: f32,
    pub sky_colour: [f32; 3],
    pub fog: [f32; 3],
    pub sky_light: [f32; 3],
    pub haze: f64,
}

pub(crate) const NIGHT_188: Night = Night {
    sky: 0.30,
    sky_colour: [0.060, 0.012, 0.012],
    fog: [0.110, 0.024, 0.022],
    sky_light: [1.0, 0.28, 0.24],
    haze: 90.0,
};

/// Level 188, the city: the whole of it from above, its plans, the party's path, two
/// cuts, the walking views in the night the level has, and a sheet of the textures drawn for it.
///
/// The night is the pictures' own: the sky dark, the far haze dark red. In the game the night, the
/// sky's colour and the haze are the code's to make. Where a caption says "lit", the
/// windows that see are shown as a party sees them while the music plays (packets in the game; the
/// world keeps them shut).
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_level_188() {
    use super::level188::{self as city, STREET_Y, X0, Z0, floor_y};
    use super::render::{Cut, Image, decode_png};
    use crate::palette::{COURT_WINDOW, STRIPPED_BIRCH_WOOD, WINDOW_LIT, WINDOW_SHUT};
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return;
    };
    let out = std::path::PathBuf::from(out);
    let t = Template::build();
    let night = |mut stage: Stage, far: f64| {
        stage.sky = NIGHT_188.sky;
        stage.sky_colour = NIGHT_188.sky_colour;
        stage.fog = NIGHT_188.fog;
        stage.sky_light_colour = NIGHT_188.sky_light;
        stage.haze = NIGHT_188.haze;
        stage.far = far;
        // The pictures in the high windows are not the lamps of a storey's plan.
        stage.lights_above = 32;
        stage
    };
    // The world as it is, and as a party meets it: the windows that see lit, the circle of wood.
    let world = |x: i32, y: i32, z: i32| t.block_at(x, y, z);
    let met = |x: i32, y: i32, z: i32| {
        let b = t.block_at(x, y, z);
        if city::court_window_at(x, y, z) {
            // The Central Courtyard's windows while its fronts see: dark glass.
            COURT_WINDOW
        } else if b == WINDOW_SHUT && city::sees(x, y, z) {
            WINDOW_LIT
        } else if y == STREET_Y && city::circle(x, z) {
            STRIPPED_BIRCH_WOOD
        } else {
            b
        }
    };
    let at = |u: f64, y: i32, v: f64| (f64::from(X0) + u, f64::from(y), f64::from(Z0) + v);
    let feet = STREET_Y + 1;
    let storey = |k: i32| floor_y(k) + 1;
    let only = std::env::var("BACKROOMS_PICTURES_ONLY").unwrap_or_default();
    let wanted = |part: &str| only.is_empty() || only.split(',').any(|p| p == part);

    // ---- The Central Courtyard with the ring around it, down to the shaft's floor.
    if wanted("court") {
        let bounds = [X0 + 212, -62, Z0 + 166, X0 + 298, 58, Z0 + 250];
        let lit = night(Stage::new(&met, bounds), 160.0);
        take(
            &lit,
            &[],
            &[
                shot(
                    "walk-16-room-with-a-cord-lit",
                    at(226.2, storey(2), 198.2),
                    -68.0,
                    2.0,
                ),
                shot(
                    "walk-17-central-courtyard-from-its-gate-lit",
                    at(232.5, feet, 207.9),
                    -90.0,
                    -12.0,
                ),
                // The west front near: its windows dark glass, the rooms
                // behind them, the light before them; tufts of grass on the lawn.
                shot(
                    "walk-17b-the-west-fronts-windows-near-lit",
                    at(237.5, feet, 190.5),
                    120.0,
                    -30.0,
                ),
                shot(
                    "walk-18-central-courtyard-looking-up-lit",
                    at(249.5, feet, 224.5),
                    -148.0,
                    -36.0,
                ),
                shot(
                    "walk-19-path-and-circle-from-the-walkway-lit",
                    at(246.5, feet + 1, 185.5),
                    -28.0,
                    20.0,
                ),
            ],
        );
        let shut = night(Stage::new(&world, bounds), 160.0);
        take(
            &shut,
            &[],
            &[
                shot(
                    "walk-20-courtyard-with-its-fronts-shut",
                    at(249.5, feet, 224.5),
                    -148.0,
                    -22.0,
                ),
                shot("walk-21-down-the-shaft", at(256.5, feet, 203.6), 0.0, 58.0),
                shot(
                    "walk-15-inner-ring-storey-2",
                    at(222.5, storey(2), 177.5),
                    0.0,
                    2.0,
                ),
            ],
        );
        let c = |name, from: (i32, i32), to: (i32, i32)| Cut {
            name,
            from: (X0 + from.0, Z0 + from.1),
            to: (X0 + to.0, Z0 + to.1),
        };
        let rows: [&[Cut]; 1] = [&[
            c(
                "the ring, a room, the courtyard, the circle and its shaft",
                (216, 208),
                (296, 208),
            ),
            c("north to south", (256, 170), (256, 246)),
        ]];
        let path = out.join("cut-02-the-shaft.png");
        shut.section(
            "Level 188 cut through the Central Courtyard and the shaft",
            &rows,
            (-62, 56),
            6,
            4,
        )
        .save(&path);
        println!("{}", path.display());
    }

    // ---- The street between the arrival tower and the Core while the music plays.
    if wanted("wave") {
        let bounds = [X0 + 58, 20, Z0 + 96, X0 + 300, 150, Z0 + 330];
        let lit = night(Stage::new(&met, bounds), 240.0);
        take(
            &lit,
            &[],
            &[
                shot(
                    "walk-11-street-to-the-core-windows-lit",
                    at(141.5, feet, 156.5),
                    -20.0,
                    -8.0,
                ),
                shot(
                    "walk-09-arrival-courtyard-looking-up-lit",
                    at(100.5, feet, 172.5),
                    180.0,
                    -40.0,
                ),
            ],
        );
    }

    // ---- The street and the courtyards up close (the rework of the look): the street at
    // night lit by its lamps and its shops, a shop's light, a lamp's pool, the arcade, the ground
    // from two blocks.
    if wanted("street") {
        let bounds = [X0 + 40, 20, Z0 + 96, X0 + 300, 150, Z0 + 330];
        let shut = night(Stage::new(&world, bounds), 240.0);
        take(
            &shut,
            &[],
            &[
                shot("walk-25-street-at-night", at(161.5, feet, 121.5), 8.0, -4.0),
                shot("walk-26-the-shops-light", at(143.5, feet, 143.5), 35.0, 4.0),
                // A lamp's pool of light.
                shot(
                    "walk-26b-a-lamps-pool-of-light",
                    at(140.5, feet, 141.5),
                    -12.0,
                    14.0,
                ),
                shot(
                    "walk-27-the-arcade-of-the-arrival-courtyard",
                    at(74.5, feet, 134.5),
                    -2.0,
                    -2.0,
                ),
                shot(
                    "walk-28-the-street-ground-from-two-blocks",
                    at(145.5, feet, 129.5),
                    90.0,
                    58.0,
                ),
                shot(
                    "walk-29-the-courtyard-ground-from-two-blocks",
                    at(250.5, feet, 199.5),
                    30.0,
                    55.0,
                ),
            ],
        );
    }

    // ---- The whole city, with Level 4's east end.
    if wanted("city") {
        let stage = night(
            Stage::new(&world, [X0 - 82, 20, Z0, X0 + 463, 304, Z0 + 415]),
            440.0,
        );
        let all = [X0 - 6, Z0, X0 + 463, Z0 + 415];
        let core = [X0 + 160, Z0 + 112, X0 + 351, Z0 + 303];
        let ring = [X0 + 216, Z0 + 168, X0 + 295, Z0 + 247];
        let a2 = [X0 + 56, Z0 + 112, X0 + 143, Z0 + 199];
        let tops = [
            top("top-01-city-from-above", all, 303, 21, 3),
            top("top-02-street-level", all, STREET_Y + 3, 21, 3),
            top("top-03-core-ground-storey", core, STREET_Y + 3, 21, 6),
            top(
                "top-04-ring-storey-2-and-courtyard",
                ring,
                floor_y(2) + 3,
                21,
                12,
            ),
            top(
                "top-05-arrival-tower-storey-10",
                a2,
                floor_y(10) + 3,
                floor_y(10),
                8,
            ),
            top(
                "top-06-arrival-tower-storey-7",
                a2,
                floor_y(7) + 3,
                floor_y(7),
                8,
            ),
            top(
                "top-07-arrival-tower-storey-3",
                a2,
                floor_y(3) + 3,
                floor_y(3),
                8,
            ),
            top("top-08-arrival-tower-ground", a2, STREET_Y + 3, 21, 8),
        ];
        let shots = [
            shot(
                "walk-01-skywalk-out-of-level-4",
                at(1.5, storey(10), 156.5),
                -90.0,
                0.0,
            ),
            shot(
                "walk-02-skywalk-over-the-boulevard",
                at(30.5, storey(10), 156.5),
                -38.0,
                14.0,
            ),
            shot(
                "walk-03-skywalk-looking-back-at-level-4",
                at(44.5, storey(10), 156.5),
                64.0,
                0.0,
            ),
            shot(
                "walk-04-arrival-storey-and-the-station",
                at(74.5, storey(10), 150.5),
                0.0,
                2.0,
            ),
            shot(
                "walk-05-arrival-storey-into-the-courtyard",
                at(75.7, storey(10), 152.0),
                -90.0,
                38.0,
            ),
            shot(
                "walk-06-stairwell",
                at(78.5, storey(10), 126.6),
                152.0,
                30.0,
            ),
            shot(
                "walk-07-corridor-storey-7",
                at(80.5, storey(7), 130.5),
                -90.0,
                2.0,
            ),
            shot(
                "walk-08-arrival-courtyard-from-the-arcade",
                at(73.5, feet, 155.5),
                -90.0,
                -8.0,
            ),
            shot(
                "walk-09-arrival-courtyard-looking-up",
                at(100.5, feet, 172.5),
                180.0,
                -40.0,
            ),
            shot(
                "walk-10-street-to-the-core",
                at(141.5, feet, 156.5),
                -20.0,
                -8.0,
            ),
            shot(
                "walk-12-boulevard-under-the-skywalk",
                at(30.5, feet, 108.5),
                0.0,
                -24.0,
            ),
            shot(
                "walk-13-core-west-gate",
                at(146.5, feet, 207.5),
                -90.0,
                -10.0,
            ),
            shot("walk-14-west-hall", at(166.5, feet, 207.5), -90.0, 2.0),
            shot(
                "walk-22-over-the-roofs",
                at(138.5, floor_y(20) + 1, 194.5),
                -125.0,
                -6.0,
            ),
            shot(
                "walk-23-lane-along-the-painted-sky",
                at(460.5, feet, 300.5),
                168.0,
                -12.0,
            ),
            shot(
                "walk-24-over-the-cores-roof-to-the-sky",
                at(138.5, floor_y(20) + 1, 194.5),
                -84.0,
                6.0,
            ),
        ];
        take(&stage, &tops, &shots);

        // The party's path over the ground plan, a colour a storey.
        let bounds = [X0 - 14, Z0 + 100, X0 + 300, Z0 + 310];
        let scale = 4;
        let plan = top("top-09-the-partys-path", bounds, STREET_Y + 3, 21, scale);
        let mut image = stage.top(&plan);
        let w = |list: &[(i32, i32)]| -> Vec<(i32, i32)> {
            list.iter().map(|&(u, v)| (X0 + u, Z0 + v)).collect()
        };
        let legs: [(&str, [u8; 3], Vec<(i32, i32)>); 6] = [
            (
                "storey 10: the skywalk, the station, to the north-west stairs",
                [255, 230, 60],
                w(&[(-10, 156), (74, 156), (74, 130), (77, 130), (77, 126)]),
            ),
            (
                "storey 7: half-way round to the south-east stairs",
                [255, 140, 40],
                w(&[
                    (78, 126),
                    (78, 131),
                    (126, 131),
                    (126, 181),
                    (123, 181),
                    (123, 186),
                ]),
            ),
            (
                "storey 3: half-way round to the north-west stairs",
                [70, 220, 255],
                w(&[
                    (122, 186),
                    (122, 182),
                    (73, 182),
                    (73, 129),
                    (76, 129),
                    (76, 126),
                ]),
            ),
            (
                "ground: the arcade or the courtyard, the door, the street, the west hall, the ring",
                [90, 255, 110],
                w(&[
                    (77, 127),
                    (77, 130),
                    (100, 131),
                    (100, 156),
                    (139, 156),
                    (152, 156),
                    (152, 207),
                    (222, 207),
                    (222, 174),
                    (228, 174),
                    (228, 179),
                ]),
            ),
            (
                "storeys 1 to 5 of the ring and their stairs, to the four rooms with a cord",
                [255, 90, 220],
                w(&[
                    (222, 207),
                    (222, 241),
                    (228, 241),
                    (228, 236),
                    (228, 241),
                    (289, 241),
                    (284, 241),
                    (284, 236),
                    (284, 241),
                    (289, 241),
                    (289, 174),
                    (284, 174),
                    (284, 179),
                    (284, 174),
                    (222, 174),
                ]),
            ),
            (
                "ground again: through a gate into the Central Courtyard, to the circle",
                [255, 255, 255],
                w(&[(222, 208), (252, 208)]),
            ),
        ];
        for (i, (label, colour, points)) in legs.iter().enumerate() {
            draw_walk(&mut image, bounds, scale, points, *colour);
            let y = 16 + 12 * i64::try_from(i).unwrap_or(0);
            image.rect(40, y, 10, 7, *colour);
            image.label(54, y, 1, label);
        }
        for f in &city::FRONTS {
            let (u, v) = ((f.room[0] + f.room[2]) / 2, (f.room[1] + f.room[3]) / 2);
            draw_walk(
                &mut image,
                bounds,
                scale,
                &w(&[(u - 1, v), (u + 1, v), (u, v), (u, v - 1), (u, v + 1)]),
                [255, 60, 60],
            );
        }
        image.rect(40, 16 + 12 * 6, 10, 7, [255, 60, 60]);
        image.label(
            54,
            16 + 12 * 6,
            1,
            "a room with a cord (storeys 2, 1, 3, 5: west, south, east, north)",
        );
        let path = out.join("top-09-the-partys-path.png");
        image.save(&path);
        println!("{}", path.display());

        // West to east along the path: Level 4's lobby, the skywalk, the arrival tower, the
        // street; then the street, the west hall, the ring and the Central Courtyard.
        let rows: [&[Cut]; 2] = [
            &[Cut {
                name: "the lobby of Level 4, the skywalk, the arrival tower with its courtyard, its door, the street",
                from: (X0 - 14, 60),
                to: (X0 + 166, 60),
            }],
            &[Cut {
                name: "the street, the west gate of the Core, the west hall, the ring, the Central Courtyard",
                from: (X0 + 138, Z0 + 207),
                to: (X0 + 300, Z0 + 207),
            }],
        ];
        let path = out.join("cut-01-skywalk-to-courtyard.png");
        stage
            .section(
                "Level 188 cut west to east along the path of a party",
                &rows,
                (20, 126),
                5,
                4,
            )
            .save(&path);
        println!("{}", path.display());
    }

    // ---- The textures drawn for the city (`pack/level188-ground-textures.cjs` outdoors, 64 x 64;
    // `pack/level188-textures.cjs` indoors and the painted sky, 32 x 32), each 192 pixels wide,
    // pixel for pixel (nearest).
    let names = [
        ("brooms188_concrete", "tower concrete"),
        ("brooms188_window", "window, blinds down"),
        ("brooms188_sky", "the painted sky"),
        ("brooms188_sky_star", "the painted sky, stars"),
        ("brooms188_wall", "corridor wall"),
        ("brooms188_floor", "corridor floor"),
        ("brooms188_ceiling", "corridor ceiling"),
        ("brooms188_road", "road"),
        ("brooms188_road_worn", "road, second picture"),
        ("brooms188_pavement", "pavement"),
        ("brooms188_kerb", "kerb"),
        ("brooms188_paving", "courtyard flags"),
        ("brooms188_paving_worn", "flags, second picture"),
        ("brooms188_lawn", "lawn"),
        ("brooms188_lawn_thin", "lawn, second picture"),
        ("brooms188_earth", "planting bed"),
        ("brooms188_column", "column"),
        ("brooms188_column_cap", "column base and head, ledges"),
        ("brooms188_plinth", "plinth"),
        ("brooms188_shutter", "shutter"),
    ];
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pack/textures/block");
    let read = |path: &std::path::Path| -> super::render::Texture {
        decode_png(&std::fs::read(path).unwrap_or_else(|_| panic!("{}", path.display())))
            .unwrap_or_else(|| panic!("{} is not read", path.display()))
    };
    // A texture drawn `side` pixels wide at (x0, y0), nearest pixel.
    let draw =
        |sheet: &mut Image, t: &super::render::Texture, x0: usize, y0: usize, side: usize| {
            for y in 0..side {
                for x in 0..side {
                    let p = t.rgba[(y * t.h / side) * t.w + x * t.w / side];
                    sheet.put((x0 + x) as i64, (y0 + y) as i64, [p[0], p[1], p[2]]);
                }
            }
        };
    let (side, gap, per_row) = (192_usize, 12_usize, 5_usize);
    let cell = side + gap;
    let rows = names.len().div_ceil(per_row);
    let mut sheet = Image::new(gap + per_row * cell, gap + rows * (cell + 14), [24, 24, 28]);
    for (i, (file, label)) in names.iter().enumerate() {
        let texture = read(&folder.join(format!("{file}.png")));
        let (x0, y0) = (gap + i % per_row * cell, gap + i / per_row * (cell + 14));
        draw(&mut sheet, &texture, x0, y0, side);
        let label = format!("{label} ({})", texture.w);
        sheet.text(
            x0 as i64,
            (y0 + side + 4) as i64,
            1,
            &label,
            [230, 230, 230],
        );
    }
    let path = out.join("textures.png");
    sheet.save(&path);
    println!("{}", path.display());

    // ---- Before and after: above, the city's outdoor textures and Level 4's carpet as they were
    // (32 x 32, drawn in the red); below, as they are. The old files are read from the folder
    // `BACKROOMS_OLD_TEXTURES` names; without it this sheet is not drawn.
    let Ok(old) = std::env::var("BACKROOMS_OLD_TEXTURES") else {
        println!("set BACKROOMS_OLD_TEXTURES for textures-before-and-after.png");
        return;
    };
    let old = std::path::PathBuf::from(old);
    let pairs = [
        ("brooms188_concrete", "tower concrete"),
        ("brooms188_road", "road"),
        ("brooms188_road_worn", "road, 2nd"),
        ("brooms188_pavement", "pavement"),
        ("brooms188_kerb", "kerb"),
        ("brooms188_paving", "flags"),
        ("brooms188_paving_worn", "flags, 2nd"),
        ("brooms188_lawn", "lawn"),
        ("brooms188_lawn_thin", "lawn, 2nd"),
        ("brooms188_earth", "earth"),
        ("brooms188_plinth", "plinth"),
        ("brooms188_shutter", "shutter"),
        ("broomsl4_floor", "Level 4 carpet"),
    ];
    let (side, gap) = (128_usize, 10_usize);
    let cell = side + gap;
    let mut sheet = Image::new(
        gap + pairs.len() * cell,
        gap + 2 * (cell + 14) + 16,
        [24, 24, 28],
    );
    sheet.text(
        gap as i64,
        2,
        1,
        "before (32 x 32, drawn in the red)",
        [230, 230, 230],
    );
    for (i, (file, label)) in pairs.iter().enumerate() {
        let x0 = gap + i * cell;
        let before = read(&old.join(format!("{file}.png")));
        let after = read(&folder.join(format!("{file}.png")));
        draw(&mut sheet, &before, x0, gap + 2, side);
        draw(&mut sheet, &after, x0, gap + cell + 16, side);
        sheet.text(
            x0 as i64,
            (gap + 2 * cell + 20) as i64,
            1,
            label,
            [230, 230, 230],
        );
    }
    sheet.text(
        gap as i64,
        (gap + cell + 4) as i64,
        1,
        "after (64 x 64, their own colours; the red is the light's)",
        [230, 230, 230],
    );
    let path = out.join("textures-before-and-after.png");
    sheet.save(&path);
    println!("{}", path.display());
}

/// The vents: for each level a mouth with its cover as a walker sees it and a look out
/// of a duct (the eye 0.4 above the duct's floor), the places of the vents' own (the room with no
/// door, the dead lift, the round chamber), the long duct with the city's red in its slits, each
/// vent's plan at the duct's height (the metal is the duct), and a sheet of the vents' two
/// pictures (the cover, which is the iron trapdoor's, and the ducts' metal) over the four floors.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_vents() {
    use super::level188::{COURT_CEILING_Y, STREET_Y, X0, Z0};
    use super::render::{EYE, Image, decode_png};
    use crate::geom::{L4_UPPER_CEILING_Y, L4_UPPER_FLOOR_Y, L37_TOP_Y, Level};
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return;
    };
    let t = Template::build();
    let world = |x: i32, y: i32, z: i32| t.block_at(x, y, z);
    let only = std::env::var("BACKROOMS_PICTURES_ONLY").unwrap_or_default();
    let wanted = |part: &str| only.is_empty() || only.split(',').any(|p| p == part);
    // A plan at a duct's height: the walls cut at the duct, the floors and the duct's metal (the
    // dark line), each cover framed in white.
    let plan = |stage: &Stage, name: &'static str, bounds: [i32; 4], y: i32, scale: usize| {
        let mut image = stage.top(&Top {
            name,
            bounds,
            from_y: y,
            to_y: y - 1,
            scale,
            reach: None,
        });
        // `Stage::top` leaves this margin left of and above its blocks.
        let (left, head, s) = (34, 12, scale as i64);
        for e in super::vents::VENTS.iter().flat_map(|v| &v.ends) {
            let (x, cy, z) = e.cover;
            if cy != y || x < bounds[0] || x > bounds[2] || z < bounds[1] || z > bounds[3] {
                continue;
            }
            let (px, py) = (
                left + i64::from(x - bounds[0]) * s,
                head + i64::from(z - bounds[1]) * s,
            );
            let white = [255, 255, 255];
            image.rect(px, py, s, 2, white);
            image.rect(px, py + s - 2, s, 2, white);
            image.rect(px, py, 2, s, white);
            image.rect(px + s - 2, py, 2, s, white);
        }
        let path = std::path::PathBuf::from(&out).join(format!("{name}.png"));
        image.save(&path);
        println!("{}", path.display());
    };
    // The feet of somebody whose eye is 0.4 over the floor of a duct at `y`.
    let lying = |y: i32| f64::from(y) + 0.4 - EYE;
    let low = FLOOR_Y + 1;

    if wanted("l0") {
        let stage = Stage::new(&world, [0, FLOOR_Y - 2, 0, 175, CEILING_Y + 1, 175]);
        plan(&stage, "plan-l0-partition", [84, 14, 116, 40], low, 20);
        plan(
            &stage,
            "plan-l0-room-with-no-door",
            [14, 114, 44, 138],
            low,
            20,
        );
        take(
            &stage,
            &[],
            &[
                shot(
                    "l0-partition-mouth",
                    (94.5, f64::from(low), 21.5),
                    0.0,
                    20.0,
                ),
                shot(
                    "l0-partition-from-inside",
                    (94.5, lying(low), 28.4),
                    180.0,
                    0.0,
                ),
                shot(
                    "l0-thick-wall-mouth",
                    (21.5, f64::from(low), 125.5),
                    -90.0,
                    18.0,
                ),
                shot(
                    "l0-room-with-no-door",
                    (35.3, f64::from(low), 129.4),
                    125.0,
                    6.0,
                ),
            ],
        );
    }
    if wanted("l37") {
        let ox = Level::L37.min_x();
        let stage = Stage::new(
            &world,
            [ox - 2, FLOOR_Y - 6, 36, ox + 62, L37_TOP_Y + 2, 74],
        );
        let at = |x: f64, y: f64, z: f64| (f64::from(ox) + x, y, z);
        plan(
            &stage,
            "plan-l37-dry-duct",
            [ox + 2, 46, ox + 50, 64],
            low,
            20,
        );
        take(
            &stage,
            &[],
            &[
                shot(
                    "l37-showers-mouth",
                    at(25.5, f64::from(low), 55.5),
                    90.0,
                    14.0,
                ),
                shot(
                    "l37-duct-from-inside",
                    at(16.5, lying(low), 55.5),
                    -90.0,
                    0.0,
                ),
                shot(
                    "l37-round-chamber",
                    at(13.3, f64::from(low), 55.5),
                    90.0,
                    -14.0,
                ),
                shot(
                    "l37-round-chamber-floor",
                    at(12.6, f64::from(low), 57.4),
                    125.0,
                    28.0,
                ),
            ],
        );
    }
    let night = |mut stage: Stage| {
        stage.sky = 0.22;
        stage.sky_colour = [0.050, 0.012, 0.014];
        stage.fog = [0.085, 0.018, 0.018];
        stage.sky_light_colour = NIGHT_188.sky_light;
        stage
    };
    let l4 = Level::L4;
    let (ox, oz) = (l4.min_x(), l4.min_z());
    let at4 = |x: f64, y: f64, z: f64| (f64::from(ox) + x, y, f64::from(oz) + z);
    let high = L4_UPPER_FLOOR_Y + 1;
    if wanted("l4") {
        let stage = night(Stage::new(
            &world,
            [
                ox - 2,
                FLOOR_Y - 2,
                oz - 2,
                l4.max_x() + 2,
                L4_UPPER_CEILING_Y + 3,
                l4.max_z() + 2,
            ],
        ));
        plan(
            &stage,
            "plan-l4-dead-lift",
            [ox + 96, oz + 88, ox + 127, oz + 119],
            low,
            20,
        );
        plan(
            &stage,
            "plan-l4-camp",
            [ox + 142, oz + 20, ox + 168, oz + 42],
            low,
            20,
        );
        plan(
            &stage,
            "plan-l4-long-duct",
            [ox + 180, oz + 54, ox + 207, oz + 166],
            high,
            9,
        );
        take(
            &stage,
            &[],
            &[
                shot(
                    "l4-copy-room-mouth",
                    at4(122.5, f64::from(low), 95.5),
                    0.0,
                    22.0,
                ),
                shot(
                    "l4-dead-lift-inside",
                    at4(119.3, f64::from(low), 109.6),
                    -110.0,
                    10.0,
                ),
                shot(
                    "l4-camp-mouth",
                    at4(146.5, f64::from(low), 28.5),
                    -90.0,
                    16.0,
                ),
                shot(
                    "l4-camp-mouth-inside",
                    at4(155.5, f64::from(low), 35.0),
                    180.0,
                    14.0,
                ),
                shot(
                    "l4-stair-corridor-mouth",
                    at4(192.6, f64::from(high), 162.6),
                    105.0,
                    22.0,
                ),
                shot(
                    "l4-camp-duct-from-inside",
                    at4(153.5, lying(low), 28.5),
                    90.0,
                    0.0,
                ),
                shot(
                    "l4-skywalk-lobby-mouth",
                    at4(200.5, f64::from(high), 60.5),
                    90.0,
                    16.0,
                ),
            ],
        );
    }
    if wanted("slits") {
        // The hall has no light of its own: the long duct's slits are seen in the city's night
        // with the city outside the window, as the hall's own pictures are.
        let mut glow = night(Stage::new(
            &world,
            [ox + 176, 20, Z0 + 96, X0 + 150, 150, Z0 + 300],
        ));
        glow.far = 330.0;
        take(
            &glow,
            &[],
            &[shot(
                "l4-long-duct-through-a-slit",
                at4(185.6, lying(high), 108.5),
                -90.0,
                -4.0,
            )],
        );
    }
    if wanted("l188") {
        let mut stage = night(Stage::new(
            &world,
            [
                X0 + 214,
                STREET_Y - 8,
                Z0 + 166,
                X0 + 297,
                COURT_CEILING_Y + 2,
                Z0 + 249,
            ],
        ));
        stage.sky = NIGHT_188.sky;
        stage.sky_light_colour = NIGHT_188.sky_light;
        let at = |u: f64, y: f64, v: f64| (f64::from(X0) + u, y, f64::from(Z0) + v);
        let feet = f64::from(STREET_Y + 1);
        plan(
            &stage,
            "plan-l188-courtyard",
            [X0 + 216, Z0 + 168, X0 + 295, Z0 + 247],
            STREET_Y + 1,
            10,
        );
        take(
            &stage,
            &[],
            &[
                shot("l188-courtyard-mouth", at(237.5, feet, 192.5), 90.0, 10.0),
                shot(
                    "l188-duct-from-inside",
                    at(226.5, lying(STREET_Y + 1), 192.5),
                    -90.0,
                    0.0,
                ),
                shot(
                    "l188-ring-corridor-mouth",
                    at(222.2, feet, 196.5),
                    -156.0,
                    16.0,
                ),
                shot(
                    "l188-north-front-mouth",
                    at(254.5, feet, 188.5),
                    150.0,
                    12.0,
                ),
            ],
        );
    }
    if wanted("tiles") {
        // The two pictures of `pack/vents-textures.cjs`, and the four floors a cover lies on.
        let names = [
            ("iron_trapdoor", "the cover: iron trapdoor"),
            ("brooms_duct", "the ducts' metal"),
            ("broomsl0_floor", "floor, Level 0"),
            ("broomsl37_floor", "floor, Level 37"),
            ("broomsl4_floor", "floor, Level 4"),
            ("brooms188_floor", "floor, Level 188"),
        ];
        let (side, gap, per_row) = (192_usize, 12_usize, 3_usize);
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("pack/textures/block");
        let cell = side + gap;
        let rows = names.len().div_ceil(per_row);
        let mut sheet = Image::new(gap + per_row * cell, gap + rows * (cell + 14), [24, 24, 28]);
        for (i, (file, label)) in names.iter().enumerate() {
            let bytes = std::fs::read(folder.join(format!("{file}.png"))).unwrap();
            let texture = decode_png(&bytes).unwrap_or_else(|| panic!("{file} is not read"));
            let scale = side / texture.w;
            let (x0, y0) = (gap + i % per_row * cell, gap + i / per_row * (cell + 14));
            for y in 0..texture.h {
                for x in 0..texture.w {
                    let p = texture.rgba[y * texture.w + x];
                    sheet.rect(
                        (x0 + x * scale) as i64,
                        (y0 + y * scale) as i64,
                        scale as i64,
                        scale as i64,
                        [p[0], p[1], p[2]],
                    );
                }
            }
            sheet.text(x0 as i64, (y0 + side + 4) as i64, 1, label, [230, 230, 230]);
        }
        let path = std::path::PathBuf::from(&out).join("tiles.png");
        sheet.save(&path);
        println!("{}", path.display());
    }
}

/// The doors: one door again from a fixed spot (`after-...`), and one view of every kind
/// of door in each level from the side a party comes from: Level 0's dead man's door (which the
/// game shows; here it is put into the stage) and the Manila Room's open doors, Level 4's locked
/// stair door and an exit, the city's doors in a tower's niche, in the Arrival Tower's corridor, in
/// the ring's corridor, and one that stands alone.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_doors() {
    use super::level188::{COURT_CEILING_Y, STREET_Y, X0, Z0, floor_y};
    use crate::geom::{Face, L4_EXITS, L4_LOCKED_DOORS, L4_UPPER_CEILING_Y, Level};
    use crate::palette::{IRON_DOOR_LOWER, IRON_DOOR_UPPER, describe};
    if std::env::var(OUT).is_err() {
        println!("set {OUT} to the folder the pictures go into");
        return;
    }
    let t = Template::build();
    let (dx, dz) = crate::places::DEAD_DOOR;
    // The world with the dead man's door shown, as a party sees it that has found it.
    let world = |x: i32, y: i32, z: i32| {
        if (x, z) == (dx, dz) && y == FLOOR_Y + 1 {
            IRON_DOOR_LOWER
        } else if (x, z) == (dx, dz) && y == FLOOR_Y + 2 {
            IRON_DOOR_UPPER
        } else {
            t.block_at(x, y, z)
        }
    };
    // A door's lower half: the way one walks through it, and whether it is hinged left.
    let door = |x: i32, y: i32, z: i32| -> Option<(Face, bool)> {
        let (name, props) = describe(world(x, y, z))?;
        let prop = |k: &str| {
            props
                .iter()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.as_str())
        };
        (name.ends_with("_door") && prop("half") == Some("lower")).then(|| {
            let f = match prop("facing") {
                Some("north") => Face::North,
                Some("south") => Face::South,
                Some("east") => Face::East,
                _ => Face::West,
            };
            (f, prop("hinge") == Some("left"))
        })
    };
    // The view of the door at a column from the side one comes from: `wide` doors side by side,
    // this one the left; the eye a little to the right of the middle, `back` blocks before it.
    let view = |name: &'static str, (x, y, z): (i32, i32, i32), wide: i32, back: f64| {
        let (f, _) = door(x, y, z).unwrap_or_else(|| panic!("{name}: no door at {x} {y} {z}"));
        let (rx, rz) = f.right();
        let mid = f64::from(wide - 1) / 2.0 + 0.35;
        let at = (
            f64::from(x) + 0.5 + f64::from(rx) * mid - f64::from(f.dx()) * back,
            f64::from(y),
            f64::from(z) + 0.5 + f64::from(rz) * mid - f64::from(f.dz()) * back,
        );
        let yaw = match f {
            Face::North => 180.0,
            Face::South => 0.0,
            Face::East => -90.0,
            Face::West => 90.0,
        };
        // Close to a door (a corridor is narrow) the eye looks down a little, to see all of it.
        shot(name, at, yaw - 8.0, if back < 2.5 { 13.0 } else { 4.0 })
    };
    let night = |mut stage: Stage| {
        stage.sky = NIGHT_188.sky;
        stage.sky_colour = NIGHT_188.sky_colour;
        stage.fog = NIGHT_188.fog;
        stage.sky_light_colour = NIGHT_188.sky_light;
        stage.haze = NIGHT_188.haze;
        stage
    };
    let low = FLOOR_Y + 1;

    // Level 0.
    {
        let stage = Stage::new(
            &world,
            [
                dx - 14,
                FLOOR_Y - 2,
                dz - 12,
                dx + 14,
                CEILING_Y + 1,
                dz + 14,
            ],
        );
        take(
            &stage,
            &[],
            &[view("l0-dead-mans-door", (dx, low, dz), 1, 3.4)],
        );
        let b = crate::manila::BOX;
        let stage = Stage::new(
            &world,
            [
                b[0] - 6,
                FLOOR_Y - 2,
                b[1] - 6,
                b[2] + 6,
                CEILING_Y + 1,
                b[3] + 6,
            ],
        );
        let (ex, ez) = crate::manila::ENTRY;
        take(
            &stage,
            &[],
            &[shot(
                "l0-manila-room-open-doors",
                (f64::from(ex) + 1.4, f64::from(low), f64::from(ez) - 3.4),
                18.0,
                4.0,
            )],
        );
    }
    // Level 4.
    {
        let l4 = Level::L4;
        let (ox, oz) = (l4.min_x(), l4.min_z());
        let stage = night(Stage::new(
            &world,
            [
                ox - 2,
                FLOOR_Y - 2,
                oz - 2,
                l4.max_x() + 2,
                L4_UPPER_CEILING_Y + 3,
                l4.max_z() + 2,
            ],
        ));
        // The left leaf of a pair is the one whose other leaf is to its right.
        let left_of = |columns: [(i32, i32); 2], f: Face| {
            let (rx, rz) = f.right();
            let (a, b) = (columns[0], columns[1]);
            if (b.0 - a.0) * rx + (b.1 - a.1) * rz > 0 {
                a
            } else {
                b
            }
        };
        let (columns, f) = L4_LOCKED_DOORS[0];
        let (lx, lz) = left_of(columns, f);
        let e = L4_EXITS[0];
        let (ex, ez) = left_of(e.door, e.face);
        take(
            &stage,
            &[],
            &[
                view("l4-locked-stair-door", (ox + lx, low, oz + lz), 2, 3.2),
                view("l4-exit-door", (ox + ex, low, oz + ez), 2, 4.5),
            ],
        );
    }
    // The city.
    {
        // The first door of a kind in a box of the city at a height: a left leaf with its right
        // leaf beside it (`pair`), or a door with none beside it.
        let find = |b: [i32; 4], y: i32, pair: bool| {
            (b[0]..=b[2])
                .flat_map(|x| (b[1]..=b[3]).map(move |z| (x, z)))
                .find_map(|(x, z)| {
                    let (f, left) = door(x, y, z)?;
                    let (rx, rz) = f.right();
                    let beside = |way: i32| door(x + way * rx, y, z + way * rz).is_some();
                    let fits = if pair {
                        left && beside(1)
                    } else {
                        !beside(1) && !beside(-1)
                    };
                    fits.then_some((x, y, z))
                })
        };
        let around = |(x, y, z): (i32, i32, i32)| {
            night(Stage::new(
                &world,
                [x - 26, y - 3, z - 26, x + 26, y + 9, z + 26],
            ))
        };
        let feet = STREET_Y + 1;
        // His door: the same stage and the same place as `l188-ring-corridor-mouth`.
        let stage = night(Stage::new(
            &world,
            [
                X0 + 214,
                STREET_Y - 8,
                Z0 + 166,
                X0 + 297,
                COURT_CEILING_Y + 2,
                Z0 + 249,
            ],
        ));
        take(
            &stage,
            &[],
            &[shot(
                "after-l188-ring-corridor-door",
                (
                    f64::from(X0) + 222.2,
                    f64::from(feet),
                    f64::from(Z0) + 196.5,
                ),
                -156.0,
                16.0,
            )],
        );
        let ring = find([X0 + 216, Z0 + 168, X0 + 295, Z0 + 247], feet, true).expect("a ring door");
        take(
            &stage,
            &[],
            &[view("l188-ring-corridor-door", ring, 2, 2.3)],
        );
        // A tower's niche at the street, outside the Core.
        let niche = find([X0 + 60, Z0 + 100, X0 + 200, Z0 + 200], feet, true).expect("a niche");
        take(
            &around(niche),
            &[],
            &[view("l188-tower-niche-door", niche, 2, 4.0)],
        );
        // The Arrival Tower's corridor, storey 3.
        let y = floor_y(3) + 1;
        let a2 = find([X0 + 60, Z0 + 120, X0 + 140, Z0 + 190], y, true).expect("an A2 door");
        take(
            &around(a2),
            &[],
            &[view("l188-arrival-corridor-door", a2, 2, 2.3)],
        );
        let alone = (0..=12)
            .find_map(|k| {
                find(
                    [X0 + 60, Z0 + 120, X0 + 300, Z0 + 250],
                    floor_y(k) + 1,
                    false,
                )
            })
            .expect("a door alone");
        take(
            &around(alone),
            &[],
            &[view("l188-door-alone", alone, 1, 2.3)],
        );
    }
}

/// The city's street doors from fixed cameras, so that the same lines drawn before and after a
/// change compare: a door in a tower's front, the street along the Core's west front
/// with its doors, one of them from the side, and cuts at door height.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_street_doors() {
    use super::level188::{STREET_Y, X0, Z0};
    if std::env::var(OUT).is_err() {
        println!("set {OUT} to the folder the pictures go into");
        return;
    }
    let t = Template::build();
    let world = |x: i32, y: i32, z: i32| t.block_at(x, y, z);
    let prefix = std::env::var("BACKROOMS_PICTURES_PREFIX").unwrap_or_default();
    let name = |n: &str| -> &'static str { Box::leak(format!("{prefix}{n}").into_boxed_str()) };
    let night = |mut stage: Stage| {
        stage.sky = NIGHT_188.sky;
        stage.sky_colour = NIGHT_188.sky_colour;
        stage.fog = NIGHT_188.fog;
        stage.sky_light_colour = NIGHT_188.sky_light;
        stage.haze = NIGHT_188.haze;
        stage
    };
    let feet = STREET_Y + 1;
    let (x0, z0) = (f64::from(X0), f64::from(Z0));
    // The yaw that looks from one place to another (the game's: 0 south, 90 west).
    let towards = |from: (f64, f64), to: (f64, f64)| {
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        (-dx).atan2(dz).to_degrees() as f32
    };
    // A door of the arrival tower's west front, 122 blocks down the city.
    let a2 = night(Stage::new(
        &world,
        [
            X0 + 34,
            STREET_Y - 3,
            Z0 + 96,
            X0 + 86,
            STREET_Y + 12,
            Z0 + 148,
        ],
    ));
    take(
        &a2,
        &[Top {
            name: name("cut-l188-tower-front-door"),
            bounds: [X0 + 50, Z0 + 112, X0 + 70, Z0 + 132],
            from_y: feet + 1,
            to_y: STREET_Y - 1,
            scale: 24,
            reach: None,
        }],
        &[
            shot(
                name("l188-tower-front-door"),
                (777.5, 23.0, 26.4),
                -98.0,
                4.0,
            ),
            shot(
                name("l188-tower-front-door-side"),
                (x0 + 56.5, f64::from(feet), z0 + 117.5),
                towards((56.5, 117.5), (60.0, 122.0)),
                6.0,
            ),
        ],
    );
    // The Core's west front along the street from the arrival tower.
    let street = night(Stage::new(
        &world,
        [
            X0 + 130,
            STREET_Y - 3,
            Z0 + 110,
            X0 + 180,
            STREET_Y + 14,
            Z0 + 180,
        ],
    ));
    take(
        &street,
        &[Top {
            name: name("cut-l188-street-door"),
            bounds: [X0 + 152, Z0 + 136, X0 + 172, Z0 + 156],
            from_y: feet + 1,
            to_y: STREET_Y - 1,
            scale: 24,
            reach: None,
        }],
        &[
            shot(
                name("l188-street-doors"),
                (x0 + 161.5, f64::from(feet), z0 + 168.5),
                -165.0,
                2.0,
            ),
            shot(
                name("l188-street-door-side"),
                (x0 + 160.5, f64::from(feet), z0 + 151.5),
                towards((160.5, 151.5), (164.0, 146.0)),
                6.0,
            ),
        ],
    );
}

/// The figures of Level 188 as boxes: a player's shape, 1.8 tall, in the watcher's near-black
/// colours (`pack/watcher-texture.cjs`: the head a shade darker, as a hood), turned to
/// [`super::level188::FIGURE_YAW`].
fn figure_solids() -> Vec<super::render::Solid> {
    use super::level188::{FIGURE_YAW, FIGURES};
    use crate::props::{axis_angle, rotate};
    let px = 1.8 / 32.0;
    let colour = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
    let (head, body, arm, leg) = (
        colour([11, 11, 14]),
        colour([17, 17, 21]),
        colour([15, 15, 19]),
        colour([14, 14, 18]),
    );
    // (x1, y1, z1, x2, y2, z2) in the model's pixels from the feet's middle, +z its front.
    let parts: [([f64; 6], [f32; 3]); 6] = [
        ([-4.0, 0.0, -2.0, 0.0, 12.0, 2.0], leg),
        ([0.0, 0.0, -2.0, 4.0, 12.0, 2.0], leg),
        ([-4.0, 12.0, -2.0, 4.0, 24.0, 2.0], body),
        ([-8.0, 12.0, -2.0, -4.0, 24.0, 2.0], arm),
        ([4.0, 12.0, -2.0, 8.0, 24.0, 2.0], arm),
        ([-4.0, 24.0, -4.0, 4.0, 32.0, 4.0], head),
    ];
    let mut out = Vec::new();
    for (i, &(x, y, z)) in FIGURES.iter().enumerate() {
        let q = axis_angle((0.0, 1.0, 0.0), -f64::from(FIGURE_YAW[i]));
        let feet = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
        for (b, c) in parts {
            let corner = rotate(q, (b[0] * px, b[1] * px, b[2] * px));
            let edge = |v: (f64, f64, f64)| {
                let r = rotate(q, (v.0 * px, v.1 * px, v.2 * px));
                [r.0, r.1, r.2]
            };
            let axes = [
                edge((b[3] - b[0], 0.0, 0.0)),
                edge((0.0, b[4] - b[1], 0.0)),
                edge((0.0, 0.0, b[5] - b[2])),
            ];
            let origin = [feet.0 + corner.0, feet.1 + corner.1, feet.2 + corner.2];
            out.extend(super::render::Solid::new(origin, axes, c));
        }
    }
    out
}

/// The things on Level 188's tables ([`super::level188::table_things`]): each display's model of
/// the pack, its boxes drawn with the model's own picture, as the game draws the item display.
fn thing_solids() -> Vec<super::render::Solid> {
    use super::level188 as city;
    let pack = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pack");
    let mut out = Vec::new();
    for t in city::table_things() {
        let Some(model) = t.item_model else { continue };
        let name = model.trim_start_matches("backrooms_demo:");
        let json =
            std::fs::read_to_string(pack.join(format!("models/item/{name}.json"))).expect(name);
        let png = std::fs::read(pack.join(format!("textures/item/{name}.png"))).expect(name);
        let p = t.piece;
        out.extend(
            super::render::model_solids(
                &json,
                &png,
                [p.origin.0, p.origin.1, p.origin.2],
                p.translation.map(f64::from),
                p.rotation.map(f64::from),
                p.scale.map(f64::from),
            )
            .expect(name),
        );
    }
    out
}

/// Level 188's things on their tables and a figure at the end of its corridor, as a party meets
/// them; the white screen at the end of the fall; the four photographs.
#[test]
#[ignore = "a tool, not a check: writes the pictures into BACKROOMS_PICTURES_OUT"]
fn pictures_level_188_things() {
    use super::level188::{self as city, FIGURES, TABLES};
    use super::render::Image;
    let Ok(out) = std::env::var(OUT) else {
        println!("set {OUT} to the folder the pictures go into");
        return;
    };
    let out = std::path::PathBuf::from(out);
    let t = Template::build();
    let world = |x: i32, y: i32, z: i32| t.block_at(x, y, z);
    let met = |x: i32, y: i32, z: i32| {
        let b = t.block_at(x, y, z);
        if city::court_window_at(x, y, z) {
            crate::palette::COURT_WINDOW
        } else if b == crate::palette::WINDOW_SHUT && city::sees(x, y, z) {
            crate::palette::WINDOW_LIT
        } else if y == city::STREET_Y && city::circle(x, z) {
            crate::palette::STRIPPED_BIRCH_WOOD
        } else {
            b
        }
    };
    // A stage of the night around a place, up past the roofs, with the things and the figures.
    let stage = |look: &dyn Fn(i32, i32, i32) -> u8, (x, z): (i32, i32), r: i32, low: i32| {
        let mut s = Stage::new(look, [x - r, low, z - r, x + r, 200, z + r]);
        s.sky = NIGHT_188.sky;
        s.sky_colour = NIGHT_188.sky_colour;
        s.fog = NIGHT_188.fog;
        s.sky_light_colour = NIGHT_188.sky_light;
        s.haze = NIGHT_188.haze;
        s.far = 96.0;
        s.lights_above = 32;
        s.solids = thing_solids();
        s.solids.extend(figure_solids());
        s
    };
    // Before a table's front, a step back from its edge, looking down at its things.
    let before = |i: usize, back: f64| {
        let (x, y, z) = TABLES[i];
        let (fx, fz) = city::TABLE_FRONTS[i];
        let (ax, az) = (f64::from(fz.abs()), f64::from(fx.abs()));
        let middle = (f64::from(x) + 0.5 + ax * 0.5, f64::from(z) + 0.5 + az * 0.5);
        let at = (
            middle.0 + f64::from(fx) * (0.5 + back),
            f64::from(y),
            middle.1 + f64::from(fz) * (0.5 + back),
        );
        let yaw = (f64::from(fx)).atan2(-f64::from(fz)).to_degrees();
        (at, yaw as f32)
    };
    let tables: [(&'static str, usize, f64, f32, bool); 3] = [
        ("things-01-table-on-storey-7-the-clock", 0, 0.9, 34.0, false),
        (
            "things-02-table-in-the-west-hall-books",
            3,
            0.9,
            34.0,
            false,
        ),
        (
            "things-03-the-gramophone-beside-the-circle-lit",
            5,
            1.1,
            28.0,
            true,
        ),
    ];
    for (name, i, back, pitch, lit) in tables {
        let (x, y, z) = TABLES[i];
        let look: &dyn Fn(i32, i32, i32) -> u8 = if lit { &met } else { &world };
        let s = stage(look, (x, z), 30, y - 3);
        let (at, yaw) = before(i, back);
        take(&s, &[], &[shot(name, at, yaw, pitch)]);
    }
    // Storey 3: the figure at the far end of its corridor, seen from 14 blocks (it goes at 12).
    let (fx, fy, fz) = FIGURES[1];
    let s = stage(&world, (fx, fz + 7), 30, fy - 3);
    take(
        &s,
        &[],
        &[shot(
            "things-04-the-figure-at-the-end-of-a-corridor-storey-3",
            (f64::from(fx) + 0.5, f64::from(fy), f64::from(fz) + 14.5),
            180.0,
            0.0,
        )],
    );
    // The twelve models close up, four to a picture, on a desk's wood under the noon sky.
    let pack = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pack");
    let desk = |_: i32, y: i32, _: i32| {
        if y == 0 {
            crate::palette::DESK_N
        } else {
            crate::palette::AIR
        }
    };
    let turn = crate::props::axis_angle((0.0, 1.0, 0.0), 25.0).map(|v| v as f32);
    for (n, four) in city::THING_MODELS.chunks(4).enumerate() {
        let mut s = Stage::new(&desk, [-4, 0, -4, 6, 6, 4]);
        for (i, m) in four.iter().enumerate() {
            let name = m.model.trim_start_matches("backrooms_demo:");
            let json =
                std::fs::read_to_string(pack.join(format!("models/item/{name}.json"))).expect(name);
            let png = std::fs::read(pack.join(format!("textures/item/{name}.png"))).expect(name);
            let x = 0.35 + 0.55 * i as f64;
            s.solids.extend(
                super::render::model_solids(
                    &json,
                    &png,
                    [x, 1.0, 0.5],
                    [0.0, 0.125, 0.0],
                    turn.map(f64::from),
                    [0.25; 3],
                )
                .expect(name),
            );
        }
        let name: &'static str = [
            "things-05-the-models-1",
            "things-05-the-models-2",
            "things-05-the-models-3",
        ][n];
        take(&s, &[], &[shot(name, (1.175, 0.0, 1.3), 180.0, 34.0)]);
    }
    // The end of the fall: Java and Bedrock side by side.
    let gap = 24_i64;
    let (w, h) = (600_i64, 338_i64);
    let mut end = Image::new(
        (2 * w + 3 * gap) as usize,
        (h + 2 * gap + 40) as usize,
        [34, 34, 34],
    );
    let line = "You fell out.";
    for (n, (screen, ink, caption)) in [
        (
            [255, 255, 255],
            [85, 85, 85],
            "Java: the white screen (camera overlay), the line in dark grey",
        ),
        (
            [0, 0, 0],
            [255, 255, 255],
            "Bedrock: no overlay; the line alone, white, over the shaft",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let left = gap + n as i64 * (w + gap);
        end.rect(left, gap, w, h, screen);
        let scale = 5;
        let tw = Image::text_width(line, scale);
        end.text(
            left + (w - tw) / 2,
            gap + h / 2 - 4 * scale,
            scale,
            line,
            ink,
        );
        // The hotbar stays over the screen.
        end.rect(left + w / 2 - 91, gap + h - 26, 182, 22, [70, 70, 70]);
        end.label(left, gap + h + 8, 1, caption);
    }
    end.save(&out.join("end-of-the-fall-white-screen.png"));
}

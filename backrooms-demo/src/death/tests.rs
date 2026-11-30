use super::*;

/// Alone, or with nobody of his group alive in the stop: back to the lobby; with a living member:
/// watch him.
#[test]
fn the_second_button_follows_the_living_members() {
    assert_eq!(Second::for_living(0), Second::Lobby);
    assert_eq!(Second::for_living(1), Second::Spectate);
    assert_eq!(Second::for_living(7), Second::Spectate);
}

/// The bar's short words in each language: the title, the respawn button, Return to hub, Spectate
/// (short labels; "Berry Points", never "BP").
const WORDS: [(Lang, &str, &str, &str, &str); 4] = [
    (
        Lang::En,
        "You died",
        "Respawn (39 Berry Points)",
        "Return to hub",
        "Spectate",
    ),
    (
        Lang::Fr,
        "Tu es mort",
        "Réapparaître (39 Berry Points)",
        "Retour au hub",
        "Regarder",
    ),
    (
        Lang::Es,
        "Has muerto",
        "Reaparecer (39 Berry Points)",
        "Volver al hub",
        "Observar",
    ),
    (
        Lang::Tr,
        "Öldün",
        "Yeniden doğ (39 Berry Points)",
        "Hub'a dön",
        "İzle",
    ),
];

/// The page's element objects, as written (the page JSON is flat apart from them).
fn elements(page: &str) -> Vec<&str> {
    let start = page.find(r#""elements":["#).unwrap() + r#""elements":["#.len();
    page[start..page.len() - 2].split("},{").collect::<Vec<_>>()
}

/// The page holds a one-line title and the two buttons, near the bottom, with equal gutters, in
/// the player's language, and it is not closed by sneaking.
#[test]
fn the_page_is_a_title_and_two_buttons_near_the_bottom() {
    for (lang, title, respawn, lobby, spectate) in WORDS {
        for (second, label) in [(Second::Lobby, lobby), (Second::Spectate, spectate)] {
            let text = page(lang, second, 0, true);
            let fields = object(&text).unwrap();
            assert_eq!(get_str(&fields, "id"), Some(PAGE_ID));
            assert_eq!(get(&fields, "can_close"), Some(&Value::Bool(false)));
            assert_eq!(
                get_str(&fields, "title"),
                Some(title),
                "the page title stays: Bedrock's form and the narrator"
            );
            let e = elements(&text);
            assert_eq!(e.len(), 3, "{text}");
            assert_eq!(
                e[0],
                format!(
                    r#"{{"type":"text","id":"title","x":960,"y":{TITLE_Y},"align":"center","size":2,"text":{},"layer":1"#,
                    quote(title)
                ),
                "{text}"
            );
            assert!(
                e[1].contains(&format!(r#""label":{}"#, quote(respawn))),
                "{text}"
            );
            assert!(
                e[2].contains(&format!(r#""label":{}"#, quote(label))),
                "{text}"
            );
            assert!(e[1].contains(r#""id":"respawn""#));
            assert!(e[2].contains(&format!(r#""id":"{}""#, second.element())));
            assert_eq!(text.matches(r#""type":"button""#).count(), 2);
            assert!(
                !text.contains(r#""type":"block""#),
                "nothing covers the world"
            );
            assert!(!text.contains('&'), "no colour codes on a page");
        }
    }
    assert_eq!(LEFT_X, 1920 - RIGHT_X - BUTTON_W, "equal outer gutters");
    assert_eq!(RIGHT_X - LEFT_X - BUTTON_W, 40);
    assert_eq!(BUTTON_Y, 900);
    const {
        assert!(
            BUTTON_Y + BUTTON_H < 1080 && BUTTON_Y > 1080 / 2,
            "near the bottom"
        );
        assert!(
            TITLE_Y + 2 * 9 < BUTTON_Y,
            "the title sits above the buttons"
        );
    };
}

/// No `size` on a button: `user_interface` fits each label to its button. Short labels keep the
/// size large: each fits its button at twice the chat size (the game's font is about 6 canvas
/// pixels a character at size 1, with room for the button's own padding).
#[test]
fn the_buttons_have_no_size_and_short_labels() {
    for (lang, _, respawn, lobby, spectate) in WORDS {
        for second in [Second::Lobby, Second::Spectate] {
            let text = page(lang, second, 0, true);
            for e in elements(&text)
                .iter()
                .filter(|e| e.contains(r#""type":"button""#))
            {
                assert!(!e.contains(r#""size""#), "{e}");
            }
        }
        for label in [respawn, lobby, spectate] {
            let width = label.chars().count() as u32 * 6 * 2;
            assert!(width + 80 <= BUTTON_W, "{label}: {width} px");
        }
    }
}

/// The pointer takes `user_interface`'s default size (no `size` of the bar's own).
#[test]
fn the_pointer_takes_the_default_size() {
    let text = page(Lang::En, Second::Lobby, 0, true);
    assert!(
        text.contains(r#""pointer":{"text":"+","color":"white","sweep":80}"#),
        "{text}"
    );
}

/// The bar puts nothing near his camera: the page owns that space (no entity, display or block
/// of the death's own).
#[test]
fn the_death_spawns_nothing_near_the_camera() {
    let death = include_str!("../game/death.rs");
    for call in [
        "spawn_entity",
        "spawn_display",
        "set_block",
        "TextDisplay",
        "BlockDisplay",
        "ItemDisplay",
        "summon",
    ] {
        assert!(!death.contains(call), "{call}");
    }
}

/// No player-facing word says "BP": it is "Berry Points".
#[test]
fn no_language_says_bp() {
    for name in ["en", "fr", "es", "tr"] {
        let file = match name {
            "en" => include_str!("../../lang/en.lang"),
            "fr" => include_str!("../../lang/fr.lang"),
            "es" => include_str!("../../lang/es.lang"),
            _ => include_str!("../../lang/tr.lang"),
        };
        for line in file.lines().filter(|l| !l.starts_with('#')) {
            let value = line.split_once('=').map_or("", |(_, v)| v);
            let bp = value
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w.eq_ignore_ascii_case("bp"));
            assert!(!bp, "{name}: {line}");
        }
    }
}

/// One who went back to the lobby dead has no paid respawn any more: his bar has only its
/// second button, in the middle.
#[test]
fn after_the_lobby_the_bar_has_no_respawn() {
    for second in [Second::Lobby, Second::Spectate] {
        let with = page(Lang::En, second, 0, true);
        assert!(with.contains(&format!("\"id\":\"{RESPAWN}\"")));
        let without = page(Lang::En, second, 0, false);
        assert!(
            !without.contains(&format!("\"id\":\"{RESPAWN}\"")),
            "{without}"
        );
        assert!(without.contains(&format!("\"id\":\"{}\"", second.element())));
        assert!(without.contains(&format!("\"x\":{}", 960 - BUTTON_W / 2)));
    }
}

#[test]
fn the_requests_name_the_player() {
    let uuid = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
    let open = open_request(uuid, Lang::En, Second::Lobby, 0, true);
    let fields = object(&open).unwrap();
    assert_eq!(get_str(&fields, "op"), Some("page.open"));
    assert_eq!(get_str(&fields, "player"), Some(uuid));
    assert_eq!(get(&fields, "page"), Some(&Value::Nested));
    let close = object(&close_request(uuid)).unwrap();
    assert_eq!(get_str(&close, "op"), Some("page.close"));
}

/// The events of the bar, as `user_interface` sends them; another page's are not ours.
#[test]
fn the_bars_events_are_read() {
    let click = br#"{"event": "page_click", "player": "u-1", "page": "backrooms_death", "element": "respawn", "generation": 3}"#;
    assert_eq!(
        ui_event(click),
        Some(UiEvent::Click {
            player: "u-1".into(),
            element: "respawn".into(),
            generation: 3
        })
    );
    let close =
        br#"{"event":"page_close","player":"u-1","page":"backrooms_death","reason":"death"}"#;
    assert_eq!(
        ui_event(close),
        Some(UiEvent::Close {
            player: "u-1".into(),
            reason: "death".into()
        })
    );
    for other in [
        &br#"{"event":"page_click","player":"u","page":"shop","element":"respawn","generation":1}"#
            [..],
        br#"{"event":"click","player":"u","screen":"backrooms_death","button":"x"}"#,
        br#"not json"#,
        br#"{"event":"page_click","page":"backrooms_death"}"#,
        br#"{"event":"page_click","player":"u","page":"backrooms_death","element":"x"} trailing"#,
    ] {
        assert_eq!(ui_event(other), None, "{}", String::from_utf8_lossy(other));
    }
}

#[test]
fn the_open_answer_gives_the_generation_or_the_error() {
    assert_eq!(
        opened(br#"{"generation": 4, "ok": true, "shown_as": "page"}"#),
        Ok(4)
    );
    assert_eq!(
        opened(br#"{"ok": true, "shown_as": "form", "generation": 9}"#),
        Ok(9)
    );
    assert_eq!(
        opened(br#"{"ok": false, "error": "player not online"}"#),
        Err("player not online".into())
    );
    assert!(opened(b"").is_err());
}

#[test]
fn json_strings_are_escaped_and_read_back() {
    let tricky = "a \"quoted\" \\ line\nand\ttab \u{1} é";
    let text = format!("{{\"k\":{}}}", quote(tricky));
    assert_eq!(
        object(&text).unwrap(),
        vec![("k".into(), Value::Str(tricky.into()))]
    );
    assert_eq!(
        object(r#"{"a":[1,{"b":"]"}],"c":null,"d":-1.5e2,"e":"\u00e9"}"#).unwrap(),
        vec![
            ("a".into(), Value::Nested),
            ("c".into(), Value::Null),
            ("d".into(), Value::Num(-150.0)),
            ("e".into(), Value::Str("é".into())),
        ]
    );
    assert_eq!(object("{}").unwrap(), vec![]);
    for bad in [
        "",
        "[]",
        "{",
        r#"{"a"}"#,
        r#"{"a":}"#,
        r#"{"a":1,}"#,
        r#"{"a":"x"#,
    ] {
        assert!(object(bad).is_none(), "{bad}");
    }
}

/// The platform's answers: `paid` says nothing (the order respawns him), the others say why not in
/// his language; `needs_client` carries its link.
#[test]
fn the_answers_of_the_platform() {
    let link = "https://playstrawberry.net";
    let client = Answer::NeedsClient(link.into());
    assert_eq!(client.link(), Some(link));
    assert_eq!(Answer::Paid("O1".into()).message(), None);
    for said in [Answer::NotEnoughBerryPoints, client, Answer::Refused] {
        assert!(said.message().is_some(), "{said:?}");
    }
    assert_eq!(Answer::Refused.link(), None);
}

/// Each answer's text and the shop's own lines, in the four languages: present, short, no "BP",
/// and the "coming soon" text is gone.
#[test]
fn each_answers_text_in_four_languages() {
    let keys = [
        Answer::NotEnoughBerryPoints.message().unwrap(),
        Answer::NeedsClient(String::new()).message().unwrap(),
        Answer::Refused.message().unwrap(),
        "backrooms.death.unavailable",
        "backrooms.death.waiting",
        "backrooms.death.saved",
        "backrooms.death.respawn_saved",
    ];
    for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
        for key in keys {
            let text = lang::raw(lang, key);
            assert_ne!(text, key, "{lang:?} {key}");
            assert!(text.chars().count() <= 110, "{lang:?} {key}: short");
            assert!(!text.contains("BP"), "{lang:?} {key}");
        }
        assert!(lang::raw(lang, "backrooms.death.not_enough").contains("Play Strawberry"));
        assert_eq!(
            lang::raw(lang, "backrooms.death.respawn_soon"),
            "backrooms.death.respawn_soon"
        );
    }
}

/// With saved respawns the button reads "Respawn (1 saved)", or the count; without, the price.
#[test]
fn the_button_shows_the_saved_respawns() {
    for (lang, one, three) in [
        (Lang::En, "Respawn (1 saved)", "Respawn (3 saved)"),
        (
            Lang::Fr,
            "Réapparaître (1 en réserve)",
            "Réapparaître (3 en réserve)",
        ),
        (
            Lang::Es,
            "Reaparecer (1 en reserva)",
            "Reaparecer (3 en reserva)",
        ),
        (
            Lang::Tr,
            "Yeniden doğ (1 kayıtlı)",
            "Yeniden doğ (3 kayıtlı)",
        ),
    ] {
        assert_eq!(respawn_label(lang, 1), one);
        assert_eq!(respawn_label(lang, 3), three);
        assert!(page(lang, Second::Lobby, 1, true).contains(&quote(one)));
    }
    assert_eq!(respawn_label(Lang::En, 0), "Respawn (39 Berry Points)");
}

#[test]
fn twenty_seconds_of_invulnerability() {
    assert_eq!(INVULNERABLE_TICKS, 20 * 20);
}

// ------------------------------------------------------------------ the paid respawn

mod respawn {
    use super::super::{Friend, Ground, HUNTER_CLEAR, Place, beside, choose_place, safe};
    use crate::palette::{AIR, COBWEB, LEVER_N, MAGMA_BLOCK, WATER, YELLOW_CONCRETE, YELLOW_WOOL};
    use creator_kit::checkpoints::Spot;

    const OK: Ground = Ground {
        floor: YELLOW_CONCRETE,
        feet: AIR,
        head: AIR,
        inside: true,
        hunter_d2: None,
        red_middle: false,
    };

    /// Safe: a solid floor, two blocks of air, no lava (magma), no void, no deep water, no hunting
    /// stalker near.
    #[test]
    fn a_safe_spot_has_a_floor_two_air_and_nothing_hunting_near() {
        assert!(safe(OK));
        assert!(
            safe(Ground {
                floor: YELLOW_WOOL,
                ..OK
            }),
            "any solid floor"
        );
        assert!(
            safe(Ground {
                head: LEVER_N,
                ..OK
            }),
            "a wall lever takes no room"
        );
        for floor in [AIR, WATER, COBWEB, MAGMA_BLOCK] {
            assert!(!safe(Ground { floor, ..OK }), "floor {floor}");
        }
        for b in [YELLOW_WOOL, WATER, COBWEB] {
            assert!(!safe(Ground { feet: b, ..OK }), "feet {b}");
            assert!(!safe(Ground { head: b, ..OK }), "head {b}");
        }
        assert!(
            !safe(Ground {
                inside: false,
                ..OK
            }),
            "the void"
        );
        assert!(
            !safe(Ground {
                red_middle: true,
                ..OK
            }),
            "a red zone's middle"
        );
        let near = (HUNTER_CLEAR - 0.5).powi(2);
        let far = (HUNTER_CLEAR + 0.5).powi(2);
        assert!(
            !safe(Ground {
                hunter_d2: Some(near),
                ..OK
            }),
            "a hunting stalker"
        );
        assert!(safe(Ground {
            hunter_d2: Some(far),
            ..OK
        }));
    }

    /// The blocks tried beside a member: the 8 around him, then a block up, then a block down;
    /// never his own block.
    #[test]
    fn beside_tries_the_ring_then_up_then_down() {
        let b = beside();
        assert!(b[..8].iter().all(|o| o.1 == 0));
        assert!(b[8..16].iter().all(|o| o.1 == 1));
        assert!(b[16..].iter().all(|o| o.1 == -1));
        assert!(b.iter().all(|o| (o.0, o.2) != (0, 0)));
        let mut seen = b.to_vec();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), 24);
        assert!(
            b[..4].iter().all(|o| o.0.abs() + o.2.abs() == 1),
            "the sides first"
        );
    }

    /// With a party member alive: beside him. With nobody (or no safe block beside anyone): the
    /// death spot if safe, else the checkpoint.
    #[test]
    fn the_respawn_goes_beside_a_friend_else_the_death_spot_else_the_checkpoint() {
        let died = Spot::at(10.5, 65.0, 10.5).facing(30.0, 20.0);
        let checkpoint = Spot::at(0.5, 65.0, 0.5);
        let ada = Friend {
            id: 1,
            pos: (3.4, 65.0, 4.7),
            yaw: 90.0,
        };
        let ben = Friend {
            id: 2,
            pos: (20.5, 65.0, 20.5),
            yaw: -45.0,
        };
        let everywhere = |_: i32, _: i32, _: i32| true;
        // Beside the first friend with a safe block: the first of the ring, his yaw, level.
        assert_eq!(
            choose_place(&[ada, ben], died, checkpoint, &everywhere),
            Place::Friend(Spot::at(4.5, 65.0, 4.5).facing(90.0, 0.0))
        );
        // No safe block beside Ada: beside Ben.
        let not_by_ada = |x: i32, _: i32, _: i32| x > 10;
        assert_eq!(
            choose_place(&[ada, ben], died, checkpoint, &not_by_ada),
            Place::Friend(Spot::at(21.5, 65.0, 20.5).facing(-45.0, 0.0))
        );
        // A block up when his own level has none.
        let up = |_: i32, y: i32, _: i32| y == 66;
        assert_eq!(
            choose_place(&[ada], died, checkpoint, &up),
            Place::Friend(Spot::at(4.5, 66.0, 4.5).facing(90.0, 0.0))
        );
        // Nobody: the death spot (as he fell, rotation and all) if safe, else the checkpoint.
        assert_eq!(
            choose_place(&[], died, checkpoint, &everywhere),
            Place::DeathSpot(died)
        );
        assert_eq!(
            choose_place(&[], died, checkpoint, &|_, _, _| false),
            Place::Checkpoint(checkpoint)
        );
    }
}

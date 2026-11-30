//! The pack's source (`pack/`, built into the Java and Bedrock zips by the pack tool): every
//! retextured block is described with its texture, the sounds are the originals byte for byte and
//! named once, and the description holds every line the plugin names, in all four languages.

use std::path::PathBuf;

use sha2::{Digest, Sha256};

use crate::build::render::decode_png;
use crate::lang::{Lang, raw};
use crate::palette::{RETEXTURES, describe};
use crate::{ambience, decor, looks};

fn pack(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("pack")
        .join(rel)
}

fn read(rel: &str) -> Vec<u8> {
    std::fs::read(pack(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn description() -> String {
    String::from_utf8(read("backrooms-demo-pack.json")).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// One role per block: the description retextures exactly the palette's blocks, each with its own
/// texture file.
#[test]
fn each_retextured_block_is_described_with_its_own_texture() {
    let text = description();
    for r in &RETEXTURES {
        let (name, _) = describe(r.block).expect("a palette block");
        let block = name.strip_prefix("minecraft:").expect("a vanilla block");
        let want = format!(
            "{{\"block\": \"{block}\", \"texture\": \"{0}\", \"file\": \"textures/block/{0}.png\"}}",
            r.texture
        );
        assert!(text.contains(&want), "{want}");
        let png = read(&format!("textures/block/{}.png", r.texture));
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{}", r.texture);
    }
    assert_eq!(
        text.matches("\"block\":").count(),
        RETEXTURES.len(),
        "no other block changes"
    );
}

/// Whether this copy of the game holds the recorded loops (`pack/sources/`). One without them carries computed
/// sounds in their place (`pack/gramophone`, `computed`), and there is nothing to compare.
fn has_recordings() -> bool {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("pack/sources/backrooms_level0.ogg")
        .exists()
}

/// The three recorded loops are kept as they came: the same length and the same SHA-256. Level 37's
/// running water is in the pack as it is; Level 0's and Level 4's are the source of their beds,
/// outside the pack.
#[test]
fn the_sounds_are_the_originals_byte_for_byte() {
    if !has_recordings() {
        return;
    }
    for (name, length, hash) in [
        (
            "sources/backrooms_level0.ogg",
            103_584,
            "0d83310e3223c5707693b3d5fc72801fdbebd29bfdc969dff68da8247a1913b9",
        ),
        (
            "sounds/backrooms_level37.ogg",
            182_422,
            "1f735add5ec25aa014eae87e1fd726c3caa6ba7e39d7cd5dcded0b5ddc70e477",
        ),
        (
            "sources/backrooms_level4.ogg",
            113_547,
            "0229eb553d72f2af9b51715f7e1c2078441ef620020e1ef8cb8b064d723c3e11",
        ),
    ] {
        let data = read(name);
        assert_eq!(data.len(), length, "{name}");
        assert_eq!(hex(&Sha256::digest(&data)), hash, "{name}");
    }
}

/// Level 188's tune made a sound now and then "like a computer's". The record's pops are
/// gone from the program that computes the tune, no click of the needle is larger than a grain of
/// dust, and the pack's files are what that program writes now (`pack/gramophone`, `make`): the
/// tune and its wind-down are new, the blinds are the file they were. Level 37's still
/// water is that program's too.
#[test]
fn the_record_has_no_pops_and_the_computed_sounds_are_the_programs() {
    let source = String::from_utf8(read("gramophone/src/main.rs")).unwrap();
    let surface = &source[source.find("fn surface(").unwrap()..];
    let surface = &surface[..surface.find("\n}\n").unwrap()];
    assert_eq!(
        surface.matches("click(&mut hiss").count(),
        1,
        "the dust's small clicks, and no pop"
    );
    assert!(surface.contains("let amp = 0.006 + 0.012 * rng.f().powi(3);"));
    for (name, length, hash) in [
        (
            "backrooms_gramophone.ogg",
            285_993,
            "4b44d54037f9dbeb0c3c1190367888ee9ba54b82326ac0b927e1ff682c588afe",
        ),
        (
            "backrooms_gramophone_stop.ogg",
            25_679,
            "b08c7123e9260c2bd5a0b25fe9d484f894ce230fc84b998df2e707487379a435",
        ),
        (
            "backrooms_blinds.ogg",
            17_641,
            "3a235ddc1aeb3ff28425860684d42a692528c5617e63806c9f94309d640c66d0",
        ),
        (
            "backrooms_level37_still.ogg",
            113_629,
            "d8da298fc522147a5e9eec953a0da435a66c4efc7be10a55b46a49d331b58b36",
        ),
    ] {
        let data = read(&format!("sounds/{name}"));
        assert_eq!(data.len(), length, "{name}");
        assert_eq!(hex(&Sha256::digest(&data)), hash, "{name}");
    }
}

/// The pack's files of Level 0's and Level 4's loops are what `pack/gramophone`
/// (`beds`) makes of the recordings in `pack/sources/`: the same sound in two channels, and Level
/// 0's again in one channel for the Manila Room's quiet. Their channels and lengths are checked in
/// `ambience::tests::level_0_and_level_4_are_beds_in_two_channels`.
#[test]
fn the_beds_are_the_programs_from_the_recorded_loops() {
    if !has_recordings() {
        return;
    }
    let source = String::from_utf8(read("gramophone/src/main.rs")).unwrap();
    assert!(source.contains("const BED_QUALITY: f32 = 0.3;"));
    assert!(source.contains("encode_stereo(&beds::bed(&x), BED_QUALITY, BED_SERIAL)"));
    let beds = String::from_utf8(read("gramophone/src/beds.rs")).unwrap();
    assert!(
        beds.contains("[one.clone(), one]"),
        "the same sound in both channels"
    );
    for (name, length, hash) in [
        (
            "backrooms_level0.ogg",
            149_816,
            "b23420f4139f6a8ab81da78f8dc21ff156fb62cf6bc3c5ae8e60e02891b7e3d1",
        ),
        (
            "backrooms_level0_edge.ogg",
            133_904,
            "67258a77eca4008308931f998718f9786eb0d27bea845d245428885f6d5e6413",
        ),
        (
            "backrooms_level4.ogg",
            139_021,
            "4c1d91374b7e5e08995593b085e0271a2290bbfeef49b0e147f99369be333792",
        ),
    ] {
        let data = read(&format!("sounds/{name}"));
        assert_eq!(data.len(), length, "{name}");
        assert_eq!(hex(&Sha256::digest(&data)), hash, "{name}");
    }
}

/// A sound's name is in one place: the plugin plays `ambience`'s names, and the description is
/// checked against them. All loops are streamed, and on Bedrock heard the same everywhere.
#[test]
fn the_loops_are_described_and_streamed() {
    let text = description();
    let (namespace, loops) = (
        "backrooms_demo:",
        [ambience::LEVEL0, ambience::LEVEL37, ambience::LEVEL4],
    );
    for l in loops {
        let event = l.name.strip_prefix(namespace).unwrap();
        let want = format!(
            "\"name\": \"{event}\", \"file\": \"sounds/backrooms_{event}.ogg\", \"stream\": true, \
             \"category\": \"ambient\", \"positional\": false"
        );
        assert!(text.contains(&want), "{want}");
    }
    // Level 37's running water is the level's old loop at a place of the world: one
    // channel on Java, and on Bedrock positional with the reach the plugin plays it at.
    let current = ambience::LEVEL37_CURRENT;
    let event = current.name.strip_prefix(namespace).unwrap();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let reach = ambience::reach(current) as u32;
    let want = format!(
        "\"name\": \"{event}\", \"file\": \"sounds/backrooms_{event}.ogg\", \"stream\": true, \
         \"category\": \"ambient\", \"positional\": true, \"max_distance\": {reach}"
    );
    assert!(text.contains(&want), "{want}");
    // Level 0's hum at the Manila Room's quiet is a place of the world too: one channel
    // on Java, positional on Bedrock with its reach.
    let edge = ambience::LEVEL0_EDGE;
    let event = edge.name.strip_prefix(namespace).unwrap();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let reach = ambience::reach(edge) as u32;
    assert_eq!(reach, 16);
    let want = format!(
        "\"name\": \"{event}\", \"file\": \"sounds/backrooms_{event}.ogg\", \"stream\": true, \
         \"category\": \"ambient\", \"positional\": true, \"max_distance\": {reach}"
    );
    assert!(text.contains(&want), "{want}");
    // The level loops, the running water, Level 0's edge and Level 188's gramophone tune
    // are streamed; nothing else.
    assert_eq!(text.matches("\"stream\": true").count(), loops.len() + 3);
}

/// Every line the plugin names is in the description, in all four languages, and so is a subtitle
/// per sound.
#[test]
fn every_line_has_all_four_languages() {
    let text = description();
    for key in [decor::BLOOD_KEY] {
        let at = text
            .find(&format!("\"key\": \"{key}\""))
            .unwrap_or_else(|| panic!("{key}"));
        let line = text[at..].lines().next().unwrap();
        for lang in ["en", "fr", "es", "tr"] {
            assert!(line.contains(&format!("\"{lang}\": \"")), "{lang} {key}");
        }
    }
    // One subtitle per sound: the eight of `"sounds"`.
    assert_eq!(text.matches("\"subtitle\":").count(), 8);
}

/// Each texture and sound of the record has its twin in the other edition's zip, with the same bytes.
#[test]
fn every_java_file_has_its_bedrock_twin_with_the_same_bytes() {
    let record = String::from_utf8(read("backrooms-demo-record.json")).unwrap();
    let hash_of = |path: &str| hash_in(&record, path);
    for r in &RETEXTURES {
        assert_eq!(
            hash_of(&format!(
                "java/assets/backrooms_demo/textures/block/{}.png",
                r.texture
            )),
            hash_of(&format!(
                "bedrock/textures/backrooms_demo/{}.png",
                r.texture
            )),
            "{}",
            r.texture
        );
    }
    for name in ["level0", "level37", "level37_still", "level4"] {
        assert_eq!(
            hash_of(&format!("java/assets/backrooms_demo/sounds/{name}.ogg")),
            hash_of(&format!("bedrock/sounds/backrooms_demo/{name}.ogg")),
            "{name}"
        );
    }
    for model in looks::MODELS {
        let name = model.strip_prefix("backrooms_demo:").unwrap();
        assert_eq!(
            hash_of(&format!(
                "java/assets/backrooms_demo/textures/item/{name}.png"
            )),
            hash_of(&format!("bedrock/textures/backrooms_demo/items/{name}.png")),
            "{name}"
        );
    }
}

/// The SHA-256 a record holds for the file `path` of a build (`<edition>/<path in the zip>`).
fn hash_in(record: &str, path: &str) -> String {
    let at = record
        .find(&format!("\"{path}\": \""))
        .unwrap_or_else(|| panic!("{path} is not in the record"));
    let rest = &record[at + path.len() + 5..];
    rest[..rest.find('"').unwrap()].to_owned()
}

/// The juice's picture: the original 32 x 32 file, copied byte for byte.
const JUICE_PNG: (usize, &str) = (
    1_075,
    "c395d2675e50debed4b43f6ba3538512cbf71c2eb896fa3ab829fe4468203c30",
);

/// A line of the plugin's language files without its `&` colour codes.
fn plain(lang: Lang, key: &str) -> String {
    let mut out = String::new();
    let mut chars = raw(lang, key).chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// The juice is a flat item of the pack: the original picture byte for byte, the name the plugin
/// gives it in each of the four languages, its base item (the honey bottle, which it is on the
/// server: it drinks as one on both editions) and the honey bottle's stack size (vanilla stacks it
/// to 16), so a Bedrock client that learns the item from the pack stacks it as the server does.
#[test]
fn the_juice_is_a_flat_item_with_trs_picture() {
    let png = read("textures/item/juice.png");
    assert_eq!(png.len(), JUICE_PNG.0);
    assert_eq!(hex(&Sha256::digest(&png)), JUICE_PNG.1);
    let names = [Lang::En, Lang::Fr, Lang::Es, Lang::Tr].map(|l| plain(l, "backrooms.item.juice"));
    let want = format!(
        "{{\"name\": \"juice\", \"base\": \"minecraft:honey_bottle\", \"stack\": 16, \"file\": \"textures/item/juice.png\", \
         \"names\": {{\"en\": \"{}\", \"fr\": \"{}\", \"es\": \"{}\", \"tr\": \"{}\"}}}}",
        names[0], names[1], names[2], names[3]
    );
    assert!(description().contains(&want), "{want}");
    assert_eq!(crate::survival::JUICE_ITEM, "minecraft:honey_bottle");
}

/// The looks the plugin names are the pack's items, one for one: a look without its item would be
/// the missing model, an item without its look a file no stack uses.
#[test]
fn the_plugins_looks_are_the_packs_items() {
    let text = description();
    assert!(text.contains("\"namespace\": \"backrooms_demo\""));
    for model in looks::MODELS {
        let name = model
            .strip_prefix("backrooms_demo:")
            .expect("the pack's namespace");
        assert!(
            text.contains(&format!("{{\"name\": \"{name}\", ")),
            "{model}"
        );
    }
    assert_eq!(text.matches("\"stack\":").count(), looks::MODELS.len());
    assert!(
        !text.contains("certificate"),
        "no certificate: finishing is an achievement"
    );
}

/// The records come from a build that holds the juice: its Java item definition and model, its
/// picture in both editions with the original's bytes, its entry for the server, and the
/// generation after the one before it. The lobby's half holds no juice; for the halves' balance of
/// bytes it holds the gramophone's tune and Level 188's twelve things, while Level
/// 0's ambience went to the game's half, so its generation moved too.
#[test]
fn the_records_hold_the_juice() {
    for (record, generation) in [
        ("backrooms-demo-record.json", 34),
        ("backrooms-demo-game-record.json", 32),
    ] {
        let text = String::from_utf8(read(record)).unwrap();
        for path in [
            "java/assets/backrooms_demo/items/juice.json",
            "java/assets/backrooms_demo/models/item/juice.json",
            "bedrock/textures/item_texture.json",
        ] {
            hash_in(&text, path);
        }
        for path in [
            "java/assets/backrooms_demo/textures/item/juice.png",
            "bedrock/textures/backrooms_demo/items/juice.png",
        ] {
            assert_eq!(hash_in(&text, path), JUICE_PNG.1, "{record} {path}");
        }
        assert!(
            text.contains("\"identifier\": \"backrooms_demo:juice\""),
            "{record}"
        );
        assert!(text.contains("\"max_stack\": 16"), "{record}");
        assert!(
            text.contains("\"base\": \"minecraft:honey_bottle\""),
            "{record}"
        );
        assert!(
            text.contains(&format!("\"generation\": {generation},")),
            "{record}"
        );
    }
    let lobby = String::from_utf8(read("backrooms-demo-lobby-record.json")).unwrap();
    assert!(!lobby.contains("juice"));
    // A newer pack tool writes other Bedrock bytes for the same blocks (its double
    // slabs), so the lobby's half moved to its next generation too. Level 37's
    // still water and the gramophone's tune without its pops are new content of the lobby's half,
    // the record's wind-down of the game's. The published pack tool gives the 3D items a
    // Bedrock display animation; then the computed hazmat suit is new content of the game's half.
    assert!(lobby.contains("\"generation\": 8,"));
}

/// The watcher's own dark figure: a 64 x 64 player skin of the pack (drawn by
/// `pack/watcher-texture.cjs`, nothing copied), in the whole pack and the lobby's half, for Java only
/// (Bedrock draws no pack skin on a figure, so its half stays as it was). The lobby's watcher wears
/// it.
#[test]
fn the_watcher_is_our_own_skin_in_the_pack() {
    let png = read("textures/entity/watcher.png");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && &png[12..16] == b"IHDR");
    let side = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
    assert_eq!(
        (side(16), side(20), png[24], png[25]),
        (64, 64, 8, 6),
        "64 x 64 RGBA"
    );
    let text = description();
    assert!(
        text.contains(r#"{"name": "entity/watcher", "file": "textures/entity/watcher.png"}"#),
        "the description names the skin"
    );
    let want = hex(&Sha256::digest(&png));
    let path = "java/assets/backrooms_demo/textures/entity/watcher.png";
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-lobby-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        assert_eq!(hash_in(&r, path), want, "{record}");
        assert!(
            !r.contains("bedrock/textures/backrooms_demo/entity"),
            "{record}"
        );
    }
    let game = String::from_utf8(read("backrooms-demo-game-record.json")).unwrap();
    assert!(!game.contains("entity/watcher"));
}

fn bytes_in(record: &str, edition: &str) -> u64 {
    let text = String::from_utf8(read(record)).unwrap();
    let at = text
        .find(&format!("\"{edition}\": {{"))
        .unwrap_or_else(|| panic!("{record}: {edition}"));
    let rest = &text[at..];
    let from = rest.find("\"bytes\": ").unwrap() + 9;
    let digits: String = rest[from..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap()
}

/// The pack in two halves, the lobby's and the game's: each thing of the source is in exactly one.
#[test]
fn each_thing_is_in_one_half() {
    let split = String::from_utf8(read("backrooms-demo-split.json")).unwrap();
    let once = |name: &str| {
        assert_eq!(split.matches(&format!("\"{name}\"")).count(), 1, "{name}");
    };
    for r in &RETEXTURES {
        let (name, _) = describe(r.block).expect("a palette block");
        once(name.strip_prefix("minecraft:").expect("a vanilla block"));
    }
    for l in [
        ambience::LEVEL0,
        ambience::LEVEL0_EDGE,
        ambience::LEVEL37,
        ambience::LEVEL37_CURRENT,
        ambience::LEVEL4,
    ] {
        once(l.name.strip_prefix("backrooms_demo:").unwrap());
    }
    for key in [decor::BLOOD_KEY] {
        once(key);
    }
    for model in looks::MODELS {
        once(model.strip_prefix("backrooms_demo:").unwrap());
    }
    assert!(
        split.contains("\"retextures\": [],"),
        "the lobby's half changes no block"
    );
    let game = &split[split.find("\"game\"").unwrap()..];
    // The creature's pieces are the game's too.
    assert!(
        game.contains("\"items\": [\"juice\", \"hazmat_jacket\", \"hazmat_trousers\", \"hazmat_boots\", ")
            && crate::creature::PIECES.iter().all(|piece| {
                game.contains(&format!("\"{}\"", piece.model.trim_start_matches("backrooms_demo:")))
            }),
        "the juice, the suit and the creature are the game's"
    );
    assert!(
        game.contains("\"equipment\": [\"hazmat\"]"),
        "the suit's look is the game's"
    );
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n") && &png[12..16] == b"IHDR");
    let side = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
    (side(16), side(20))
}

/// The suit's six pictures are at their sizes, written by a script that reads no file
/// (`pack/suit-textures.cjs`; `pack/suit.test.cjs` runs it with every read refused).
#[test]
fn the_suit_is_computed_and_the_right_size() {
    for (name, size) in [
        ("entity/hazmat.png", (64, 64)),
        ("entity/equipment/humanoid/hazmat.png", (64, 32)),
        ("entity/equipment/humanoid_leggings/hazmat.png", (64, 32)),
        ("item/hazmat_jacket.png", (16, 16)),
        ("item/hazmat_trousers.png", (16, 16)),
        ("item/hazmat_boots.png", (16, 16)),
    ] {
        let png = read(&format!("textures/{name}"));
        assert_eq!(png_size(&png), size, "{name}");
    }
    let script = String::from_utf8(read("suit-textures.cjs")).unwrap();
    for call in ["readFile", "openSync", "createReadStream", "require('./"] {
        assert!(
            !script.contains(call),
            "{call}: the generator reads no file"
        );
    }
}

/// The hazmat suit's own look is in the pack. One equipment asset (`backrooms_demo:hazmat`,
/// the body layer and the leggings layer), and one `wear` item per piece of `crate::suit::PIECES`
/// with the piece's vanilla base item, its slot, its icon and its name in all four languages. The
/// game's half holds them in both editions (the Java equipment asset, the Bedrock attachables); the
/// lobby's half, where no suit is worn, holds none.
#[test]
fn the_suit_has_its_own_look_in_the_pack() {
    use crate::suit::{PIECES, Slot};
    let text = description();
    assert!(text.contains(
        "{\"name\": \"hazmat\", \"humanoid\": \"textures/entity/equipment/humanoid/hazmat.png\", \
         \"humanoid_leggings\": \"textures/entity/equipment/humanoid_leggings/hazmat.png\"}"
    ));
    // The records hold the computed pictures, in both editions, and no other picture of a suit.
    let mut pictures = Vec::new();
    for (layer, bedrock) in [("humanoid", "1"), ("humanoid_leggings", "2")] {
        let name = format!("entity/equipment/{layer}/hazmat.png");
        let png = read(&format!("textures/{name}"));
        assert_eq!(png_size(&png), (64, 32), "{layer}");
        let java = format!("java/assets/backrooms_demo/textures/{name}");
        let armor = format!("bedrock/textures/backrooms_demo/models/armor/hazmat_{bedrock}.png");
        pictures.push((java, armor, hex(&Sha256::digest(&png))));
    }
    for (piece, wear) in PIECES.iter().zip(["jacket", "trousers", "boots"]) {
        let slot = match piece.slot {
            Slot::Chest => "chest",
            Slot::Legs => "legs",
            Slot::Feet => "feet",
        };
        let names = [Lang::En, Lang::Fr, Lang::Es, Lang::Tr].map(|l| plain(l, piece.name));
        let want = format!(
            "{{\"name\": \"hazmat_{wear}\", \"base\": \"{}\", \"file\": \"textures/item/hazmat_{wear}.png\", \
             \"names\": {{\"en\": \"{}\", \"fr\": \"{}\", \"es\": \"{}\", \"tr\": \"{}\"}}, \
             \"wear\": {{\"slot\": \"{slot}\", \"equipment\": \"hazmat\"}}}}",
            piece.item, names[0], names[1], names[2], names[3]
        );
        assert!(text.contains(&want), "{want}");
        let icon = read(&format!("textures/item/hazmat_{wear}.png"));
        assert_eq!(png_size(&icon), (16, 16), "{wear}");
        pictures.push((
            format!("java/assets/backrooms_demo/textures/item/hazmat_{wear}.png"),
            format!("bedrock/textures/backrooms_demo/items/hazmat_{wear}.png"),
            hex(&Sha256::digest(&icon)),
        ));
    }
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        for path in [
            "java/assets/backrooms_demo/equipment/hazmat.json",
            "java/assets/backrooms_demo/items/hazmat_jacket.json",
            "bedrock/attachables/backrooms_demo/hazmat_jacket.json",
            "bedrock/attachables/backrooms_demo/hazmat_trousers.json",
            "bedrock/attachables/backrooms_demo/hazmat_boots.json",
        ] {
            assert!(r.contains(path), "{record}: {path}");
        }
        for (java, bedrock, hash) in &pictures {
            assert_eq!(&hash_in(&r, java), hash, "{record}: {java}");
            assert_eq!(&hash_in(&r, bedrock), hash, "{record}: {bedrock}");
        }
        // The five pictures above in each edition and Java's skin for the dead man: no further one.
        let suit = r
            .lines()
            .filter_map(|line| line.trim().strip_prefix('"')?.split('"').next())
            .filter(|path| path.contains("hazmat") && path.ends_with(".png"))
            .count();
        assert_eq!(suit, 2 * pictures.len() + 1, "{record}");
    }
    let lobby = String::from_utf8(read("backrooms-demo-lobby-record.json")).unwrap();
    assert!(!lobby.contains("hazmat_"), "the lobby holds no suit");
}

/// Each half is about half the bytes in each edition. Together they cost at most what two more
/// small files cost over the one pack: a second manifest, its sound table and language lines.
#[test]
fn each_half_is_about_half_the_bytes() {
    // Bedrock 1_800, from 1_600: the newer pack tool gives each half a little more of its
    // own. Bedrock 1_900, from 1_800: the game's half holds the suit's three attachables
    // and its own manifest.
    for (edition, over) in [("java", 1_400), ("bedrock", 1_900)] {
        let lobby = bytes_in("backrooms-demo-lobby-record.json", edition);
        let game = bytes_in("backrooms-demo-game-record.json", edition);
        let one = bytes_in("backrooms-demo-record.json", edition);
        let share = lobby * 100 / (lobby + game);
        assert!((40..=60).contains(&share), "{edition}: {share} %");
        assert!(lobby + game <= one + over, "{edition}: {lobby} + {game}");
    }
}

/// Reality's three textures are in the pack, each on its own block, made from Level 0's own by
/// `office-textures.cjs` (the same pixels, an office's colours): the files are what the script makes.
#[test]
fn the_pack_retextures_reality() {
    let text = description();
    for (block, texture) in [
        ("white_terracotta", "office_wall"),
        ("gray_wool", "office_floor"),
        ("white_wool", "office_ceiling"),
    ] {
        let want = format!(
            "{{\"block\": \"{block}\", \"texture\": \"{texture}\", \"file\": \"textures/block/{texture}.png\"}}"
        );
        assert!(text.contains(&want), "{want}");
        let made = read(&format!("textures/block/{texture}.png"));
        let source = read(&format!(
            "textures/block/broomsl0_{}.png",
            texture.trim_start_matches("office_")
        ));
        assert_eq!(
            made.len(),
            source.len(),
            "{texture}: only the palette differs"
        );
        assert_ne!(made, source, "{texture}");
    }
    assert!(
        text.contains("\"generation\": 34,"),
        "new content, the next generation (the half sanity icon's other side; Level 37's still water, \
         the tune without pops; the Java light map's red block light; \
         the biomes' colours; the published pack tool's Bedrock display animations, then the computed \
         hazmat suit). \
         The light map is Java's alone, so \
         the generation counts Bedrock's content and stays"
    );
}

/// The dead man's skin is the suit with its hood (`pack/suit-textures.cjs`), in the whole pack and the game's half,
/// for Java only (Bedrock has no pack skin on a figure); the lobby's half has none. The red zones need nothing of the
/// pack: their red is the platform's screen tint, so no half holds a shader.
#[test]
fn the_dead_mans_skin_is_in_the_pack_and_no_shader_is() {
    let png = read("textures/entity/hazmat.png");
    assert_eq!(png_size(&png), (64, 64), "a 64 x 64 skin");
    let text = description();
    assert!(text.contains(r#"{"name": "entity/hazmat", "file": "textures/entity/hazmat.png"}"#));
    assert!(!text.contains("shaders"));
    let skin = "java/assets/backrooms_demo/textures/entity/hazmat.png";
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
        "backrooms-demo-lobby-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        assert!(!r.contains("shaders") && !r.contains("lightmap"), "{record}");
        if record == "backrooms-demo-lobby-record.json" {
            assert!(!r.contains("hazmat"));
        } else {
            assert_eq!(hash_in(&r, skin), hex(&Sha256::digest(&png)), "{record}");
        }
    }
    let line = r#""key": "backrooms_demo.l0.blood", "en": "I need to find a way to jump up here""#;
    assert!(text.contains(line), "the line, word for word");
}

/// Each retextured block's Java model is in the build, so the client draws that block with the
/// pack's texture (a plain full cube has one model, named after the block).
#[test]
fn every_retextured_block_has_its_model_in_the_record() {
    let record = String::from_utf8(read("backrooms-demo-record.json")).unwrap();
    for r in &RETEXTURES {
        let (name, _) = describe(r.block).expect("a palette block");
        let block = name.strip_prefix("minecraft:").unwrap();
        hash_in(
            &record,
            &format!("java/assets/minecraft/models/block/{block}.json"),
        );
        hash_in(
            &record,
            &format!(
                "java/assets/backrooms_demo/textures/block/{}.png",
                r.texture
            ),
        );
    }
}

/// Level 4's sanity look. The pack replaces only the Hunger effect's three food sprites with the
/// sanity icons (9 x 9), for Java only and in the game's half; the normal food sprites are
/// untouched and the lobby's half has none. The client draws them only while the Hunger effect is
/// on (`game::survival`).
#[test]
fn the_sanity_icons_replace_only_the_hunger_food_sprites() {
    let icons = [
        (
            "food_full_hunger",
            "94e517e08931f569e1581b02f11be3075d19d0482a338005ddb389fab113a881",
        ),
        (
            "food_half_hunger",
            "73edc83bbaeb9b13c04236afd27ad2a8f13729ee2c2a509c08f3b6b8de49ccce",
        ),
        (
            "food_empty_hunger",
            "d6e18c6e22ed3df76f7470b8bdb14ad223a97a04e91e79e07983a42de26321d5",
        ),
    ];
    let text = description();
    let split = String::from_utf8(read("backrooms-demo-split.json")).unwrap();
    let game = &split[split.find("\"game\"").unwrap()..];
    let lobby_half = &split[..split.find("\"game\"").unwrap()];
    for (name, sha) in icons {
        let png = read(&format!("textures/gui/sprites/hud/{name}.png"));
        let side = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        assert_eq!((side(16), side(20)), (9, 9), "{name}: 9 x 9");
        assert_eq!(hex(&Sha256::digest(&png)), sha, "{name}");
        assert!(text.contains(&format!(
            r#"{{"path": "hud/{name}", "file": "textures/gui/sprites/hud/{name}.png"}}"#
        )));
        assert!(
            game.contains(&format!("\"hud/{name}\"")),
            "{name} in the game's half"
        );
        assert!(!lobby_half.contains(name), "{name} not in the lobby's half");
        let path = format!("java/assets/minecraft/textures/gui/sprites/hud/{name}.png");
        for record in [
            "backrooms-demo-record.json",
            "backrooms-demo-game-record.json",
        ] {
            let r = String::from_utf8(read(record)).unwrap();
            assert_eq!(hash_in(&r, &path), sha, "{record}");
        }
    }
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
        "backrooms-demo-lobby-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        for plain in [
            "hud/food_full.png",
            "hud/food_half.png",
            "hud/food_empty.png",
        ] {
            assert!(
                !r.contains(plain),
                "{record}: the normal food sprite stays the game's own"
            );
        }
        assert!(!r.contains("bedrock/textures/gui"), "{record}: Java only");
    }
    let lobby = String::from_utf8(read("backrooms-demo-lobby-record.json")).unwrap();
    assert!(!lobby.contains("hunger"));
}

/// The Java food bar fills from the right (slot 0 is the rightmost) and draws the empty sprite
/// under every slot, then the full or the half sprite over it. So the half sprite holds only the
/// right part of the full one and its left part is clear, where the empty look shows. It had the
/// left part, so the sanity bar at half read the wrong way round. Column 4 is the middle one of the
/// nine and the icon's seam; it goes with the right part because vanilla's own `food_half` does:
/// it holds every pixel of `food_full` from column 4 on, and on the left only a slanted rim (none
/// in column 1, one in column 2, four of five in column 3). Ours is symmetric, so the cut is straight.
#[test]
fn the_half_sanity_icon_is_the_right_part_of_the_full_one() {
    let sprite = |name: &str| {
        let png = read(&format!("textures/gui/sprites/hud/{name}.png"));
        assert_eq!(
            (png[24], png[25]),
            (8, 6),
            "{name}: RGBA, eight bits a channel"
        );
        decode_png(&png).unwrap_or_else(|| panic!("{name} is not read"))
    };
    let (full, half) = (sprite("food_full_hunger"), sprite("food_half_hunger"));
    for (name, icon) in [("full", &full), ("half", &half)] {
        assert_eq!((icon.w, icon.h), (9, 9), "{name}: 9 x 9");
    }
    let mut kept = 0;
    for y in 0..9 {
        for x in 0..9 {
            let at = y * 9 + x;
            if x < 4 {
                assert_eq!(half.rgba[at][3], 0, "half ({x}, {y}): clear on the left");
            } else {
                assert_eq!(
                    half.rgba[at], full.rgba[at],
                    "half ({x}, {y}): the full one's"
                );
                kept += usize::from(full.rgba[at][3] > 0);
            }
        }
    }
    assert!(kept > 0, "the right part is drawn, not empty");
}

/// The Manila Room's wallpaper. Made like Level 0's yellow one (`office-textures.cjs`, a pale
/// brown-beige recolour of `broomsl0_wall`), it replaces birch planks' texture in the game's half.
/// Bedrock gets it too, as its twin `planks_birch` with the same bytes (the same room for every
/// player). Birch planks are the Manila Room's wall and used nowhere else in the game.
#[test]
fn the_manila_wallpaper_is_the_birch_planks_texture_of_both_editions_in_the_game_half() {
    const MANILA_PNG: &str = "40acbc25e303dac3ab588254eec17f696a4981b45283876cee87f6d83455355f";
    let png = read("textures/block/broomsl0_manila.png");
    assert_eq!(hex(&Sha256::digest(&png)), MANILA_PNG);
    let wall = read("textures/block/broomsl0_wall.png");
    assert_eq!(png.len(), wall.len(), "the same pixels, another palette");
    let cjs = String::from_utf8(read("office-textures.cjs")).unwrap();
    assert!(cjs.contains("['broomsl0_wall', 'broomsl0_manila', [222, 200, 156]]"));
    assert_eq!(
        describe(crate::palette::MANILA_WALL).map(|d| d.0),
        Some("minecraft:birch_planks")
    );
    assert!(description().contains(
        r#"{"path": "block/birch_planks", "file": "textures/block/broomsl0_manila.png"}"#
    ));
    let split = String::from_utf8(read("backrooms-demo-split.json")).unwrap();
    let (lobby, game) = split.split_at(split.find("\"game\"").unwrap());
    assert!(game.contains("\"textures\": [\"block/birch_planks\""));
    assert!(lobby.contains("\"textures\": []"));
    let path = "java/assets/minecraft/textures/block/birch_planks.png";
    let twin = "bedrock/textures/blocks/planks_birch.png";
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        assert_eq!(hash_in(&r, path), MANILA_PNG, "{record}");
        assert_eq!(hash_in(&r, twin), MANILA_PNG, "{record}: Bedrock's twin");
    }
    let lobby = String::from_utf8(read("backrooms-demo-lobby-record.json")).unwrap();
    assert!(!lobby.contains("birch_planks"));
    // Used only by the Manila Room: no grid (the levels' cores, the office, the sections) builds
    // birch planks; the outskirts only in the Manila Room's gradient.
    let t = crate::build::Template::build();
    for g in t.grids() {
        for x in 0..g.width {
            for z in 0..g.length {
                for y in g.min_y..g.min_y + g.height {
                    assert_ne!(g.get(x, y, z), crate::palette::MANILA_WALL);
                }
            }
        }
    }
}

/// The locked door's texture is the iron door's, Java only, in the game's half only: exactly the
/// two vanilla iron door block files are added (no item texture: nobody holds an iron door in the
/// Backrooms, and another script's iron door menu icon stays vanilla), with fixed bytes (their
/// sha256), the vanilla model untouched; the lobby's half has none; no other script's pack touches
/// the iron door.
#[test]
fn the_iron_door_texture_is_in_the_game_half_only() {
    let files = [
        (
            "block/iron_door_top",
            "374f4091c48b32f73a100da05d5acc8a214e410bdae1f9f07147a98a76051f32",
        ),
        (
            "block/iron_door_bottom",
            "244b013a0b311d37a48c49783a2910d7069e2320effe44799bb566ad75e3e827",
        ),
    ];
    let text = description();
    let split = String::from_utf8(read("backrooms-demo-split.json")).unwrap();
    let at = split.find("\"game\"").unwrap();
    let (lobby_half, game_half) = (&split[..at], &split[at..]);
    for (path, sha) in files {
        let png = read(&format!("textures/{path}.png"));
        assert_eq!(hex(&Sha256::digest(&png)), sha, "{path}");
        assert!(text.contains(&format!(
            r#"{{"path": "{path}", "file": "textures/{path}.png"}}"#
        )));
        assert!(game_half.contains(&format!("\"{path}\"")), "{path}");
        assert!(!lobby_half.contains(path), "{path}");
        let built = format!("java/assets/minecraft/textures/{path}.png");
        for record in [
            "backrooms-demo-record.json",
            "backrooms-demo-game-record.json",
        ] {
            let r = String::from_utf8(read(record)).unwrap();
            assert_eq!(hash_in(&r, &built), sha, "{record}: {path}");
        }
    }
    for record in [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
        "backrooms-demo-lobby-record.json",
    ] {
        let r = String::from_utf8(read(record)).unwrap();
        let doors = r.matches("iron_door").count();
        let want = if record.contains("lobby") { 0 } else { 2 };
        assert_eq!(
            doors, want,
            "{record}: only the two block files, no model or blockstate"
        );
        assert!(
            !r.contains("bedrock/textures/blocks/iron_door"),
            "{record}: Java only"
        );
        assert!(
            !r.contains("textures/item/iron_door"),
            "{record}: no item texture"
        );
    }
    // No other script's pack retextures the iron door.
    let workspace = pack("").join("../..");
    for entry in std::fs::read_dir(&workspace).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "backrooms-demo" {
            continue;
        }
        let Ok(packs) = std::fs::read_dir(entry.path().join("pack")) else {
            continue;
        };
        for file in packs.flatten() {
            if file.path().extension().is_some_and(|e| e == "json") {
                let body = std::fs::read_to_string(file.path()).unwrap_or_default();
                assert!(!body.contains("iron_door"), "{name}: {:?}", file.path());
            }
        }
    }
}

/// A Bedrock player sees a data pack biome's colours only from the Bedrock pack. Every
/// biome the game's data pack ships is named in the description with the file the script registers,
/// in the game's half; the pack tool writes each of its colours for Bedrock; and both records hold
/// what it wrote. A colour with no check here fails, so none is lost unseen.
#[test]
fn every_biome_of_the_data_pack_is_in_the_bedrock_pack_with_its_colours() {
    use serde_json::Value;
    use std::collections::{BTreeMap, BTreeSet};
    // The sky light's colour has no Bedrock form; the water fog's end distance is no colour.
    const NOT_ON_BEDROCK: [&str; 2] = [
        "minecraft:visual/sky_light_color",
        "minecraft:visual/water_fog_end_distance",
    ];
    let json = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).unwrap();
    let shipped: Vec<(String, String, Vec<u8>)> = crate::chunkgen::datapack()
        .into_iter()
        .filter_map(|(path, bytes)| {
            let (namespace, file) = path.strip_prefix("data/")?.split_once("/worldgen/biome/")?;
            let id = format!("{namespace}:{}", file.strip_suffix(".json")?);
            Some((id, path, bytes))
        })
        .collect();
    assert_eq!(shipped.len(), 1 + crate::chunkgen::BIOMES.len());

    let source = json(&read("backrooms-demo-pack.json"));
    let entries = source["biomes"]
        .as_array()
        .expect("the description names the biomes");
    let named: BTreeMap<&str, &str> = entries
        .iter()
        .map(|b| (b["id"].as_str().unwrap(), b["file"].as_str().unwrap()))
        .collect();
    assert_eq!(entries.len(), shipped.len());
    for (id, path, bytes) in &shipped {
        assert_eq!(named.get(id.as_str()), Some(&path.as_str()), "{id}");
        assert!(
            read(path) == *bytes,
            "{path} is not what the script registers"
        );
    }
    let split = json(&read("backrooms-demo-split.json"));
    let half = |name: &str| -> BTreeSet<&str> {
        let list = split[name]["biomes"].as_array().expect("a half's biomes");
        list.iter().map(|v| v.as_str().unwrap()).collect()
    };
    let ids: BTreeSet<&str> = shipped.iter().map(|(id, ..)| id.as_str()).collect();
    assert_eq!(half("game"), ids, "the game's half");
    assert!(
        half("lobby").is_empty(),
        "the lobby has none of these biomes"
    );

    let converted = pack_convert::convert(&pack_convert::Pack {
        name: "biomes",
        namespace: "backrooms_demo",
        description: "The biomes alone",
        generation: 1,
        biomes: shipped
            .iter()
            .map(|(id, _, json)| pack_convert::Biome { id, json })
            .collect(),
        retextures: Vec::new(),
        sounds: Vec::new(),
        lines: Vec::new(),
        items: Vec::new(),
        skins: Vec::new(),
        shaders: Vec::new(),
        sprites: Vec::new(),
        textures: Vec::new(),
        equipment: Vec::new(),
        fonts: Default::default(),
        extra_assets: Vec::new(),
    })
    .unwrap_or_else(|refused| panic!("{refused:?}"));
    let records = [
        "backrooms-demo-record.json",
        "backrooms-demo-game-record.json",
    ]
    .map(|r| String::from_utf8(read(r)).unwrap());
    let written = |path: &str| -> Value {
        let file = converted.bedrock.iter().find(|f| f.path == path);
        let file = file.unwrap_or_else(|| panic!("Bedrock gets no {path}"));
        for record in &records {
            assert_eq!(
                hash_in(record, &format!("bedrock/{path}")),
                hex(&Sha256::digest(&file.bytes)),
                "{path}: build the pack"
            );
        }
        json(&file.bytes)
    };

    // The same colour, however each side writes its letters.
    let same = |bedrock: &Value, java: &Value, what: String| {
        let java = java.as_str().expect(&what).to_ascii_lowercase();
        let bedrock = bedrock.as_str().map(str::to_ascii_lowercase);
        assert_eq!(bedrock, Some(java), "{what}");
    };
    for (id, _, bytes) in &shipped {
        let java = json(bytes);
        let (namespace, name) = id.split_once(':').unwrap();
        let client = written(&format!("biomes/{namespace}-{name}.client_biome.json"));
        let client = &client["minecraft:client_biome"];
        assert_eq!(client["description"]["identifier"], id.as_str());
        let given = &client["components"];
        let fog = given.get("minecraft:fog_appearance").map(|named| {
            assert_eq!(named["fog_identifier"], format!("{namespace}:biome_{name}"));
            let file = written(&format!("fogs/{namespace}/biome_{name}.json"));
            file["minecraft:fog_settings"]["distance"].clone()
        });
        let fog = fog.unwrap_or(Value::Null);
        for (key, value) in java["attributes"].as_object().unwrap() {
            if !key.starts_with("minecraft:visual/") || NOT_ON_BEDROCK.contains(&key.as_str()) {
                continue;
            }
            let bedrock = match key.as_str() {
                "minecraft:visual/sky_color" => &given["minecraft:sky_color"]["sky_color"],
                "minecraft:visual/fog_color" => &fog["air"]["fog_color"],
                "minecraft:visual/water_fog_color" => &fog["water"]["fog_color"],
                other => panic!("{id}: {other} has no Bedrock check"),
            };
            same(bedrock, value, format!("{id} {key}"));
        }
        for (key, value) in java["effects"].as_object().unwrap() {
            let bedrock = match key.as_str() {
                "water_color" => &given["minecraft:water_appearance"]["surface_color"],
                "foliage_color" => &given["minecraft:foliage_appearance"]["color"],
                "dry_foliage_color" => &given["minecraft:dry_foliage_color"]["color"],
                "grass_color_modifier" => {
                    assert_eq!(value, "swamp", "{id}");
                    let grass = &given["minecraft:grass_appearance"]["color"];
                    assert_eq!(grass["color_map"], "swamp_grass", "{id}");
                    continue;
                }
                other => panic!("{id}: effects.{other} has no Bedrock check"),
            };
            same(bedrock, value, format!("{id} effects.{key}"));
        }
    }
}

//! The texts in English, French, Spanish and Turkish (`lang/<code>.lang`, `key=text` lines,
//! `#` comments, `\n` for a line break, `%name%` placeholders, `&` colour codes). English is the
//! source and the fallback; a key English lacks shows as the key.

use std::collections::HashMap;
use std::sync::OnceLock;

const FILES: [(&str, &str); 4] = [
    ("en", include_str!("../lang/en.lang")),
    ("fr", include_str!("../lang/fr.lang")),
    ("es", include_str!("../lang/es.lang")),
    ("tr", include_str!("../lang/tr.lang")),
];

/// A supported language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Fr,
    Es,
    Tr,
}

impl Lang {
    /// The language of a locale as Minecraft writes it (`fr_fr`, `es_mx`, `esan`, `tr_tr`): the
    /// part before `_` names the language (`fra_de` is East Franconian, a German dialect). Others
    /// read English.
    #[must_use]
    pub fn of_locale(locale: &str) -> Self {
        let language = locale.split(['_', '-']).next().unwrap_or("");
        match language.to_ascii_lowercase().as_str() {
            "fr" => Self::Fr,
            "es" | "esan" => Self::Es,
            "tr" => Self::Tr,
            _ => Self::En,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::En => 0,
            Self::Fr => 1,
            Self::Es => 2,
            Self::Tr => 3,
        }
    }
}

fn parse(file: &'static str) -> HashMap<&'static str, String> {
    file.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim().replace("\\n", "\n")))
        .collect()
}

fn tables() -> &'static [HashMap<&'static str, String>; 4] {
    static TABLES: OnceLock<[HashMap<&'static str, String>; 4]> = OnceLock::new();
    TABLES.get_or_init(|| FILES.map(|(_, file)| parse(file)))
}

/// The raw text of `key` (colour codes still as `&`).
#[must_use]
pub fn raw(lang: Lang, key: &str) -> &str {
    let t = tables();
    t[lang.index()]
        .get(key)
        .or_else(|| t[0].get(key))
        .map_or(key, String::as_str)
}

/// The text of `key` with every `%name%` replaced by its value.
#[must_use]
pub fn text(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = raw(lang, key).to_owned();
    for (name, value) in args {
        out = out.replace(&format!("%{name}%"), value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(text: &str) -> Vec<String> {
        let parts: Vec<&str> = text.split('%').collect();
        let mut out: Vec<String> = parts
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                i % 2 == 1 && !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c == '_')
            })
            .map(|(_, p)| (*p).to_owned())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn every_language_has_every_key_with_the_same_placeholders() {
        let t = tables();
        let english = &t[0];
        assert!(english.len() > 150, "{} English keys", english.len());
        for (i, (code, _)) in FILES.iter().enumerate() {
            let table = &t[i];
            for (key, text) in english {
                let found = table
                    .get(key)
                    .unwrap_or_else(|| panic!("{code} lacks {key}"));
                assert_eq!(placeholders(found), placeholders(text), "{code} {key}");
                assert!(!found.trim().is_empty(), "{code} {key} is empty");
            }
            for key in table.keys() {
                assert!(
                    english.contains_key(key),
                    "{code} has {key}, English does not"
                );
            }
        }
    }

    /// No Visitor certificate: finishing the Backrooms is a Strawberry achievement. No language
    /// line names a certificate any more. The game has no /continue; every game text that
    /// names it says it is typed in the lobby.
    #[test]
    fn continue_is_named_only_as_the_lobbys() {
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for (key, text) in &tables()[lang.index()] {
                if text.contains("/continue") {
                    let t = text.to_lowercase();
                    assert!(t.contains("lobby") || t.contains("lobi"), "{lang:?} {key}: {text}");
                }
            }
        }
    }

    /// The way back reads "hub", never "lobby", in all four languages; the command
    /// `/backrooms lobby` keeps its name.
    #[test]
    fn the_way_back_reads_hub() {
        let button = [
            (Lang::En, "Return to hub"),
            (Lang::Fr, "Retour au hub"),
            (Lang::Es, "Volver al hub"),
            (Lang::Tr, "Hub'a dön"),
        ];
        for (lang, want) in button {
            assert_eq!(raw(lang, "backrooms.death.lobby"), want);
        }
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for key in ["backrooms.death.lobby", "backrooms.death.no_respawn_after_lobby"] {
                let t = raw(lang, key).to_lowercase();
                assert!(!t.contains("lobby") && !t.contains("lobi"), "{lang:?} {key}: {t}");
            }
            let bar = raw(lang, "backrooms.death.no_bar_lobby");
            assert!(bar.contains("/backrooms lobby"), "{lang:?}: the command stays");
            let words = bar.replace("/backrooms lobby", "").to_lowercase();
            assert!(!words.contains("lobby") && !words.contains("lobi"), "{lang:?}: {bar}");
        }
    }

    #[test]
    fn no_line_gives_a_certificate() {
        for table in tables() {
            for (key, line) in table {
                assert!(!key.contains("certificate"), "{key}");
                let line = line.to_lowercase();
                for word in ["certificate", "certificat", "certificado", "belge"] {
                    assert!(!line.contains(word), "{key}: {line}");
                }
            }
        }
    }

    /// The code a player's game runs: a source file without its test module, and no test file.
    fn shipped(path: &std::path::Path, source: &str) -> Option<String> {
        let name = path.file_name()?.to_str()?;
        if name == "tests.rs" || name.ends_with("_tests.rs") {
            return None;
        }
        // The first inline test module (`mod x {`, not a file module `mod x;`) to the end.
        let end = source
            .match_indices("\n#[cfg(test)]\nmod ")
            .find(|&(at, head)| {
                source[at + head.len()..]
                    .lines()
                    .next()
                    .is_some_and(|line| line.ends_with('{'))
            })
            .map_or(source.len(), |(at, _)| at);
        Some(source[..end].to_owned())
    }

    /// Every language key the code names is in the English file. A test may name a key to say it
    /// is gone, so only the code a player runs is read.
    #[test]
    fn every_key_in_the_code_exists() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let source = std::fs::read_to_string(&path).unwrap();
                    out.extend(shipped(&path, &source));
                }
            }
        }
        let mut sources = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut sources,
        );
        let english = &tables()[0];
        let mut count = 0;
        for source in sources {
            for piece in source.split('"').skip(1).step_by(2) {
                let is_key = (piece.starts_with("backrooms.")
                    || piece.starts_with("menu.backrooms."))
                    && piece.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_'
                    })
                    && !piece.ends_with('.');
                if is_key {
                    count += 1;
                    assert!(
                        english.contains_key(piece),
                        "the code uses {piece}, en.lang lacks it"
                    );
                }
            }
        }
        assert!(count > 50, "{count} keys found in the code");
    }

    /// The prose of a Markdown text: fenced code blocks and `code spans` left out (names, paths
    /// and the WIT package keep their own words).
    fn prose(md: &str) -> String {
        let mut out = String::new();
        let mut fenced = false;
        for line in md.lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            for (i, part) in line.split('`').enumerate() {
                if i % 2 == 0 {
                    out.push_str(part);
                    out.push(' ');
                }
            }
            out.push('\n');
        }
        out
    }

    /// What a player or a server owner reads says "script", never "plugin" (or "eklenti"): every
    /// line of the game's language files, the README's prose, and the console lines a server owner
    /// sees. (The lobby checks its own.)
    #[test]
    fn players_and_owners_read_script_never_plugin() {
        let banned = |text: &str| {
            let low = text.to_lowercase();
            low.contains("plugin") || low.contains("eklenti")
        };
        let langs = [
            include_str!("../lang/en.lang"),
            include_str!("../lang/fr.lang"),
            include_str!("../lang/es.lang"),
            include_str!("../lang/tr.lang"),
        ];
        for text in langs {
            for line in text.lines().filter(|l| !l.starts_with('#')) {
                let value = line.split_once('=').map_or(line, |(_, v)| v);
                assert!(!banned(value), "{line}");
            }
        }
        for line in prose(include_str!("../README.md")).lines() {
            assert!(!banned(line), "README.md: {line}");
        }
        let consoles = [include_str!("game/mod.rs"), include_str!("game/flow.rs")];
        for code in consoles {
            for said in [
                "plugin time per tick",
                "game plugin's name",
                "holograms plugin is",
                "ms in the plugin",
            ] {
                assert!(!code.contains(said), "{said}");
            }
        }
    }

    /// The compass is in Level 0 alone. Its item lives in `compass` only, the needle's
    /// call in `game::level0` only, its lodestone tracker (the needle holds still) in
    /// `game::host`'s `still_needle` only; its only lines are its item's three.
    #[test]
    fn the_compass_is_level0s_only() {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let mut sources = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut sources,
        );
        let only = [
            (["minecraft:", "compass"].concat(), "compass.rs"),
            (["set_compass", "_target"].concat(), "game/level0.rs"),
            (["Lodestone", "Tracker"].concat(), "game/host.rs"),
            (["backrooms.", "compass"].concat(), "nowhere"),
        ];
        let mut found = 0;
        for (path, text) in &sources {
            for (word, home) in &only {
                if text.contains(word.as_str()) {
                    assert!(path.ends_with(home), "{} has {word}", path.display());
                    found += 1;
                }
            }
        }
        assert!(found >= 2, "the item and the needle are there");
        let lines = [
            "backrooms.item.compass",
            "backrooms.item.compass_flavour",
            "backrooms.item.compass_use",
        ];
        for table in tables() {
            let keys: Vec<&str> = table
                .keys()
                .copied()
                .filter(|k| k.contains("compass"))
                .collect();
            assert_eq!(keys.len(), 3, "{keys:?}");
            assert!(keys.iter().all(|k| lines.contains(k)), "{keys:?}");
        }
    }

    /// Reality's second room, where the story ended, is gone, and with it the questions
    /// that waited there, until the game design names the story's new end. No source, line, pack
    /// file or README of the game names either, in any language.
    #[test]
    fn no_second_room_and_no_end_questions_anywhere() {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| {
                    ["rs", "lang", "json", "cjs", "md", "sh"].contains(&e.to_str().unwrap_or(""))
                }) {
                    out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for dir in ["src", "lang", "pack"] {
            walk(&root.join(dir), &mut files);
        }
        files.push((
            root.join("README.md"),
            std::fs::read_to_string(root.join("README.md")).unwrap(),
        ));
        // Split, so that this test does not find itself.
        let banned = [
            ["recep", "tion"].concat(),
            ["recepci", "ón"].concat(),
            ["danış", "ma"].concat(),
            ["inter", "view"].concat(),
            ["entretien de ", "sortie"].concat(),
            ["entrevista de ", "salida"].concat(),
            ["çıkış ", "görüşmesi"].concat(),
        ];
        for (path, text) in &files {
            let low = text.to_lowercase();
            for word in &banned {
                assert!(
                    !low.contains(word.as_str()),
                    "{} has {word}",
                    path.display()
                );
            }
        }
    }

    /// Bedrock writes its locales with a capital country, and Java in lower case; any case reads.
    #[test]
    fn bedrock_locales_pick_their_language_too() {
        for (locale, lang) in [
            ("en_US", Lang::En),
            ("en_GB", Lang::En),
            ("fr_FR", Lang::Fr),
            ("fr_CA", Lang::Fr),
            ("es_MX", Lang::Es),
            ("es_ES", Lang::Es),
            ("tr_TR", Lang::Tr),
            ("TR_tr", Lang::Tr),
            ("FR-fr", Lang::Fr),
            ("de_DE", Lang::En),
        ] {
            assert_eq!(Lang::of_locale(locale), lang, "{locale}");
        }
    }

    /// A Bedrock name reads whole in a line, in every language.
    #[test]
    fn a_bedrock_name_reads_whole_in_a_line() {
        for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
            for key in [
                "backrooms.party.cmd.invited",
                "backrooms.party.cmd.invite_received",
                "backrooms.party.cmd.joined",
                "backrooms.party.cmd.partner_left",
            ] {
                let line = text(lang, key, &[("player", ".Name_1")]);
                assert!(line.contains(".Name_1"), "{lang:?} {key}: {line}");
            }
            let list = text(
                lang,
                "backrooms.party.cmd.list",
                &[("players", ".Name_1, Ben")],
            );
            assert!(list.contains(".Name_1, Ben"), "{lang:?}: {list}");
            let bar = text(
                lang,
                "backrooms.spectate.watching",
                &[("player", ".Name_1")],
            );
            assert!(bar.contains(".Name_1"), "{lang:?}: {bar}");
        }
    }

    #[test]
    fn locales_pick_their_language_and_fall_back_to_english() {
        assert_eq!(Lang::of_locale("fr_ca"), Lang::Fr);
        assert_eq!(Lang::of_locale("ES_MX"), Lang::Es);
        assert_eq!(Lang::of_locale("tr_tr"), Lang::Tr);
        assert_eq!(Lang::of_locale("de_de"), Lang::En);
        assert_eq!(Lang::of_locale("esan"), Lang::Es, "Andalusian Spanish");
        assert_eq!(
            Lang::of_locale("fra_de"),
            Lang::En,
            "East Franconian is German"
        );
        assert_eq!(Lang::of_locale(""), Lang::En);
        assert_eq!(raw(Lang::Tr, "no.such.key"), "no.such.key");
        assert_eq!(
            text(
                Lang::En,
                "backrooms.l0.event.door",
                &[("done", "2"), ("target", "3")]
            ),
            "&e[Level 0] &fThe key turns. The door opens. &7(2/3)"
        );
        assert!(raw(Lang::En, "backrooms.party.leader_body").contains("\n\n"));
    }

    /// No word of `words` is left in the code, the language files, the pack or the README (each word
    /// in lower case; the files are read in lower case).
    fn no_word_is_left(words: &[String]) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut stack = vec![
            root.join("src"),
            root.join("lang"),
            root.join("pack"),
            root.join("README.md"),
        ];
        let mut seen = 0;
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).unwrap() {
                    stack.push(entry.unwrap().path());
                }
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                seen += 1;
                let text = text.to_lowercase();
                for word in words {
                    assert!(
                        !text.contains(word.as_str()),
                        "{} still names {word}",
                        path.display()
                    );
                }
            }
        }
        assert!(seen > 10, "the files were read");
    }

    /// The camera task left the game.
    #[test]
    fn no_camera_task_is_left() {
        no_word_is_left(&[["cam", "corder"].concat()]);
    }

    /// The Dark's way on is Level 37, Level 4's is Level 188; the two rooms that stood
    /// between left the game, and no word of them is left (spelled in parts here, so that this file
    /// passes too).
    #[test]
    fn the_two_old_rooms_are_gone() {
        no_word_is_left(&[
            ["closing", " room"].concat(),
            ["closing", "_room"].concat(),
            ["closing", "room"].concat(),
            ["switch", "board"].concat(),
            ["switch", " board"].concat(),
        ]);
    }
}

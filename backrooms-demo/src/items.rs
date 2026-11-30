//! The game's items as a player reads them (`design/items-and-inventory.md`). Every item
//! is described the same way, with an empty line between the parts: its name (white, upright), one
//! grey italic sentence of flavour, "Use:" and what to do with it, and one bold word in capitals for
//! its kind, in the kind's colour. Each item also names its description box by its kind
//! (`tooltip_style`, the pack's `tooltip/backrooms_<kind>_*` sprites).
//!
//! The words are in the language files, broken by hand into lines of at most [`MAX_LINE`]
//! characters (`\n`); the colours and the layout are here, so a language file cannot change them.
//! The lines are built when an item is given, never per tick.

use crate::lang::{self, Lang};

/// The longest line of a description, in characters.
pub const MAX_LINE: usize = 40;

/// The name: white.
pub const NAME: u32 = 0x00FF_FFFF;
/// The flavour: grey, italic.
pub const FLAVOUR: u32 = 0x008C_8C8C;
/// The word "Use:".
pub const USE_LABEL: u32 = 0x00D9_D9D9;
/// What to do with it; also the grey line of a menu's entry.
pub const USE: u32 = 0x00A6_A6A6;

/// What sort of thing an item is. Not a rarity: the game has no loot and no chances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Something used up.
    Supply,
    /// Something that does a thing in its level.
    Tool,
    /// Something found that does nothing.
    Keepsake,
}

impl Kind {
    /// The language key of its word (SUPPLY, TOOL, KEEPSAKE).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Supply => "backrooms.item.kind_supply",
            Self::Tool => "backrooms.item.kind_tool",
            Self::Keepsake => "backrooms.item.kind_keepsake",
        }
    }

    /// Its colour, `0xRRGGBB`: wallpaper yellow, sage, grey.
    #[must_use]
    pub const fn colour(self) -> u32 {
        match self {
            Self::Supply => 0x00E8_C547,
            Self::Tool => 0x00A3_B18A,
            Self::Keepsake => 0x009A_9A9A,
        }
    }

    /// Its description box: the `tooltip_style` the client finds the pack's
    /// `tooltip/backrooms_<kind>_background` and `_frame` sprites by.
    #[must_use]
    pub const fn tooltip_style(self) -> &'static str {
        match self {
            Self::Supply => "minecraft:backrooms_supply",
            Self::Tool => "minecraft:backrooms_tool",
            Self::Keepsake => "minecraft:backrooms_keepsake",
        }
    }
}

/// Every item the game gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Forgotten Fruit Juice: the stations and cases.
    Juice,
    /// The Old Key from under the paper on the Manila Room's table, Level 0.
    OldKey,
    /// The dead surveyor's wind charge, Level 0.
    WindCharge,
    /// The compass of Level 0.
    Compass,
    /// The pool boat, Level 37.
    PoolBoat,
    /// The keepsakes of Level 4.
    OfficeMap,
    OldNote,
    StoppedClock,
    /// The survey's kit (`survey::Kit`): custom items, paper under their own look.
    SurveyLamp,
    WindupClock,
    ValveHandle,
    BlackUmbrella,
}

/// All of them.
pub const ITEMS: [Item; 12] = [
    Item::Juice,
    Item::OldKey,
    Item::WindCharge,
    Item::Compass,
    Item::PoolBoat,
    Item::OfficeMap,
    Item::OldNote,
    Item::StoppedClock,
    Item::SurveyLamp,
    Item::WindupClock,
    Item::ValveHandle,
    Item::BlackUmbrella,
];

impl Item {
    /// The vanilla item it is.
    #[must_use]
    pub const fn base(self) -> &'static str {
        match self {
            Self::Juice => crate::survival::JUICE_ITEM,
            Self::OldKey => "minecraft:trial_key",
            Self::WindCharge => "minecraft:wind_charge",
            Self::Compass => crate::compass::ITEM,
            Self::PoolBoat => crate::boats::BOAT_ITEM,
            Self::OfficeMap => "minecraft:filled_map",
            Self::OldNote => "minecraft:paper",
            Self::StoppedClock => "minecraft:clock",
            Self::SurveyLamp | Self::WindupClock | Self::ValveHandle | Self::BlackUmbrella => {
                "minecraft:paper"
            }
        }
    }

    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Juice | Self::WindupClock => Kind::Supply,
            Self::OldKey
            | Self::WindCharge
            | Self::Compass
            | Self::PoolBoat
            | Self::SurveyLamp
            | Self::ValveHandle
            | Self::BlackUmbrella => Kind::Tool,
            Self::OfficeMap | Self::OldNote | Self::StoppedClock => Kind::Keepsake,
        }
    }

    /// The language keys of its name, its flavour and its use.
    #[must_use]
    pub const fn keys(self) -> [&'static str; 3] {
        match self {
            Self::Juice => [
                "backrooms.item.juice",
                "backrooms.item.juice_flavour",
                "backrooms.item.juice_use",
            ],
            Self::OldKey => [
                "backrooms.item.old_key",
                "backrooms.item.old_key_flavour",
                "backrooms.item.old_key_use",
            ],
            Self::WindCharge => [
                "backrooms.item.wind_charge",
                "backrooms.item.wind_charge_flavour",
                "backrooms.item.wind_charge_use",
            ],
            Self::Compass => [
                "backrooms.item.compass",
                "backrooms.item.compass_flavour",
                "backrooms.item.compass_use",
            ],
            Self::PoolBoat => [
                "backrooms.item.pool_boat",
                "backrooms.item.pool_boat_flavour",
                "backrooms.item.pool_boat_use",
            ],
            Self::OfficeMap => [
                "backrooms.item.office_map",
                "backrooms.item.office_map_flavour",
                "backrooms.item.office_map_use",
            ],
            Self::OldNote => [
                "backrooms.item.old_note",
                "backrooms.item.old_note_flavour",
                "backrooms.item.old_note_use",
            ],
            Self::StoppedClock => [
                "backrooms.item.stopped_clock",
                "backrooms.item.stopped_clock_flavour",
                "backrooms.item.stopped_clock_use",
            ],
            Self::SurveyLamp => [
                "backrooms.item.survey_lamp",
                "backrooms.item.survey_lamp_flavour",
                "backrooms.item.survey_lamp_use",
            ],
            Self::WindupClock => [
                "backrooms.item.windup_clock",
                "backrooms.item.windup_clock_flavour",
                "backrooms.item.windup_clock_use",
            ],
            Self::ValveHandle => [
                "backrooms.item.valve_handle",
                "backrooms.item.valve_handle_flavour",
                "backrooms.item.valve_handle_use",
            ],
            Self::BlackUmbrella => [
                "backrooms.item.black_umbrella",
                "backrooms.item.black_umbrella_flavour",
                "backrooms.item.black_umbrella_use",
            ],
        }
    }
}

/// A run of text in one style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    /// `0xRRGGBB`.
    pub colour: u32,
    pub italic: bool,
    pub bold: bool,
}

impl Span {
    fn new(text: &str, colour: u32) -> Self {
        Self {
            text: text.to_owned(),
            colour,
            italic: false,
            bold: false,
        }
    }

    fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

/// One line of a description: its runs; none for an empty line.
pub type Line = Vec<Span>;

/// The text of a line, as a player reads it.
#[must_use]
pub fn plain(line: &[Span]) -> String {
    line.iter().map(|s| s.text.as_str()).collect()
}

/// A language text without its `&` colour codes: the layout gives the colours here.
#[must_use]
pub fn without_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            let mut ahead = chars.clone();
            if ahead
                .next()
                .is_some_and(|code| code.is_ascii_hexdigit() || "klmnorKLMNOR".contains(code))
            {
                chars = ahead;
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn words(lang: Lang, key: &str) -> String {
    without_codes(&lang::text(lang, key, &[]))
}

/// The item's name: white, upright.
#[must_use]
pub fn name(item: Item, lang: Lang) -> Span {
    Span::new(&words(lang, item.keys()[0]), NAME)
}

/// Everything under the name, line by line: an empty line, the flavour, an empty line, "Use:" and
/// the use, an empty line, the kind.
#[must_use]
pub fn lore(item: Item, lang: Lang) -> Vec<Line> {
    let [_, flavour, used] = item.keys();
    let mut lines: Vec<Line> = vec![Vec::new()];
    lines.extend(
        words(lang, flavour)
            .lines()
            .map(|l| vec![Span::new(l, FLAVOUR).italic()]),
    );
    lines.push(Vec::new());
    let label = words(lang, "backrooms.item.use_label");
    for (i, l) in words(lang, used).lines().enumerate() {
        if i == 0 {
            lines.push(vec![
                Span::new(&label, USE_LABEL),
                Span::new(&format!(" {l}"), USE),
            ]);
        } else {
            lines.push(vec![Span::new(l, USE)]);
        }
    }
    lines.push(Vec::new());
    let kind = item.kind();
    lines.push(vec![
        Span::new(&words(lang, kind.word()), kind.colour()).bold(),
    ]);
    lines
}

/// An entry of a menu: its name in white and one grey line under it, no kind.
#[must_use]
pub fn menu_entry(lang: Lang, name_key: &str, line_key: &str) -> (Span, Line) {
    (
        Span::new(&words(lang, name_key), NAME),
        vec![Span::new(&words(lang, line_key), USE)],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGS: [Lang; 4] = [Lang::En, Lang::Fr, Lang::Es, Lang::Tr];

    /// The parts of a description, as the lines of `lore` hold them.
    fn parts(lines: &[Line]) -> Vec<Vec<String>> {
        lines
            .split(Vec::is_empty)
            .map(|part| part.iter().map(|l| plain(l)).collect())
            .collect()
    }

    /// Each item, in each language, has its four parts in order: the name, the flavour
    /// (grey, italic), "Use:" and what to do (upright), the kind's word (bold, its colour); an
    /// empty line between each.
    #[test]
    fn every_item_has_its_four_parts_in_every_language() {
        for item in ITEMS {
            for lang in LANGS {
                let what = format!("{item:?} in {lang:?}");
                let title = name(item, lang);
                assert!(
                    !title.text.is_empty() && !title.text.contains('.'),
                    "{what}"
                );
                assert!(
                    !title.italic && !title.bold && title.colour == NAME,
                    "{what}"
                );
                let lines = lore(item, lang);
                assert!(lines[0].is_empty(), "{what}: an empty line under the name");
                let parts = parts(&lines[1..]);
                assert_eq!(parts.len(), 3, "{what}: {parts:?}");
                let flavour = &lines[1..=parts[0].len()];
                assert!(
                    flavour
                        .iter()
                        .flatten()
                        .all(|s| s.italic && s.colour == FLAVOUR),
                    "{what}"
                );
                let label = lang::text(lang, "backrooms.item.use_label", &[]);
                assert!(parts[1][0].starts_with(&format!("{label} ")), "{what}");
                let used = &lines[parts[0].len() + 2..][..parts[1].len()];
                assert_eq!(used[0][0].colour, USE_LABEL, "{what}");
                assert!(
                    used.iter().flatten().all(|s| !s.italic && !s.bold),
                    "{what}"
                );
                let kind = item.kind();
                assert_eq!(parts[2], vec![lang::text(lang, kind.word(), &[])], "{what}");
                let word = &lines[lines.len() - 1][0];
                assert!(word.bold && word.colour == kind.colour(), "{what}");
                assert_eq!(word.text, word.text.to_uppercase(), "{what}");
                for l in &lines {
                    for s in l {
                        assert!(!s.text.contains(['&', '§', '%']), "{what}: {}", s.text);
                    }
                }
            }
        }
    }

    /// No line of a description is longer than 40 characters; the language files break them by
    /// hand.
    #[test]
    fn no_line_is_longer_than_40() {
        for item in ITEMS {
            for lang in LANGS {
                let title = name(item, lang).text;
                assert!(title.chars().count() <= MAX_LINE, "{title}");
                for line in lore(item, lang) {
                    let text = plain(&line);
                    assert!(
                        text.chars().count() <= MAX_LINE,
                        "{item:?} in {lang:?}: {text:?} has {} characters",
                        text.chars().count()
                    );
                    assert_eq!(text.trim(), text, "{item:?} in {lang:?}: {text:?}");
                }
            }
        }
    }

    /// Nothing is sold in the game: no line says that something can or cannot be sold, and the
    /// old "Cannot be sold." lines are gone from every language file.
    #[test]
    fn no_line_speaks_of_selling() {
        let selling = [
            "sell",
            "sold",
            "vend",
            "invendable",
            "satıl",
            "satılamaz",
            "satış",
        ];
        for item in ITEMS {
            for lang in LANGS {
                let mut lines = vec![name(item, lang).text];
                lines.extend(lore(item, lang).iter().map(|l| plain(l)));
                for line in lines {
                    let low = line.to_lowercase();
                    assert!(
                        !selling.iter().any(|w| low.contains(w)),
                        "{item:?} in {lang:?}: {line}"
                    );
                }
            }
        }
        for (_, file) in lang_files() {
            for line in file.lines() {
                assert!(!line.contains("Invendable"), "{line}");
                assert!(!line.contains("Satılamaz"), "{line}");
                assert!(!line.contains("be sold"), "{line}");
                assert!(!line.contains("se puede vender"), "{line}");
            }
        }
    }

    fn lang_files() -> [(&'static str, &'static str); 4] {
        [
            ("en", include_str!("../lang/en.lang")),
            ("fr", include_str!("../lang/fr.lang")),
            ("es", include_str!("../lang/es.lang")),
            ("tr", include_str!("../lang/tr.lang")),
        ]
    }

    /// The kinds' colours and boxes, as the design and the pack name them.
    #[test]
    fn each_kind_has_its_colour_and_its_box() {
        assert_eq!(Kind::Supply.colour(), 0xE8C547);
        assert_eq!(Kind::Tool.colour(), 0xA3B18A, "sage, not the old pool blue");
        assert_eq!(Kind::Keepsake.colour(), 0x9A9A9A);
        // Each item's box is its kind's (design/items-and-inventory.md), the survey's four
        // items among them.
        let designed = [
            (Item::Juice, "supply"),
            (Item::OldKey, "tool"),
            (Item::WindCharge, "tool"),
            (Item::Compass, "tool"),
            (Item::PoolBoat, "tool"),
            (Item::SurveyLamp, "tool"),
            (Item::WindupClock, "supply"),
            (Item::ValveHandle, "tool"),
            (Item::BlackUmbrella, "tool"),
            (Item::OfficeMap, "keepsake"),
            (Item::OldNote, "keepsake"),
            (Item::StoppedClock, "keepsake"),
        ];
        assert_eq!(ITEMS.len(), designed.len(), "every item has its kind");
        for (item, kind) in designed {
            assert!(ITEMS.contains(&item), "{item:?}");
            assert_eq!(
                item.kind().tooltip_style(),
                format!("minecraft:backrooms_{kind}"),
                "{item:?}"
            );
        }
        let pack = include_str!("../pack/backrooms-demo-pack.json");
        for kind in [Kind::Supply, Kind::Tool, Kind::Keepsake] {
            let name = kind.tooltip_style().trim_start_matches("minecraft:");
            for part in ["background", "frame"] {
                let sprite = format!("\"tooltip/{name}_{part}\"");
                assert!(pack.contains(&sprite), "the pack ships {sprite}");
            }
        }
    }

    /// The Manila Room's key is an item, the Old Key: a trial key, a TOOL, with the
    /// design's words in each language.
    #[test]
    fn the_old_key_is_a_trial_key_and_a_tool() {
        assert!(ITEMS.contains(&Item::OldKey));
        assert_eq!(Item::OldKey.base(), "minecraft:trial_key");
        assert_eq!(Item::OldKey.kind(), Kind::Tool);
        let names = LANGS.map(|l| name(Item::OldKey, l).text);
        assert_eq!(
            names,
            ["Old Key", "Vieille clé", "Llave vieja", "Eski Anahtar"]
        );
        let used = LANGS.map(|l| lang::text(l, Item::OldKey.keys()[2], &[]));
        assert_eq!(
            used,
            [
                "It opens the iron door.",
                "Elle ouvre la porte de fer.",
                "Abre la puerta de hierro.",
                "Demir kapıyı açar."
            ]
        );
    }

    /// The flashlight left the game: no item, no language line, no tag.
    #[test]
    fn the_flashlight_is_gone() {
        for (code, file) in lang_files() {
            let low = file.to_lowercase();
            for word in ["flashlight", "lampe torche", "linterna", "el feneri"] {
                assert!(!low.contains(word), "{code}.lang names the {word}");
            }
        }
        let host = include_str!("game/host.rs");
        assert!(!host.to_lowercase().contains("flashlight"));
        let atmosphere = include_str!("atmosphere.rs");
        assert!(!atmosphere.to_lowercase().contains("flashlight"));
    }

    /// A menu's entry: the name in white, one grey line, no kind; no colour code of the language
    /// file reaches it.
    #[test]
    fn a_menu_entry_is_a_white_name_and_one_grey_line() {
        for lang in LANGS {
            let (title, line) = menu_entry(
                lang,
                "menu.backrooms.level0_name",
                "menu.backrooms.click_travel",
            );
            assert_eq!(title.colour, NAME);
            assert!(!title.italic && !title.bold);
            assert!(!title.text.contains('&'), "{}", title.text);
            assert_eq!(line.len(), 1);
            assert_eq!(line[0].colour, USE);
            assert!(!line[0].text.contains('&'));
        }
    }

    #[test]
    fn colour_codes_go_and_other_ampersands_stay() {
        assert_eq!(without_codes("&e&lLevel 0"), "Level 0");
        assert_eq!(without_codes("&7Salt & pepper &r"), "Salt & pepper ");
        assert_eq!(
            without_codes("Salt &pepper"),
            "Salt &pepper",
            "p is no code"
        );
    }
}

//! The hazmat suit every player wears (`design/hazmat-suit.md`): a jacket, trousers and
//! boots, no helmet (his own face shows), put on when he comes into the game and never taken off
//! while he plays.
//!
//! - **It stays on** by the vanilla rule: each piece carries Curse of Binding, which keeps an armour
//!   piece in its slot for a survival or adventure player against every click, key and swap. The
//!   client knows the rule too, so nothing flickers and the server sends nothing more.
//! - **It changes nothing else**: no armour points (an empty `attribute_modifiers`), never wears
//!   out (`unbreakable`), no enchantment shine. `keep_inventory` keeps it through a fall and a
//!   respawn.
//! - **Its look** is the suit's own: each piece wears the pack's equipment asset
//!   `backrooms_demo:hazmat` (`equippable`, drawn on the body on Java; Bedrock gets the same pictures
//!   through the pack tool's attachables) and is held and shown in the inventory as the pack's item
//!   `backrooms_demo:hazmat_<piece>` (`item_model`). It is no longer dyed leather. The vanilla lines
//!   the game adds by itself ("Curse of Binding", "Unbreakable") are hidden, as every line the game
//!   adds is (`design/hazmat-suit.md`); the piece's own "Use:" line says why it stays on.
//!
//! - **It is only ever worn**: a piece found anywhere else (a hotbar or storage slot,
//!   the off hand, the cursor, the head) is taken away, the missing pieces are put on again, and
//!   no piece lies loose in the world. A worn piece has fallen at a death even with
//!   `keep_inventory`, and the player picked it up into his hand.
//!
//! Sent when he arrives and checked again after a respawn and after a click on or a throw of a
//! piece: at most 41 slots read, on those events only. Nothing runs per tick.

/// The custom data key that marks a piece of the suit.
pub const TAG_SUIT: &str = "hazmat_suit";

/// The pack's equipment asset that draws the suit worn (`pack/backrooms-demo-pack.json`, `equipment`).
pub const ASSET: &str = "backrooms_demo:hazmat";

/// Where a piece is worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Chest,
    Legs,
    Feet,
}

/// One piece of the suit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub slot: Slot,
    /// The vanilla item it is: leather armour of the piece's slot (the pack item's base).
    pub item: &'static str,
    /// The pack's item that is its look in a slot, in the inventory and in the hand
    /// (`item_model`; a `wear` item of the pack).
    pub model: &'static str,
    /// Its name's language key.
    pub name: &'static str,
}

/// The three pieces. The head stays open: no helmet.
pub const PIECES: [Piece; 3] = [
    Piece {
        slot: Slot::Chest,
        item: "minecraft:leather_chestplate",
        model: "backrooms_demo:hazmat_jacket",
        name: "backrooms.item.suit_jacket",
    },
    Piece {
        slot: Slot::Legs,
        item: "minecraft:leather_leggings",
        model: "backrooms_demo:hazmat_trousers",
        name: "backrooms.item.suit_trousers",
    },
    Piece {
        slot: Slot::Feet,
        item: "minecraft:leather_boots",
        model: "backrooms_demo:hazmat_boots",
        name: "backrooms.item.suit_boots",
    },
];

/// The lines under each piece's name, as language keys.
pub const LORE: [&str; 2] = ["backrooms.item.suit_flavour", "backrooms.item.suit_use"];

/// Where a stack can be on a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// One of the 36 main slots, the hotbar first.
    Main(u8),
    OffHand,
    /// On the cursor of his open screen.
    Cursor,
    Head,
    Worn(Slot),
}

/// Whether a piece of the suit (`item`, a stack carrying [`TAG_SUIT`]) may stay at
/// `place`: only in its own armour slot. Anywhere else it is a stray, and the game takes it away;
/// the piece he wears stays.
#[must_use]
pub fn stays(item: &str, place: Place) -> bool {
    let item = item.trim_start_matches("minecraft:");
    match place {
        Place::Worn(slot) => PIECES
            .iter()
            .any(|p| p.slot == slot && p.item.trim_start_matches("minecraft:") == item),
        Place::Main(_) | Place::OffHand | Place::Cursor | Place::Head => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    #[test]
    fn three_pieces_one_per_slot_and_no_helmet() {
        let slots: Vec<Slot> = PIECES.iter().map(|p| p.slot).collect();
        assert_eq!(slots, vec![Slot::Chest, Slot::Legs, Slot::Feet]);
        for piece in PIECES {
            assert!(
                piece.item.starts_with("minecraft:leather_"),
                "{} is the base of the pack's wear item",
                piece.item
            );
            assert!(piece.model.starts_with("backrooms_demo:hazmat_"));
            assert!(!piece.item.contains("helmet"));
        }
    }

    /// A piece of the suit stays only in its own armour slot. In a hotbar or storage
    /// slot, the off hand, the cursor, on the head or in another piece's slot it is a stray.
    #[test]
    fn a_piece_stays_only_in_its_own_armour_slot() {
        for piece in PIECES {
            for slot in [Slot::Chest, Slot::Legs, Slot::Feet] {
                assert_eq!(
                    stays(piece.item, Place::Worn(slot)),
                    slot == piece.slot,
                    "{}",
                    piece.item
                );
            }
            let bare = piece.item.trim_start_matches("minecraft:");
            assert!(
                stays(bare, Place::Worn(piece.slot)),
                "{bare} named without its namespace"
            );
            for main in [0, 8, 9, 35] {
                assert!(
                    !stays(piece.item, Place::Main(main)),
                    "{} in slot {main}",
                    piece.item
                );
            }
            for place in [Place::OffHand, Place::Cursor, Place::Head] {
                assert!(!stays(piece.item, place), "{} at {place:?}", piece.item);
            }
        }
    }

    /// Every line a player reads ships in en, fr, es and tr, each at most 40 characters
    /// (`design/items-and-inventory.md`).
    #[test]
    fn every_line_is_in_four_languages_and_short() {
        let keys = PIECES.iter().map(|p| p.name).chain(LORE);
        for key in keys {
            for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
                let line = crate::lang::text(lang, key, &[]);
                assert_ne!(line, key, "{key} in {lang:?}");
                let shown = line.replace("&f", "").replace("&l", "").replace("&7", "");
                assert!(shown.chars().count() <= 40, "{key} in {lang:?}: {shown}");
            }
        }
    }
}

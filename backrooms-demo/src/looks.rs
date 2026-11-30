//! The game's items with a look of their own in the pack, and who is sent it.
//!
//! A stack's `item_model` names an item of the pack's description (`pack/backrooms-demo-pack.json`,
//! `items`). The base item stays what it is, so the stack keeps the base item's behaviour: the juice
//! is still drunk as a honey bottle, and the game's checks (its item name and its tag) do not change.

use crate::edition::Edition;

/// The juice's look: its own picture as a flat item, in the game's half of the pack.
pub const JUICE: &str = "backrooms_demo:juice";

/// Every look the plugin gives a player: each is an item of the pack with a stack size. The pack's
/// other items are Level 188's things on the tables, 3D models (`build::level188::THING_MODELS`),
/// shown on the tables' displays only and never given, so they have no stack
/// size and are not listed here.
pub const MODELS: [&str; 1] = [JUICE];

/// Whether a stack given to this player carries its look.
/// - Java: unless his client reported a pack it will not have; it would draw the missing model.
/// - Bedrock: the same stack as on Java. The server draws its base item today (the juice is a honey
///   bottle there); once it lists the server's own items at login, it draws the look for a client
///   that proved the pack, and the base item for any other.
#[must_use]
pub const fn gets_the_look(edition: Edition, refused_the_pack: bool) -> bool {
    match edition {
        Edition::Java => !refused_the_pack,
        Edition::Bedrock => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Java client that reported a pack it will not have would draw the missing model, so it gets
    /// the base item. A Bedrock client is sent the same stack as a Java one: the engine decides what
    /// it draws (today the base item; later the look, for a client that proved the pack).
    #[test]
    fn a_java_client_without_the_pack_gets_the_base_item() {
        assert!(gets_the_look(Edition::Java, false));
        assert!(!gets_the_look(Edition::Java, true));
        assert!(gets_the_look(Edition::Bedrock, false));
        assert!(
            gets_the_look(Edition::Bedrock, true),
            "the engine decides for Bedrock"
        );
    }
}

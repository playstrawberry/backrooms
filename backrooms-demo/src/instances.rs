//! Level 37 in a world per group, pure: which group owns which world.
//!
//! Level 37 is the one level where one group's things act on another's in a shared world: each
//! player's boat is a real entity, and a boat collides with another group's boat even when it is
//! hidden (real collision as in vanilla). So each group plays Level 37 in its own world:
//!
//! - made at the group's arrival with the game's own generator, so it is Level 37 block for block;
//! - in its own world group, with at most the group's size in players;
//! - unloaded without saving and deleted once nobody of the group is in it any more
//!   ([`EMPTY_CHECK_TICKS`] after the last one left). Nothing of a group's Level 37 lives in its
//!   world: valves, gates, the culvert and the boats' owners are the game's own state, so
//!   `/continue` and a rejoin make the same world again and find the group's progress there. No
//!   world is kept for `/continue`.
//!
//! Every other level and section stays in the one main world, kept apart by packets.

use std::collections::HashMap;

use crate::data::Id;
use crate::geom::{self, Level};

/// Every group world's name (and world group) starts with this.
pub const PREFIX: &str = "br-l37-";
/// A group world nobody has been in for this long (5 s) goes.
pub const EMPTY_CHECK_TICKS: u64 = 100;
/// At load, the names of group worlds a crash may have left behind that are deleted (the numbers
/// start at 1 again at each load).
pub const SWEEP_MAX: u32 = 256;

/// Who owns a group world: a party's session, or a player with none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Owner {
    Session(u64),
    Solo(Id),
}

/// The group worlds by owner.
#[derive(Debug, Default)]
pub struct Instances {
    by_owner: HashMap<Owner, String>,
    owner_of: HashMap<String, Owner>,
    next: u64,
}

impl Instances {
    /// The world of `owner`, if it has one.
    #[must_use]
    pub fn get(&self, owner: Owner) -> Option<&str> {
        self.by_owner.get(&owner).map(String::as_str)
    }

    /// A name for a new group world (never one used since the load).
    pub fn new_name(&mut self) -> String {
        self.next += 1;
        world_name(self.next)
    }

    /// Lists `name` as `owner`'s world (made).
    pub fn insert(&mut self, owner: Owner, name: String) {
        self.by_owner.insert(owner, name.clone());
        self.owner_of.insert(name, owner);
    }

    /// Takes `name` off the list: its owner, if it was listed.
    pub fn forget(&mut self, name: &str) -> Option<Owner> {
        let owner = self.owner_of.remove(name)?;
        self.by_owner.remove(&owner);
        Some(owner)
    }

    /// Every group world's name.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.owner_of.keys().map(String::as_str)
    }

    /// How many group worlds there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.owner_of.len()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.owner_of.is_empty()
    }
}

/// The name of group world `n`.
#[must_use]
pub fn world_name(n: u64) -> String {
    format!("{PREFIX}{n}")
}

/// Whether `name` is a group world's.
#[must_use]
pub fn is_group_world(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether a spot at `pos` is played in the group's own world: Level 37's.
#[must_use]
pub fn in_group_world(pos: (f64, f64, f64)) -> bool {
    let (x, _, z) = geom::block_of(pos.0, pos.1, pos.2);
    geom::level_at(x, z) == Some(Level::L37)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_group_gets_its_own_world_once() {
        let mut i = Instances::default();
        let a = Owner::Session(7);
        let b = Owner::Solo(42);
        assert_eq!(i.get(a), None);
        let wa = i.new_name();
        let wb = i.new_name();
        assert_eq!(i.get(a), None, "listed once made");
        i.insert(a, wa.clone());
        i.insert(b, wb.clone());
        assert_ne!(wa, wb);
        assert_eq!(i.get(a), Some(wa.as_str()));
        assert_eq!(i.get(b), Some(wb.as_str()));
        assert!(is_group_world(&wa) && is_group_world(&wb));
        assert_eq!(i.len(), 2);
        assert_eq!(i.forget(&wa), Some(a));
        assert_eq!(i.get(a), None, "gone with its world");
        assert_eq!(i.forget(&wa), None);
        let again = i.new_name();
        assert_ne!(again, wa, "a new world, never the deleted one's name");
    }

    #[test]
    fn group_world_names() {
        assert!(is_group_world("br-l37-1"));
        assert!(!is_group_world("br-l37-"));
        assert!(!is_group_world("br-l37-x"));
        assert!(!is_group_world("minecraft:overworld"));
        assert!(!is_group_world("lobby-2"));
    }

    /// Only Level 37 is played in the group's world; Level 0, the sections, Level 4 and reality
    /// stay in the main world.
    #[test]
    fn only_level_37_is_a_group_world() {
        let l37 = geom::level_spawn(Level::L37);
        assert!(in_group_world((l37.x, l37.y, l37.z)));
        for level in [Level::L0, Level::L4] {
            let s = geom::level_spawn(level);
            assert!(!in_group_world((s.x, s.y, s.z)), "{level:?}");
        }
        let office = geom::office_spawn();
        assert!(!in_group_world((office.x, office.y, office.z)));
        for section in geom::Section::ALL {
            let s = section.entry();
            assert!(!in_group_world((s.x, s.y, s.z)), "{section:?}");
        }
    }
}

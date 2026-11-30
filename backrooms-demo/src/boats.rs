//! Level 37's boats (pure rules): one boat per player, seen only by his session, ridden only by
//! him. A boat is the one way across the dirty water, so a player must never be left without it.
//! `game::boats` makes the host calls.

use crate::data::Id;
use crate::geom::{self, Level, Spot};

/// A ridden boat is looked at every 2 ticks: the server tells a plugin nothing when a player
/// drives a boat, so the gates and the map follow its position from here.
pub const DRIVE_PERIOD: u64 = 2;
/// Every boat's upkeep: 1 Hz.
pub const UPKEEP_PERIOD: u64 = 20;
/// The closed-gate warning at most every 1.2 s.
pub const GATE_WARN_TICKS: u64 = 24;
/// The entity custom data of a boat: its owner, so a boat saved with its chunk can be told apart
/// and removed when its chunk comes back.
pub const TAG_BOAT: &str = "pool_boat";
/// The item a stored boat becomes.
pub const TAG_BOAT_ITEM: &str = "pool_boat_item";
/// The stored boat's item: the only birch boat in the game, so a drop event's item name is enough.
pub const BOAT_ITEM: &str = "minecraft:birch_boat";

/// The dock's slots, in the order a party's members take them: the map's moorings beside the
/// jetty, one for each of at most eight members.
pub const DOCK_SLOTS: usize = geom::L37_MOORINGS.len();

/// The dock slot of `id`: his place in his party's order (`order`, its members in the
/// ticket's order), so two members never share a slot; a player alone takes the first. Before,
/// the slot came from a hash of his id, and two members could get the same one: their boats
/// appeared inside each other.
#[must_use]
pub fn slot_of(order: &[Id], id: Id) -> usize {
    order.iter().position(|m| *m == id).unwrap_or(0) % DOCK_SLOTS
}

/// Where the boat of the member in dock `slot` first appears: his mooring by the jetty
/// (`geom::L37_MOORINGS`), facing south into the round pool.
#[must_use]
pub fn dock(slot: usize) -> Spot {
    let (x, z) = geom::L37_MOORINGS[slot % DOCK_SLOTS];
    Spot::at(
        f64::from(Level::L37.min_x() + x) + 0.5,
        f64::from(geom::FLOOR_Y + 1),
        f64::from(Level::L37.min_z() + z) + 0.5,
    )
}

/// How far (in steps along the floor and the water) a boat sent back looks for water from the
/// party's checkpoint.
const RECOVERY_REACH: i32 = 40;

/// Where a boat lands when it is sent back: at the dock before the first valve, else on the water
/// nearest the party's checkpoint (`geom::L37_CHECKPOINTS`, the dry block in front of the valve),
/// one place per member. The dirty water ends with valve 3, so that is the last place a
/// boat is of use.
#[must_use]
pub fn recovery(slot: usize, progress: i32) -> Spot {
    water_recovery(slot, usize::try_from(progress.clamp(0, 3)).unwrap_or(0))
}

/// The full party's recovery destinations by checkpoint. The first set is at the moorings.
/// Each later set is on navigable water by the last valve, including in the east part.
pub(crate) static WATER_RECOVERY: std::sync::LazyLock<[Vec<Spot>; geom::L37_CHECKPOINTS.len()]> =
    std::sync::LazyLock::new(|| {
        std::array::from_fn(|index| {
            if index == 0 {
                return (0..DOCK_SLOTS).map(dock).collect();
            }
            let progress = i32::try_from(index).unwrap_or_default();
            water_by(geom::L37_CHECKPOINTS[index], progress, DOCK_SLOTS)
                .into_iter()
                .map(|(x, z)| {
                    Spot::at(
                        f64::from(Level::L37.min_x() + x) + 0.5,
                        f64::from(geom::FLOOR_Y + 1),
                        f64::from(Level::L37.min_z() + z) + 0.5,
                    )
                })
                .collect()
        })
    });

/// The boat and player use this same spot for a water recovery.
pub(crate) fn water_recovery(slot: usize, checkpoint: usize) -> Spot {
    let places = &WATER_RECOVERY[checkpoint];
    places
        .get(slot)
        .or(places.last())
        .copied()
        .unwrap_or_else(|| dock(slot))
}

/// The first `want` boat places, local, nearest the local column `from` by a walk or a swim that
/// passes no gate the party has not opened (`progress` valves): water with water on its four sides
/// (room for a boat), each two blocks or more from the ones before it.
fn water_by(from: (i32, i32), progress: i32, want: usize) -> Vec<(i32, i32)> {
    let maps = geom::l37();
    let open = |x: i32, z: i32| maps.reachable(x, z) && maps.required_valves(x, z) <= progress;
    let roomy = |x: i32, z: i32| {
        [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .all(|&(dx, dz)| maps.depth(x + dx, z + dz) > 0)
    };
    let mut seen = std::collections::HashSet::from([from]);
    let mut ring = vec![from];
    let mut out: Vec<(i32, i32)> = Vec::new();
    for _ in 0..RECOVERY_REACH {
        let mut next = Vec::new();
        for &(x, z) in &ring {
            let apart = out
                .iter()
                .all(|&(ox, oz)| (ox - x).abs().max((oz - z).abs()) >= 2);
            if apart && roomy(x, z) {
                out.push((x, z));
                if out.len() == want {
                    return out;
                }
            }
            for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                if open(nx, nz) && seen.insert((nx, nz)) {
                    next.push((nx, nz));
                }
            }
        }
        ring = next;
    }
    out
}

/// Where a player's boat may appear, best first. On arriving in the level it waits at the dock, also
/// for a member who comes after his party pulled the valves: he has the whole dirty water ahead of
/// him. Later, one that went out of his view comes back by the checkpoint or else at the dock.
#[must_use]
pub fn places(slot: usize, progress: i32, arriving: bool) -> [Spot; 2] {
    if arriving {
        [dock(slot), recovery(slot, progress)]
    } else {
        [recovery(slot, progress), dock(slot)]
    }
}

/// What a right-click with the stored boat does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The boat goes on the water at this block.
    Spawn,
    /// Refused, with this line in chat.
    Refuse(&'static str),
    /// Refused, with the dirty-water warning.
    Dirty,
}

/// The answer for a click: `in_l37`, the target block when it is water, and whether a boat is
/// out already.
#[must_use]
pub fn place(in_l37: bool, water: Option<(i32, i32, i32)>, active: bool) -> Place {
    if !in_l37 {
        return Place::Refuse("backrooms.l37.boat_level_only");
    }
    let Some((x, y, z)) = water else {
        return Place::Refuse("backrooms.l37.boat_normal_water");
    };
    if !geom::is_l37_designed_water(x, z) {
        return Place::Refuse("backrooms.l37.boat_invalid_area");
    }
    if geom::is_l37_dangerous_water(x, y, z) {
        return Place::Dirty;
    }
    if active {
        return Place::Refuse("backrooms.l37.boat_already_active");
    }
    Place::Spawn
}

/// Only a boat's owner may enter it; anything else is the server's business. `owner`: the owner if
/// the vehicle is one of the game's boats; `entering`: who it is, if a player of the game.
#[must_use]
pub fn may_enter(owner: Option<Id>, entering: Option<Id>) -> bool {
    owner.is_none() || owner == entering
}

/// Whether a boat at (x, y, z) may be stored: never over dirty water, where its owner would be left
/// swimming.
#[must_use]
pub fn may_store(x: i32, y: i32, z: i32) -> bool {
    !geom::is_l37_dangerous_water(x, y, z) && !geom::is_l37_dangerous_water(x, y - 1, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level's water at world block (x, z), clean or murky: where a boat floats.
    fn boat_water(x: i32, z: i32) -> bool {
        geom::is_l37_designed_water(x, z)
    }

    /// Where the first member's boat comes back with 1 and with 3 valves (world x, z).
    const PIN_V1: (f64, f64) = (318.5, 52.5);
    const PIN_V3: (f64, f64) = (428.5, 155.5);

    /// A boat of each dock slot stands on the first pool's clean water, the first gate still ahead.
    #[test]
    fn every_dock_slot_is_clean_water_with_room_for_a_boat() {
        for n in 0..DOCK_SLOTS {
            let spot = dock(n);
            #[allow(clippy::cast_possible_truncation)]
            let (x, z) = (spot.x.floor() as i32, spot.z.floor() as i32);
            for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                assert!(
                    geom::is_l37_designed_water(x + dx, z + dz),
                    "{n}: {x},{z} is no water"
                );
                assert!(!geom::is_l37_dangerous_water(x + dx, 64, z + dz), "{n}");
            }
            assert_eq!(geom::blocked_gate((spot.x, spot.z), (spot.x, spot.z), 0), 0);
        }
    }

    /// No mooring is in a corridor, on the jetty or on the way east from the round pool (Z 24..30):
    /// a parked boat is solid, and three of them closed the corridor to the second room.
    #[test]
    fn the_docks_keep_out_of_the_way() {
        let corridors = geom::L37_CORRIDORS_H.iter().chain(&geom::L37_CORRIDORS_V);
        let mut boxes: Vec<[i32; 4]> = corridors.copied().collect();
        boxes.push(geom::L37_JETTY);
        for n in 0..DOCK_SLOTS {
            let s = dock(n);
            #[allow(clippy::cast_possible_truncation)]
            let (x, z) = (s.x.floor() as i32 - Level::L37.min_x(), s.z.floor() as i32);
            for b in &boxes {
                assert!(
                    x + 1 < b[0] || x - 1 > b[2] || z + 1 < b[1] || z - 1 > b[3],
                    "{n}: {x} {z} in {b:?}"
                );
            }
            assert!(z + 1 < 24 || z - 1 > 30, "{n}: {x} {z} on the way east");
        }
    }

    #[test]
    fn each_checkpoint_has_a_separate_usable_recovery_spot_for_every_member() {
        let template = crate::build::Template::build();
        for (checkpoint, spots) in WATER_RECOVERY.iter().enumerate() {
            assert_eq!(spots.len(), DOCK_SLOTS, "checkpoint {checkpoint}");
            for (slot, &spot) in spots.iter().enumerate() {
                assert_eq!(water_recovery(slot, checkpoint), spot);
                assert!(!geom::is_l37_final_room(spot.x, spot.z));
                let (x, y, z) = geom::block_of(spot.x, spot.y, spot.z);
                assert_eq!(template.block_at(x, y - 1, z), crate::palette::WATER);
                assert_eq!(template.block_at(x, y, z), crate::palette::AIR);
                assert_eq!(template.block_at(x, y + 1, z), crate::palette::AIR);
                assert_eq!(
                    geom::blocked_gate((spot.x, spot.z), (spot.x, spot.z), checkpoint as i32),
                    0,
                );
                assert!(spots[..slot].iter().all(|other| {
                    (spot.x - other.x).abs().max((spot.z - other.z).abs()) >= 2.0
                }));
            }
        }
    }

    /// The boats wait at the map's moorings, one per slot.
    #[test]
    fn the_dock_is_the_maps_moorings() {
        for (n, &(x, z)) in geom::L37_MOORINGS.iter().enumerate() {
            let s = dock(n);
            assert_eq!(
                (s.x, s.y, s.z),
                (f64::from(256 + x) + 0.5, 65.0, f64::from(z) + 0.5)
            );
        }
        assert_eq!(DOCK_SLOTS, 8);
        assert_eq!(
            dock(8).x.to_bits(),
            dock(0).x.to_bits(),
            "a ninth wraps round"
        );
    }

    /// The broken boat spawn: a party's members must never get the same dock slot, or
    /// their boats appear inside each other. These eight ids all fell on one slot of the old hash.
    #[test]
    fn the_members_of_a_party_never_share_a_dock_slot() {
        let party: [Id; 8] = [1, 25, 49, 73, 97, 121, 145, 169];
        let spots: std::collections::HashSet<(i64, i64)> = party
            .iter()
            .map(|id| {
                let s = dock(slot_of(&party, *id));
                #[allow(clippy::cast_possible_truncation)]
                ((s.x * 10.0) as i64, (s.z * 10.0) as i64)
            })
            .collect();
        assert_eq!(spots.len(), party.len());
        assert_eq!(
            slot_of(&party, 25),
            slot_of(&party, 25),
            "the same every time"
        );
        assert_eq!(slot_of(&[], 25), 0, "alone: the first slot");
    }

    /// A party sent back to a checkpoint gets one boat place per member, each on the
    /// level's water with room for a boat, none inside another, on the party's side of its gates.
    #[test]
    fn a_partys_boats_by_a_checkpoint_stand_apart() {
        let maps = geom::l37();
        for progress in 1..=3 {
            let spots: Vec<Spot> = (0..8).map(|slot| recovery(slot, progress)).collect();
            for (i, a) in spots.iter().enumerate() {
                #[allow(clippy::cast_possible_truncation)]
                let (x, z) = (a.x.floor() as i32, a.z.floor() as i32);
                assert!(boat_water(x, z), "valve {progress}, slot {i}: {x},{z}");
                assert!(
                    maps.required_valves(x - 256, z) <= progress,
                    "valve {progress}, slot {i}: behind a gate"
                );
                for b in &spots[i + 1..] {
                    let d = (a.x - b.x).abs().max((a.z - b.z).abs());
                    assert!(d >= 2.0, "valve {progress}: {a:?} and {b:?}");
                }
            }
        }
    }

    /// Every slot is a place of its own.
    #[test]
    fn the_dock_spreads_the_players() {
        let spots: std::collections::HashSet<(i64, i64)> = (0..DOCK_SLOTS)
            .map(|n| {
                let s = dock(n);
                #[allow(clippy::cast_possible_truncation)]
                ((s.x * 10.0) as i64, (s.z * 10.0) as i64)
            })
            .collect();
        assert_eq!(spots.len(), DOCK_SLOTS);
    }

    /// Before the first valve the boat comes back to the dock, after it on the water by the
    /// party's checkpoint (`geom::L37_CHECKPOINTS`), and after valve 3 by valve 3.
    #[test]
    fn a_boat_comes_back_by_the_checkpoint() {
        assert_eq!(recovery(3, 0).x.to_bits(), dock(3).x.to_bits());
        for progress in 1..=3 {
            let (cx, cz) = geom::L37_CHECKPOINTS[usize::try_from(progress).unwrap()];
            let r = recovery(0, progress);
            let d = (r.x - f64::from(256 + cx)).abs() + (r.z - f64::from(cz)).abs();
            assert!(
                d <= 12.0,
                "valve {progress}: {r:?} is {d} from its checkpoint"
            );
        }
        let v1 = recovery(0, 1);
        assert_eq!((v1.x, v1.z), PIN_V1);
        let v3 = recovery(0, 3);
        assert_eq!((v3.x, v3.z), PIN_V3);
        let v5 = recovery(0, 5);
        assert_eq!((v5.x, v5.z), (v3.x, v3.z), "no dirty water after valve 3");
    }

    /// A member who arrives after his party pulled every valve gets his boat at the dock, where the
    /// dirty water still lies ahead of him; one who lost his boat out of view gets it by the checkpoint.
    #[test]
    fn a_late_member_starts_at_the_dock() {
        let [first, _] = places(3, 5, true);
        assert_eq!(first.x.to_bits(), dock(3).x.to_bits());
        let [first, second] = places(0, 2, false);
        assert_eq!((first.x, first.z), (recovery(0, 2).x, recovery(0, 2).z));
        assert_eq!(second.x.to_bits(), dock(0).x.to_bits());
    }

    /// The order of refusals: the level, the water, the area, the dirty water, one boat.
    #[test]
    fn placing_the_stored_boat() {
        let clean = (256 + 40, 64, 27);
        let dirty = (256 + 90, 64, 45);
        let dry = (256 + 15, 64, 20);
        let key = |k| Place::Refuse(k);
        assert_eq!(
            place(false, Some(clean), false),
            key("backrooms.l37.boat_level_only")
        );
        assert_eq!(
            place(true, None, false),
            key("backrooms.l37.boat_normal_water")
        );
        assert_eq!(
            place(true, Some(dry), false),
            key("backrooms.l37.boat_invalid_area")
        );
        assert_eq!(place(true, Some(dirty), false), Place::Dirty);
        assert_eq!(
            place(true, Some(clean), true),
            key("backrooms.l37.boat_already_active")
        );
        assert_eq!(place(true, Some(clean), false), Place::Spawn);
    }

    /// Only the owner enters his boat; a mob or another player does not, and a vehicle that is not
    /// one of the game's is none of this rule's business.
    #[test]
    fn only_the_owner_enters_his_boat() {
        assert!(may_enter(Some(1), Some(1)));
        assert!(!may_enter(Some(1), Some(2)), "a party member");
        assert!(!may_enter(Some(1), None), "a mob");
        assert!(may_enter(None, Some(2)), "not the game's boat");
    }

    /// A boat is never stored over dirty water, where its owner would be left swimming.
    #[test]
    fn storing_is_refused_over_dirty_water() {
        assert!(!may_store(256 + 90, 65, 45), "the boat sits on the surface");
        assert!(!may_store(256 + 90, 64, 45));
        assert!(may_store(256 + 40, 65, 27));
    }
}

//! The Creator Kit's adapter: the shared types between the game and `creator-kit`. The
//! game keeps its own catalogs and its `%name%` texts in all four languages; it shows no kit text.
//!
//! - **Ids:** the game's [`Id`] and the kit's [`PlayerId`] are the same 128 bits of a UUID.
//! - **Spots:** [`geom::Spot`] and the kit's [`checkpoints::Spot`] carry the same position, yaw
//!   and pitch.
//! - **Stop starts:** [`stop_spawns`] is the keyed checkpoint projection: where each stop of the
//!   path starts. It is only a lookup; the game's own gates decide who may enter a stop, and the
//!   vanilla respawn location is not a checkpoint.
//! - **Checkpoints:** [`checkpoint_spot`] reads each stop's checkpoints from the map's
//!   tables; the game keeps which one a party reached (`game::Game::checkpoint_index`).

use std::sync::LazyLock;

pub use creator_kit::PlayerId;
pub use creator_kit::checkpoints::{self, StageSpawns};

use creator_kit::props::{EntityId, Props};
use creator_kit::sdk::props::Handles;
use strawberry_plugin_api::{Entity, EntityType, World};

use crate::data::Id;
use crate::geom::{self, Level, Section};
use crate::spectate::Stop;

/// The game's player id is the kit's.
const _: fn(Id) -> PlayerId = |id| id;

impl From<geom::Spot> for checkpoints::Spot {
    fn from(s: geom::Spot) -> Self {
        Self::at(s.x, s.y, s.z).facing(s.yaw, s.pitch)
    }
}

impl From<checkpoints::Spot> for geom::Spot {
    fn from(s: checkpoints::Spot) -> Self {
        let (x, y, z) = s.pos;
        Self {
            x,
            y,
            z,
            yaw: s.yaw,
            pitch: s.pitch,
        }
    }
}

/// Every stop of the path, in the story's order.
pub const STOPS: [Stop; 5] = [
    Stop::Level(Level::L0),
    Stop::Section(Section::EchoMaze),
    Stop::Level(Level::L37),
    Stop::Level(Level::L4),
    Stop::Level(Level::L188),
];

static STOP_SPAWNS: LazyLock<StageSpawns<Stop>> = LazyLock::new(|| {
    StageSpawns::new(
        STOPS
            .into_iter()
            .map(|stop| {
                let spot = match stop {
                    Stop::Level(level) => geom::level_spawn(level),
                    Stop::Section(section) => section.entry(),
                };
                (stop, spot.into())
            })
            .collect(),
    )
});

/// Where each stop starts (the kit's keyed stage spawns, built once).
#[must_use]
pub fn stop_spawns() -> &'static StageSpawns<Stop> {
    &STOP_SPAWNS
}

/// Where `stop` starts.
#[must_use]
pub fn stop_start(stop: Stop) -> geom::Spot {
    stop_spawns()
        .spot(stop)
        .map_or_else(|| geom::level_spawn(Level::L0), geom::Spot::from)
}

// ------------------------------------------------------------------ checkpoints

/// The checkpoints of `stop`, in the map's order, as feet blocks (world): the respawn and
/// `/continue` places. They are the map's tables: Level 37's `geom::L37_CHECKPOINTS` (the first
/// room's deck, then the dry block in front of each valve), Level 4's `geom::L4_CHECKPOINTS` (the
/// lift lobby, the stair's foot, the skywalk lobby), the city's `build::level188::CHECKPOINTS`
/// (the end of the skywalk, the arrival tower's ground door, the end of the west hall, the four
/// rooms with a cord). Level 0 (the landing room, `geom::level0_spawn_chamber`) and the Echo Maze
/// (its entry) have one: their start.
fn checkpoint_blocks(stop: Stop) -> Vec<(i32, i32, i32)> {
    match stop {
        Stop::Level(Level::L37) => geom::L37_CHECKPOINTS
            .iter()
            .map(|&(x, z)| {
                (
                    Level::L37.min_x() + x,
                    geom::FLOOR_Y + 1,
                    Level::L37.min_z() + z,
                )
            })
            .collect(),
        Stop::Level(Level::L4) => geom::L4_CHECKPOINTS
            .iter()
            .map(|&c| geom::l4_world(c))
            .collect(),
        Stop::Level(Level::L188) => crate::build::level188::CHECKPOINTS.to_vec(),
        Stop::Level(Level::L0) | Stop::Section(_) => Vec::new(),
    }
}

/// How many checkpoints `stop` has (at least one: its start).
#[must_use]
pub fn checkpoint_count(stop: Stop) -> usize {
    checkpoint_blocks(stop).len().max(1)
}

/// The place of checkpoint `index` of `stop` (the last one past the end): the middle of its feet
/// block, facing the way the stop's start faces. A stop without a table has its start.
#[must_use]
pub fn checkpoint_spot(stop: Stop, index: usize) -> geom::Spot {
    let start = stop_start(stop);
    let blocks = checkpoint_blocks(stop);
    let Some(&(x, y, z)) = blocks.get(index.min(blocks.len().saturating_sub(1))) else {
        return start;
    };
    geom::Spot {
        x: f64::from(x) + 0.5,
        y: f64::from(y),
        z: f64::from(z) + 0.5,
        ..start
    }
}

/// How near (in blocks, each way, on the same storey) a player's feet must come to a checkpoint
/// that is reached on foot.
pub const CHECKPOINT_REACH: i32 = 1;

/// The checkpoint of `stop` reached on foot by feet in `block`, if any: only the city's. Level
/// 37's follow its valves and Level 4's the doors the game opens (its exit's lobby, the skywalk
/// lobby), since a block near them may lie behind a wall a party has not passed yet.
#[must_use]
pub fn checkpoint_at(stop: Stop, (bx, by, bz): (i32, i32, i32)) -> Option<usize> {
    if stop != Stop::Level(Level::L188) {
        return None;
    }
    checkpoint_blocks(stop).iter().position(|&(x, y, z)| {
        (bx - x).abs() <= CHECKPOINT_REACH
            && (bz - z).abs() <= CHECKPOINT_REACH
            && (by - y).abs() <= 1
    })
}

/// The game's transient props (Level 37's boats, the stalkers): the kit's [`Props`] and entity
/// [`Handles`]. Each is spawned not persistent and tagged with this run of the script
/// (`creator_kit:prop`), registered under the kit's cap; the vehicle, mob and visibility settings
/// stay the game's (`setup`). Chunk-saved decorations are not props.
pub struct Entities {
    props: Props<Id>,
    handles: Handles,
    run: String,
}

/// The script's name in a prop's tag.
pub const SCRIPT: &str = "backrooms-demo";

impl Entities {
    /// This run's props (`run`: new at each start of the script).
    #[must_use]
    pub fn new(run: String) -> Self {
        Self {
            props: Props::default(),
            handles: Handles::default(),
            run,
        }
    }

    /// Spawns `kind` at `pos` in `world` for `owner`: not persistent, tagged with this run,
    /// `setup` before anyone sees it. The prop and the entity's network id; none past the cap.
    pub fn spawn(
        &mut self,
        world: &World,
        kind: EntityType,
        pos: (f64, f64, f64),
        owner: Id,
        now: u64,
        setup: impl FnOnce(&Entity),
    ) -> Option<(EntityId, i32)> {
        let prop = self.handles.spawn_tracked(
            &mut self.props,
            world,
            kind,
            pos,
            (SCRIPT, &self.run),
            owner,
            None,
            now,
            setup,
        )?;
        let network = self
            .handles
            .get(prop)
            .map_or(-1, |e| i32::try_from(e.get_id()).unwrap_or(-1));
        Some((prop, network))
    }

    /// The entity of a live prop.
    #[must_use]
    pub fn get(&self, prop: EntityId) -> Option<&Entity> {
        self.handles.get(prop)
    }

    /// Removes a prop from the world.
    pub fn remove(&mut self, prop: EntityId) {
        self.handles.remove(&[prop]);
        self.props.forget(prop);
    }

    /// The server dropped a prop by itself (it left with its chunk): its handle goes.
    pub fn forget(&mut self, prop: EntityId) {
        self.handles.forget(prop);
        self.props.forget(prop);
    }

    /// Sweeps a batch of the world's entities of one kind: an older run's props, this run's
    /// untracked ones and what an older version tagged `legacy` (`backrooms_demo:<legacy>`) go;
    /// another script's and untagged entities stay. How many went.
    pub fn reconcile(&self, entities: Vec<Entity>, legacy: &str) -> u32 {
        let removed = self.handles.reconcile(
            entities,
            (SCRIPT, &self.run),
            &|e| e.has_custom_data(crate::game::host::NAMESPACE, legacy),
            usize::MAX,
        );
        u32::try_from(removed).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The projection gives each stop exactly the start the game used before: position, yaw and
    /// pitch, bit for bit.
    #[test]
    fn every_stop_starts_where_it_started_before() {
        for stop in STOPS {
            let before = match stop {
                Stop::Level(level) => geom::level_spawn(level),
                Stop::Section(section) => section.entry(),
            };
            let now = stop_start(stop);
            assert_eq!(now.x.to_bits(), before.x.to_bits(), "{stop:?}");
            assert_eq!(now.y.to_bits(), before.y.to_bits(), "{stop:?}");
            assert_eq!(now.z.to_bits(), before.z.to_bits(), "{stop:?}");
            assert_eq!(now.yaw.to_bits(), before.yaw.to_bits(), "{stop:?}");
            assert_eq!(now.pitch.to_bits(), before.pitch.to_bits(), "{stop:?}");
        }
    }

    /// Every stop of the path is in the projection once, in the story's order.
    #[test]
    fn the_stops_are_the_story_in_order() {
        let mut stop = Stop::Level(Level::L0);
        for (i, expected) in STOPS.iter().enumerate() {
            assert_eq!(stop, *expected, "stop {i}");
            if let crate::spectate::Next::Stop(next) = stop.next() {
                stop = next;
            }
        }
        for s in STOPS {
            assert!(stop_spawns().spot(s).is_some(), "{s:?}");
        }
    }

    /// Every stop's checkpoints are the map's tables, in their order; a stop without a
    /// table has one, its start; an index past the end is the last.
    #[test]
    fn the_checkpoints_are_the_maps_tables() {
        let feet = |s: geom::Spot| ((s.x - 0.5) as i32, s.y as i32, (s.z - 0.5) as i32);
        let l37 = Stop::Level(Level::L37);
        assert_eq!(checkpoint_count(l37), 6);
        assert_eq!(
            checkpoint_spot(l37, 0),
            geom::level_spawn(Level::L37),
            "the deck"
        );
        for (i, (x, z)) in geom::L37_CHECKPOINTS.into_iter().enumerate() {
            let s = checkpoint_spot(l37, i);
            assert_eq!(
                feet(s),
                (
                    Level::L37.min_x() + x,
                    geom::FLOOR_Y + 1,
                    Level::L37.min_z() + z
                )
            );
        }
        let l4 = Stop::Level(Level::L4);
        assert_eq!(checkpoint_count(l4), 3);
        for (i, c) in geom::L4_CHECKPOINTS.into_iter().enumerate() {
            assert_eq!(feet(checkpoint_spot(l4, i)), geom::l4_world(c));
        }
        let foot = crate::level4::stair_foot(0.0, 0.0);
        let s = checkpoint_spot(l4, 1);
        assert_eq!(
            (s.x, s.y, s.z),
            (foot.x, foot.y, foot.z),
            "the stair's foot"
        );
        let city = Stop::Level(Level::L188);
        assert_eq!(checkpoint_count(city), 7);
        for (i, c) in crate::build::level188::CHECKPOINTS.into_iter().enumerate() {
            assert_eq!(feet(checkpoint_spot(city, i)), c);
        }
        assert_eq!(checkpoint_spot(city, 99), checkpoint_spot(city, 6));
        for stop in [Stop::Level(Level::L0), Stop::Section(Section::EchoMaze)] {
            assert_eq!(checkpoint_count(stop), 1);
            assert_eq!(checkpoint_spot(stop, 0), stop_start(stop));
            assert_eq!(checkpoint_spot(stop, 3), stop_start(stop));
        }
        for stop in STOPS {
            let start = stop_start(stop);
            let s = checkpoint_spot(stop, 0);
            assert_eq!(
                (s.yaw, s.pitch),
                (start.yaw, start.pitch),
                "{stop:?} faces its way in"
            );
        }
    }

    /// Only the city's checkpoints are reached on foot, on their block or one beside it,
    /// on the same storey; Level 37's follow its valves and Level 4's its doors.
    #[test]
    fn only_the_citys_checkpoints_are_reached_on_foot() {
        let city = Stop::Level(Level::L188);
        for (i, (x, y, z)) in crate::build::level188::CHECKPOINTS.into_iter().enumerate() {
            assert_eq!(checkpoint_at(city, (x, y, z)), Some(i));
            assert_eq!(checkpoint_at(city, (x + 1, y, z - 1)), Some(i));
            assert_eq!(checkpoint_at(city, (x + 2, y, z)), None);
            assert_eq!(checkpoint_at(city, (x, y + 4, z)), None, "another storey");
        }
        for stop in [Stop::Level(Level::L37), Stop::Level(Level::L4)] {
            let (x, y, z) = feet_of(checkpoint_spot(stop, 1));
            assert_eq!(checkpoint_at(stop, (x, y, z)), None, "{stop:?}");
        }
    }

    fn feet_of(s: geom::Spot) -> (i32, i32, i32) {
        (s.x.floor() as i32, s.y.floor() as i32, s.z.floor() as i32)
    }

    /// A spot crosses to the kit and back unchanged.
    #[test]
    fn a_spot_round_trips() {
        let s = geom::Spot {
            x: -176.2,
            y: 65.0,
            z: -80.5,
            yaw: 90.0,
            pitch: -12.5,
        };
        assert_eq!(geom::Spot::from(checkpoints::Spot::from(s)), s);
    }
}

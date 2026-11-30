//! The pack's own sounds of the gramophone and the blinds, each with the vanilla sound
//! that stands in for it on a client without the pack (one who refused it or failed to load it),
//! as the level loops do (`atmosphere::play_loop`).

use strawberry_plugin_api::Player;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::{Sound, SoundCategory};

use super::{Game, host};
use crate::ambience;
use crate::data::Id;

/// Level 188's gramophone tune: 64.8 s, made to loop.
pub const TUNE: &str = "backrooms_demo:gramophone";
/// Its loop on a client with the pack, in ticks.
pub const TUNE_TICKS: u64 = 1_296;
/// The tune winding down when the fourth cord is pulled: 5 s, played once.
pub const TUNE_STOP: &str = "backrooms_demo:gramophone_stop";
/// Blinds coming down: 2.2 s.
pub const BLINDS: &str = "backrooms_demo:blinds";

/// The tune's stand-in, a vanilla record, slowed a little as an old gramophone plays.
pub const TUNE_STAND_IN: Sound = Sound::MusicDiscFar;
pub const STAND_IN_PITCH: f32 = 0.9;
/// The record's length at [`STAND_IN_PITCH`] (174 s at its own pitch).
pub const STAND_IN_TICKS: u64 = 3_860;
/// The blinds' stand-in.
pub const BLINDS_STAND_IN: Sound = Sound::BlockBambooWoodTrapdoorClose;

/// Whether a player hears the pack's sounds or their stand-ins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ears {
    pub pack: bool,
}

impl Ears {
    /// `id`'s ears: the pack's sounds unless their client refused the pack.
    #[must_use]
    pub fn of(g: &Game, _: &Player, id: Id) -> Self {
        Self {
            pack: ambience::hears_the_pack(g.pack_answers.refused(id)),
        }
    }

    /// How long the tune he hears lasts before it plays again.
    #[must_use]
    pub const fn tune_ticks(self) -> u64 {
        if self.pack {
            TUNE_TICKS
        } else {
            STAND_IN_TICKS
        }
    }

    /// The tune at a gramophone (`spot`), in `category`; a volume over 1 carries it further.
    pub fn tune(self, p: &Player, spot: (f64, f64, f64), category: SoundCategory, volume: f32) {
        if self.pack {
            host::pack_sound_in(p, spot, TUNE, category, volume, 1.0);
        } else {
            host::sound_in(p, spot, TUNE_STAND_IN, category, volume, STAND_IN_PITCH);
        }
    }

    /// Stops the tune of `category`, both the pack's and the stand-in (his pack may have changed
    /// since it started).
    pub fn stop_tune(p: &Player, category: SoundCategory) {
        host::stop_pack_sound(p, TUNE, category);
        host::stop_sound(p, TUNE_STAND_IN, category);
    }

    /// Blinds coming down, heard where he stands.
    pub fn blinds(self, p: &Player, volume: f32, stand_in_pitch: f32) {
        if self.pack {
            host::pack_sound_in(
                p,
                p.get_position(),
                BLINDS,
                SoundCategory::Blocks,
                volume,
                1.0,
            );
        } else {
            host::sound_at(p, BLINDS_STAND_IN, volume, stand_in_pitch);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names are the pack's (its description, `pack/backrooms-demo-pack.json`), and the loop is
    /// the tune's 64.8 s.
    #[test]
    fn the_sounds_are_the_packs() {
        let pack = include_str!("../../pack/backrooms-demo-pack.json");
        for name in [TUNE, TUNE_STOP, BLINDS] {
            let short = name.strip_prefix("backrooms_demo:").unwrap();
            assert!(pack.contains(&format!("{{\"name\": \"{short}\"")), "{name}");
        }
        assert_eq!(TUNE_TICKS * 50, 64_800);
        let ears = |pack| Ears { pack };
        assert_eq!(ears(true).tune_ticks(), TUNE_TICKS);
        assert_eq!(ears(false).tune_ticks(), STAND_IN_TICKS);
    }
}

//! The crawl (`design/vents.md`, pure): shift on a vent's cover lays a player down, and
//! he stays down inside the duct. The map's table of vents is `build::vents`; this module decides
//! from it and the player's position on the server, never from his client.
//!
//! - **Where he is** ([`spot`]): on a cover when any part of his feet (a square 0.6 wide, as a
//!   player is) is over the cover's block at its height: on the trapdoor itself, or on the floor
//!   right beside it touching it, as he stands when he walks up to a vent; in a duct when any part
//!   of his feet is in one of its cells (the mouths included).
//! - **Shift** ([`Crawl::sneak`]): on a cover or in a mouth he lies down; lying on a cover, out of
//!   the duct, he stands up; anywhere else it is the normal sneak and nothing of this happens.
//! - **A move** ([`Crawl::moved`]): lying and neither in the duct nor on a cover of its vent, he
//!   stands up; lying and come onto a cover, the block above that cover is shown again (its
//!   chunk may have reached his client after he lay down).
//!
//! The pose is held by the server (`player.set-pose(swimming, fixed)`). A Java client picks its
//! own pose, and lies by itself only when something is above its head: so, as the SDK's
//! documentation of `set-pose` says, the lying player is shown a barrier one block above each
//! cover of his vent while he lies (to him alone; the world does not change), and the real block
//! again when he stands. Inside the duct its own ceiling keeps him lying.

use std::collections::HashMap;

use crate::build::vents::{self, Cell, VENTS, Vent};
use crate::data::Id;

/// Half the width of a player's feet (a player is 0.6 wide).
pub const HALF_WIDTH: f64 = 0.3;
/// How high above the cover's block his feet may be and he still stands on it: on the trapdoor
/// they are 3/16 above it, on the floor beside it 0; a jump is not standing.
pub const ON_COVER_HEIGHT: f64 = 0.5;
/// How often the line "Shift: crawl" is shown again while he stands on a cover (the action bar
/// fades after about 3 s).
pub const BAR_EVERY: u64 = 40;
/// How often the lying players are looked at again (still held, still alive, still at the vent).
pub const CHECK_EVERY: u64 = 10;
/// The line on his action bar while he stands on a cover.
pub const BAR_KEY: &str = "backrooms.vent.crawl";

/// Where a player's feet are, with regard to the vents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Over the cover of `end` (0 or 1) of the vent `vent` (an index of [`VENTS`]).
    Cover { vent: usize, end: usize },
    /// In the duct of the vent `vent`.
    Duct { vent: usize },
}

impl Spot {
    #[must_use]
    pub const fn vent(self) -> usize {
        match self {
            Self::Cover { vent, .. } | Self::Duct { vent } => vent,
        }
    }
}

fn index_of(v: &'static Vent) -> Option<usize> {
    VENTS.iter().position(|w| std::ptr::eq(w, v))
}

/// The blocks his feet's square covers at the height `y`.
fn under_feet((x, y, z): (f64, f64, f64)) -> impl Iterator<Item = Cell> {
    #[allow(clippy::cast_possible_truncation)]
    let span = |c: f64| {
        (
            (c - HALF_WIDTH).floor() as i32,
            (c + HALF_WIDTH).floor() as i32,
        )
    };
    #[allow(clippy::cast_possible_truncation)]
    let by = y.floor() as i32;
    let ((x0, x1), (z0, z1)) = (span(x), span(z));
    (x0..=x1).flat_map(move |bx| (z0..=z1).map(move |bz| (bx, by, bz)))
}

/// Where a player whose feet are at `pos` is: in a duct before on a cover, `None` elsewhere.
#[must_use]
pub fn spot(pos: (f64, f64, f64)) -> Option<Spot> {
    // A lying player's feet are at the duct's floor; a small lift (a step's rounding) stays in it.
    let duct = under_feet((pos.0, pos.1 + 0.01, pos.2))
        .find_map(|(x, y, z)| vents::duct_at(x, y, z).and_then(index_of));
    if let Some(vent) = duct {
        return Some(Spot::Duct { vent });
    }
    if pos.1 - pos.1.floor() >= ON_COVER_HEIGHT {
        return None;
    }
    under_feet(pos).find_map(|(x, y, z)| {
        let (v, e) = vents::cover_at(x, y, z)?;
        let vent = index_of(v)?;
        let end = v.ends.iter().position(|f| std::ptr::eq(f, e))?;
        Some(Spot::Cover { vent, end })
    })
}

/// The block shown as a barrier to a lying player above a cover: one block above the cover's
/// block, so its bottom is 13/16 above his feet on the trapdoor and 1 above them on the floor
/// beside it (the client lies under a block whose bottom is 0.6 to 1.5 above his feet).
#[must_use]
pub const fn above(cover: Cell) -> Cell {
    (cover.0, cover.1 + 1, cover.2)
}

/// The blocks shown as barriers to a player lying in the vent `vent`: above both its covers.
#[must_use]
pub fn barriers(vent: usize) -> [Cell; 2] {
    let ends = &VENTS[vent].ends;
    [above(ends[0].cover), above(ends[1].cover)]
}

/// What the game does for a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Lay him down and hold it; show him the barriers of `vent`.
    Lie { vent: usize },
    /// Let him stand where he has room (lying on where he has none, until he is out); show him
    /// the real blocks of `vent` again.
    Stand { vent: usize },
    /// Show him again the barrier above this cover of the vent he lies in.
    Show { block: Cell },
}

/// One lying player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lying {
    pub vent: usize,
    /// The cover he was last over (`None` in the duct or between).
    pub cover: Option<usize>,
}

/// Who lies in a vent and who stands on a cover.
#[derive(Debug, Default)]
pub struct Crawl {
    lying: HashMap<Id, Lying>,
    /// The players standing on a cover, not lying: the tick their line was last shown.
    on_cover: HashMap<Id, u64>,
}

impl Crawl {
    #[must_use]
    pub fn lying(&self, id: Id) -> Option<Lying> {
        self.lying.get(&id).copied()
    }

    /// He lies in a duct (not on a cover): the stalker does not catch him, the windows do not
    /// see him.
    #[must_use]
    pub fn in_duct(&self, id: Id, pos: (f64, f64, f64)) -> bool {
        self.lying.contains_key(&id) && matches!(spot(pos), Some(Spot::Duct { .. }))
    }

    /// The players who lie, for the tick's look at them.
    #[must_use]
    pub fn lying_ids(&self) -> Vec<Id> {
        self.lying.keys().copied().collect()
    }

    /// He pressed shift (not on release) with his feet at `pos`.
    #[must_use]
    pub fn sneak(&self, id: Id, pos: (f64, f64, f64)) -> Option<Act> {
        let here = spot(pos);
        match (self.lying.get(&id), here) {
            (Some(l), Some(Spot::Cover { vent, .. })) if vent == l.vent => {
                Some(Act::Stand { vent })
            }
            (Some(_), _) => None,
            (None, Some(Spot::Cover { vent, .. } | Spot::Duct { vent })) => Some(Act::Lie { vent }),
            (None, None) => None,
        }
    }

    /// He lies now (the pose was set), at `pos`.
    pub fn lay(&mut self, id: Id, vent: usize, pos: (f64, f64, f64)) {
        let cover = match spot(pos) {
            Some(Spot::Cover { vent: v, end }) if v == vent => Some(end),
            _ => None,
        };
        self.on_cover.remove(&id);
        self.lying.insert(id, Lying { vent, cover });
    }

    /// He stands again, or is gone: forgotten.
    pub fn forget(&mut self, id: Id) -> Option<Lying> {
        self.on_cover.remove(&id);
        self.lying.remove(&id)
    }

    /// He moved to `pos`. For a standing player only whether he is on a cover is kept (the line).
    pub fn moved(&mut self, id: Id, pos: (f64, f64, f64)) -> Option<Act> {
        let here = spot(pos);
        let Some(l) = self.lying.get_mut(&id) else {
            if matches!(here, Some(Spot::Cover { .. })) {
                self.on_cover.entry(id).or_insert(0);
            } else {
                self.on_cover.remove(&id);
            }
            return None;
        };
        match here {
            Some(Spot::Duct { vent }) if vent == l.vent => {
                l.cover = None;
                None
            }
            Some(Spot::Cover { vent, end }) if vent == l.vent => {
                let came = l.cover != Some(end);
                l.cover = Some(end);
                came.then(|| Act::Show {
                    block: above(VENTS[vent].ends[end].cover),
                })
            }
            _ => Some(Act::Stand { vent: l.vent }),
        }
    }

    /// The standing players on a cover whose line is due at `now` (marked as shown).
    pub fn bars_due(&mut self, now: u64) -> Vec<Id> {
        let mut due = Vec::new();
        for (id, at) in &mut self.on_cover {
            if *at == 0 || now >= *at + BAR_EVERY {
                *at = now.max(1);
                due.push(*id);
            }
        }
        due
    }

    /// The standing players on a cover.
    #[must_use]
    pub fn on_cover_ids(&self) -> Vec<Id> {
        self.on_cover.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The middle of a block's top face, with the feet `lift` above it.
    fn on(c: Cell, lift: f64) -> (f64, f64, f64) {
        (
            f64::from(c.0) + 0.5,
            f64::from(c.1) + lift,
            f64::from(c.2) + 0.5,
        )
    }

    /// On the trapdoor: 3/16 above its block's bottom.
    const TRAPDOOR: f64 = 3.0 / 16.0;

    fn every_end() -> impl Iterator<Item = (usize, usize)> {
        (0..VENTS.len()).flat_map(|v| (0..2).map(move |e| (v, e)))
    }

    #[test]
    fn on_the_trapdoor_of_every_cover_shift_lays_him_down() {
        for (v, e) in every_end() {
            let pos = on(VENTS[v].ends[e].cover, TRAPDOOR);
            assert_eq!(
                spot(pos),
                Some(Spot::Cover { vent: v, end: e }),
                "{}",
                VENTS[v].name
            );
            assert_eq!(Crawl::default().sneak(1, pos), Some(Act::Lie { vent: v }));
        }
    }

    /// Shift where he stands at a vent must work. He stands beside the trapdoor as often as on it:
    /// any part of his feet over it counts.
    #[test]
    fn beside_the_cover_touching_it_counts_and_a_step_further_does_not() {
        for (v, e) in every_end() {
            let end = VENTS[v].ends[e];
            let (cx, cy, cz) = end.cover;
            let (dx, dz) = (end.facing.dx(), end.facing.dz());
            // In front of the cover (away from the mouth) and to its sides, on the floor.
            let sides = [(dx, dz), (dz, dx), (-dz, -dx)];
            for (sx, sz) in sides {
                let edge =
                    |c: i32, s: i32| f64::from(c) + 0.5 + f64::from(s) * (0.5 + HALF_WIDTH - 0.05);
                let near = (edge(cx, sx), f64::from(cy), edge(cz, sz));
                assert_eq!(
                    spot(near),
                    Some(Spot::Cover { vent: v, end: e }),
                    "{} end {e}: touching from ({sx}, {sz})",
                    VENTS[v].name
                );
                let far = |c: i32, s: i32| f64::from(c) + 0.5 + f64::from(s) * 1.0;
                let away = (far(cx, sx), f64::from(cy), far(cz, sz));
                assert_eq!(spot(away), None, "{} end {e}: a block away", VENTS[v].name);
                assert_eq!(Crawl::default().sneak(1, away), None, "the normal sneak");
            }
        }
    }

    #[test]
    fn a_jump_over_the_cover_is_not_standing_on_it() {
        let c = VENTS[0].ends[0].cover;
        assert_eq!(spot(on(c, 0.9)), None);
        assert_eq!(Crawl::default().sneak(1, on(c, 0.9)), None);
    }

    #[test]
    fn in_a_mouth_shift_lays_him_down_too() {
        for (v, e) in every_end() {
            let pos = on(VENTS[v].ends[e].mouth, 0.0);
            assert_eq!(spot(pos), Some(Spot::Duct { vent: v }));
            assert_eq!(Crawl::default().sneak(1, pos), Some(Act::Lie { vent: v }));
        }
    }

    #[test]
    fn he_stays_down_through_the_whole_duct_and_stands_off_the_far_cover() {
        for (v, vent) in VENTS.iter().enumerate() {
            let mut c = Crawl::default();
            let start = on(vent.ends[0].cover, TRAPDOOR);
            c.lay(7, v, start);
            assert_eq!(
                c.lying(7),
                Some(Lying {
                    vent: v,
                    cover: Some(0)
                })
            );
            for cell in vent.cells() {
                let pos = on(cell, 0.0);
                assert_eq!(c.moved(7, pos), None, "{}: {cell:?}", vent.name);
                assert!(c.in_duct(7, pos));
                assert_eq!(c.sneak(7, pos), None, "shift in the duct changes nothing");
            }
            let far = vent.ends[1];
            assert_eq!(
                c.moved(7, on(far.cover, TRAPDOOR)),
                Some(Act::Show {
                    block: above(far.cover)
                }),
                "{}: the far cover's barrier is shown again",
                vent.name
            );
            assert_eq!(c.moved(7, on(far.cover, TRAPDOOR)), None, "once");
            assert!(!c.in_duct(7, on(far.cover, TRAPDOOR)));
            let off = (
                f64::from(far.cover.0 + 2 * far.facing.dx()) + 0.5,
                f64::from(far.cover.1),
                f64::from(far.cover.2 + 2 * far.facing.dz()) + 0.5,
            );
            assert_eq!(
                c.moved(7, off),
                Some(Act::Stand { vent: v }),
                "{}",
                vent.name
            );
        }
    }

    #[test]
    fn shift_again_on_a_cover_stands_him_up() {
        let mut c = Crawl::default();
        let pos = on(VENTS[2].ends[1].cover, TRAPDOOR);
        c.lay(3, 2, pos);
        assert_eq!(c.sneak(3, pos), Some(Act::Stand { vent: 2 }));
        assert_eq!(c.forget(3).map(|l| l.vent), Some(2));
        assert_eq!(c.lying(3), None);
    }

    #[test]
    fn the_barriers_are_above_the_two_covers_in_the_clients_lying_range() {
        for (v, vent) in VENTS.iter().enumerate() {
            let [a, b] = barriers(v);
            for (barrier, end) in [(a, vent.ends[0]), (b, vent.ends[1])] {
                assert_eq!(barrier, (end.cover.0, end.cover.1 + 1, end.cover.2));
                for feet in [TRAPDOOR, 0.0] {
                    let gap = 1.0 - feet;
                    assert!((0.6..1.5).contains(&gap), "{}: {gap}", vent.name);
                }
                // Not a duct cell, not the mouth's wall: the room's air over the cover.
                assert_eq!(
                    vents::duct_at(barrier.0, barrier.1, barrier.2).map(|w| w.name),
                    None
                );
            }
        }
    }

    /// The barrier only adds a ceiling the room does not have: above every cover the built world
    /// is open, so a player standing there has room, and the real block shown again is air.
    #[test]
    fn above_every_cover_the_built_world_is_open() {
        let template = crate::build::Template::build();
        for (v, vent) in VENTS.iter().enumerate() {
            for (x, y, z) in barriers(v) {
                let b = template.block_at(x, y, z);
                assert!(
                    crate::palette::passable(b),
                    "{}: ({x}, {y}, {z}) holds {b}",
                    vent.name
                );
            }
        }
    }

    #[test]
    fn the_line_shows_on_a_cover_and_again_every_two_seconds() {
        let mut c = Crawl::default();
        let pos = on(VENTS[0].ends[0].cover, TRAPDOOR);
        assert_eq!(c.moved(5, pos), None);
        assert_eq!(c.bars_due(100), vec![5]);
        assert!(c.bars_due(101).is_empty());
        assert_eq!(c.bars_due(100 + BAR_EVERY), vec![5]);
        assert_eq!(c.moved(5, on(VENTS[0].ends[0].cover, 2.0)), None);
        assert!(c.bars_due(1_000).is_empty(), "off the cover: no line");
        c.moved(5, pos);
        c.lay(5, 0, pos);
        assert!(c.bars_due(2_000).is_empty(), "lying: no line");
    }

    #[test]
    fn a_cover_faces_its_mouth() {
        // The table's promise the spot rule leans on: the cover is the block in front of the
        // mouth, at its height.
        for vent in &VENTS {
            for end in vent.ends {
                assert_eq!(
                    end.cover,
                    (
                        end.mouth.0 + end.facing.dx(),
                        end.mouth.1,
                        end.mouth.2 + end.facing.dz()
                    )
                );
            }
        }
    }
}

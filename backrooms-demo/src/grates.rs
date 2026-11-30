//! Level 37's grates and pulled valves (pure): what one party's clients see in the new part,
//! from the party's valve count.
//!
//! The world has air in the three grated doorways and unpowered levers at valves 4 and 5. Through
//! the fake-block layer ([`crate::fake_blocks`]) each party sees bars in a doorway until it has
//! the valves that open it, and its own valves 4 and 5 pulled once pulled. The gate lines refuse
//! the crossing on the server either way (`geom::blocked_gate`), so a client that missed the bars
//! sees an open doorway and is still stopped: the safe direction is "closed".

use crate::fake_blocks::Pos;
use crate::geom::{self, L37_GRATE_Y, L37_GRATES, Level};
use crate::palette::{IRON_BARS_EW, LEVER_ON_N, facing_offset};

/// One shown block: a position and the palette index shown there, or `None` for the world's.
pub type Shown = (Pos, Option<u8>);
/// A step of a lifting grate: its delay in ticks and what changes then.
pub type Step = (u64, Vec<Shown>);

/// Ticks between the rows of a lifting grate, bottom row first.
pub const ROW_TICKS: u64 = 3;

/// The valves whose lever stays pulled for the party (valves 1 to 3 keep the original game's look).
const SHOWN_PULLED: [(&str, i32); 2] = [("valve_4", 4), ("valve_5", 5)];

const fn world(x: i32, y: i32, z: i32) -> Pos {
    (x + Level::L37.min_x(), y, z + Level::L37.min_z())
}

/// Every bar of every grate, bottom row first within a grate, with the valves that open it.
fn bars() -> impl Iterator<Item = (Pos, i32, i32)> {
    L37_GRATES.into_iter().flat_map(|(x1, x2, z, valves)| {
        (L37_GRATE_Y.0..=L37_GRATE_Y.1)
            .flat_map(move |y| (x1..=x2).map(move |x| (world(x, y, z), valves, y)))
    })
}

/// The lever of a shown valve, its pulled palette index and the valve count that pulls it.
fn levers() -> impl Iterator<Item = (Pos, u8, i32)> {
    SHOWN_PULLED.into_iter().filter_map(|(id, valves)| {
        let (x, z, _, _) = geom::valve_anchor(id)?;
        let pulled = LEVER_ON_N + facing_offset(geom::valve_facing(id));
        Some((world(x, geom::FLOOR_Y + 2, z), pulled, valves))
    })
}

/// A party's whole fake state in the new part at `valves`: every position it can show fake,
/// with the palette index shown there or `None` for the world's block.
#[must_use]
pub fn view(valves: i32) -> Vec<Shown> {
    bars()
        .map(|(pos, need, _)| (pos, (valves < need).then_some(IRON_BARS_EW)))
        .chain(levers().map(|(pos, pulled, need)| (pos, (valves >= need).then_some(pulled))))
        .collect()
}

/// What the party sees change when its valve count becomes `valves`, over time, as
/// (delay in ticks, changes): the lever pulled at once, and the rows of each grate that count
/// opens, bottom first, [`ROW_TICKS`] apart. Empty for a count that opens nothing.
#[must_use]
pub fn opened(valves: i32) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut at = |delay: u64, change: Shown| match steps.iter_mut().find(|s| s.0 == delay) {
        Some(step) => step.1.push(change),
        None => steps.push((delay, vec![change])),
    };
    for (pos, pulled, need) in levers() {
        if need == valves {
            at(0, (pos, Some(pulled)));
        }
    }
    for (pos, need, y) in bars() {
        if need == valves {
            let row = u64::try_from(y - L37_GRATE_Y.0).unwrap_or(0);
            at(row * ROW_TICKS, (pos, None));
        }
    }
    steps.sort_by_key(|s| s.0);
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(view: &[Shown], what: u8) -> usize {
        view.iter().filter(|(_, s)| *s == Some(what)).count()
    }

    #[test]
    fn a_party_sees_bars_until_it_has_the_valves() {
        let v3 = view(3);
        assert_eq!(v3.len(), 33 + 2, "33 bars and 2 levers");
        assert_eq!(shown(&v3, IRON_BARS_EW), 33);
        assert!(
            v3.iter()
                .all(|(p, _)| geom::level_at(p.0, p.2) == Some(Level::L37))
        );
        let v4 = view(4);
        assert_eq!(shown(&v4, IRON_BARS_EW), 24, "D4's 9 bars are gone");
        assert!(
            v4.iter()
                .filter(|(p, _)| p.2 == 146)
                .all(|(_, s)| s.is_none())
        );
        assert_eq!(shown(&v4, LEVER_ON_N), 1, "valve 4 pulled (it faces north)");
        let v5 = view(5);
        assert_eq!(shown(&v5, IRON_BARS_EW), 0);
        assert_eq!(shown(&v5, LEVER_ON_N) + shown(&v5, LEVER_ON_N + 1), 2);
        assert_eq!(view(0), view(3), "valves 1 to 3 open no grate");
    }

    #[test]
    fn a_grate_lifts_row_by_row_bottom_first() {
        assert!(opened(3).is_empty());
        let four = opened(4);
        let delays: Vec<u64> = four.iter().map(|s| s.0).collect();
        assert_eq!(delays, vec![0, 3, 6]);
        assert_eq!(four[0].1.len(), 1 + 3, "the lever and D4's bottom row");
        assert!(four[0].1.iter().any(|c| c.1 == Some(LEVER_ON_N)));
        assert!(
            four[0]
                .1
                .iter()
                .filter(|c| c.1.is_none())
                .all(|c| c.0.1 == 65)
        );
        assert!(four[2].1.iter().all(|c| c.0.1 == 67 && c.1.is_none()));
        let five = opened(5);
        assert_eq!(
            five.iter().map(|s| s.1.len()).sum::<usize>(),
            1 + 9 + 15,
            "D5 and D6"
        );
        // Applying every step to the state at 4 gives the state at 5.
        let mut state = view(4);
        for (_, changes) in &five {
            for (pos, s) in changes {
                state.iter_mut().find(|c| c.0 == *pos).unwrap().1 = *s;
            }
        }
        assert_eq!(state, view(5));
    }
}

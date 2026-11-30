//! The Level 0 creature's own figure at run time: six item displays on seats the server
//! keeps with the Creaking, animated by the server's display rig. A Java member who has the pack
//! sees the figure and not the Creaking; Bedrock members, and a Java client that refused the pack,
//! see the Creaking as before. The rules (pieces, animations) are pure in `crate::creature`; the
//! Creaking still does everything it did.

use std::collections::HashSet;

use strawberry_plugin_api::display::{
    DisplayRig, ItemDisplayEntity, RigAnimation, RigKeyframe, RigTrack,
};
use strawberry_plugin_api::item_stack::ItemStack;
use strawberry_plugin_api::{Entity, PlayerEntityVisibilityExt, Server};

use super::{Area, Game, flow, host};
use crate::creature::{self as rules, MOTIONS, Motion, PIECES, SCALE};
use crate::data::Id;
use crate::edition::Edition;
use crate::geom::Level;

/// The figure is brought up to date this often.
pub const PERIOD: u64 = 5;
/// It walks while it moved this recently.
const STILL_AFTER: u64 = 10;

/// One creature's figure. Its seats go with the Creaking when it is removed.
pub struct Figure {
    seats: Vec<Entity>,
    rig: DisplayRig,
    viewers: HashSet<Id>,
    motion: Motion,
    strike_until: u64,
    last: (f64, f64, f64),
    moved_at: u64,
}

impl Figure {
    /// Whether `id` is shown the figure, and so not the Creaking.
    #[must_use]
    pub fn drawn_for(&self, id: Id) -> bool {
        self.viewers.contains(&id)
    }
}

fn animation(motion: Motion) -> RigAnimation {
    let ticks = rules::keyframes(motion);
    let frames: Vec<(u32, [rules::Placement; PIECES.len()])> = ticks
        .into_iter()
        .map(|t| (t, rules::placements(motion, t)))
        .collect();
    RigAnimation {
        name: motion.name().into(),
        length_ticks: motion.length(),
        tracks: (0..PIECES.len())
            .map(|i| RigTrack {
                piece: u32::try_from(i).unwrap_or(0),
                keyframes: frames
                    .iter()
                    .map(|(tick, p)| RigKeyframe {
                        tick: *tick,
                        transformation: host::transformation(
                            p[i].translation,
                            [SCALE; 3],
                            p[i].rotation,
                        ),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The pieces on their seats at the Creaking's feet, hidden from everyone, idling.
fn build(creaking: &Entity) -> Result<Figure, String> {
    let mut seats = Vec::with_capacity(PIECES.len());
    let made = pieces(creaking, &mut seats).and_then(|rig| {
        for motion in MOTIONS {
            rig.add_animation(&animation(motion))?;
        }
        rig.play(Motion::Idle.name(), Motion::Idle.looped())?;
        Ok(rig)
    });
    match made {
        Ok(rig) => Ok(Figure {
            seats,
            rig,
            viewers: HashSet::new(),
            motion: Motion::Idle,
            strike_until: 0,
            last: creaking.get_position(),
            moved_at: 0,
        }),
        Err(e) => {
            for seat in &seats {
                seat.remove();
            }
            Err(e)
        }
    }
}

fn pieces(creaking: &Entity, seats: &mut Vec<Entity>) -> Result<DisplayRig, String> {
    let rest = rules::placements(Motion::Idle, 0);
    let mut displays = Vec::with_capacity(PIECES.len());
    for (piece, at) in PIECES.iter().zip(rest) {
        let seat = creaking.add_seat((0.0, 0.0, 0.0))?;
        seat.set_visible_by_default(false);
        let item = ItemDisplayEntity::from_entity(&seat);
        seats.push(seat);
        let item = item.ok_or("the seat is no item display")?;
        let stack = ItemStack::new("minecraft:paper", 1);
        host::set_look(&stack, piece.model);
        item.set_item(Some(stack));
        let display = item.get_display();
        display.set_transformation(host::transformation(at.translation, [SCALE; 3], at.rotation));
        displays.push(display);
    }
    DisplayRig::create(&displays.iter().collect::<Vec<_>>())
}

/// Who is to see the figure of `owner`'s creature: his party's Java members in Level 0 who did not
/// refuse the pack.
fn viewers(g: &Game, owner: Id) -> HashSet<Id> {
    g.parties
        .session_members(owner)
        .into_iter()
        .filter(|m| {
            g.online
                .get(m)
                .is_some_and(|o| o.area == Area::Level(Level::L0))
                && g.edition(*m) == Edition::Java
                && !g.pack_answers.refused(*m)
        })
        .collect()
}

/// Every [`PERIOD`] ticks: each creature's figure is made, shown to who sees it, and does what the
/// creature does.
pub fn tick(g: &mut Game, server: &Server) {
    let owners: Vec<Id> = g.stalkers.by_owner.keys().copied().collect();
    for owner in owners {
        sync(g, server, owner);
    }
}

fn sync(g: &mut Game, server: &Server, owner: Id) {
    let want = viewers(g, owner);
    let hunting = g.stalkers.hunting(owner);
    let now = g.tick;
    let Some(s) = g.stalkers.by_owner.get_mut(&owner) else {
        return;
    };
    let Some(creaking) = g.entities.get(s.prop) else {
        return;
    };
    if s.figure.is_none() {
        if s.figure_failed || want.is_empty() {
            return;
        }
        match build(creaking) {
            Ok(figure) => s.figure = Some(figure),
            Err(e) => {
                // The Creaking stays everyone's look.
                s.figure_failed = true;
                host::log_error(&format!("Backrooms Demo: the creature's figure: {e}"));
                return;
            }
        }
    }
    let Some(figure) = s.figure.as_mut() else {
        return;
    };
    for m in want.difference(&figure.viewers) {
        if let Some(p) = flow::player(server, *m) {
            for seat in &figure.seats {
                p.show(seat);
            }
            p.hide(creaking);
            s.shown.remove(m);
        }
    }
    for m in figure.viewers.difference(&want) {
        if let Some(p) = flow::player(server, *m) {
            for seat in &figure.seats {
                p.hide(seat);
            }
        }
    }
    figure.viewers = want;
    let at = creaking.get_position();
    let (dx, dy, dz) = (at.0 - figure.last.0, at.1 - figure.last.1, at.2 - figure.last.2);
    if dx * dx + dy * dy + dz * dz > 0.002 {
        figure.moved_at = now;
        figure.last = at;
    }
    let motion = if now < figure.strike_until {
        Motion::Strike
    } else if hunting {
        Motion::Chase
    } else if figure.moved_at > 0 && now - figure.moved_at <= STILL_AFTER {
        Motion::Walk
    } else {
        Motion::Idle
    };
    play(figure, motion);
}

fn play(figure: &mut Figure, motion: Motion) {
    if figure.motion == motion {
        return;
    }
    match figure.rig.play(motion.name(), motion.looped()) {
        Ok(()) => figure.motion = motion,
        Err(e) => host::log_error(&format!("Backrooms Demo: the creature's {}: {e}", motion.name())),
    }
}

/// Its blow lands: it strikes.
pub fn strike(g: &mut Game, owner: Id) {
    let now = g.tick;
    if let Some(figure) = g
        .stalkers
        .by_owner
        .get_mut(&owner)
        .and_then(|s| s.figure.as_mut())
    {
        figure.strike_until = now + u64::from(Motion::Strike.length());
        play(figure, Motion::Strike);
    }
}

#[cfg(test)]
mod tests {
    /// The pieces are hidden until shown, and only Java members with the pack get them.
    #[test]
    fn the_figure_is_for_java_members_with_the_pack() {
        let code = include_str!("creature.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        assert!(code.contains("seat.set_visible_by_default(false);"));
        assert!(code.contains("g.edition(*m) == Edition::Java"));
        assert!(code.contains("!g.pack_answers.refused(*m)"));
        assert!(code.contains("p.hide(creaking);"));
        let stalker = include_str!("stalker.rs");
        assert!(stalker.contains("drawn_for(m)"), "the Creaking is not shown to them");
    }
}

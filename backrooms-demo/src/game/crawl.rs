//! The crawl's run-time side. The rules are pure in `crate::crawl`; this module makes
//! the host calls.
//!
//! - **Shift** (`player-toggle-sneak-event`, on press only): one host call (his position), the
//!   table's lookups; on a cover or in a mouth, `set-pose(swimming, fixed)`, the two barriers above
//!   his vent's covers shown to him (one `send-block-change` each) and a soft knock of sheet metal.
//! - **A move**: the table's lookups only; a lying player who is out of the duct and off its
//!   covers stands (`set-pose(standing)`, or `swimming` without the hold where he has no room, and
//!   the real blocks shown again).
//! - **Each tick**: the line "Shift: crawl" for the players standing on a cover, every 2 s.
//!   Every 10 ticks, for each lying player only: whether he is still online, playing and held
//!   (`has-fixed-pose`), and where he is (`get-position`), so a teleport or a death ends his crawl.
//!
//! Nothing of this is saved. A script reload finds a lying player through [`taken_in`]: still held
//! at a vent, he lies on; held anywhere else, he is let stand.

use strawberry_plugin_api::common::EntityPose;
use strawberry_plugin_api::wit::strawberry::plugin::common::BlockPos;
use strawberry_plugin_api::wit::strawberry::plugin::sounds::Sound;
use strawberry_plugin_api::{Player, Server};

use super::{Game, flow, host, world_state};
use crate::build::vents::Cell;
use crate::crawl::{self, Act, BAR_KEY, CHECK_EVERY};
use crate::data::Id;
use crate::palette::BARRIER;

/// Whether the game plays him: online, alive, not watching, not on his way somewhere.
fn playing(g: &Game, id: Id) -> bool {
    g.online
        .get(&id)
        .is_some_and(|o| !o.dead && !o.teleport_pending)
        && !g.spectators.is_spectating(id)
        && !g.fallen.contains_key(&id)
}

/// He pressed (`sneaking`) or released shift.
pub fn sneaked(g: &mut Game, p: &Player, id: Id, sneaking: bool) {
    if !sneaking || !playing(g, id) {
        return;
    }
    let pos = p.get_position();
    match g.crawl.sneak(id, pos) {
        Some(Act::Lie { vent }) => lie(g, p, id, vent, pos),
        Some(Act::Stand { vent }) => stand(g, p, id, vent),
        _ => {}
    }
}

/// He moved to `to` (the move handler, for a player the game plays).
pub fn moved(g: &mut Game, p: &Player, id: Id, to: (f64, f64, f64)) {
    match g.crawl.moved(id, to) {
        Some(Act::Stand { vent }) => stand(g, p, id, vent),
        Some(Act::Show { block }) => show(g, p, id, &[block], true),
        _ => {}
    }
}

/// One game tick: the lines due, and every 10 ticks the lying players.
pub fn tick(g: &mut Game, server: &Server) {
    let now = g.tick;
    for id in g.crawl.bars_due(now) {
        if let (Some(p), Some(lang)) = (flow::player(server, id), g.online.get(&id).map(|o| o.lang))
        {
            host::bar_text(&p, lang, BAR_KEY, &[]);
        }
    }
    if !now.is_multiple_of(CHECK_EVERY) {
        return;
    }
    let gone: Vec<Id> = g
        .crawl
        .on_cover_ids()
        .into_iter()
        .filter(|id| !playing(g, *id))
        .collect();
    for id in gone {
        g.crawl.forget(id);
    }
    for id in g.crawl.lying_ids() {
        let Some(p) = flow::player(server, id) else {
            g.crawl.forget(id);
            continue;
        };
        let Some(l) = g.crawl.lying(id) else {
            continue;
        };
        if !p.has_fixed_pose() {
            // His hold ended without us (a death): only the blocks are shown again.
            g.crawl.forget(id);
            show(g, &p, id, &crawl::barriers(l.vent), false);
        } else if !playing(g, id) {
            stand(g, &p, id, l.vent);
        } else {
            moved(g, &p, id, p.get_position());
        }
    }
}

/// The game took in a player who was online before it loaded (a script reload): a hold left
/// from before at a vent goes on, any other hold ends.
pub fn taken_in(g: &mut Game, p: &Player, id: Id) {
    if !p.has_fixed_pose() {
        return;
    }
    let pos = p.get_position();
    match crawl::spot(pos) {
        Some(at) => {
            g.crawl.lay(id, at.vent(), pos);
            show(g, p, id, &crawl::barriers(at.vent()), true);
        }
        None => {
            if p.set_pose(EntityPose::Standing, false).is_err() {
                let _ = p.set_pose(EntityPose::Swimming, false);
            }
        }
    }
}

/// Lays him down and holds it; he sees the barriers above his vent's covers.
fn lie(g: &mut Game, p: &Player, id: Id, vent: usize, pos: (f64, f64, f64)) {
    if let Err(e) = p.set_pose(EntityPose::Swimming, true) {
        host::log_error(&format!(
            "Backrooms Demo: the crawl could not lay a player down: {e}"
        ));
        return;
    }
    g.crawl.lay(id, vent, pos);
    show(g, p, id, &crawl::barriers(vent), true);
    host::sound_at(p, Sound::BlockIronTrapdoorClose, 0.35, 0.6);
}

/// Lets him stand where he has room (lying on where he has none, as the game keeps anyone in a
/// gap one block high), and shows him the real blocks again.
fn stand(g: &mut Game, p: &Player, id: Id, vent: usize) {
    g.crawl.forget(id);
    if p.set_pose(EntityPose::Standing, false).is_err() {
        let _ = p.set_pose(EntityPose::Swimming, false);
    }
    show(g, p, id, &crawl::barriers(vent), false);
}

/// Shows him a barrier at each block, or what his party sees there.
fn show(g: &Game, p: &Player, id: Id, blocks: &[Cell], barrier: bool) {
    for &(x, y, z) in blocks {
        let state = if barrier {
            g.states.get(usize::from(BARRIER)).copied().unwrap_or(0)
        } else {
            g.fake_view(id)
                .and_then(|v| g.fake.get(&v, (x, y, z)))
                .unwrap_or_else(|| world_state(&g.template, &g.states, x, y, z))
        };
        p.send_block_change(BlockPos { x, y, z }, state);
    }
}

#[cfg(test)]
mod tests {
    /// The stalker of Level 0 does not catch a player lying in a duct (`design/vents.md`).
    #[test]
    fn the_stalker_does_not_catch_a_player_lying_in_a_duct() {
        let stalker = include_str!("stalker.rs");
        let stalker = stalker.split("#[cfg(test)]").next().unwrap();
        assert!(stalker.contains("if d2 <= KILL_D2 && !g.crawl.in_duct(id, owner) {"));
        assert_eq!(
            stalker.matches("catch_owner(g, server, &p, id);").count(),
            1
        );
    }

    /// Shift is looked at after the sneak, on its press only, and a move of a player the game
    /// plays tells the crawl where he is.
    #[test]
    fn shift_and_moves_reach_the_crawl() {
        let events = include_str!("events.rs");
        assert!(events.contains(
            "register_event_handler_with_options::<PlayerToggleSneakEvent, _>(\n        Sneak,\n        options(Monitor, false, Allow),"
        ));
        assert!(events.contains("if event.cancelled || !event.is_sneaking {"));
        assert!(events.contains("super::crawl::moved(g, &event.player, id, (tx, ty, tz));"));
        assert!(include_str!("mod.rs").contains("crawl::tick,"));
    }
}

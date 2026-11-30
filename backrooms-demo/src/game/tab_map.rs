//! The map on Tab in the game: a player holding Tab sees, above the player list, the map
//! of the level he is in, with only the cells he has stood in drawn and the rest black.
//!
//! - **His arrow**: over his own cell, pointing the way he looks, in eight ways of 45°,
//!   like a vanilla map's player marker (`tab_map_font`).
//! - **When it is sent:** on a move or a turn, only when he enters another cell (his arrow moves
//!   with him), looks past the edge of another way (`tab_map::Maps::turn`, 5° of slack so a look
//!   held on an edge does not flip it), or is in another level than the map shows
//!   (`tab_map::Maps::update`); taken away when he is in no level (the office, the Echo Maze) and
//!   when he leaves the game (a quit, the way back to the lobby). Nothing per tick. A header of a
//!   whole open level is a few kilobytes, sent at most once per 8 blocks walked or per 45° turned.
//! - **What it is:** one header, built from the pack's own fonts (`tab_map_font`); the footer
//!   stays empty. The player list and its names are not touched.
//! - **Java only:** a Bedrock player's list has no header, so nothing is sent to him.
//! - **The run:** a join starts with nothing open (`Game::fresh_start`); a seat kept for
//!   `/continue` keeps his map in memory, and taking up the seat gives it back. A server restart
//!   forgets the open cells (the run itself is kept).

use strawberry_plugin_api::Player;
use strawberry_plugin_api::text::TextComponent;

use super::{Area, Game};
use crate::data::Id;
use crate::edition::{self, Edition};
use crate::geom::Level;
use crate::tab_map_font::Fonts;

/// His move in the game to the block column `(block_x, block_z)` of `area` (not for a spectator
/// or a fallen player: they open nothing).
pub fn moved(g: &mut Game, p: &Player, id: Id, area: Area, (block_x, block_z): (i32, i32)) {
    match area.level() {
        Some(level) => {
            let drawn = g.tab_maps.update(id, level, block_x, block_z);
            // His arrow turns with his look (the move event fires on a turn too).
            let turned = g.tab_maps.turn(id, p.get_yaw());
            if drawn || turned {
                draw(g, p, id, Some(level));
            }
        }
        None => {
            if g.tab_maps.hide(id) {
                draw(g, p, id, None);
            }
        }
    }
}

/// His part of the game ends (a quit, the way back to the lobby): his map goes with his kept seat
/// or is forgotten, and his header is empty again.
pub fn left(g: &mut Game, p: &Player, id: Id) {
    let kept = g
        .runs
        .of(id)
        .filter(|run| g.runs.get(*run).is_some_and(|r| r.seats.contains_key(&id)));
    match kept {
        Some(run) => g.tab_maps.keep(run, id),
        None => g.tab_maps.forget(id),
    }
    g.tab_maps.hide(id);
    if edition::of(p) == Edition::Java {
        clear(p);
    }
}

/// An empty header and footer: the client shows none.
fn clear(p: &Player) {
    p.set_tab_list_header_footer(TextComponent::text(""), TextComponent::text(""));
}

/// His header: the map of `level`, or none.
fn draw(g: &Game, p: &Player, id: Id, level: Option<Level>) {
    if edition::of(p) == Edition::Bedrock {
        return;
    }
    let (Some(level), Some(fonts)) = (level, Fonts::get()) else {
        clear(p);
        return;
    };
    // His arrow on his own cell, pointing his way, so he always finds himself on it.
    let way = g.tab_maps.facing_of(id).unwrap_or(0);
    let here = g
        .tab_maps
        .here(id)
        .filter(|(at, ..)| *at == level)
        .map(|(_, column, row)| ((column, row), way));
    let h = fonts.header_at(level, g.tab_maps.of(id), here);
    let mut header = TextComponent::text("")
        .add_child(TextComponent::text(&h.backdrop).font(&fonts.images))
        .add_child(TextComponent::text(&h.map).font(&h.font));
    if let Some(m) = &h.marker {
        // The moves are in the font of the images; the arrow in the sheet's font of his row.
        header = header
            .add_child(TextComponent::text(&m.to).font(&fonts.images))
            .add_child(TextComponent::text(&m.arrow.to_string()).font(&m.font))
            .add_child(TextComponent::text(&m.back).font(&fonts.images));
    }
    let header = header.add_child(TextComponent::text(&"\n".repeat(h.lines)));
    p.set_tab_list_header_footer(header, TextComponent::text(""));
}

#[cfg(test)]
mod tests {
    /// The text of `src` from `head` to the end of its item (a line that is only `}`).
    fn body(src: &str, head: &str) -> String {
        let at = src
            .find(head)
            .unwrap_or_else(|| panic!("{head} is not in the file"));
        let rest = &src[at..];
        rest[..rest.find("\n}\n").unwrap_or(rest.len())].to_owned()
    }

    fn before(text: &str, first: &str, second: &str) -> bool {
        matches!((text.find(first), text.find(second)), (Some(a), Some(b)) if a < b)
    }

    #[test]
    fn a_move_draws_the_map_after_the_spectators_and_the_fallen_are_let_through() {
        let events = include_str!("events.rs");
        let handler = body(events, "impl EventHandler<PlayerMoveEvent> for Move {");
        let call = "super::tab_map::moved(g, &event.player, id, area,";
        assert_eq!(handler.matches(call).count(), 1);
        assert!(before(&handler, "if g.is_fallen(id)", call));
        assert!(before(&handler, "g.spectators.get(id)", call));
        assert!(before(&handler, call, "super::crawl::moved("));
    }

    #[test]
    fn leaving_the_game_takes_the_map_away_after_the_run_is_kept() {
        let events = include_str!("events.rs");
        let leave = body(events, "pub fn leave_game(");
        assert!(before(
            &leave,
            "super::runs::quit(g, p, id);",
            "super::tab_map::left(g, p, id);"
        ));
        let me = include_str!("tab_map.rs");
        let left = body(me, "pub fn left(");
        assert!(left.contains("g.tab_maps.keep(run, id)"));
        assert!(left.contains("g.tab_maps.forget(id)"));
        assert!(left.contains("clear(p)"));
    }

    #[test]
    fn a_new_run_starts_dark_and_continue_brings_the_map_back() {
        let game = include_str!("mod.rs");
        assert!(body(game, "pub fn fresh_start(").contains("self.tab_maps.start(id);"));
        let runs = include_str!("runs.rs");
        assert!(before(
            runs,
            "let seat = g.runs.take_seat(run, id);",
            "g.tab_maps.resume(run, id);"
        ));
        assert!(before(
            runs,
            "let Some(kept) = g.runs.take(run) else {",
            "g.tab_maps.resume(run, m);"
        ));
    }

    #[test]
    fn only_a_java_player_gets_a_header() {
        let me = include_str!("tab_map.rs");
        let draw = body(me, "fn draw(");
        assert!(before(
            &draw,
            "Edition::Bedrock",
            "set_tab_list_header_footer"
        ));
        assert!(draw.contains(".font(&fonts.images)"));
        assert!(draw.contains(".font(&h.font)"));
        // His arrow in its own font, untinted (white with its dark edge).
        assert!(draw.contains(".font(&m.font)"));
        assert!(!draw.contains("color_named"));
    }

    /// A move or a turn asks both the cell and the look, and draws once if either
    /// changed (no `||` that would skip the turn).
    #[test]
    fn a_turn_draws_his_arrow_again() {
        let me = include_str!("tab_map.rs");
        let moved = body(me, "pub fn moved(");
        assert!(before(
            &moved,
            "let drawn = g.tab_maps.update(id, level, block_x, block_z);",
            "let turned = g.tab_maps.turn(id, p.get_yaw());"
        ));
        assert!(moved.contains("if drawn || turned {"));
        assert!(body(me, "fn draw(").contains("g.tab_maps.facing_of(id)"));
    }
}

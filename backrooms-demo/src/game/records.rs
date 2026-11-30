//! The player's record on Play Strawberry at run time: the keys of [`crate::stats`] written through
//! the platform's player data, for the lobby to show. In the game his name is his plain name, no
//! tag: the tags are the lobby's.
//!
//! Nothing runs per tick: the writes go out at a join, at the "player-data-ready" event and when
//! the game gives him something new (a game, a level, a tag). Every call answers from the server's
//! cache; for a player without a linked account (`no-account`, `unverified`) or on a server
//! without player data (`unavailable`) nothing is written and nothing is kept.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::player_data::{self, DataError, DataState, Key, Value};
use strawberry_plugin_api::wit::strawberry::plugin::event::ExtensionEvent;
use strawberry_plugin_api::{Player, Server};

use super::{Game, flow, host};
use crate::data::Id;
use crate::geom::Level;
use crate::stats::{self, Stored, Tag, Write};

/// Ready events that came while the game was busy (a call back into the plugin), taken on the
/// next tick.
static WAITING: Mutex<Vec<Id>> = Mutex::new(Vec::new());
static ANY_WAITING: AtomicBool = AtomicBool::new(false);
/// The first refused declaration or write is logged, then no more.
static SAID: AtomicBool = AtomicBool::new(false);

fn say_once(line: &str) {
    if !SAID.swap(true, Ordering::Relaxed) {
        log(LogLevel::Warn, line);
    }
}

/// Declares the keys; in `on_load`. Without the permission (or player data on this server) the
/// game runs as before and keeps nothing on the platform.
pub fn declare() {
    let keys = [
        Key::int(stats::TOTAL_GAMES).shared(),
        Key::int(stats::LEVELS_REACHED).shared(),
        // Shared, so the lobby's notebook marks each level reached.
        Key::json(stats::LEVELS_SEEN)
            .shared()
            .max_bytes(stats::SMALL_BYTES),
        Key::text(stats::TAG).shared().max_bytes(stats::SMALL_BYTES),
        // Read by the lobby's `/continue` (`game::runs`).
        Key::int(crate::runs::CONTINUE_GROUP).shared(),
        // Read by the lobby's trophy wall.
        Key::int(super::survey::PAGES_KEY).shared(),
        Key::int(super::survey::FINISHES_KEY).shared(),
        // Read by the lobby's friend page (where a friend plays, who plays together).
        Key::text(stats::STOP)
            .shared()
            .max_bytes(stats::WHERE_BYTES),
        Key::text(stats::PARTY)
            .shared()
            .max_bytes(stats::WHERE_BYTES),
    ];
    if let Err(e) = player_data::declare(keys) {
        log(
            LogLevel::Warn,
            &format!("backrooms-demo: player records are off on this server ({e})"),
        );
    }
}

/// Once a second: each online player's `stop` and `party` as his party plays now, written
/// only when they changed (a value that no longer holds is deleted). A lobby's friend page reads
/// them through Play Strawberry's friends.
pub fn wheres(g: &mut Game, server: &Server) {
    let online: Vec<Id> = g.online.keys().copied().collect();
    g.records.forget_wheres(|id| g.online.contains_key(&id));
    for id in online {
        let now = stats::Where {
            stop: super::notebook::party_stop(g, id).map(stats::stop_word),
            party: g.parties.session_of(id),
        };
        if !g.records.where_changed(id, now) {
            continue;
        }
        let Some(p) = flow::player(server, id) else {
            continue;
        };
        if player_data::state(&p) != DataState::Ready {
            continue;
        }
        let stop = match now.stop {
            Some(word) => player_data::set(&p, stats::STOP, &Value::Text(word.to_owned())),
            None => player_data::delete(&p, stats::STOP),
        };
        let party = match now.party {
            Some(session) => player_data::set(&p, stats::PARTY, &Value::Text(session.to_string())),
            None => player_data::delete(&p, stats::PARTY),
        };
        match stop.and(party) {
            Ok(()) => g.records.where_written(id, now),
            Err(e) => say_once(&format!(
                "backrooms-demo: where a player plays is not shared ({e:?})"
            )),
        }
    }
}

/// He joined (after `flow::joined`): his new game, his saved levels and tag; his plain name in the
/// tab list; the writes if his data is ready already.
pub fn joined(g: &mut Game, p: &Player, id: Id) {
    let kept_run = g
        .runs
        .of(id)
        .is_some_and(|run| g.runs.get(run).is_some_and(|r| r.seats.contains_key(&id)));
    let progress = g.progress(id);
    g.records.joined(id, &progress, kept_run);
    plain_name(p);
    flush(g, p, id);
}

/// He plays his new run.
pub fn played(g: &mut Game, server: &Server, id: Id) {
    if g.records.new_game(id) == Some(stats::NewGame::Waiting) {
        g.records.played(id);
        write_now(g, server, id);
    }
}

/// He took up his kept run with `/continue`.
pub fn continued(g: &mut Game, id: Id) {
    g.records.continued(id);
}

/// He joined back into his party's game after a drop: his saved levels and tag as at any join, but
/// no new game (the run he comes back to was counted when it started).
pub fn joined_back(g: &mut Game, p: &Player, id: Id) {
    let progress = g.progress(id);
    g.records.joined(id, &progress, true);
    g.records.continued(id);
    plain_name(p);
    flush(g, p, id);
}

/// He arrived in a level: reached; past Level 0 he plays his new run (a `/continue` said so first).
pub fn reached(g: &mut Game, server: &Server, id: Id, level: Level) {
    g.records.reached(id, level);
    if level != Level::L0 {
        g.records.played(id);
    }
    write_now(g, server, id);
}

/// His saved progress gives a new tag (the Pool, the Finished achievement).
pub fn earned(g: &mut Game, p: &Player, id: Id) {
    let tag = Tag::of(&g.progress(id));
    g.records.earned(id, tag);
    flush(g, p, id);
}

/// He left: the last writes (saved by the server at the leave), then his record work goes.
pub fn left(g: &mut Game, p: &Player, id: Id) {
    flush(g, p, id);
    g.records.left(id);
}

fn write_now(g: &mut Game, server: &Server, id: Id) {
    if let Some(p) = flow::player(server, id) {
        flush(g, &p, id);
    }
}

/// His tab-list name is his own name, no tag (the platform's badge is the engine's).
/// In one server the lobby leaves its tagged name on him (`backrooms-lobby` `progress::departed`):
/// cleared here when the game takes him in.
fn plain_name(p: &Player) {
    p.set_tab_list_name(None);
}

/// What the platform has for him now; `None` while his data is not ready.
fn stored(p: &Player) -> Option<Stored> {
    let get = |key: &str| player_data::get(p, key);
    let levels_json = match get(stats::LEVELS_SEEN) {
        Ok(Some(Value::Json(json))) => Some(json),
        Ok(_) => None,
        Err(DataError::NotReady(_)) => return None,
        Err(_) => None,
    };
    let levels_reached = match get(stats::LEVELS_REACHED) {
        Ok(Some(Value::Int(n))) => Some(n),
        _ => None,
    };
    let tag = match get(stats::TAG) {
        Ok(Some(Value::Text(key))) => Tag::from_key(&key),
        _ => None,
    };
    Some(Stored {
        levels: levels_json
            .as_deref()
            .map(stats::parse_levels)
            .unwrap_or_default(),
        levels_json,
        levels_reached,
        tag,
    })
}

/// His `continue_group` can be read now and is still 1: [`flush`] tells him his friends' game ended.
pub fn continue_still_set(p: &Player) -> bool {
    player_data::state(p) == DataState::Ready
        && matches!(
            player_data::get(p, crate::runs::CONTINUE_GROUP),
            Ok(Some(Value::Int(1)))
        )
}

/// Sends what he is owed, when his data is ready.
pub fn flush(g: &mut Game, p: &Player, id: Id) {
    if player_data::state(p) != DataState::Ready {
        return;
    }
    super::survey::flush(g, p, id);
    // He joined again, so the lobby's `/continue` has no drop to send him back to. A key still at 1
    // that this game could not settle (a restart lost his drop record) tells him his friends' game
    // ended, never a silent fresh start.
    if let Some(&settled) = g.continue_clear.get(&id) {
        let key = match player_data::get(p, crate::runs::CONTINUE_GROUP) {
            Ok(Some(Value::Int(n))) => Some(n),
            _ => None,
        };
        // Still 1 while he has a kept seat, for the lobby's `/continue`.
        let has_seat = g.has_seat(id);
        let value = Value::Int(crate::runs::continue_key(has_seat));
        if player_data::set(p, crate::runs::CONTINUE_GROUP, &value).is_ok() {
            g.continue_clear.remove(&id);
            if crate::runs::continue_ended(key, settled, has_seat) {
                host::say(p, g.lang(id), "backrooms.continue.ended", &[]);
            }
        }
    }
    let Some(stored) = stored(p) else { return };
    let Some(owed) = g.records.owed(id).cloned() else {
        return;
    };
    let mut made = Vec::new();
    for write in stats::writes(&owed, &stored) {
        let result = match &write {
            Write::AddGames(n) => player_data::increment(p, stats::TOTAL_GAMES, *n).map(|_| ()),
            Write::Levels { json, count } => {
                player_data::set(p, stats::LEVELS_SEEN, &Value::Json(json.clone()))
                    .and_then(|()| player_data::set(p, stats::LEVELS_REACHED, &Value::Int(*count)))
            }
            Write::Tag(tag) => player_data::set(p, stats::TAG, &Value::Text(tag.key().to_owned())),
        };
        match result {
            Ok(()) => {}
            // Not ready after all: what was written counts, the rest waits for the ready event.
            Err(DataError::NotReady(_)) => {
                g.records.sent(id, &stats::covered(&owed, &made));
                return;
            }
            Err(e) => say_once(&format!(
                "backrooms-demo: the platform refused a player record ({e:?}); it is not sent again"
            )),
        }
        made.push(write);
    }
    g.records.sent(id, &owed);
}

/// "player-data-ready": his data can be written now.
pub fn on_ready(_server: Server, event: &ExtensionEvent) {
    if player_data::ready_state(event) != Some(DataState::Ready) {
        return;
    }
    let Some(p) = event.player() else { return };
    let id = host::id_of(p.get_id());
    if super::with_game(|g| flush(g, &p, id)).is_none() {
        WAITING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(id);
        ANY_WAITING.store(true, Ordering::Release);
    }
}

/// On the tick, only after a ready event found the game busy: those players' writes.
pub fn take_waiting(g: &mut Game, server: &Server) {
    if !ANY_WAITING.swap(false, Ordering::Acquire) {
        return;
    }
    let ids = std::mem::take(
        &mut *WAITING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for id in ids {
        write_now(g, server, id);
    }
}

#[cfg(test)]
mod tests {
    /// In the game a player shows his plain name, in the TAB list and in the chat: no tag
    /// such as `[Escaped]` or `[Pool]` and no prefix (the lobby keeps its tags). In one server the
    /// lobby leaves its tagged name on him; the game clears it when it takes him in.
    #[test]
    fn the_game_shows_plain_names() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/game");
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            assert!(
                !code.contains(concat!("set_tab_list_name(", "Some")),
                "{}: a tab-list name with words",
                path.display()
            );
            assert!(
                !code.contains(concat!("AsyncPlayerChatEvent", "> for")),
                "{}: a chat line changed",
                path.display()
            );
        }
        let me = include_str!("records.rs");
        let plain = "fn plain_name(p: &Player) {\n    p.set_tab_list_name(None);\n}";
        assert!(me.contains(plain));
        for at in ["pub fn joined(", "pub fn joined_back("] {
            let body = me.split(at).nth(1).unwrap().split("\n}\n").next().unwrap();
            assert!(body.contains("plain_name(p);"), "{at}");
        }
        for (lang, words) in [
            ("en", include_str!("../../lang/en.lang")),
            ("fr", include_str!("../../lang/fr.lang")),
            ("es", include_str!("../../lang/es.lang")),
            ("tr", include_str!("../../lang/tr.lang")),
        ] {
            assert!(!words.contains("backrooms.tag."), "{lang}: a name tag");
        }
    }
}

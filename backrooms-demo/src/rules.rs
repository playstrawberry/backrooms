//! What a player may say and run on the game server (pure).
//!
//! - **Commands.** A player has only the game's own commands; every vanilla command is refused
//!   with vanilla's unknown-command answer, so `/msg`, `/tell`, `/me` or `/teammsg` cannot get
//!   around party chat and `/list` shows no other party. Staff (`backrooms-demo:admin`, operators)
//!   keep every command.
//! - **Chat** reaches only the sender's session: see `Game::chat_recipients`.
//! - **Effects** (particles, sounds) reach only the players of one group too: the game never sends
//!   one to everyone near a place, as a world's particle or sound would.

/// The game's own commands (with their aliases): the only ones a player has. No `/continue`: it is
/// the lobby's only.
/// `notebook` is the market script `user_interface`'s command that opens the survey's
/// notebook (`ui/game/screens/notebook.json`), the same as the L key.
pub const PLAYER_COMMANDS: [&str; 4] = ["backrooms", "bakrum", "party", "notebook"];
/// One server: the lobby script's commands a player in the lobby's world keeps in his command tree,
/// besides the game's. `/continue` is the lobby's only: never in the tree of a player in
/// the game.
pub const LOBBY_COMMANDS: [&str; 1] = ["continue"];
/// The plugin's name, which a command may carry as its namespace (`backrooms-demo:party`).
const NAMESPACE: &str = "backrooms-demo:";

/// A command's name: its first word in lower case, without a leading slash or this plugin's
/// namespace.
#[must_use]
pub fn command_name(command: &str) -> String {
    let word = command
        .trim_start()
        .trim_start_matches('/')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    word.strip_prefix(NAMESPACE)
        .map_or(word.clone(), str::to_owned)
}

/// Whether a player may run `command` (a command line or a command tree name): staff may run
/// every command, everyone else only the game's.
#[must_use]
pub fn command_allowed(command: &str, staff: bool) -> bool {
    staff || PLAYER_COMMANDS.contains(&command_name(command).as_str())
}

/// Whether a player's command tree keeps `command`: the game's commands, and, for a player in the
/// lobby's world of one server (`in_lobby`), the lobby's (staff keep every command).
#[must_use]
pub fn in_tree(command: &str, in_lobby: bool) -> bool {
    command_allowed(command, false) || (in_lobby && LOBBY_COMMANDS.contains(&command))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `/continue` is in the tree only of a player in the lobby's world; in the game
    /// (on every server) it is neither in the tree nor runs.
    #[test]
    fn continue_is_in_the_lobbys_tree_only() {
        assert!(in_tree("continue", true));
        assert!(!in_tree("continue", false));
        assert!(!in_tree("backrooms-lobby:continue", false));
        assert!(!in_tree("another-lobby:continue", false));
        assert!(!in_tree("msg", true), "vanilla stays out in the lobby too");
        for game in ["party", "backrooms", "bakrum"] {
            assert!(in_tree(game, true) && in_tree(game, false), "{game}");
        }
    }

    /// The notebook's command (the L key's window, `user_interface`'s `/notebook`) and
    /// the notebook's buttons (`/backrooms notes`, `/backrooms leave`) run for a player.
    #[test]
    fn the_notebook_and_its_buttons_run() {
        for line in [
            "notebook",
            "/notebook",
            "backrooms notes",
            "backrooms leave",
        ] {
            assert!(command_allowed(line, false), "{line}");
        }
        assert!(in_tree("notebook", false));
    }

    #[test]
    fn a_player_has_only_the_games_commands() {
        for allowed in [
            "backrooms",
            "bakrum level0",
            "party",
            "party leave",
            "/party",
            "PARTY",
            "backrooms-demo:party",
        ] {
            assert!(command_allowed(allowed, false), "{allowed}");
        }
        for refused in [
            "msg Bob hi",
            "tell Bob hi",
            "w Bob hi",
            "me waves",
            "teammsg hi",
            "tm hi",
            "list",
            "minecraft:msg Bob hi",
            "help",
            "trigger x",
            "partyx",
            "backroomsx",
            "other-plugin:party",
            // `/continue` is the lobby's only.
            "continue",
            "/continue",
            "",
            " ",
        ] {
            assert!(!command_allowed(refused, false), "{refused:?}");
        }
    }

    #[test]
    fn staff_keep_every_command() {
        for command in ["msg Bob hi", "list", "gamemode creative", "party"] {
            assert!(command_allowed(command, true), "{command}");
        }
    }

    /// The world calls that send to every player near a place (Paper's `World#spawnParticle` and
    /// `World#playSound`): another group would get them. Each effect goes to the players of one
    /// group instead (`Player#spawnParticle`, `Player#playSound`).
    /// (Split in two, so that the sound scan of `game::host` does not read these names as calls.)
    const WORLD_WIDE: [&str; 4] = [
        ".spawn_particle(",
        concat!("world.play", "_sound("),
        concat!("get_world().play", "_sound("),
        "world_sound(",
    ];

    /// Every source file of the crate, its tests left out.
    fn sources() -> Vec<(String, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            entries.sort();
            for path in entries {
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let code = text.split("#[cfg(test)]").next().unwrap_or_default();
                    out.push((path.display().to_string(), code.to_owned()));
                }
            }
        }
        let mut out = Vec::new();
        walk(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut out,
        );
        out
    }

    #[test]
    fn no_effect_is_sent_to_everyone_near_a_place() {
        let files = sources();
        assert!(files.len() > 40, "{} files", files.len());
        let mut found = Vec::new();
        for (file, code) in &files {
            for call in WORLD_WIDE {
                if code.contains(call) {
                    found.push(format!("{file}: {call}"));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }

    /// The game shows no sidebar and touches no player's scoreboard (the scoreboard is the
    /// lobby's): no scoreboard call anywhere in the crate's code.
    #[test]
    fn the_game_shows_no_sidebar() {
        let mut found = Vec::new();
        for (file, code) in &sources() {
            for call in [
                "get_scoreboard(",
                "reset_scoreboard(",
                "set_display_slot(",
                "DisplaySlot::",
            ] {
                if code.contains(call) {
                    found.push(format!("{file}: {call}"));
                }
            }
        }
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn the_command_name_is_the_first_word() {
        assert_eq!(command_name("/Party  leave"), "party");
        assert_eq!(command_name("backrooms-demo:backrooms exit"), "backrooms");
        assert_eq!(command_name("minecraft:msg x"), "minecraft:msg");
        assert_eq!(command_name(""), "");
    }
}

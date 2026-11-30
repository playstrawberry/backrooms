//! The game script settings in its data folder.

pub use backrooms_handoff::Group;

/// The game script's settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// Source for authenticated game arrivals and destination for Return to hub.
    /// A sub-server name or ID, or "main" for the group's main server.
    pub lobby_target: Option<String>,
    /// One server: the lobby is the world of this name in this same server (the lobby script's),
    /// and the game's levels are in [`Self::game_world`]. None: the lobby is another server, as for
    /// our own demo.
    pub lobby_world: Option<String>,
    /// The lobby script, the only one whose `enter` this game accepts, and the one a player going
    /// back to the lobby is handed to.
    pub lobby_script: String,
    /// The game's own world in one server (made at load in its own world group).
    pub game_world: String,
}

/// The lobby script's name by default: the game takes hand-overs from the configured lobby script
/// only. A config may name another script; without one, no other script can admit or move a
/// player.
pub const DEFAULT_LOBBY_SCRIPT: &str = "backrooms-lobby";
/// The game's world in one server by default.
pub const DEFAULT_GAME_WORLD: &str = "backrooms";

/// A world's or a script's name in `config.toml`: `[a-z0-9_.-]`, 1 to 64 characters, never one
/// made only of dots (`.`, `..`: a path, never a world).
fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.bytes().all(|b| b == b'.')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lobby_target: None,
            lobby_world: None,
            lobby_script: DEFAULT_LOBBY_SCRIPT.into(),
            game_world: DEFAULT_GAME_WORLD.into(),
        }
    }
}

impl Settings {
    /// Reads `config.toml`: `key = value` lines, `#` comments, booleans and quoted strings.
    ///
    /// # Errors
    /// An unknown key, a malformed line or value, or conflicting lobby modes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut s = Self::default();
        let mut legacy_key = None;
        for (n, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let at = |what: &str| format!("config.toml line {}: {what}", n + 1);
            let (key, value) = line
                .split_once('=')
                .map(|(k, v)| (k.trim(), v.trim()))
                .ok_or_else(|| at("expected key = value"))?;
            let string = || {
                value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .filter(|v| !v.contains('"'))
                    .map(str::to_owned)
                    .ok_or_else(|| at("expected a quoted string"))
            };
            match key {
                "lobby_target" => {
                    let target = string()?;
                    if !backrooms_handoff::valid_target(&target) {
                        return Err(at("lobby_target must name a sub-server"));
                    }
                    s.lobby_target = Some(target);
                }
                // Existing one-server configs may still carry these unused settings.
                "require_ticket" | "read_ticket" | "audience" | "key_file" | "lobby_host"
                | "lobby_port" => legacy_key = Some(key),
                "lobby_world" | "lobby_script" | "game_world" => {
                    let name = string()?;
                    if !valid_name(&name) {
                        return Err(at(&format!("{key} is [a-z0-9_.-], 1 to 64 characters")));
                    }
                    match key {
                        "lobby_world" => s.lobby_world = Some(name),
                        "lobby_script" => s.lobby_script = name,
                        _ => s.game_world = name,
                    }
                }
                _ => return Err(at(&format!("unknown key {key:?}"))),
            }
        }
        if s.lobby_world.as_deref() == Some(s.game_world.as_str()) {
            return Err("config.toml: lobby_world and game_world must differ".into());
        }
        if !s.one_server()
            && let Some(key) = legacy_key
        {
            return Err(format!("config.toml: {key} was replaced by lobby_target"));
        }
        if s.one_server() && s.lobby_target.is_some() {
            return Err("config.toml: choose lobby_target or lobby_world".into());
        }
        Ok(s)
    }

    /// The lobby is a world in this server.
    #[must_use]
    pub const fn one_server(&self) -> bool {
        self.lobby_world.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_can_name_the_main_or_a_specific_lobby() {
        assert_eq!(Settings::default().lobby_target, None);
        for name in ["main", "The Lobby", "PanelId15"] {
            let settings = Settings::parse(&format!("lobby_target = \"{name}\"")).unwrap();
            assert_eq!(settings.lobby_target.as_deref(), Some(name));
            assert!(!settings.one_server());
        }
        assert!(Settings::parse("lobby_target = \"\"").is_err());
        assert!(Settings::parse("require_ticket = true").is_err());
        assert!(
            Settings::parse(
                "lobby_target = \"main\"
lobby_world = \"world\""
            )
            .is_err()
        );
    }

    #[test]
    fn existing_one_server_settings_still_load() {
        let settings = Settings::parse(
            "lobby_world = \"world\"
lobby_script = \"backrooms-lobby\"
require_ticket = true",
        )
        .unwrap();
        assert!(settings.one_server());
        assert_eq!(settings.lobby_target, None);
        assert_eq!(settings.lobby_script, "backrooms-lobby");
        assert_eq!(settings.game_world, "backrooms");
    }
}

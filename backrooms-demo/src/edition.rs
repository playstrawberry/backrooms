//! Which client a player has, Java or Bedrock: the plugin's only place that asks.
//!
//! The game is one program. The state machines (`lights_out`, `echo_maze`, `spectate`, `party`,
//! `story`) hold no edition; only the last step, what is drawn or sent, looks here.

use strawberry_plugin_api::wit::strawberry::plugin::forms::Form;
use strawberry_plugin_api::{JavaPlayer, Player, Verification};

/// A player's client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edition {
    #[default]
    Java,
    Bedrock,
}

/// The line a session that may not play reads at login.
pub const UNVERIFIED: &str = "backrooms.bedrock_unverified";

/// The language line that refuses a session at login, if it must be refused. A Bedrock session
/// gets in only when it is verified: nothing else stands behind its name.
#[must_use]
pub const fn login_refusal(edition: Edition, session: Verification) -> Option<&'static str> {
    match (edition, session) {
        (Edition::Java, _) | (Edition::Bedrock, Verification::Premium) => None,
        (Edition::Bedrock, _) => Some(UNVERIFIED),
    }
}

/// The player's client.
#[must_use]
pub fn of(p: &Player) -> Edition {
    if p.as_bedrock().is_some() {
        Edition::Bedrock
    } else {
        Edition::Java
    }
}

/// How the player's session was verified.
#[must_use]
pub fn session(p: &Player) -> Verification {
    p.verification()
}

/// The player's Java handle: what only a Java client can be sent (dialogs, raw border packets, the
/// settings it reported). `None` on any other client.
#[must_use]
pub fn java(p: &Player) -> Option<JavaPlayer> {
    p.as_java()
}

/// Opens a Bedrock form; the id its answer comes back with. `None`: the client has no forms.
pub fn open_form(p: &Player, form: Form) -> Option<u32> {
    p.as_bedrock().map(|bedrock| bedrock.open_form(form))
}

/// Disconnect in the player's language, on either edition.
pub fn kick(p: &Player, lang: crate::lang::Lang, key: &str) {
    use strawberry_plugin_api::wit::strawberry::plugin::player::{
        BedrockDisconnectReason, BedrockKickOptions, JavaKickOptions, SocketTeardownPolicy,
    };
    if let Some(java) = p.as_java() {
        java.kick(JavaKickOptions {
            reason: strawberry_plugin_api::text::TextComponent::from_legacy_string_with_code(
                &crate::lang::text(lang, key, &[]),
                '&',
            ),
            log_to_console: false,
            teardown_policy: SocketTeardownPolicy::Graceful,
        });
    } else if let Some(bedrock) = p.as_bedrock() {
        bedrock.kick(&BedrockKickOptions {
            reason: BedrockDisconnectReason::Kicked,
            message: crate::lang::text(lang, key, &[]),
            skip_message: false,
            filtered_message: String::new(),
            log_to_console: false,
            teardown_policy: SocketTeardownPolicy::Graceful,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Lang, raw};

    fn sources() -> Vec<(std::path::PathBuf, String)> {
        fn walk(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push((path.clone(), std::fs::read_to_string(&path).unwrap()));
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

    /// Java is admitted however its session was verified; Bedrock only when it was verified.
    #[test]
    fn only_a_verified_bedrock_session_gets_in() {
        for session in [
            Verification::Premium,
            Verification::Password,
            Verification::None,
            Verification::Proxy,
        ] {
            assert_eq!(login_refusal(Edition::Java, session), None, "{session:?}");
        }
        assert_eq!(login_refusal(Edition::Bedrock, Verification::Premium), None);
        for session in [
            Verification::Password,
            Verification::None,
            Verification::Proxy,
        ] {
            assert_eq!(
                login_refusal(Edition::Bedrock, session),
                Some(UNVERIFIED),
                "{session:?}"
            );
        }
    }

    /// The refusal reads in the player's language, and says something of its own in each.
    #[test]
    fn the_refusal_is_in_all_four_languages() {
        let english = raw(Lang::En, UNVERIFIED);
        assert_ne!(english, UNVERIFIED, "en.lang has the line");
        for lang in [Lang::Fr, Lang::Es, Lang::Tr] {
            assert_ne!(raw(lang, UNVERIFIED), english, "{lang:?}");
        }
    }

    /// This file is the only place that asks a player for his edition's handle.
    #[test]
    fn only_this_file_asks_for_the_editions_handles() {
        let here = std::path::Path::new("src").join("edition.rs");
        let mut looked = 0;
        for (path, text) in sources() {
            if path.ends_with(&here) {
                continue;
            }
            looked += 1;
            assert!(
                !text.contains(".as_java(") && !text.contains(".as_bedrock("),
                "{} asks for an edition's handle",
                path.display()
            );
        }
        assert!(looked > 30, "{looked} files looked at");
    }

}

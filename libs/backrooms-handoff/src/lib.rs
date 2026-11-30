//! Application data carried by the platform's signed sub-server move.

use strawberry_plugin_api::sub_servers::{Role, ServerInfo};

pub const MAX_MEMBERS: usize = 100;
const HEADER: &[u8] = b"Backrooms/1";
/// The data of the game's move back to the lobby when a party did not all arrive: the lobby tells
/// the players it receives. No [`Entry`] reads it.
pub const PARTY_INCOMPLETE: &[u8] = b"Backrooms/party-incomplete";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: u128,
    pub members: Vec<u128>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Launch(Group),
    Continue,
}

impl Entry {
    pub fn encode(&self) -> Vec<u8> {
        let mut data = HEADER.to_vec();
        match self {
            Self::Launch(group) => {
                data.extend(group.id.to_be_bytes());
                for member in &group.members {
                    data.extend(member.to_be_bytes());
                }
            }
            Self::Continue => {}
        }
        data
    }

    pub fn decode(data: &[u8], player: u128) -> Option<Self> {
        let body = data.strip_prefix(HEADER)?;
        if body.is_empty() {
            return Some(Self::Continue);
        }
        let (words, rest) = body.as_chunks::<16>();
        let (id, members) = words.split_first()?;
        let id = u128::from_be_bytes(*id);
        if !rest.is_empty() || id == 0 || members.len() > MAX_MEMBERS {
            return None;
        }
        let mut roster = Vec::with_capacity(members.len());
        for member in members.iter().copied().map(u128::from_be_bytes) {
            if roster.contains(&member) {
                return None;
            }
            roster.push(member);
        }
        roster.contains(&player).then_some(Self::Launch(Group {
            id,
            members: roster,
        }))
    }
}

pub fn valid_target(target: &str) -> bool {
    !target.is_empty() && target.trim() == target && !target.chars().any(char::is_control)
}

/// The configured server's stable ID, with exact names accepted when unambiguous.
/// The reserved setting "main" selects the main server by role.
pub fn target_id<'a>(target: &str, servers: &'a [ServerInfo]) -> Option<&'a str> {
    if target == "main" {
        return servers
            .iter()
            .find(|server| server.role == Role::Main)
            .map(|server| server.id.as_str());
    }
    if let Some(server) = servers.iter().find(|server| server.id == target) {
        return Some(&server.id);
    }
    let mut matching = servers.iter().filter(|server| server.name == target);
    let server = matching.next()?;
    matching.next().is_none().then_some(&server.id)
}

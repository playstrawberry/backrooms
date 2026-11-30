//! Network lobby handoff. The same-server world handoff goes through its existing IPC.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use backrooms_handoff::{Entry, PARTY_INCOMPLETE, target_id};
use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::sub_servers::{self, MoveJob, Refusal, ServerInfo, Uuid};
use strawberry_plugin_api::{Context, Player, Result, Server};

use super::{Game, death, flow, host};
use crate::data::Id;
use crate::lang::Lang;

/// How long a moved player waits here for the rest of the party. A transfer sent is not an arrival
/// (`sub-servers.wit`): a member who closed after the hand-over never comes, and a pass lives 30 s,
/// so this is our own deadline, past that life. Past it, those who did arrive go back to the lobby.
const ARRIVAL_WAIT_TICKS: u64 = 60 * 20;
const JOIN_FAILED: &str = "backrooms.join.refused";
const RETURN_FAILED: &str = "backrooms.lobby.refused";

static ARRIVED: Mutex<Vec<Arrival>> = Mutex::new(Vec::new());
static FAILED: Mutex<Vec<(Id, Refusal)>> = Mutex::new(Vec::new());

struct Arrival {
    id: Id,
    entity: i32,
    from: String,
    entry: Entry,
}

struct Waiting {
    entity: i32,
    until: u64,
    claim: Option<(String, Entry)>,
}

struct Returning {
    job: MoveJob,
    died: bool,
    entity: i32,
}

/// One move back to the lobby of everyone of a party who arrived, each with their connection.
struct SentBack {
    job: MoveJob,
    players: Vec<(Id, i32)>,
}

#[derive(Default)]
pub(super) struct Moves {
    arrivals: HashMap<Id, Waiting>,
    returning: HashMap<Id, Returning>,
    sent_back: Vec<SentBack>,
}

fn entity(p: &Player) -> i32 {
    i32::try_from(p.as_entity().get_id()).unwrap_or(-1)
}

pub(crate) fn register(context: &Context) -> Result<()> {
    ARRIVED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    FAILED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    context.on_sub_server_arrived(|p, from, data| {
        let id = host::id_of(p.get_id());
        if let Some(entry) = data.as_deref().and_then(|bytes| Entry::decode(bytes, id)) {
            ARRIVED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Arrival {
                    id,
                    entity: entity(&p),
                    from,
                    entry,
                });
        }
    })?;
    context.on_sub_server_move_failed(|id, reason| {
        FAILED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((host::id_of(id), reason));
    })?;
    Ok(())
}

/// A normal join precedes the SDK arrival event. Only the latter can admit a game on this server.
pub(super) fn await_arrival(g: &mut Game, p: &Player) {
    let id = host::id_of(p.get_id());
    let entity = entity(p);
    if g.online.get(&id).is_some_and(|p| p.entity_id == entity) {
        return;
    }
    let waiting = g.lobby_moves.arrivals.entry(id).or_insert(Waiting {
        entity,
        until: g.tick + ARRIVAL_WAIT_TICKS,
        claim: None,
    });
    if waiting.entity != entity {
        *waiting = Waiting {
            entity,
            until: g.tick + ARRIVAL_WAIT_TICKS,
            claim: None,
        };
    }
}

fn accept_arrivals(g: &mut Game, server: &Server, lobby: &str) {
    for arrived in std::mem::take(&mut *ARRIVED.lock().unwrap_or_else(PoisonError::into_inner)) {
        let Some(p) = flow::player(server, arrived.id).filter(|p| entity(p) == arrived.entity)
        else {
            continue;
        };
        await_arrival(g, &p);
        if let Some(waiting) = g.lobby_moves.arrivals.get_mut(&arrived.id) {
            waiting.claim = Some((arrived.from, arrived.entry));
        }
    }
    let have_claims = g
        .lobby_moves
        .arrivals
        .values()
        .any(|waiting| waiting.claim.is_some());
    if have_claims {
        let servers = sub_servers::list();
        if let Some(source) = target_id(lobby, &servers) {
            admit_ready(g, server, source);
        }
    }

    for party in give_up(&mut g.lobby_moves.arrivals, g.tick) {
        send_back(g, server, lobby, party);
    }
}

/// Takes out of the wait every party whose deadline passed: with the member whose wait ran out go
/// all who arrived with the same launch, even those who came later. A connection that brought no
/// launch goes alone. No run was started for any of them.
fn give_up(waiting: &mut HashMap<Id, Waiting>, tick: u64) -> Vec<Vec<(Id, i32)>> {
    let mut parties = Vec::new();
    while let Some((&first, state)) = waiting.iter().find(|(_, state)| tick >= state.until) {
        let launch = state
            .claim
            .clone()
            .filter(|(_, entry)| matches!(entry, Entry::Launch(_)));
        let mut ids: Vec<Id> = match &launch {
            Some(_) => waiting
                .iter()
                .filter(|(_, other)| other.claim == launch)
                .map(|(&id, _)| id)
                .collect(),
            None => vec![first],
        };
        ids.sort_unstable();
        parties.push(
            ids.into_iter()
                .filter_map(|id| waiting.remove(&id).map(|state| (id, state.entity)))
                .collect(),
        );
    }
    parties
}

/// Moves a party that did not all arrive back to the lobby in one move. This touches no run: none
/// was started, and a seat kept for `/continue` stays. The lobby tells them (the data), as a line
/// said here might not outlast the move. Only a move that is refused disconnects them.
fn send_back(g: &mut Game, server: &Server, lobby: &str, party: Vec<(Id, i32)>) {
    let here: Vec<(Id, i32)> = party
        .into_iter()
        .filter(|&(id, connection)| {
            flow::player(server, id).is_some_and(|p| entity(&p) == connection)
        })
        .collect();
    if here.is_empty() {
        return;
    }
    let servers = sub_servers::list();
    match lobby_server(lobby, &servers) {
        Ok(to) => {
            let job = submit_send_back(&here, to, sub_servers::move_players);
            g.lobby_moves.sent_back.push(SentBack { job, players: here });
        }
        Err(reason) => disconnect(server, &here, reason),
    }
}

/// The lobby as a move's target: no id for the main server, else the configured server's id.
fn lobby_server<'a>(
    target: &str,
    servers: &'a [ServerInfo],
) -> std::result::Result<Option<&'a str>, Refusal> {
    if target == "main" {
        return Ok(None);
    }
    target_id(target, servers)
        .map(Some)
        .ok_or(Refusal::UnknownServer)
}

fn submit_send_back<J>(
    party: &[(Id, i32)],
    to: Option<&str>,
    submit: impl FnOnce(&[Uuid], Option<&str>, Option<&[u8]>) -> J,
) -> J {
    let players: Vec<_> = party.iter().map(|&(id, _)| host::uuid_of(id)).collect();
    submit(&players, to, Some(PARTY_INCOMPLETE))
}

/// Who a send-back leaves here for good: everyone of a refused move. A member a sent move does not
/// name is disconnected by the server itself.
fn stayed(
    party: &[(Id, i32)],
    result: &std::result::Result<Vec<Uuid>, Refusal>,
) -> Vec<(Id, i32)> {
    match result {
        Ok(_) => Vec::new(),
        Err(_) => party.to_vec(),
    }
}

/// The last resort: the "could not join" line as the reason of a disconnect.
fn disconnect(server: &Server, party: &[(Id, i32)], reason: Refusal) {
    for &(id, connection) in party {
        if let Some(p) = flow::player(server, id).filter(|p| entity(p) == connection) {
            crate::edition::kick(&p, Lang::of_locale(&p.get_locale()), JOIN_FAILED);
        }
    }
    log(
        LogLevel::Warn,
        &format!("Backrooms Demo: a party could not be sent back to the lobby ({reason:?})"),
    );
}

fn poll_sent_back(g: &mut Game, server: &Server) {
    g.lobby_moves.sent_back.retain(|sent| {
        let Some(result) = sent.job.poll() else {
            return true;
        };
        let refused = stayed(&sent.players, &result);
        if let Err(reason) = result {
            disconnect(server, &refused, reason);
        }
        false
    });
}

/// The launch group and whether this is a return to a saved run. Only the lobby's `/continue`
/// returns: a platform launch starts anew, alone or in a party.
fn admission(entry: &Entry) -> (Option<backrooms_handoff::Group>, bool) {
    match entry {
        Entry::Launch(group) => (Some(group.clone()), false),
        Entry::Continue => (None, true),
    }
}

/// Identify one complete roster at a time, using the first member to emit the launch once.
fn ready_rosters(waiting: &HashMap<Id, Waiting>, source: &str) -> Vec<(Vec<Id>, Entry)> {
    let mut ready = Vec::new();
    for (&id, state) in waiting {
        let Some((from, entry)) = &state.claim else {
            continue;
        };
        if from != source {
            continue;
        }
        match entry {
            Entry::Continue => ready.push((vec![id], Entry::Continue)),
            Entry::Launch(group) if group.members.first() == Some(&id) => {
                if group.members.iter().all(|member| {
                    waiting
                        .get(member)
                        .is_some_and(|other| other.claim == state.claim)
                }) {
                    ready.push((group.members.clone(), entry.clone()));
                }
            }
            Entry::Launch(_) => {}
        }
    }
    ready
}

fn admit_ready(g: &mut Game, server: &Server, source: &str) {
    for (roster, entry) in ready_rosters(&g.lobby_moves.arrivals, source) {
        let players: Option<Vec<_>> = roster
            .iter()
            .map(|&id| {
                let waiting = g.lobby_moves.arrivals.get(&id)?;
                flow::player(server, id).filter(|p| entity(p) == waiting.entity)
            })
            .collect();
        let Some(players) = players else { continue };
        for (id, p) in roster.into_iter().zip(players) {
            g.lobby_moves.arrivals.remove(&id);
            let (group, returning) = admission(&entry);
            if flow::takes_up_kept_run(g, id, returning) {
                g.continuing.insert(id);
            }
            flow::joined_with(g, &p, group, returning);
            flow::sync_visibility(g, server, id);
        }
    }
}

/// Whether the player's move to the lobby is on its way: nothing pressed or bought may change the
/// run until Strawberry answers it, or it would leave with them.
pub(super) fn leaving(g: &Game, id: Id) -> bool {
    g.lobby_moves.returning.contains_key(&id)
}

pub(super) fn return_to_lobby(g: &mut Game, p: &Player, id: Id, target: &str, died: bool) {
    if g.lobby_moves.returning.contains_key(&id) {
        return;
    }
    let servers = sub_servers::list();
    let to = match lobby_server(target, &servers) {
        Ok(to) => to,
        Err(reason) => {
            refused(p, reason);
            return;
        }
    };
    let job = submit_return(id, to, sub_servers::move_players);
    g.lobby_moves.returning.insert(
        id,
        Returning {
            job,
            died,
            entity: entity(p),
        },
    );
}

fn submit_return<J>(
    id: Id,
    to: Option<&str>,
    submit: impl FnOnce(&[Uuid], Option<&str>, Option<&[u8]>) -> J,
) -> J {
    submit(&[host::uuid_of(id)], to, None)
}

fn refused(p: &Player, reason: Refusal) {
    host::say(p, Lang::of_locale(&p.get_locale()), RETURN_FAILED, &[]);
    log(
        LogLevel::Warn,
        &format!("Backrooms Demo: sub-server move refused ({reason:?})"),
    );
}

fn poll_return(g: &mut Game, id: Id, player: Option<&Player>, failure: Option<Refusal>) {
    let Some(moving) = g.lobby_moves.returning.get(&id) else {
        return;
    };
    let result = match failure {
        Some(reason) => Err(reason),
        None => match moving.job.poll() {
            Some(Ok(moved)) if moved.iter().any(|&player| host::id_of(player) == id) => Ok(()),
            Some(Ok(_)) => Err(Refusal::Offline),
            Some(Err(reason)) => Err(reason),
            None => return,
        },
    };
    let died = moving.died;
    let player = player.filter(|p| entity(p) == moving.entity);
    // A newer connection with this UUID has its own run. Never complete an old move against it.
    let current = g
        .online
        .get(&id)
        .is_none_or(|p| p.entity_id == moving.entity);
    g.lobby_moves.returning.remove(&id);
    if current {
        conclude_return(g, player, id, died, result);
    }
}

pub(super) fn conclude_return(
    g: &mut Game,
    player: Option<&Player>,
    id: Id,
    died: bool,
    result: std::result::Result<(), Refusal>,
) {
    match result {
        Ok(()) => death::finish_lobby_departure(g, player, id, died),
        Err(reason) => {
            if let Some(p) = player {
                refused(p, reason);
            }
        }
    }
}

pub(super) fn left(g: &mut Game, p: &Player, id: Id) {
    if g.lobby_moves
        .arrivals
        .get(&id)
        .is_some_and(|w| w.entity == entity(p))
    {
        g.lobby_moves.arrivals.remove(&id);
    }
    poll_return(g, id, Some(p), None);
}

pub(super) fn tick(g: &mut Game, server: &Server) {
    let Some(lobby) = g.lobby.clone() else { return };
    for (id, reason) in std::mem::take(&mut *FAILED.lock().unwrap_or_else(PoisonError::into_inner))
    {
        poll_return(g, id, flow::player(server, id).as_ref(), Some(reason));
    }
    let returns: Vec<_> = g.lobby_moves.returning.keys().copied().collect();
    for id in returns {
        poll_return(g, id, flow::player(server, id).as_ref(), None);
    }
    poll_sent_back(g, server);
    accept_arrivals(g, server, &lobby);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_waits_for_every_member_from_the_configured_lobby() {
        let group = Entry::Launch(backrooms_handoff::Group {
            id: 42,
            members: vec![11, 22],
        });
        let waiting = |from: &str, entry| Waiting {
            entity: 0,
            until: 0,
            claim: Some((from.into(), entry)),
        };
        let mut arrivals = HashMap::from([(11, waiting("lobby", group.clone()))]);
        assert!(ready_rosters(&arrivals, "lobby").is_empty());
        arrivals.insert(22, waiting("other", group.clone()));
        assert!(ready_rosters(&arrivals, "lobby").is_empty());
        arrivals.insert(22, waiting("lobby", group.clone()));
        assert_eq!(ready_rosters(&arrivals, "lobby"), [(vec![11, 22], group)]);
    }

    /// A member whose connection closed after the hand-over never arrives: the others start nothing,
    /// are still waiting when that pass is long dead, and leave the wait at the deadline.
    #[test]
    fn a_party_missing_a_member_past_a_passs_life_starts_nothing_and_gives_up() {
        const PASS_TICKS: u64 = 30 * 20;
        let party = Entry::Launch(backrooms_handoff::Group {
            id: 42,
            members: vec![11, 22],
        });
        let arrived = Waiting {
            entity: 7,
            until: ARRIVAL_WAIT_TICKS,
            claim: Some(("lobby".into(), party.clone())),
        };
        let mut waiting = HashMap::from([(11, arrived)]);
        for tick in [PASS_TICKS + 1, ARRIVAL_WAIT_TICKS - 1] {
            assert!(give_up(&mut waiting, tick).is_empty(), "still waiting at {tick}");
            assert!(ready_rosters(&waiting, "lobby").is_empty(), "no run short of one");
        }
        assert_eq!(give_up(&mut waiting, ARRIVAL_WAIT_TICKS), [vec![(11, 7)]]);
        assert!(waiting.is_empty() && ready_rosters(&waiting, "lobby").is_empty());
    }

    /// A slow member who joins after the first one has waited more than a pass's life still
    /// completes the party.
    #[test]
    fn a_member_who_arrives_late_but_inside_the_wait_starts_the_whole_party() {
        let party = Entry::Launch(backrooms_handoff::Group {
            id: 42,
            members: vec![11, 22],
        });
        let arrived = |until| Waiting {
            entity: 0,
            until,
            claim: Some(("lobby".into(), party.clone())),
        };
        let mut waiting = HashMap::from([(11, arrived(ARRIVAL_WAIT_TICKS))]);
        let late = 45 * 20;
        assert!(give_up(&mut waiting, late).is_empty());
        waiting.insert(22, arrived(late + ARRIVAL_WAIT_TICKS));
        assert_eq!(ready_rosters(&waiting, "lobby"), [(vec![11, 22], party)]);
    }

    /// The wait ran out with one member missing: those who arrived go back to the lobby together, in
    /// one move, and only a refused move disconnects them. Nobody's run or kept seat is touched.
    #[test]
    fn a_party_that_did_not_all_arrive_goes_back_to_the_lobby_in_one_move() {
        let party = Entry::Launch(backrooms_handoff::Group {
            id: 42,
            members: vec![11, 22, 33],
        });
        let arrived = |until, entity| Waiting {
            entity,
            until,
            claim: Some(("lobby".into(), party.clone())),
        };
        // 22 came 20 seconds after 11; 33 never comes.
        let mut waiting = HashMap::from([
            (11, arrived(ARRIVAL_WAIT_TICKS, 1)),
            (22, arrived(ARRIVAL_WAIT_TICKS + 400, 2)),
        ]);
        assert!(give_up(&mut waiting, ARRIVAL_WAIT_TICKS - 1).is_empty());
        let gone = give_up(&mut waiting, ARRIVAL_WAIT_TICKS);
        assert_eq!(gone, [vec![(11, 1), (22, 2)]]);
        assert!(waiting.is_empty());

        let mut calls = 0;
        submit_send_back(&gone[0], Some("lobby-id"), |players, to, data| {
            calls += 1;
            let ids: Vec<_> = players.iter().copied().map(host::id_of).collect();
            assert_eq!(ids, [11, 22]);
            assert_eq!(to, Some("lobby-id"));
            assert_eq!(data, Some(PARTY_INCOMPLETE));
        });
        assert_eq!(calls, 1);
        assert_eq!(Entry::decode(PARTY_INCOMPLETE, 11), None, "no launch of its own");

        let moved = Ok(vec![host::uuid_of(11), host::uuid_of(22)]);
        assert!(stayed(&gone[0], &moved).is_empty());
        for refusal in [Refusal::Full, Refusal::NotRunning, Refusal::NoPermission] {
            assert_eq!(stayed(&gone[0], &Err(refusal)), gone[0]);
        }

        // No run starts and no seat is spent or ended on this way back.
        let code = include_str!("server_move.rs").replace("\r\n", "\n");
        let way = &code[code.find("fn send_back(").unwrap()..code.find("fn admission(").unwrap()];
        for forbidden in [
            "joined_with",
            "takes_up_kept_run",
            "finish_lobby_departure",
            "end_run",
            "keep_run",
        ] {
            assert!(!way.contains(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn only_the_lobbys_continue_returns_to_a_saved_run() {
        for members in [vec![11], vec![11, 22]] {
            let group = backrooms_handoff::Group { id: 42, members };
            let launch = Entry::Launch(group.clone());
            assert_eq!(admission(&launch), (Some(group), false));
        }
        assert_eq!(admission(&Entry::Continue), (None, true));
    }

    /// A reload on the game server: no second arrival comes for a player already there, so he
    /// starts a new run instead of waiting to be kicked.
    #[test]
    fn a_player_present_at_a_reload_is_taken_in_not_left_waiting() {
        let code = include_str!("mod.rs").replace("\r\n", "\n");
        let take_in = &code[code.find("pub fn take_in(").unwrap()..];
        let take_in = &take_in[..take_in.find("\n}\n").unwrap()];
        assert!(take_in.contains("flow::joined_with(g, player, None, false)"));
        assert!(!take_in.contains("await_arrival"));
        assert!(take_in.contains("crawl::taken_in("));
    }

    /// A move is not instant: until it is answered the death bar takes no press, and a paid order
    /// that arrives then is kept instead of used.
    #[test]
    fn no_respawn_is_spent_while_the_move_to_the_lobby_is_on_its_way() {
        let body = |code: &'static str, head: &str| {
            let code = code.replace("\r\n", "\n");
            let from = &code[code.find(head).unwrap()..];
            from[..from.find("\n}\n").unwrap()].to_string()
        };
        let choose = body(include_str!("death.rs"), "pub fn choose(");
        let guard = choose.find("server_move::leaving(g, id)").unwrap();
        assert!(guard < choose.find("respawn(g, server, p, id)").unwrap());
        assert!(guard < choose.find("spectate(g, server, p, id)").unwrap());
        let on_bar = body(include_str!("shop.rs"), "pub(super) fn on_bar(");
        assert!(on_bar.contains("!super::server_move::leaving(g, id)"));
    }

    #[test]
    fn return_moves_one_player_to_the_configured_lobby_or_main() {
        for target in [Some("lobby-panel-id"), None] {
            let mut calls = 0;
            submit_return(42, target, |players, to, data| {
                calls += 1;
                assert_eq!(
                    players.iter().copied().map(host::id_of).collect::<Vec<_>>(),
                    [42]
                );
                assert_eq!(to, target);
                assert_eq!(data, None);
            });
            assert_eq!(calls, 1);
        }
    }
}

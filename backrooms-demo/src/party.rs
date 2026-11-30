//! Parties and sessions, as a state machine with no host calls, on the Creator Kit's lobby modules:
//! the partner links and the entry consent are the kit's [`Partners`], the sessions, the lobby
//! groups and the kept seats its [`SessionSeats`].
//!
//! A session is the group of players who play one run together and see each other.
//!
//! - **From the lobby.** Players who walked into a lobby zone together arrive with one ticket
//!   group; the first to join creates the session and the others join it
//!   ([`Parties::start_group`]). Walking into the zone was the consent, so there is no prompt.
//! - **Without tickets** (a dev server), the office flow: a player invites another in the office
//!   with `/party`, the other accepts, and they are partners until one leaves. When a player
//!   noclips into the Backrooms with partners standing in the office, the original game's consent
//!   flow runs over them: the leader chooses (20 s, then alone), each partner accepts or declines
//!   (25 s), and the session starts with those who accepted.
//! - **A quit keeps the seat** for 5 minutes: the player is away, still a member, and a rejoin
//!   returns him to his session while another member is online ([`Parties::rejoin`]).

use creator_kit::lobby::partners::{Action as KitAction, EntryPolicy, PartnerError, Partners};
use creator_kit::lobby::seats::SessionSeats;

use crate::data::Id;

/// The leader's choice times out after 20 s (`CHOICE_TIMEOUT_TICKS`).
pub const CHOICE_TIMEOUT_TICKS: u64 = 20 * 20;
/// The partners' answers time out after 25 s (`INVITE_TIMEOUT_TICKS`); also a `/party` invite's.
pub const INVITE_TIMEOUT_TICKS: u64 = 20 * 25;
/// Partners one player can have at once (a bound for the plugin's memory; the original game's own partner limit
/// is not part of the Backrooms code).
pub const MAX_PARTNERS: usize = 7;
/// A quitter's seat is kept 5 minutes.
pub const SEAT_TICKS: u64 = 20 * 60 * 5;
/// Members of a lobby group who join this long after the first one still join his session: the
/// lobby's ticket lifetime (30 s by default) plus 10 s for the transfers.
pub const GROUP_WINDOW_TICKS: u64 = 20 * (30 + 10);

/// The kit's entry policy with the game's numbers.
const POLICY: EntryPolicy = EntryPolicy {
    max_partners: MAX_PARTNERS,
    choice_ticks: CHOICE_TIMEOUT_TICKS,
    answer_ticks: INVITE_TIMEOUT_TICKS,
};

/// What the caller must do, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Ask the leader whether the partners come along (dialog or chest).
    LeaderPrompt {
        leader: Id,
        request: u64,
        partners: Vec<Id>,
    },
    /// Ask a partner to join the leader's run.
    Invite {
        to: Id,
        leader: Id,
        request: u64,
    },
    /// `backrooms.party.status` to everyone invited.
    Status {
        to: Vec<Id>,
        accepted: usize,
        invited: usize,
    },
    /// `backrooms.party.accepted` / `declined` to the player who answered.
    Accepted(Id),
    Declined(Id),
    /// A new session: unlock and send every member to Level 0.
    Start(Vec<Id>),
    /// One member of a lobby group goes in on his own, in the session he has (unlock, Level 0).
    Enter(Id),
    /// A quitter's seat ran out: his kept story goes.
    SeatExpired(Id),
}

/// Why `/party` refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyError {
    SelfInvite,
    AlreadyPartners,
    Full,
    NotAvailable,
    NoInvite,
    NoPartners,
}

impl From<PartnerError> for PartyError {
    fn from(e: PartnerError) -> Self {
        match e {
            PartnerError::Yourself => Self::SelfInvite,
            PartnerError::AlreadyPartners => Self::AlreadyPartners,
            PartnerError::Full => Self::Full,
            PartnerError::NotAvailable => Self::NotAvailable,
            PartnerError::NoInvite => Self::NoInvite,
            PartnerError::NoPartners => Self::NoPartners,
        }
    }
}

/// Every party, pending answer and session of the server.
#[derive(Debug)]
pub struct Parties {
    partners: Partners,
    seats: SessionSeats<u64>,
    /// The last session id given.
    next: u64,
}

impl Default for Parties {
    fn default() -> Self {
        Self {
            // A quit keeps a player's partners; they end when the kept seat runs out (`tick`).
            partners: Partners::new(POLICY).with_links_kept_on_quit(true),
            seats: SessionSeats::new(SEAT_TICKS),
            next: 0,
        }
    }
}

/// `available` and not in a session: who may be asked to come along.
fn free<'a>(
    seats: &'a SessionSeats<u64>,
    available: &'a dyn Fn(Id) -> bool,
) -> impl Fn(Id) -> bool + 'a {
    move |p| available(p) && seats.session_of(p).is_none()
}

impl Parties {
    fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// The kit's actions as the game's; a new session for each start.
    fn actions(&mut self, kit: Vec<KitAction>) -> Vec<Action> {
        let mut out = Vec::with_capacity(kit.len());
        for a in kit {
            out.push(match a {
                KitAction::LeaderPrompt {
                    leader,
                    request,
                    partners,
                } => Action::LeaderPrompt {
                    leader,
                    request,
                    partners,
                },
                KitAction::Invite {
                    to,
                    leader,
                    request,
                } => Action::Invite {
                    to,
                    leader,
                    request,
                },
                KitAction::Status {
                    to,
                    accepted,
                    invited,
                } => Action::Status {
                    to,
                    accepted,
                    invited,
                },
                KitAction::Accepted(id) => Action::Accepted(id),
                KitAction::Declined(id) => Action::Declined(id),
                KitAction::Start(members) => match self.start(members) {
                    Some(a) => a,
                    None => continue,
                },
            });
        }
        out
    }

    // ------------------------------------------------------------ /party

    /// `/party invite`: `available` says the target is online and in the office.
    ///
    /// # Errors
    /// Why the invite was refused.
    pub fn invite(
        &mut self,
        from: Id,
        to: Id,
        now: u64,
        available: bool,
    ) -> Result<(), PartyError> {
        Ok(self.partners.invite(from, to, now, available)?)
    }

    /// `/party accept`: the last invite of this player, if it has not run out. Returns the inviter.
    ///
    /// # Errors
    /// No live invite, or one of the two has too many partners now.
    pub fn accept(&mut self, by: Id, now: u64) -> Result<Id, PartyError> {
        Ok(self.partners.accept(by, now)?)
    }

    /// `/party leave`: ends every partnership of the player; returns the former partners.
    ///
    /// # Errors
    /// The player had no partner.
    pub fn leave_party(&mut self, id: Id) -> Result<Vec<Id>, PartyError> {
        Ok(self.partners.leave(id)?)
    }

    /// The player's partners.
    #[must_use]
    pub fn partners_of(&self, id: Id) -> Vec<Id> {
        self.partners.partners_of(id)
    }

    // ------------------------------------------------------------ entry consent

    /// The leader went through the wall. A member of a lobby group goes in alone, in his session:
    /// walking into the lobby zone was the consent. A partner is eligible when `available` (online,
    /// in the office) and not in a session.
    pub fn prompt_entry(
        &mut self,
        leader: Id,
        now: u64,
        available: &dyn Fn(Id) -> bool,
    ) -> Vec<Action> {
        if self.partners.is_pending(leader) {
            return Vec::new();
        }
        if self.in_group_session(leader) {
            return vec![Action::Enter(leader)];
        }
        let kit = self
            .partners
            .prompt_entry(leader, now, &free(&self.seats, available));
        self.actions(kit)
    }

    /// Whether the leader still has a choice open (the noclip waits for it).
    #[must_use]
    pub fn is_pending(&self, leader: Id) -> bool {
        self.partners.is_pending(leader)
    }

    /// The leader's choice.
    pub fn leader_choice(
        &mut self,
        leader: Id,
        request: u64,
        invite: bool,
        now: u64,
        available: &dyn Fn(Id) -> bool,
    ) -> Vec<Action> {
        let kit = self.partners.leader_choice(
            leader,
            request,
            invite,
            now,
            &free(&self.seats, available),
        );
        self.actions(kit)
    }

    /// `respond`: a partner's answer. `online` says the partner is still connected.
    pub fn respond(
        &mut self,
        player: Id,
        leader: Id,
        request: u64,
        accepted: bool,
        online: bool,
        available: &dyn Fn(Id) -> bool,
    ) -> Vec<Action> {
        let kit = self.partners.respond(
            player,
            leader,
            request,
            accepted,
            online,
            &free(&self.seats, available),
        );
        self.actions(kit)
    }

    /// The prompts and invitations whose time ran out (only while one is open), and the kept
    /// seats that ran out (only at the next one's deadline). A player whose seat ran out is gone
    /// for good: their partnerships end with it.
    pub fn tick(&mut self, now: u64, available: &dyn Fn(Id) -> bool) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.partners.busy() {
            let kit = self.partners.tick(now, &free(&self.seats, available));
            actions = self.actions(kit);
        }
        if self.seats.next_expiry().is_some_and(|t| t <= now) {
            let mut expired: Vec<Id> = self
                .seats
                .expire(now)
                .into_iter()
                .map(|e| e.player)
                .collect();
            expired.sort_unstable();
            for &gone in &expired {
                // Refused only when he had no partner.
                let _ = self.partners.leave(gone);
            }
            actions.extend(expired.into_iter().map(Action::SeatExpired));
        }
        actions
    }

    /// A player quit: their prompts go, an open invitation to them counts as declined, the ones
    /// they sent can no longer be accepted, and their seat in a session is kept for
    /// [`SEAT_TICKS`]. Partnerships stay over the quit; without a session there is no seat to run
    /// out, and they stay while the script runs.
    pub fn on_quit(&mut self, player: Id, now: u64, available: &dyn Fn(Id) -> bool) -> Vec<Action> {
        let kit = self.partners.quit(player, &free(&self.seats, available));
        let actions = self.actions(kit);
        self.seats.quit(player, now);
        actions
    }

    /// A player joined again: back into his kept seat when his session has a member online
    /// (`true`); otherwise the seat goes (`false`) and he starts over.
    pub fn rejoin(&mut self, id: Id) -> bool {
        self.seats.rejoin(id)
    }

    /// Whether the player quit and his seat is still kept.
    #[must_use]
    pub fn is_away(&self, id: Id) -> bool {
        self.seats.is_away(id)
    }

    // ------------------------------------------------------------ sessions

    /// A new session of `members` (the leader first), in the order the game always started them:
    /// by id, the leader swapped to the front.
    fn start(&mut self, members: Vec<Id>) -> Option<Action> {
        let leader = *members.first()?;
        let mut ordered = members;
        ordered.sort_unstable();
        if let Some(pos) = ordered.iter().position(|m| *m == leader) {
            ordered.swap(0, pos);
        }
        let id = self.next_id();
        for m in &ordered {
            self.seats.join(*m, id);
        }
        Some(Action::Start(ordered))
    }

    /// A session of his own, if he has none.
    pub fn ensure_solo(&mut self, id: Id) {
        if self.seats.session_of(id).is_none() {
            let s = self.next_id();
            self.seats.join(id, s);
        }
    }

    /// `leave`.
    pub fn leave_session(&mut self, id: Id) {
        self.seats.leave_session(id);
    }

    /// A player the lobby sent with ticket group `group` (whose members are `members`, in the
    /// lobby's order) joined at tick `now`. The
    /// group's first member to join creates the session; members who join within
    /// [`GROUP_WINDOW_TICKS`] of that join it.
    pub fn start_group(&mut self, id: Id, group: u128, members: &[Id], now: u64) {
        self.seats.leave_session(id);
        let fresh = self.next + 1;
        let session =
            self.seats
                .admit_verified_group(group, members, id, now, GROUP_WINDOW_TICKS, || fresh);
        if session == fresh {
            self.next = fresh;
        }
    }

    /// The members of a lobby group's session in the ticket's order (the player's session
    /// otherwise, in [`session_members`](Self::session_members) order).
    /// A member who came in later by `/continue` follows the ticket's members.
    #[must_use]
    pub fn ticket_order(&self, id: Id) -> Vec<Id> {
        if !self.seats.in_group_session(id) {
            return self.session_members(id);
        }
        let mut order = self.seats.ticket_order(id);
        if let Some(s) = self.seats.session_of(id) {
            for m in self.seats.members_of(s) {
                if !order.contains(&m) {
                    order.push(m);
                }
            }
        }
        order
    }

    /// The order in which a session's members take Level 37's moorings: the ticket's
    /// for a lobby group's session, else the members in id order, the same list for every member.
    /// ([`ticket_order`](Self::ticket_order) puts the player himself first outside a lobby group,
    /// so every member of a party made in the office took the first mooring.)
    #[must_use]
    pub fn dock_order(&self, id: Id) -> Vec<Id> {
        if self.seats.in_group_session(id) {
            return self.ticket_order(id);
        }
        self.seats
            .session_of(id)
            .map_or_else(|| vec![id], |s| self.seats.members_of(s))
    }

    /// Whether the player's session was made from a lobby group.
    #[must_use]
    pub fn in_group_session(&self, id: Id) -> bool {
        self.seats.in_group_session(id)
    }

    /// Whether two players share a session.
    #[must_use]
    pub fn same_session(&self, a: Id, b: Id) -> bool {
        a == b
            || self
                .seats
                .session_of(a)
                .is_some_and(|s| self.seats.session_of(b) == Some(s))
    }

    /// `members`: the session, the player first.
    #[must_use]
    pub fn session_members(&self, id: Id) -> Vec<Id> {
        let mut out = vec![id];
        if let Some(s) = self.seats.session_of(id) {
            out.extend(self.seats.members_of(s).into_iter().filter(|m| *m != id));
        }
        out
    }

    /// Whether the player is in a session.
    #[must_use]
    pub fn in_session(&self, id: Id) -> bool {
        self.seats.session_of(id).is_some()
    }

    /// The id of the player's session, if he is in one.
    #[must_use]
    pub fn session_of(&self, id: Id) -> Option<u64> {
        self.seats.session_of(id)
    }

    /// Whether the session still has members (online or away with a kept seat).
    #[must_use]
    pub fn has_session(&self, session: u64) -> bool {
        !self.seats.members_of(session).is_empty()
    }

    /// The members of a session, in id order.
    #[must_use]
    pub fn members_of(&self, session: u64) -> Vec<Id> {
        self.seats.members_of(session)
    }

    /// `/continue` into a run his group still plays: he leaves his own session and joins that
    /// one, at the end of its order. `false`: that session is gone or full.
    pub fn join_session(&mut self, id: Id, session: u64) -> bool {
        if self.seats.session_of(id) == Some(session) {
            return true;
        }
        let members = self.seats.members_of(session);
        if members.is_empty() || members.len() > MAX_PARTNERS {
            return false;
        }
        self.seats.join(id, session);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Id = 1;
    const B: Id = 2;
    const C: Id = 3;

    fn all(_: Id) -> bool {
        true
    }

    fn partners() -> Parties {
        let mut p = Parties::default();
        p.invite(A, B, 0, true).unwrap();
        assert_eq!(p.accept(B, 10), Ok(A));
        p.invite(A, C, 0, true).unwrap();
        assert_eq!(p.accept(C, 10), Ok(A));
        p
    }

    #[test]
    fn party_invites_accept_leave_and_time_out() {
        let mut p = Parties::default();
        assert_eq!(p.invite(A, A, 0, true), Err(PartyError::SelfInvite));
        assert_eq!(p.invite(A, B, 0, false), Err(PartyError::NotAvailable));
        p.invite(A, B, 0, true).unwrap();
        assert_eq!(
            p.accept(B, INVITE_TIMEOUT_TICKS + 1),
            Err(PartyError::NoInvite),
            "25 s ran out"
        );
        p.invite(A, B, 0, true).unwrap();
        assert_eq!(p.accept(B, 5), Ok(A));
        assert_eq!(p.invite(B, A, 6, true), Err(PartyError::AlreadyPartners));
        assert_eq!(p.partners_of(A), vec![B]);
        assert_eq!(p.leave_party(B), Ok(vec![A]));
        assert!(p.partners_of(A).is_empty());
        assert_eq!(p.leave_party(B), Err(PartyError::NoPartners));
    }

    #[test]
    fn the_party_is_bounded() {
        let mut p = Parties::default();
        for i in 0..MAX_PARTNERS as Id {
            p.invite(100, 200 + i, 0, true).unwrap();
            p.accept(200 + i, 1).unwrap();
        }
        assert_eq!(p.invite(100, 999, 2, true), Err(PartyError::Full));
    }

    #[test]
    fn alone_the_session_starts_at_once() {
        let mut p = Parties::default();
        assert_eq!(p.prompt_entry(A, 0, &all), vec![Action::Start(vec![A])]);
        assert!(p.in_session(A));
    }

    #[test]
    fn the_leader_choice_times_out_to_alone_after_20_seconds() {
        let mut p = partners();
        let actions = p.prompt_entry(A, 100, &all);
        let Action::LeaderPrompt {
            request, partners, ..
        } = &actions[0]
        else {
            panic!("{actions:?}")
        };
        assert_eq!(partners, &vec![B, C]);
        assert!(p.is_pending(A));
        assert!(
            p.prompt_entry(A, 101, &all).is_empty(),
            "a second noclip waits for the choice"
        );
        assert!(p.tick(100 + CHOICE_TIMEOUT_TICKS - 1, &all).is_empty());
        assert_eq!(
            p.tick(100 + CHOICE_TIMEOUT_TICKS, &all),
            vec![Action::Start(vec![A])]
        );
        assert!(
            p.leader_choice(A, *request, true, 500, &all).is_empty(),
            "the old answer is ignored"
        );
    }

    #[test]
    fn partners_accept_or_decline_and_the_session_starts_when_all_answered() {
        let mut p = partners();
        let Action::LeaderPrompt { request, .. } = p.prompt_entry(A, 0, &all)[0].clone() else {
            panic!()
        };
        let actions = p.leader_choice(A, request, true, 10, &all);
        let invites: Vec<_> = actions
            .iter()
            .filter(|a| matches!(a, Action::Invite { .. }))
            .collect();
        assert_eq!(invites.len(), 2);
        let Action::Invite { request: entry, .. } = invites[0].clone() else {
            panic!()
        };
        assert!(actions.contains(&Action::Status {
            to: vec![A, B, C],
            accepted: 1,
            invited: 3
        }));
        let r = p.respond(B, A, entry, true, true, &all);
        assert_eq!(
            r,
            vec![
                Action::Accepted(B),
                Action::Status {
                    to: vec![A, B, C],
                    accepted: 2,
                    invited: 3
                }
            ]
        );
        let r = p.respond(C, A, entry, false, true, &all);
        assert_eq!(r.last(), Some(&Action::Start(vec![A, B])));
        assert!(r.contains(&Action::Declined(C)));
        assert!(p.same_session(A, B) && !p.same_session(A, C));
        assert_eq!(p.session_members(B), vec![B, A]);
    }

    #[test]
    fn invitations_time_out_after_25_seconds() {
        let mut p = partners();
        let Action::LeaderPrompt { request, .. } = p.prompt_entry(A, 0, &all)[0].clone() else {
            panic!()
        };
        let actions = p.leader_choice(A, request, true, 0, &all);
        let Action::Invite { request: entry, .. } = actions[0].clone() else {
            panic!()
        };
        p.respond(B, A, entry, true, true, &all);
        assert!(p.tick(INVITE_TIMEOUT_TICKS - 1, &all).is_empty());
        assert_eq!(
            p.tick(INVITE_TIMEOUT_TICKS, &all),
            vec![Action::Start(vec![A, B])]
        );
        assert!(
            p.respond(C, A, entry, true, true, &all).is_empty(),
            "too late"
        );
    }

    #[test]
    fn a_quitting_partner_counts_as_declined_and_partners_in_the_backrooms_are_not_asked() {
        let mut p = partners();
        let in_office = |id: Id| id != C;
        let Action::LeaderPrompt {
            request, partners, ..
        } = p.prompt_entry(A, 0, &in_office)[0].clone()
        else {
            panic!()
        };
        assert_eq!(partners, vec![B]);
        let actions = p.leader_choice(A, request, true, 0, &in_office);
        assert_eq!(
            actions
                .iter()
                .filter(|a| matches!(a, Action::Invite { .. }))
                .count(),
            1
        );
        let gone = |id: Id| id != C && id != B;
        assert_eq!(p.on_quit(B, 0, &gone), vec![Action::Start(vec![A])]);
    }

    #[test]
    fn sessions_are_left_on_death_and_rejoined_alone() {
        let mut p = Parties::default();
        p.ensure_solo(A);
        p.ensure_solo(B);
        assert!(!p.same_session(A, B));
        p.leave_session(A);
        assert!(!p.in_session(A));
        p.ensure_solo(A);
        assert!(p.in_session(A));
    }

    const G: u128 = 0xabc;

    #[test]
    fn a_group_forms_one_session_and_a_late_member_joins_it_within_the_window() {
        let mut p = Parties::default();
        let members = [A, B, C];
        p.start_group(A, G, &members, 100);
        assert!(p.in_session(A));
        p.start_group(B, G, &members, 100 + GROUP_WINDOW_TICKS);
        assert!(p.same_session(A, B), "a member a little later");
        assert_eq!(p.session_members(A), vec![A, B]);
        p.start_group(C, G, &members, 101 + GROUP_WINDOW_TICKS);
        assert!(p.in_session(C));
        assert!(!p.same_session(A, C), "too late: a session of his own");
        // Another group never joins this one.
        p.start_group(4, 0xdef, &[4, 5], 100);
        assert!(!p.same_session(A, 4));
    }

    /// The session id names a party's fake blocks; it lives as long as the session has members.
    #[test]
    fn a_session_has_one_id_while_it_has_members() {
        let mut p = Parties::default();
        assert_eq!(p.session_of(A), None);
        p.start_group(A, G, &[A, B], 0);
        p.start_group(B, G, &[A, B], 0);
        let s = p.session_of(A).expect("a session");
        assert_eq!(p.session_of(B), Some(s));
        assert!(p.has_session(s));
        p.leave_session(A);
        p.leave_session(B);
        assert_eq!(p.session_of(A), None);
        assert!(!p.has_session(s), "the last member left");
    }

    #[test]
    fn the_ticket_order_names_the_first_member() {
        let mut p = Parties::default();
        p.start_group(C, G, &[B, C, A], 0);
        p.start_group(A, G, &[B, C, A], 1);
        assert_eq!(
            p.ticket_order(A),
            vec![C, A],
            "the members who came, in ticket order"
        );
    }

    #[test]
    fn a_group_member_walks_in_alone_without_prompts() {
        let mut p = partners();
        p.start_group(A, G, &[A, B], 0);
        p.start_group(B, G, &[A, B], 0);
        assert_eq!(p.prompt_entry(A, 5, &all), vec![Action::Enter(A)]);
        assert!(!p.is_pending(A));
        assert!(p.same_session(A, B), "the session the lobby made stays");
    }

    #[test]
    fn a_seat_is_kept_for_five_minutes_then_expires() {
        let mut p = Parties::default();
        p.start_group(A, G, &[A, B], 0);
        p.start_group(B, G, &[A, B], 0);
        assert!(p.on_quit(B, 1_000, &all).is_empty());
        assert!(p.is_away(B));
        assert!(p.same_session(A, B), "his seat is kept");
        assert!(p.tick(1_000 + SEAT_TICKS - 1, &all).is_empty());
        assert_eq!(
            p.tick(1_000 + SEAT_TICKS, &all),
            vec![Action::SeatExpired(B)]
        );
        assert!(!p.in_session(B) && !p.is_away(B));
        assert_eq!(p.session_members(A), vec![A]);
    }

    /// A dropped connection does not end a partnership: back within the kept seat, the player and their partners
    /// are partners still.
    #[test]
    fn a_quit_keeps_his_partners() {
        let mut p = partners();
        p.start_group(B, G, &[B], 0);
        p.on_quit(B, 100, &all);
        assert_eq!(p.partners_of(A), vec![B, C]);
        assert_eq!(p.partners_of(B), vec![A]);
        assert!(p.tick(100 + SEAT_TICKS - 1, &all).is_empty());
        assert_eq!(p.partners_of(A), vec![B, C], "while the seat is kept");
        // One who never was in a session has no seat to run out: the links stay.
        p.on_quit(C, 200, &all);
        p.tick(200 + 10 * SEAT_TICKS, &all);
        assert!(p.partners_of(A).contains(&C));
    }

    /// The kept seat running out is when a player is gone for good: their partnerships end on both sides, and only
    /// theirs.
    #[test]
    fn an_expired_seat_ends_his_partnerships() {
        let mut p = partners();
        p.start_group(B, G, &[B], 0);
        p.on_quit(B, 100, &all);
        assert_eq!(p.tick(100 + SEAT_TICKS, &all), vec![Action::SeatExpired(B)]);
        assert!(p.partners_of(B).is_empty());
        assert_eq!(p.partners_of(A), vec![C]);
        assert_eq!(p.partners_of(C), vec![A]);
    }

    /// An invitation ends with the connection of whoever sent it.
    #[test]
    fn an_invitation_of_a_player_who_quit_cannot_be_accepted() {
        let mut p = Parties::default();
        p.invite(A, B, 0, true).unwrap();
        p.on_quit(A, 10, &all);
        assert_eq!(p.accept(B, 20), Err(PartyError::NoInvite));
    }

    #[test]
    fn a_rejoin_by_uuid_returns_to_the_kept_seat() {
        let mut p = Parties::default();
        p.start_group(A, G, &[A, B], 0);
        p.start_group(B, G, &[A, B], 0);
        p.on_quit(B, 10, &all);
        assert!(p.rejoin(B), "A is still online");
        assert!(!p.is_away(B));
        assert!(p.same_session(A, B));
        assert!(
            p.tick(10 + SEAT_TICKS, &all).is_empty(),
            "the seat is his again"
        );
    }

    #[test]
    fn a_rejoin_without_an_online_member_starts_over() {
        let mut p = Parties::default();
        p.start_group(A, G, &[A, B], 0);
        p.start_group(B, G, &[A, B], 0);
        p.on_quit(A, 10, &all);
        p.on_quit(B, 20, &all);
        assert!(!p.rejoin(B), "nobody of his session is online");
        assert!(!p.in_session(B), "the old seat is gone");
        assert!(p.is_away(A), "A's seat is A's");
        assert!(!p.rejoin(5), "a player without a seat");
    }

    /// Every member of a party made in the office reads the same mooring order, so no
    /// two take the same mooring; a lobby group's keeps the ticket's.
    #[test]
    fn a_partys_members_read_one_dock_order() {
        let mut p = partners();
        let Action::LeaderPrompt { request, .. } = p.prompt_entry(A, 0, &all)[0].clone() else {
            panic!()
        };
        let actions = p.leader_choice(A, request, true, 10, &all);
        let Some(Action::Invite { request: entry, .. }) = actions
            .iter()
            .find(|a| matches!(a, Action::Invite { .. }))
            .cloned()
        else {
            panic!()
        };
        p.respond(B, A, entry, true, true, &all);
        p.respond(C, A, entry, true, true, &all);
        assert!(p.same_session(A, B) && p.same_session(A, C));
        let orders: Vec<Vec<Id>> = [A, B, C].iter().map(|m| p.dock_order(*m)).collect();
        assert!(orders.iter().all(|o| *o == orders[0]), "{orders:?}");
        let slots: std::collections::HashSet<usize> = [A, B, C]
            .iter()
            .map(|m| crate::boats::slot_of(&p.dock_order(*m), *m))
            .collect();
        assert_eq!(slots.len(), 3);
        let mut g = Parties::default();
        g.start_group(C, 9, &[C, A], 0);
        g.start_group(A, 9, &[C, A], 5);
        assert_eq!(g.dock_order(A), vec![C, A]);
        assert_eq!(Parties::default().dock_order(B), vec![B], "alone");
    }

    /// A player who comes back into a lobby group's session by `/continue` follows the ticket's
    /// members in its order, as before the kit.
    #[test]
    fn a_continue_join_follows_the_ticket_order() {
        let mut p = Parties::default();
        p.start_group(C, 9, &[C, A], 0);
        p.start_group(A, 9, &[C, A], 5);
        let s = p.session_of(C).unwrap();
        p.ensure_solo(B);
        assert!(p.join_session(B, s));
        assert_eq!(p.ticket_order(A), vec![C, A, B]);
        assert!(p.in_group_session(B));
        assert_eq!(p.session_members(B), vec![B, A, C]);
    }
}

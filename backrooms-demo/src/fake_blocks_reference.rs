//! The fake-block layer of `backrooms-demo` 0.1.2, kept only as the reference the kit's
//! [`creator_kit::views::FakeBlocks`] is compared with, tick for tick (its own tests are the ones
//! the game had). The game's layer is the kit's now ([`super::FakeBlocks`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::data::Id;
use crate::spectate::Stop;

/// A block position in the world.
pub type Pos = (i32, i32, i32);
/// A block state id of this server.
pub type State = u16;
/// One party (its session id) in one stop.
pub type View = (u64, Stop);

/// Host calls for all players together per tick, at most.
pub const CALLS_PER_TICK: usize = 32;
/// Changes in one call, at most.
pub const BATCH_MAX: usize = 1024;
/// Queued blocks looked at per tick, at most: the ones that need no packet cost no host call, but
/// the tick's own work stays bounded too.
pub const LOOK_PER_TICK: usize = 4096;

/// One block change to send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    pub member: Id,
    pub pos: Pos,
    pub state: State,
}

/// One host call: changes for one member's client. A member told with `send-block-changes` gets
/// all his changes of a tick in one call (the server writes one section update per chunk
/// section); a member marked [`FakeBlocks::one_block_per_call`] gets one change per call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    pub member: Id,
    pub changes: Vec<(Pos, State)>,
}

#[derive(Debug, Default)]
struct Member {
    /// His client is told one block per call (no list call for it).
    single: bool,
    view: Option<View>,
    /// A second layer over his view, which others of his party do not see.
    overlay: Option<View>,
    /// What his client was told, where it differs from the world.
    shown: HashMap<Pos, State>,
    /// Blocks to look at, nearest first (squared distance at queue time).
    queue: BTreeSet<(i64, Pos)>,
    queued: std::collections::HashSet<Pos>,
    /// Queued blocks sent even when the layer thinks his client shows them right.
    forced: std::collections::HashSet<Pos>,
}

/// Every view's fake blocks and every member's client.
#[derive(Debug, Default)]
pub struct FakeBlocks {
    views: HashMap<View, HashMap<Pos, State>>,
    /// Blocks over a view, only for the members attached to them.
    overlays: HashMap<View, HashMap<Pos, State>>,
    members: BTreeMap<Id, Member>,
    turn: usize,
}

fn distance2(a: Pos, b: Pos) -> i64 {
    let d = |x: i32, y: i32| i64::from(x - y).pow(2);
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

impl FakeBlocks {
    /// The fake state of `pos` in `view` (`Some`), or the world's (`None`).
    pub fn set(&mut self, view: View, pos: Pos, state: Option<State>) {
        match state {
            Some(s) => {
                self.views.entry(view).or_default().insert(pos, s);
            }
            None => {
                if let Some(blocks) = self.views.get_mut(&view) {
                    blocks.remove(&pos);
                    if blocks.is_empty() {
                        self.views.remove(&view);
                    }
                }
            }
        }
    }

    #[must_use]
    pub fn get(&self, view: View, pos: Pos) -> Option<State> {
        self.views.get(&view).and_then(|b| b.get(&pos)).copied()
    }

    /// Whether `view` has any fake block now.
    #[must_use]
    pub fn has_blocks(&self, view: View) -> bool {
        self.views.get(&view).is_some_and(|b| !b.is_empty())
            || self.overlays.get(&view).is_some_and(|b| !b.is_empty())
    }

    /// The view the member sees now.
    #[must_use]
    pub fn view_of(&self, member: Id) -> Option<View> {
        self.members.get(&member).and_then(|m| m.view)
    }

    /// The member sees `view` from now on (`None`: the world as it is). Nothing is queued: the
    /// caller follows with [`sync`](Self::sync) once the member stands where he will be.
    pub fn attach(&mut self, member: Id, view: Option<View>) {
        self.members.entry(member).or_default().view = view;
    }

    /// The member's client is told one block per call from now on (a client the list call
    /// `send-block-changes` does not serve).
    pub fn one_block_per_call(&mut self, member: Id) {
        self.members.entry(member).or_default().single = true;
    }

    /// Whether the member's client is told one block per call.
    #[must_use]
    pub fn is_single(&self, member: Id) -> bool {
        self.members.get(&member).is_some_and(|m| m.single)
    }

    /// Queues `positions` for the member, nearest to `at` first.
    pub fn queue(&mut self, member: Id, at: Pos, positions: impl IntoIterator<Item = Pos>) {
        let Some(m) = self.members.get_mut(&member) else {
            return;
        };
        for p in positions {
            if m.queued.insert(p) {
                m.queue.insert((distance2(p, at), p));
            }
        }
    }

    /// Puts the member's client right: his view's blocks inside `held` and every block his client
    /// shows fake are looked at again; only those that differ are sent.
    pub fn sync(&mut self, member: Id, at: Pos, held: &dyn Fn(Pos) -> bool) {
        let Some(m) = self.members.get(&member) else {
            return;
        };
        let mut positions: Vec<Pos> = m.shown.keys().copied().collect();
        let layers = [
            m.view.and_then(|v| self.views.get(&v)),
            m.overlay.and_then(|v| self.overlays.get(&v)),
        ];
        for blocks in layers.into_iter().flatten() {
            positions.extend(blocks.keys().copied().filter(|p| held(*p)));
        }
        self.queue(member, at, positions);
    }

    /// The member's client may hold other blocks inside `area` than the layer thinks (a chunk
    /// reload, a teleport): every block there he may show fake, and his view's blocks there, are
    /// sent again with the state he should see, the world's included.
    pub fn resend(&mut self, member: Id, at: Pos, area: &dyn Fn(Pos) -> bool) {
        let Some(m) = self.members.get_mut(&member) else {
            return;
        };
        let mut positions: Vec<Pos> = m.shown.keys().copied().filter(|p| area(*p)).collect();
        m.shown.retain(|p, _| !area(*p));
        let layers = [
            m.view.and_then(|v| self.views.get(&v)),
            m.overlay.and_then(|v| self.overlays.get(&v)),
        ];
        for blocks in layers.into_iter().flatten() {
            positions.extend(blocks.keys().copied().filter(|p| area(*p)));
        }
        m.forced.extend(positions.iter().copied());
        self.queue(member, at, positions);
    }

    /// The overlay's fake state of `pos` (`Some`), or nothing over the view's (`None`).
    pub fn set_overlay(&mut self, view: View, pos: Pos, state: Option<State>) {
        match state {
            Some(s) => {
                self.overlays.entry(view).or_default().insert(pos, s);
            }
            None => {
                if let Some(blocks) = self.overlays.get_mut(&view) {
                    blocks.remove(&pos);
                    if blocks.is_empty() {
                        self.overlays.remove(&view);
                    }
                }
            }
        }
    }

    #[must_use]
    pub fn get_overlay(&self, view: View, pos: Pos) -> Option<State> {
        self.overlays.get(&view).and_then(|b| b.get(&pos)).copied()
    }

    /// The overlay the member sees now.
    #[must_use]
    pub fn overlay_of(&self, member: Id) -> Option<View> {
        self.members.get(&member).and_then(|m| m.overlay)
    }

    /// The member sees `overlay` over his view from now on (`None`: no overlay). As
    /// [`attach`](Self::attach), nothing is queued.
    pub fn attach_overlay(&mut self, member: Id, overlay: Option<View>) {
        self.members.entry(member).or_default().overlay = overlay;
    }

    /// The members who see `view`'s overlay now, in id order.
    #[must_use]
    pub fn members_of_overlay(&self, view: View) -> Vec<Id> {
        self.members
            .iter()
            .filter(|(_, m)| m.overlay == Some(view))
            .map(|(id, _)| *id)
            .collect()
    }

    /// The members who see `view` now, in id order.
    #[must_use]
    pub fn members_of(&self, view: View) -> Vec<Id> {
        self.members
            .iter()
            .filter(|(_, m)| m.view == Some(view))
            .map(|(id, _)| *id)
            .collect()
    }

    /// The member left the server: everything about his client goes.
    pub fn quit(&mut self, member: Id) {
        self.members.remove(&member);
    }

    /// Keeps only the views `keep` says (the others belong to sessions that ended).
    pub fn retain_views(&mut self, keep: impl Fn(&View) -> bool) {
        self.views.retain(|v, _| keep(v));
        self.overlays.retain(|v, _| keep(v));
    }

    /// Blocks queued for all members.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.members.values().map(|m| m.queue.len()).sum()
    }

    /// One tick of the pump: members take turns, each one's nearest queued blocks first, and a
    /// change goes out only where his client shows something else than it should. At most `calls`
    /// host calls in all, each a [`Batch`]. `real` is the world's block at a position.
    pub fn pump(&mut self, calls: usize, real: &dyn Fn(Pos) -> State) -> Vec<Batch> {
        let mut out: Vec<Batch> = Vec::new();
        let mut looked = 0;
        let mut ids: Vec<Id> = self
            .members
            .iter()
            .filter(|(_, m)| !m.queue.is_empty())
            .map(|(id, _)| *id)
            .collect();
        if ids.is_empty() {
            return out;
        }
        let start = self.turn % ids.len();
        ids.rotate_left(start);
        self.turn = self.turn.wrapping_add(1);
        while out.len() < calls && looked < LOOK_PER_TICK && !ids.is_empty() {
            ids.retain(|id| {
                if out.len() >= calls || looked >= LOOK_PER_TICK {
                    return true;
                }
                let Some(m) = self.members.get_mut(id) else {
                    return false;
                };
                let blocks = m.view.and_then(|v| self.views.get(&v));
                let over = m.overlay.and_then(|v| self.overlays.get(&v));
                let most = if m.single { 1 } else { BATCH_MAX };
                let mut changes = Vec::new();
                while changes.len() < most && looked < LOOK_PER_TICK {
                    let Some(&(d, p)) = m.queue.first() else {
                        break;
                    };
                    m.queue.remove(&(d, p));
                    m.queued.remove(&p);
                    looked += 1;
                    let world = real(p);
                    let want = over
                        .and_then(|b| b.get(&p))
                        .or_else(|| blocks.and_then(|b| b.get(&p)))
                        .copied()
                        .unwrap_or(world);
                    let has = m.shown.get(&p).copied().unwrap_or(world);
                    let force = m.forced.remove(&p);
                    if want != has || force {
                        if want == world {
                            m.shown.remove(&p);
                        } else {
                            m.shown.insert(p, want);
                        }
                        changes.push((p, want));
                    }
                }
                if !changes.is_empty() {
                    out.push(Batch {
                        member: *id,
                        changes,
                    });
                }
                !m.queue.is_empty()
            });
        }
        out
    }
}

/// The chunks a client holds, as the square of its view distance around its chunk (a superset of
/// the round view; a block update for a chunk the client does not hold is ignored by it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub min_cx: i32,
    pub max_cx: i32,
    pub min_cz: i32,
    pub max_cz: i32,
}

impl Held {
    /// No chunk: after a teleport every chunk the client holds counts as new.
    #[allow(dead_code)] // the game's use, not the tests'
    pub const NONE: Self = Self {
        min_cx: 1,
        max_cx: 0,
        min_cz: 1,
        max_cz: 0,
    };

    #[must_use]
    pub const fn around(pos: Pos, view_distance: i32) -> Self {
        let (cx, cz) = (pos.0 >> 4, pos.2 >> 4);
        Self {
            min_cx: cx - view_distance,
            max_cx: cx + view_distance,
            min_cz: cz - view_distance,
            max_cz: cz + view_distance,
        }
    }

    #[must_use]
    pub const fn contains(self, pos: Pos) -> bool {
        let (cx, cz) = (pos.0 >> 4, pos.2 >> 4);
        cx >= self.min_cx && cx <= self.max_cx && cz >= self.min_cz && cz <= self.max_cz
    }

    /// After a move from the chunks `old` to `self`: whether `pos` is in a chunk the client
    /// got newly.
    #[must_use]
    pub const fn newly(self, old: Self, pos: Pos) -> bool {
        self.contains(pos) && !old.contains(pos)
    }
}

#[cfg(test)]
mod overlay_tests {
    use super::*;
    use crate::geom::Section;

    const ROOM: View = (1, Stop::Section(Section::EchoMaze));
    const REAL: State = 100;
    const GLASS: State = 9;
    const BARS: State = 8;

    fn real(_: Pos) -> State {
        REAL
    }

    fn all(_: Pos) -> bool {
        true
    }

    /// A party in one room: 1 with an overlay, 2 without.
    fn room() -> FakeBlocks {
        let mut f = FakeBlocks::default();
        f.set(ROOM, (0, 66, 0), Some(BARS));
        for m in [1, 2] {
            f.attach(m, Some(ROOM));
        }
        f.attach_overlay(1, Some(ROOM));
        f
    }

    fn sent_to(f: &mut FakeBlocks, member: Id) -> Vec<(Pos, State)> {
        f.pump(CALLS_PER_TICK, &real)
            .into_iter()
            .filter(|b| b.member == member)
            .flat_map(|b| b.changes)
            .collect()
    }

    /// A member with the overlay sees its blocks over his party's; one beside him sees none of them.
    #[test]
    fn only_the_overlays_member_receives_its_blocks() {
        let mut f = room();
        f.set_overlay(ROOM, (5, 66, 0), Some(GLASS));
        assert_eq!(f.members_of_overlay(ROOM), vec![1]);
        for m in [1, 2] {
            f.sync(m, (0, 65, 0), &all);
        }
        let calls = f.pump(CALLS_PER_TICK, &real);
        let of = |m| -> Vec<(Pos, State)> {
            calls
                .iter()
                .filter(|b| b.member == m)
                .flat_map(|b| b.changes.clone())
                .collect()
        };
        assert_eq!(of(1), vec![((0, 66, 0), BARS), ((5, 66, 0), GLASS)]);
        assert_eq!(
            of(2),
            vec![((0, 66, 0), BARS)],
            "he sees the border instead"
        );
    }

    /// Only what changed goes out: a ring already on his screen is not sent again with the next.
    #[test]
    fn the_overlays_member_receives_only_what_changed() {
        let mut f = room();
        f.set_overlay(ROOM, (5, 66, 0), Some(GLASS));
        f.sync(1, (0, 65, 0), &all);
        assert_eq!(sent_to(&mut f, 1).len(), 2);
        f.set_overlay(ROOM, (4, 66, 0), Some(GLASS));
        f.queue(1, (0, 65, 0), [(4, 66, 0)]);
        assert_eq!(sent_to(&mut f, 1), vec![((4, 66, 0), GLASS)]);
        f.sync(1, (0, 65, 0), &all);
        assert!(sent_to(&mut f, 1).is_empty(), "a sync finds nothing new");
        // Taken down: the world's block comes back, and only there.
        f.set_overlay(ROOM, (5, 66, 0), None);
        f.queue(1, (0, 65, 0), [(5, 66, 0)]);
        assert_eq!(sent_to(&mut f, 1), vec![((5, 66, 0), REAL)]);
    }

    /// The overlay wins over his party's block on the same place, and goes with him.
    #[test]
    fn leaving_the_overlay_takes_its_blocks_away() {
        let mut f = room();
        f.set_overlay(ROOM, (0, 66, 0), Some(GLASS));
        f.set_overlay(ROOM, (5, 66, 0), Some(GLASS));
        f.sync(1, (0, 65, 0), &all);
        let first = sent_to(&mut f, 1);
        assert!(first.contains(&((0, 66, 0), GLASS)), "{first:?}");
        f.attach_overlay(1, None);
        f.sync(1, (0, 65, 0), &all);
        let back = sent_to(&mut f, 1);
        assert!(back.contains(&((5, 66, 0), REAL)), "{back:?}");
        assert!(back.contains(&((0, 66, 0), BARS)), "the party's own block");
        assert_eq!(f.overlay_of(1), None);
        assert!(f.members_of_overlay(ROOM).is_empty());
    }

    /// After a teleport his client may hold anything: the overlay's blocks are sent again too.
    #[test]
    fn resend_covers_the_overlay() {
        let mut f = room();
        f.set_overlay(ROOM, (5, 66, 0), Some(GLASS));
        f.sync(1, (0, 65, 0), &all);
        sent_to(&mut f, 1);
        f.resend(1, (0, 65, 0), &|p: Pos| p.0 == 5);
        assert_eq!(sent_to(&mut f, 1), vec![((5, 66, 0), GLASS)]);
        assert_eq!(f.get_overlay(ROOM, (5, 66, 0)), Some(GLASS));
        assert!(f.has_blocks(ROOM));
    }

    /// An ended session's overlay goes with its view, and an overlay alone counts as blocks.
    #[test]
    fn an_ended_sessions_overlay_goes() {
        let mut f = FakeBlocks::default();
        f.set_overlay(ROOM, (5, 66, 0), Some(GLASS));
        assert!(f.has_blocks(ROOM));
        f.retain_views(|_| false);
        assert_eq!(f.get_overlay(ROOM, (5, 66, 0)), None);
        assert!(!f.has_blocks(ROOM));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Level;
    use crate::spectate::Stop;

    const V: View = (1, Stop::Level(Level::L0));
    const W: View = (2, Stop::Level(Level::L0));
    const REAL: State = 100;
    const DARK: State = 7;

    fn real(_: Pos) -> State {
        REAL
    }

    fn all(_: Pos) -> bool {
        true
    }

    fn line(n: i32) -> Vec<Pos> {
        (0..n).map(|x| (x, 72, 0)).collect()
    }

    /// Every change of a tick's calls, in call order.
    fn sent(calls: &[Batch]) -> Vec<Sent> {
        calls
            .iter()
            .flat_map(|b| {
                b.changes.iter().map(|&(pos, state)| Sent {
                    member: b.member,
                    pos,
                    state,
                })
            })
            .collect()
    }

    /// A member is told with `send-block-changes` unless he is marked otherwise.
    fn pump(f: &mut FakeBlocks) -> Vec<Sent> {
        sent(&f.pump(CALLS_PER_TICK, &real))
    }

    #[test]
    fn a_member_gets_his_views_blocks_nearest_first() {
        let mut f = FakeBlocks::default();
        for p in line(5) {
            f.set(V, p, Some(DARK));
        }
        f.attach(1, Some(V));
        f.queue(1, (2, 65, 0), line(5));
        let sent = pump(&mut f);
        let order: Vec<i32> = sent.iter().map(|s| s.pos.0).collect();
        assert_eq!(&order[..1], &[2], "the nearest first");
        assert_eq!(order.len(), 5);
        assert!(sent.iter().all(|s| s.member == 1 && s.state == DARK));
        assert!(pump(&mut f).is_empty(), "nothing left");
    }

    /// With `send-block-changes` a member's whole wave is one host call: the middle of Level 0
    /// at view distance 4 holds 196 lights.
    #[test]
    fn a_wave_is_one_call_per_member() {
        let mut f = FakeBlocks::default();
        let lights: Vec<Pos> = (0..14)
            .flat_map(|i| (0..14).map(move |j| (5 + 10 * i, 72, 5 + 10 * j)))
            .collect();
        assert_eq!(lights.len(), 196);
        for p in &lights {
            f.set(V, *p, Some(DARK));
        }
        for m in [1, 2] {
            f.attach(m, Some(V));
            f.queue(m, (88, 65, 88), lights.iter().copied());
        }
        let calls = f.pump(CALLS_PER_TICK, &real);
        assert_eq!(calls.len(), 2, "one call per member");
        assert!(calls.iter().all(|b| b.changes.len() == 196));
        assert!(f.pump(CALLS_PER_TICK, &real).is_empty());
    }

    /// The cap counts host calls for the whole server: 40 members take two ticks.
    #[test]
    fn the_cap_counts_host_calls_for_the_whole_server() {
        let mut f = FakeBlocks::default();
        for p in line(10) {
            f.set(V, p, Some(DARK));
        }
        for m in 1..=40 {
            f.attach(m, Some(V));
            f.queue(m, (0, 65, 0), line(10));
        }
        let first = f.pump(CALLS_PER_TICK, &real);
        assert_eq!(first.len(), CALLS_PER_TICK);
        assert!(first.iter().all(|b| b.changes.len() == 10));
        let second = f.pump(CALLS_PER_TICK, &real);
        assert_eq!(second.len(), 8, "the rest on the next tick");
        let members: BTreeSet<Id> = first.iter().chain(&second).map(|b| b.member).collect();
        assert_eq!(members.len(), 40, "every member once");
        assert_eq!(f.pending(), 0);
    }

    /// A member whose client is told one block per call (no `send-block-changes`, e.g. a
    /// Bedrock player) costs one call per block, inside the same cap; members take turns.
    #[test]
    fn one_block_per_call_members_share_the_cap_and_take_turns() {
        let mut f = FakeBlocks::default();
        for p in line(40) {
            f.set(V, p, Some(DARK));
        }
        for m in [1, 2, 3] {
            f.attach(m, Some(V));
            f.one_block_per_call(m);
            f.queue(m, (0, 65, 0), line(40));
        }
        let first = f.pump(CALLS_PER_TICK, &real);
        assert_eq!(first.len(), 32, "the cap");
        assert!(first.iter().all(|b| b.changes.len() == 1));
        for m in [1, 2, 3] {
            let n = first.iter().filter(|b| b.member == m).count();
            assert!((10..=11).contains(&n), "member {m} got {n}");
        }
        let mut total = first.len();
        while total < 120 {
            let more = f.pump(CALLS_PER_TICK, &real);
            assert!(!more.is_empty() && more.len() <= 32);
            total += more.len();
        }
        assert_eq!(total, 120);
        assert_eq!(f.pending(), 0);
        // A batched member beside them takes one call for his whole wave.
        f.attach(4, Some(V));
        f.queue(4, (0, 65, 0), line(40));
        f.queue(1, (0, 65, 0), [(0, 72, 0)]);
        f.resend(1, (0, 65, 0), &all);
        let mixed = f.pump(CALLS_PER_TICK, &real);
        assert_eq!(
            mixed
                .iter()
                .find(|b| b.member == 4)
                .map(|b| b.changes.len()),
            Some(40)
        );
        assert_eq!(mixed.iter().filter(|b| b.member == 1).count(), 31);
    }

    /// One call carries at most [`BATCH_MAX`] changes, and a tick looks at a bounded number of
    /// queued blocks, so a huge queue never makes one tick long.
    #[test]
    fn a_tick_is_bounded() {
        let mut f = FakeBlocks::default();
        let many: Vec<Pos> = (0..6000).map(|i| (i % 100, 72, i / 100)).collect();
        for p in &many {
            f.set(V, *p, Some(DARK));
        }
        f.attach(1, Some(V));
        f.queue(1, (0, 65, 0), many.iter().copied());
        let calls = f.pump(CALLS_PER_TICK, &real);
        assert!(calls.iter().all(|b| b.changes.len() <= BATCH_MAX));
        let n: usize = calls.iter().map(|b| b.changes.len()).sum();
        assert_eq!(n, LOOK_PER_TICK, "bounded by the look budget");
        assert_eq!(f.pending(), 6000 - LOOK_PER_TICK);
    }

    #[test]
    fn only_what_differs_is_sent_again() {
        let mut f = FakeBlocks::default();
        for p in line(3) {
            f.set(V, p, Some(DARK));
        }
        f.attach(1, Some(V));
        f.queue(1, (0, 65, 0), line(3));
        assert_eq!(pump(&mut f).len(), 3);
        f.sync(1, (0, 65, 0), &all);
        assert!(pump(&mut f).is_empty(), "his client shows them already");
        // One block goes back to the world's state: only that one is sent.
        f.set(V, (1, 72, 0), None);
        f.sync(1, (0, 65, 0), &all);
        let sent = pump(&mut f);
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].pos, sent[0].state), ((1, 72, 0), REAL));
        // A block changed back while it waited in the queue is not sent at all.
        f.set(V, (1, 72, 0), Some(DARK));
        f.queue(1, (0, 65, 0), [(1, 72, 0)]);
        f.set(V, (1, 72, 0), None);
        assert!(pump(&mut f).is_empty());
    }

    #[test]
    fn resend_forgets_what_the_client_shows_within_the_area() {
        let mut f = FakeBlocks::default();
        for p in line(4) {
            f.set(V, p, Some(DARK));
        }
        f.attach(1, Some(V));
        f.queue(1, (0, 65, 0), line(4));
        pump(&mut f);
        // The client reloaded the chunk with x < 2: those two come again.
        f.resend(1, (0, 65, 0), &|p: Pos| p.0 < 2);
        let sent = pump(&mut f);
        let xs: BTreeSet<i32> = sent.iter().map(|s| s.pos.0).collect();
        assert_eq!(xs, BTreeSet::from([0, 1]));
    }

    /// After a teleport the layer cannot know which chunks the client kept: within the area every
    /// block he may show fake gets its wanted state again, the world's included.
    #[test]
    fn resend_puts_the_world_back_where_an_old_fake_may_be_shown() {
        let mut f = FakeBlocks::default();
        f.set(V, (0, 72, 0), Some(DARK));
        f.attach(1, Some(V));
        f.sync(1, (0, 65, 0), &all);
        assert_eq!(pump(&mut f).len(), 1);
        // He leaves the view and is teleported before the revert went out.
        f.attach(1, None);
        f.resend(1, (0, 65, 0), &all);
        let sent = pump(&mut f);
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].pos, sent[0].state), ((0, 72, 0), REAL));
        // Outside the area nothing is sent.
        f.attach(1, Some(V));
        f.sync(1, (0, 65, 0), &all);
        pump(&mut f);
        f.resend(1, (0, 65, 0), &|p: Pos| p.0 > 10);
        assert!(pump(&mut f).is_empty());
    }

    #[test]
    fn another_view_or_none_reverts_what_he_was_shown() {
        let mut f = FakeBlocks::default();
        f.set(V, (0, 72, 0), Some(DARK));
        f.set(W, (5, 72, 0), Some(DARK));
        f.attach(1, Some(V));
        f.sync(1, (0, 65, 0), &all);
        assert_eq!(pump(&mut f).len(), 1);
        // He goes to the other view: his old fake reverts, the new one comes.
        f.attach(1, Some(W));
        f.sync(1, (0, 65, 0), &all);
        let sent: BTreeSet<(Pos, State)> = pump(&mut f).iter().map(|s| (s.pos, s.state)).collect();
        assert_eq!(
            sent,
            BTreeSet::from([((0, 72, 0), REAL), ((5, 72, 0), DARK)])
        );
        // No view at all (the office): everything back to the world.
        f.attach(1, None);
        f.sync(1, (0, 65, 0), &all);
        let sent = pump(&mut f);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].state, REAL);
    }

    #[test]
    fn a_quit_clears_the_member() {
        let mut f = FakeBlocks::default();
        for p in line(10) {
            f.set(V, p, Some(DARK));
        }
        f.attach(1, Some(V));
        f.attach(2, Some(V));
        f.queue(1, (0, 65, 0), line(10));
        f.queue(2, (0, 65, 0), line(10));
        f.quit(1);
        let sent = pump(&mut f);
        assert!(sent.iter().all(|s| s.member == 2));
        assert_eq!(sent.len(), 10);
        // Back after the quit: his client has the real chunks, so he gets everything again.
        f.attach(1, Some(V));
        f.sync(1, (0, 65, 0), &all);
        assert_eq!(pump(&mut f).len(), 10);
    }

    #[test]
    fn views_of_ended_sessions_are_dropped() {
        let mut f = FakeBlocks::default();
        f.set(V, (0, 72, 0), Some(DARK));
        f.set(W, (0, 72, 0), Some(DARK));
        f.retain_views(|v| v.0 == 2);
        assert_eq!(f.get(V, (0, 72, 0)), None);
        assert_eq!(f.get(W, (0, 72, 0)), Some(DARK));
    }

    #[test]
    fn the_held_chunks_are_the_square_of_the_view_distance() {
        let held = Held::around((80, 65, 88), 4);
        assert_eq!(
            (held.min_cx, held.max_cx, held.min_cz, held.max_cz),
            (1, 9, 1, 9)
        );
        assert!(held.contains((16, 72, 16)));
        assert!(!held.contains((15, 72, 16)));
        assert!(held.contains((159, 72, 159)));
        assert!(!held.contains((160, 72, 16)));
        let corner = Held::around((-1, 65, -1), 2);
        assert_eq!((corner.min_cx, corner.max_cx), (-3, 1));
    }

    /// After a chunk crossing the newly held chunks are one row on a side (9 at view distance
    /// 4) and two rows at a corner (17); a step inside a chunk brings none.
    #[test]
    fn the_ring_after_a_crossing_is_exact_on_the_sides_and_corners() {
        let from = (88, 65, 88);
        let old = Held::around(from, 4);
        let ring = |to: Pos| {
            let new = Held::around(to, 4);
            let mut chunks = BTreeSet::new();
            for cx in -10..20 {
                for cz in -10..20 {
                    if new.newly(old, (cx * 16, 72, cz * 16)) {
                        chunks.insert((cx, cz));
                    }
                }
            }
            chunks
        };
        for to in [(96, 65, 88), (79, 65, 88), (88, 65, 96), (88, 65, 79)] {
            let r = ring(to);
            assert_eq!(r.len(), 9, "a side: {to:?}");
            let xs: BTreeSet<i32> = r.iter().map(|c| c.0).collect();
            let zs: BTreeSet<i32> = r.iter().map(|c| c.1).collect();
            assert!(xs.len() == 1 || zs.len() == 1, "one row: {r:?}");
        }
        for to in [(96, 65, 96), (79, 65, 79), (96, 65, 79), (79, 65, 96)] {
            assert_eq!(ring(to).len(), 17, "a corner: {to:?}");
        }
        assert!(ring((90, 65, 90)).is_empty(), "the same chunk");
        assert_eq!(
            ring((96, 65, 88)),
            (1..=9).map(|cz| (10, cz)).collect::<BTreeSet<_>>(),
            "east: chunk column 10, rows 1 to 9"
        );
    }
}

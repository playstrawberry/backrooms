//! The fake-block layer: blocks that one party's clients see differently from the world, made of
//! block-update packets only. The world never changes. The layer is the Creator Kit's
//! ([`creator_kit::views::FakeBlocks`]) with the game's view key; the game decides which blocks a
//! party sees (lights out, the grates and valves of Level 37, the door, the seam, the sections'
//! lever) and where each member stands.
//!
//! - A **view** is one party in one stop ([`View`]).
//! - Each **member** sees one view at a time, or none, and maybe an **overlay** over it that only
//!   some clients need (none any more).
//! - The **pump** runs once per tick for the whole server, members in turns, each one's nearest
//!   queued blocks first, within the kit's [`Budget::DEFAULT`] (32 host calls, 1,024 changes a
//!   call, 4,096 blocks looked at per tick). A Java client gets its changes of a tick in one
//!   `send-block-changes` call; any other client one change per call ([`Transport`]).
//! - The kit queues a member's blocks nearest to where he stands and only inside the chunks his
//!   client holds; the game tells it both before each use (`Game::fake_here`), from where it last
//!   saw him and his client's view distance.

pub use creator_kit::views::{
    BlockPos as Pos, BlockState as State, Budget, Call as Batch, Held, Transport, held_distance,
};

use crate::spectate::Stop;

/// One party (its session id) in one stop.
pub type View = (u64, Stop);

/// Every view's fake blocks and every member's client.
pub type FakeBlocks = creator_kit::views::FakeBlocks<View>;

#[cfg(test)]
#[path = "fake_blocks_reference.rs"]
mod reference;

/// The kit's layer, driven as the game drives it, against the game's 0.1.2 layer
/// ([`reference`]) over many random steps: views and overlays changing, members moving,
/// crossing chunks, teleported, switching views, quitting and coming back, sessions ending.
#[cfg(test)]
mod differential {
    use std::collections::BTreeMap;

    use super::reference::FakeBlocks as Old;
    use super::{Batch, Budget, FakeBlocks, Held, Pos, State, Transport, View};
    use crate::data::Id;
    use crate::geom::{Level, Section};
    use crate::spectate::Stop;

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }

        fn int(&mut self, lo: i32, hi: i32) -> i32 {
            lo + i32::try_from(self.below(u64::try_from(hi - lo + 1).unwrap())).unwrap()
        }

        fn chance(&mut self, percent: u64) -> bool {
            self.below(100) < percent
        }
    }

    /// A client: where the game last saw him, the view distance his client holds, and whether it
    /// is told one block per call.
    #[derive(Debug, Clone, Copy)]
    struct Client {
        at: Pos,
        distance: i32,
        single: bool,
    }

    const STOPS: [Stop; 2] = [Stop::Level(Level::L0), Stop::Section(Section::EchoMaze)];

    /// The world: three states, so a fake block is sometimes the world's.
    fn real(p: Pos) -> State {
        100 + u16::try_from((p.0 + p.2).rem_euclid(3)).unwrap()
    }

    /// One block of the views' grid: 16 by 16 over 8 by 8 chunks.
    fn grid(r: &mut Rng) -> Pos {
        (r.int(0, 15) * 8, 72, r.int(0, 15) * 8)
    }

    /// A tick's changes per member, call by call, with each call's transport.
    type Sent = BTreeMap<Id, Vec<(bool, Vec<(Pos, State)>)>>;

    /// What clients show where they were told something.
    type Screen = BTreeMap<(Id, Pos), State>;

    struct Sim {
        old: Old,
        new: FakeBlocks,
        old_calls: usize,
        clients: BTreeMap<Id, Client>,
        /// What each client shows where it was told something: (old layer's, kit's).
        screens: (Screen, Screen),
        /// Resends due: a ring of new chunks (`FakeRing`), or one block (`FakeResend`).
        rings: Vec<(u64, Id, Held, Held, Option<Pos>)>,
        tick: u64,
    }

    impl Sim {
        fn new(old_calls: usize, budget: Budget) -> Self {
            Self {
                old: Old::default(),
                new: FakeBlocks::new(budget),
                old_calls,
                clients: BTreeMap::new(),
                screens: (BTreeMap::new(), BTreeMap::new()),
                rings: Vec::new(),
                tick: 0,
            }
        }

        fn held(&self, id: Id) -> (Pos, Held) {
            let c = self.clients[&id];
            (c.at, Held::around(c.at, c.distance))
        }

        /// `Game::fake_here`: the kit learns where he stands and what his client holds.
        fn here(&mut self, id: Id) {
            let c = self.clients[&id];
            let transport = self.new.transport(id).unwrap_or_default();
            self.new.joined(id, c.at, c.distance, transport);
        }

        /// `fake_client`: a new client.
        fn join(&mut self, id: Id, c: Client) {
            self.clients.insert(id, c);
            if c.single {
                self.old.one_block_per_call(id);
                self.new.joined(id, c.at, c.distance, Transport::OneByOne);
            }
        }

        fn quit(&mut self, id: Id) {
            self.old.quit(id);
            self.new.quit(id);
            self.clients.remove(&id);
            self.screens.0.retain(|k, _| k.0 != id);
            self.screens.1.retain(|k, _| k.0 != id);
        }

        /// `Game::fake_change` and `fake_overlay_change`.
        fn change(&mut self, view: View, changes: &[(Pos, Option<State>)], overlay: bool) {
            for &(p, s) in changes {
                if overlay {
                    self.old.set_overlay(view, p, s);
                } else {
                    self.old.set(view, p, s);
                }
            }
            let ids = if overlay {
                self.old.members_of_overlay(view)
            } else {
                self.old.members_of(view)
            };
            for m in ids {
                let (at, held) = self.held(m);
                let near = changes.iter().map(|c| c.0).filter(|p| held.contains(*p));
                self.old.queue(m, at, near);
            }
            let ids: Vec<Id> = if overlay {
                self.new.members_of_overlay(&view).collect()
            } else {
                self.new.members_of(&view).collect()
            };
            for m in ids {
                self.here(m);
            }
            if overlay {
                self.new.change_overlay(&view, changes);
            } else {
                self.new.change(&view, changes);
            }
        }

        /// `Game::fake_plan`'s look at a member: the view and overlay he should see.
        fn show(&mut self, id: Id, view: Option<View>, over: Option<View>) {
            if self.old.view_of(id) != view || self.old.overlay_of(id) != over {
                self.old.attach(id, view);
                self.old.attach_overlay(id, over);
                let (at, held) = self.held(id);
                self.old.sync(id, at, &|p| held.contains(p));
            }
            self.here(id);
            self.new.show(id, view, over);
        }

        /// The `FakeRing` and `FakeResend` jobs.
        fn resend(&mut self, id: Id, area: &dyn Fn(Pos) -> bool) {
            let (at, _) = self.held(id);
            self.old.resend(id, at, area);
            self.here(id);
            self.new.resend(id, area);
        }

        /// `fake_arrived`: after a teleport, a join or a respawn.
        fn arrived(&mut self, id: Id, view: Option<View>, over: Option<View>) {
            let (at, held) = self.held(id);
            self.old.attach(id, view);
            self.old.attach_overlay(id, over);
            self.old.resend(id, at, &|q| held.contains(q));
            self.here(id);
            self.new.attach(id, view);
            self.new.attach_overlay(id, over);
            self.new.teleported(id, at);
        }

        /// A session ended: its members see no view any more (the next `fake_plan`), then the
        /// views go (every 20 ticks).
        fn end(&mut self, session: u64) {
            let ids: Vec<Id> = self.clients.keys().copied().collect();
            for id in ids {
                if self.old.view_of(id).is_some_and(|v| v.0 == session) {
                    self.show(id, None, None);
                }
            }
            self.old.retain_views(|v| v.0 != session);
            self.new.retain_views(|v| v.0 != session);
        }

        /// One pump of each layer: what each member was sent, call by call.
        fn pump(&mut self) -> (Sent, Sent) {
            let old: Vec<Batch> = self
                .old
                .pump(self.old_calls, &real)
                .into_iter()
                .map(|b| Batch {
                    member: b.member,
                    transport: if self.old.is_single(b.member) {
                        Transport::OneByOne
                    } else {
                        Transport::List
                    },
                    changes: b.changes,
                })
                .collect();
            let new = self.new.pump(real);
            let budget = self.new.budget();
            assert!(new.len() <= budget.calls, "the calls of a tick");
            assert!(new.iter().all(|c| c.changes.len() <= budget.per_call));
            assert!(new.iter().map(|c| c.changes.len()).sum::<usize>() <= budget.look);
            let mut out = (Sent::new(), Sent::new());
            for (calls, sent, screen) in [
                (&old, &mut out.0, &mut self.screens.0),
                (&new, &mut out.1, &mut self.screens.1),
            ] {
                for c in calls {
                    let single = c.transport == Transport::OneByOne;
                    assert!(!single || c.changes.len() == 1, "one change per call");
                    for &(p, s) in &c.changes {
                        screen.insert((c.member, p), s);
                    }
                    sent.entry(c.member)
                        .or_default()
                        .push((single, c.changes.clone()));
                }
            }
            out
        }

        fn client(r: &mut Rng) -> Client {
            Client {
                at: (r.int(-40, 170), 65, r.int(-40, 170)),
                distance: r.int(2, 5),
                single: r.chance(40),
            }
        }

        fn overlay(&self, id: Id, view: Option<View>) -> Option<View> {
            let single = self.clients.get(&id).is_some_and(|c| c.single);
            view.filter(|v| single && v.1 == Stop::Section(Section::EchoMaze))
        }

        /// One tick: the rings due, one random event of the game, `fake_plan`'s look at every
        /// member, the pump. `moves`: members walk and are teleported too.
        fn step(
            &mut self,
            r: &mut Rng,
            ids: &[Id],
            wants: &mut BTreeMap<Id, Option<View>>,
            moves: bool,
        ) -> (Sent, Sent) {
            self.tick += 1;
            let tick = self.tick;
            let due: Vec<_> = self.rings.iter().filter(|g| g.0 == tick).copied().collect();
            for (_, id, old, new, one) in due {
                if !self.clients.contains_key(&id) {
                    continue;
                }
                match one {
                    Some(pos) => self.resend(id, &|p| p == pos),
                    None => self.resend(id, &|p| new.newly(old, p)),
                }
            }
            let id = ids[usize::try_from(r.below(ids.len() as u64)).unwrap()];
            let view = (r.below(3) + 1, STOPS[usize::try_from(r.below(2)).unwrap()]);
            let has = |s: &Self, v: Option<View>| v.is_some_and(|v| s.old.has_blocks(v));
            if !self.clients.contains_key(&id) {
                let c = Self::client(r);
                self.join(id, c);
                let want = r.chance(80).then_some(view);
                wants.insert(id, want);
                self.arrived(id, want, self.overlay(id, want));
            } else {
                match r.below(100) {
                    0..30 => {
                        let n = r.int(1, 8);
                        let changes: Vec<_> = (0..n)
                            .map(|_| {
                                let state = match r.below(10) {
                                    0..2 => None,
                                    2..4 => Some(100 + u16::try_from(r.below(3)).unwrap()),
                                    _ => Some(1 + u16::try_from(r.below(5)).unwrap()),
                                };
                                (grid(r), state)
                            })
                            .collect();
                        let overlay = view.1 == STOPS[1] && r.chance(30);
                        self.change(view, &changes, overlay);
                    }
                    30..50 if moves => {
                        let c = self.clients[&id];
                        let to = (c.at.0 + r.int(-20, 20), 65, c.at.2 + r.int(-20, 20));
                        self.clients.get_mut(&id).unwrap().at = to;
                        let crossed = (c.at.0 >> 4, c.at.2 >> 4) != (to.0 >> 4, to.2 >> 4);
                        if crossed && has(self, wants[&id]) {
                            let old = Held::around(c.at, c.distance);
                            let new = Held::around(to, c.distance);
                            for delay in [10, 40] {
                                self.rings.push((tick + delay, id, old, new, None));
                            }
                        }
                    }
                    50..62 => {
                        let want = r.chance(75).then_some(view);
                        wants.insert(id, want);
                    }
                    62..68 if moves => {
                        self.clients.get_mut(&id).unwrap().at = Self::client(r).at;
                        let want = wants[&id];
                        self.arrived(id, want, self.overlay(id, want));
                        if has(self, want) {
                            let (_, held) = self.held(id);
                            for delay in [10, 40] {
                                self.rings.push((tick + delay, id, Held::NONE, held, None));
                            }
                        }
                    }
                    68..76 => {
                        let pos = grid(r);
                        let fake = wants[&id].is_some_and(|v| {
                            self.old.get(v, pos).is_some()
                                || self
                                    .old
                                    .overlay_of(id)
                                    .is_some_and(|o| self.old.get_overlay(o, pos).is_some())
                        });
                        if fake {
                            self.rings
                                .push((tick + 1, id, Held::NONE, Held::NONE, Some(pos)));
                        }
                    }
                    76..79 => {
                        self.quit(id);
                        wants.remove(&id);
                    }
                    79..81 => {
                        let session = view.0;
                        for w in wants.values_mut() {
                            if w.is_some_and(|v| v.0 == session) {
                                *w = None;
                            }
                        }
                        self.end(session);
                    }
                    81..86 if moves => {
                        self.clients.get_mut(&id).unwrap().distance = r.int(2, 6);
                    }
                    _ => {}
                }
            }
            let online: Vec<Id> = self.clients.keys().copied().collect();
            for id in online {
                let want = wants[&id];
                self.show(id, want, self.overlay(id, want));
            }
            self.pump()
        }
    }

    /// What a client shows where it differs from the world.
    fn fake_on(screen: &Screen) -> Screen {
        screen
            .iter()
            .filter(|(k, s)| **s != real(k.1))
            .map(|(k, s)| (*k, *s))
            .collect()
    }

    /// Where the server-wide budget never binds, every client gets exactly the same changes in
    /// the same order and the same calls, tick for tick, from the kit's layer as from 0.1.2's.
    #[test]
    fn each_client_gets_the_same_calls_tick_for_tick() {
        let unbound = Budget {
            calls: usize::MAX,
            ..Budget::DEFAULT
        };
        let mut sent = 0;
        for seed in [0x9E37_79B9_7F4A_7C15_u64, 7, 0xB18, 0x1234_5678_9ABC] {
            let mut r = Rng(seed);
            let mut sim = Sim::new(usize::MAX, unbound);
            let mut wants = BTreeMap::new();
            let ids: Vec<Id> = (1..=6).collect();
            for t in 0..4_000 {
                let (old, new) = sim.step(&mut r, &ids, &mut wants, true);
                assert_eq!(old, new, "seed {seed:#x}, tick {t}");
                sent += old.values().flatten().map(|c| c.1.len()).sum::<usize>();
            }
            assert_eq!(fake_on(&sim.screens.0), fake_on(&sim.screens.1));
        }
        assert!(sent > 10_000, "the steps sent blocks: {sent}");
    }

    /// With 40 members the budget binds (32 host calls a tick, a one-block-per-call client
    /// costing one per block): the kit starts each tick's turns after the member served last,
    /// 0.1.2 at a turn counter, so a member's block may come a tick sooner or later; once the
    /// queues are empty every client shows the same blocks as with 0.1.2.
    #[test]
    fn under_the_budget_every_client_ends_with_the_same_blocks() {
        let mut bound = 0;
        for seed in [3_u64, 0xDEAD_BEEF, 0xB18_0008] {
            let mut r = Rng(seed);
            let mut sim = Sim::new(super::reference::CALLS_PER_TICK, Budget::DEFAULT);
            let mut wants = BTreeMap::new();
            let ids: Vec<Id> = (1..=40).collect();
            for _ in 0..3_000 {
                let (_, new) = sim.step(&mut r, &ids, &mut wants, false);
                if new.values().map(Vec::len).sum::<usize>() == Budget::DEFAULT.calls {
                    bound += 1;
                }
            }
            sim.rings.clear();
            let mut ticks = 0;
            while sim.old.pending() + sim.new.pending() > 0 {
                ticks += 1;
                assert!(ticks < 10_000, "the queues drain");
                sim.pump();
            }
            assert_eq!(
                fake_on(&sim.screens.0),
                fake_on(&sim.screens.1),
                "seed {seed:#x}"
            );
        }
        assert!(bound > 100, "the budget bound on {bound} ticks");
    }
}

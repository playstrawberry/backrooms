//! Spectating (pure): a member who dies in a stop while another member of his party is alive
//! there watches a living member, in spectator mode. When the party leaves the stop forward he
//! counts as having finished it with them; when nobody is left alive there, he is released.
//!
//! - **A dead watcher stays dead:** when his party goes on he follows it into the next stop,
//!   still a spectator ([`Effect::Follow`]); only a paid respawn brings him back alive.
//! - **A returning player who waits (`/continue` after a drop):** alive, he watches his party
//!   ([`Spectators::wait`]) and comes back alive with it at the next stop ([`Effect::Advance`]).
//!
//! - A **stop** is a level (and later a section) of the main path; the office is none.
//! - **Alive** means a member of the session who is online (or away with his seat kept), in that
//!   stop, and not spectating. The caller works that out and passes the living members in the
//!   ticket's order ([`Living`]).
//! - Nothing here talks to the server: the caller carries out the [`Effect`]s.

use creator_kit::spectate::{self as kit, WatchKind};

use crate::data::Id;
use crate::geom::{Level, Section};

/// A stop of the main path: a level or a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stop {
    Level(Level),
    Section(Section),
}

/// Where the party goes after a stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stop(Stop),
    /// The story is over: back to the office.
    Office,
}

impl Stop {
    /// The stop after this one on the main path (`design/game.md` "The path"): Level 0,
    /// the Dark, Level 37, Level 4, Level 188, then the story is over.
    #[must_use]
    pub const fn next(self) -> Next {
        match self {
            Self::Level(Level::L0) => Next::Stop(Self::Section(Section::EchoMaze)),
            Self::Section(Section::EchoMaze) => Next::Stop(Self::Level(Level::L37)),
            Self::Level(Level::L37) => Next::Stop(Self::Level(Level::L4)),
            Self::Level(Level::L4) => Next::Stop(Self::Level(Level::L188)),
            Self::Level(Level::L188) => Next::Office,
        }
    }

    /// The level whose saved flag finishing this stop sets (sections have none).
    #[must_use]
    pub const fn level(self) -> Option<Level> {
        match self {
            Self::Level(level) => Some(level),
            Self::Section(_) => None,
        }
    }
}

/// A living member of the session in the stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Living {
    pub id: Id,
    /// Online: he can be watched. Away (his seat kept): alive, but not to be watched.
    pub online: bool,
    pub pos: (f64, f64, f64),
}

/// One spectator's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watch {
    pub stop: Stop,
    /// The member he watches; none while every living member is away.
    pub target: Option<Id>,
    /// He quit; his seat is kept.
    pub away: bool,
    /// He died (a dead watcher follows his party); `false` for one waiting to come back alive at
    /// the next stop.
    pub dead: bool,
}

impl From<kit::Watch<Stop>> for Watch {
    fn from(w: kit::Watch<Stop>) -> Self {
        Self {
            stop: w.stage,
            target: w.target,
            away: w.away,
            dead: w.kind == WatchKind::Dead,
        }
    }
}

/// What a spectator's camera shows.
pub use creator_kit::spectate::Seen;

/// What the caller does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Spectator mode, a teleport to `target` and the camera on him.
    Watch { spectator: Id, target: Id },
    /// Nobody of his party is alive in his stop any more: a fallen one goes back to his dead
    /// choice (still a spectator), one waiting alive gets his own camera back.
    Release(Id),
    /// The party left `stop` forward: its credit, then survival at the next stop (only the
    /// credit while he is `away`). For one waiting alive, and for everyone at the story's end.
    Advance {
        spectator: Id,
        stop: Stop,
        away: bool,
    },
    /// The party left `from` forward and a dead watcher goes with it to `to`, still dead: the
    /// credit of `from`, and his watch is in `to` now.
    Follow {
        spectator: Id,
        from: Stop,
        to: Stop,
        away: bool,
    },
}

/// The kit's effect as the game's (the kit never makes `Restore`, and the game asks for no
/// `Wait`: a watch whose living members are all away keeps no target until a review).
fn effect(e: kit::Effect<Stop>) -> Option<Effect> {
    Some(match e {
        kit::Effect::Watch { spectator, target } => Effect::Watch { spectator, target },
        kit::Effect::PartyEmpty { spectator, .. } => Effect::Release(spectator),
        kit::Effect::Advance {
            spectator,
            stage,
            away,
        } => Effect::Advance {
            spectator,
            stop: stage,
            away,
        },
        kit::Effect::Follow {
            spectator,
            from,
            to,
            away,
        } => Effect::Follow {
            spectator,
            from,
            to,
            away,
        },
        kit::Effect::Wait(_) | kit::Effect::Restore(_) => return None,
    })
}

fn kit_living(living: &[Living]) -> Vec<kit::Living> {
    living
        .iter()
        .map(|l| kit::Living {
            id: l.id,
            online: l.online,
            pos: l.pos,
        })
        .collect()
}

/// Every spectator of the server: the Creator Kit's spectators, whose kinds keep the no-free-life
/// rule: a dead watcher is never revived by anything here.
#[derive(Debug, Default)]
pub struct Spectators {
    kit: kit::Spectators<Stop>,
}

impl Spectators {
    #[must_use]
    pub fn get(&self, id: Id) -> Option<Watch> {
        self.kit.get(id).map(Watch::from)
    }

    /// Spectating now, or away with a spectator's seat.
    #[must_use]
    pub fn is_spectating(&self, id: Id) -> bool {
        self.kit.is_spectating(id)
    }

    /// Every spectator, in id order.
    #[must_use]
    pub fn all(&self) -> Vec<Id> {
        self.kit.all()
    }

    /// `dead` died at `at` in `stop`; `living` are the other living members there, in ticket
    /// order. With one of them he spectates (`true`), watching the online one nearest to him (on
    /// a tie the first in the ticket); without, it is the old way (`false`).
    pub fn died(&mut self, dead: Id, stop: Stop, at: (f64, f64, f64), living: &[Living]) -> bool {
        self.kit.died(dead, stop, at, &kit_living(living)).is_some()
    }

    /// `id` came back to his party's game after a drop, past its very start: alive, he watches the
    /// online member nearest to `at` and comes back alive with them at the next stop. `false` with
    /// nobody alive there.
    pub fn wait(&mut self, id: Id, stop: Stop, at: (f64, f64, f64), living: &[Living]) -> bool {
        self.kit.wait(id, stop, at, &kit_living(living)).is_some()
    }

    /// Looks at a spectator against the living members of his stop: nobody left releases him;
    /// a target who is gone (left the stop, died, quit) gives way to the first online one.
    pub fn review(&mut self, spectator: Id, living: &[Living]) -> Option<Effect> {
        self.kit
            .review(spectator, &kit_living(living))
            .and_then(effect)
    }

    /// What the spectator's camera shows now: sneaking goes to the next online member (in ticket
    /// order, round again), clicking a member of his party is accepted, anything else is set back.
    pub fn camera(&mut self, spectator: Id, seen: Seen, living: &[Living]) -> Option<Effect> {
        self.kit
            .camera(spectator, seen, &kit_living(living))
            .and_then(effect)
    }

    /// `/backrooms next`, the way to switch on a client that has no sneak on a camera: the next
    /// online member, round again. `None`: he is no spectator, or nobody else can be watched.
    pub fn next(&mut self, spectator: Id, living: &[Living]) -> Option<Effect> {
        self.kit
            .next(spectator, &kit_living(living))
            .and_then(effect)
    }

    /// The party (`members`) left `stop` forward: each of its spectators there gets the credit.
    /// One waiting alive goes on alive ([`Effect::Advance`]); a dead one follows it, still dead,
    /// his watch moved to the next stop at once ([`Effect::Follow`]). At the story's end every one
    /// of them goes with it to the office.
    pub fn party_left_forward(&mut self, members: &[Id], stop: Stop) -> Vec<Effect> {
        let next = match stop.next() {
            Next::Stop(to) => kit::Next::Stage(to),
            Next::Office => kit::Next::End { revive_dead: true },
        };
        self.kit
            .stage_left_forward(members, stop, next)
            .into_iter()
            .filter_map(effect)
            .collect()
    }

    /// `/backrooms exit` (or `/party leave`): he alone stops watching. Whether he was a spectator.
    pub fn release(&mut self, id: Id) -> bool {
        self.kit.release(id)
    }

    /// He quit while spectating: his state waits for him.
    pub fn quit(&mut self, id: Id) {
        self.kit.quit(id);
    }

    /// He joined again: still a spectator (`true`); the next review picks his target.
    pub fn rejoin(&mut self, id: Id) -> bool {
        self.kit.rejoin(id)
    }

    /// His seat ran out, or he left his session.
    pub fn forget(&mut self, id: Id) {
        self.kit.forget(id);
    }
}

/// Whether a joining player in spectator mode must be put back in survival: he is not staff and
/// has no spectator state (a game mode saved before the leave handler ran, a crash, a reload).
pub use creator_kit::spectate::stray;

#[cfg(test)]
mod next_tests {
    use super::*;

    fn living(ids: &[Id]) -> Vec<Living> {
        ids.iter()
            .map(|id| Living {
                id: *id,
                online: true,
                pos: (0.0, 0.0, 0.0),
            })
            .collect()
    }

    fn watching(s: &Spectators, id: Id) -> Option<Id> {
        s.get(id).and_then(|w| w.target)
    }

    const STOP: Stop = Stop::Level(Level::L0);

    /// In ticket order, round again.
    #[test]
    fn next_goes_through_the_living_in_order_and_wraps() {
        let mut s = Spectators::default();
        let order = living(&[1, 2, 3]);
        assert!(s.died(9, STOP, (0.0, 0.0, 0.0), &order));
        assert_eq!(watching(&s, 9), Some(1));
        for want in [2, 3, 1, 2] {
            assert_eq!(
                s.next(9, &order),
                Some(Effect::Watch {
                    spectator: 9,
                    target: want
                })
            );
            assert_eq!(watching(&s, 9), Some(want));
        }
    }

    /// One who is away is alive, but cannot be watched; alone there is nobody to go to.
    #[test]
    fn next_has_nobody_to_go_to_when_no_other_member_can_be_watched() {
        let mut s = Spectators::default();
        let mut order = living(&[1, 2]);
        order[1].online = false;
        assert!(s.died(9, STOP, (0.0, 0.0, 0.0), &order));
        assert_eq!(s.next(9, &order), None, "only 1 can be watched");
        assert_eq!(watching(&s, 9), Some(1), "he stays on him");
        assert_eq!(s.next(9, &[]), None, "nobody left");
    }

    #[test]
    fn next_is_refused_for_anyone_but_a_spectator() {
        let mut s = Spectators::default();
        assert_eq!(s.next(9, &living(&[1, 2])), None, "not a spectator");
        assert!(s.died(9, STOP, (0.0, 0.0, 0.0), &living(&[1, 2])));
        s.quit(9);
        assert_eq!(s.next(9, &living(&[1, 2])), None, "he quit: away");
    }

    /// A spectator whose target left goes to the first of the living.
    #[test]
    fn next_with_no_target_takes_the_first() {
        let mut s = Spectators::default();
        let mut away = living(&[1]);
        away[0].online = false;
        assert!(s.died(9, STOP, (0.0, 0.0, 0.0), &away));
        assert_eq!(watching(&s, 9), None);
        assert_eq!(
            s.next(9, &living(&[1, 2])),
            Some(Effect::Watch {
                spectator: 9,
                target: 1
            })
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L0: Stop = Stop::Level(Level::L0);
    const L37: Stop = Stop::Level(Level::L37);

    fn on(id: Id, x: f64) -> Living {
        Living {
            id,
            online: true,
            pos: (x, 65.0, 0.0),
        }
    }

    fn away(id: Id) -> Living {
        Living {
            id,
            online: false,
            pos: (0.0, 65.0, 0.0),
        }
    }

    #[test]
    fn the_stops_follow_the_story() {
        let maze = Stop::Section(Section::EchoMaze);
        assert_eq!(
            L0.next(),
            Next::Stop(maze),
            "the rift leads to the Echo Maze"
        );
        assert_eq!(maze.next(), Next::Stop(L37));
        let (l4, city) = (Stop::Level(Level::L4), Stop::Level(Level::L188));
        assert_eq!(L37.next(), Next::Stop(l4), "the basin leads to Level 4");
        assert_eq!(l4.next(), Next::Stop(city), "the skywalk leads to the city");
        assert_eq!(city.next(), Next::Office, "the story is over");
        // Exactly the five stops, in order, from Level 0 to the end.
        let mut path = vec![L0];
        while let Next::Stop(next) = path.last().unwrap().next() {
            path.push(next);
        }
        assert_eq!(path, vec![L0, maze, L37, l4, city]);
        assert_eq!(Section::ALL, [Section::EchoMaze], "the two rooms left");
        assert_eq!(L0.level(), Some(Level::L0));
        assert_eq!(maze.level(), None, "a section has no saved flag");
    }

    #[test]
    fn a_death_with_a_living_member_watches_the_nearest() {
        let mut s = Spectators::default();
        assert!(s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 30.0), on(3, 5.0)]));
        assert_eq!(s.get(1).and_then(|w| w.target), Some(3), "the nearest");
        let mut s = Spectators::default();
        assert!(s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 5.0), on(3, -5.0)]));
        assert_eq!(
            s.get(1).and_then(|w| w.target),
            Some(2),
            "a tie: first in the ticket"
        );
    }

    #[test]
    fn a_death_with_nobody_alive_is_the_old_way() {
        let mut s = Spectators::default();
        assert!(!s.died(1, L0, (0.0, 65.0, 0.0), &[]));
        assert!(!s.is_spectating(1));
    }

    #[test]
    fn with_only_away_members_alive_he_waits_for_one_to_come_back() {
        let mut s = Spectators::default();
        assert!(s.died(1, L0, (0.0, 65.0, 0.0), &[away(2)]));
        assert_eq!(s.get(1).and_then(|w| w.target), None);
        assert_eq!(s.review(1, &[away(2)]), None, "still waiting");
        assert_eq!(
            s.review(1, &[on(2, 0.0)]),
            Some(Effect::Watch {
                spectator: 1,
                target: 2
            })
        );
    }

    #[test]
    fn the_watched_member_leaving_or_dying_switches_the_camera() {
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0), on(3, 9.0)]);
        assert_eq!(s.review(1, &[on(2, 1.0), on(3, 9.0)]), None, "no change");
        assert_eq!(
            s.review(1, &[on(3, 9.0)]),
            Some(Effect::Watch {
                spectator: 1,
                target: 3
            }),
            "2 left the stop or died"
        );
    }

    #[test]
    fn nobody_left_alive_releases_to_the_office() {
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        assert_eq!(s.review(1, &[]), Some(Effect::Release(1)));
        assert!(!s.is_spectating(1));
        assert_eq!(s.review(1, &[]), None, "released once");
    }

    #[test]
    fn sneaking_goes_to_the_next_member_and_strangers_are_set_back() {
        let mut s = Spectators::default();
        let living = [on(2, 1.0), on(3, 9.0), away(4)];
        s.died(1, L0, (0.0, 65.0, 0.0), &living);
        let watch = |t| {
            Some(Effect::Watch {
                spectator: 1,
                target: t,
            })
        };
        assert_eq!(s.camera(1, Seen::Own, &living), watch(3), "sneak: next");
        assert_eq!(
            s.camera(1, Seen::Own, &living),
            watch(2),
            "round again, the away one skipped"
        );
        assert_eq!(
            s.camera(1, Seen::Member(3), &living),
            None,
            "clicked a member: accepted"
        );
        assert_eq!(s.get(1).and_then(|w| w.target), Some(3));
        assert_eq!(s.camera(1, Seen::Member(3), &living), None);
        assert_eq!(
            s.camera(1, Seen::Other, &living),
            watch(3),
            "a stranger or an item"
        );
        assert_eq!(
            s.camera(1, Seen::Member(9), &living),
            watch(3),
            "not of his party"
        );
    }

    /// The party leaving forward takes only its spectators of that stop. One waiting alive (back
    /// after a drop) comes back alive at the next stop; a dead one follows, still dead, his watch
    /// in the next stop at once (no free life); at the story's end all go to the office.
    #[test]
    fn the_party_leaving_forward_moves_only_its_spectators_of_that_stop() {
        let maze = Stop::Section(Section::EchoMaze);
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.died(5, L0, (0.0, 65.0, 0.0), &[on(6, 1.0)]);
        s.died(7, L37, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.died(8, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.quit(8);
        assert!(s.wait(9, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]));
        let effects = s.party_left_forward(&[1, 2, 7, 8, 9], L0);
        assert_eq!(
            effects,
            vec![
                Effect::Follow {
                    spectator: 1,
                    from: L0,
                    to: maze,
                    away: false
                },
                Effect::Follow {
                    spectator: 8,
                    from: L0,
                    to: maze,
                    away: true
                },
                Effect::Advance {
                    spectator: 9,
                    stop: L0,
                    away: false
                }
            ]
        );
        for dead in [1, 8] {
            let w = s.get(dead).expect("still a spectator");
            assert_eq!((w.stop, w.target, w.dead), (maze, None, true), "{dead}");
        }
        assert!(!s.is_spectating(9), "back alive at the next stop");
        assert!(s.get(5).is_some_and(|w| w.stop == L0), "another party");
        assert!(s.get(7).is_some_and(|w| w.stop == L37), "another stop");
        // He follows all the way; the story's end takes him out with it.
        let board = Stop::Level(Level::L188);
        let mut s = Spectators::default();
        s.died(1, board, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        assert_eq!(
            s.party_left_forward(&[1, 2], board),
            vec![Effect::Advance {
                spectator: 1,
                stop: board,
                away: false
            }]
        );
        assert!(!s.is_spectating(1));
    }

    /// A dead watcher who follows his party into the next stop picks his target there once a
    /// member is in it.
    #[test]
    fn a_dead_follower_watches_his_party_again_in_the_next_stop() {
        let maze = Stop::Section(Section::EchoMaze);
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.party_left_forward(&[1, 2], L0);
        assert_eq!(s.get(1).map(|w| w.stop), Some(maze));
        assert_eq!(
            s.review(1, &[on(2, 3.0)]),
            Some(Effect::Watch {
                spectator: 1,
                target: 2
            })
        );
    }

    #[test]
    fn a_quit_and_a_rejoin_keep_the_spectator() {
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.quit(1);
        assert!(s.get(1).is_some_and(|w| w.away));
        assert_eq!(s.review(1, &[on(2, 1.0)]), None, "nothing while he is away");
        assert_eq!(s.camera(1, Seen::Own, &[on(2, 1.0)]), None);
        assert!(s.rejoin(1));
        assert_eq!(
            s.review(1, &[on(2, 1.0)]),
            Some(Effect::Watch {
                spectator: 1,
                target: 2
            }),
            "back on his party"
        );
        assert!(!s.rejoin(9), "not a spectator");
        s.forget(1);
        assert!(!s.is_spectating(1));
    }

    #[test]
    fn exit_releases_him_alone() {
        let mut s = Spectators::default();
        s.died(1, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        s.died(3, L0, (0.0, 65.0, 0.0), &[on(2, 1.0)]);
        assert!(s.release(1));
        assert!(!s.release(1));
        assert!(s.is_spectating(3));
    }

    /// A player in spectator mode without staff rights and without a spectator state is put back
    /// in survival (a game mode saved before the leave handler ran, a crash, a reload).
    #[test]
    fn a_stray_spectator_is_put_back() {
        assert!(stray(true, false, false));
        assert!(!stray(true, true, false), "staff");
        assert!(!stray(true, false, true), "a real spectator");
        assert!(!stray(false, false, false));
    }
}

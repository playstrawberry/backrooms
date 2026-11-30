//! Runs (pure): every join starts the Backrooms from the beginning; a run left without dying is
//! kept, and `/continue` takes it up again, but only with the group that played it. The kept runs
//! are the Creator Kit's [`creator_kit::runs::Runs`], with the game's seat.
//!
//! - **The current run** is the player's saved level flags (`Progress::l0_done`, `l37_done`,
//!   `story_completed`): a join clears them, so he starts at Level 0's start.
//! - **A kept run** belongs to a group: the members of the session alive when it was left (one
//!   player alone, or a party). Each member who left alive has a seat: his flags, the stop he
//!   was in and his party's last checkpoint there. A member still playing has no seat
//!   yet; he gets one when he leaves alive too.
//! - **Kept** when a member quits alive in a stop of the path, and when the server stops. A seat
//!   that never got past Level 0's start (nothing done, still in Level 0) replaces no older run:
//!   joining and leaving at once loses nothing.
//! - **Ended** for a member when he dies and does not respawn by paying, when he goes back to the
//!   lobby, when he finishes the story, and when a new run of his replaces it. He leaves the
//!   run's group then; a run whose group is empty is gone.
//! - **`/continue`** ([`Runs::check`]): a run still played by a member of its group takes him
//!   back into that session; otherwise his party (its online members) must be exactly the group.
//!
//! Kept in `plugins/data/<plugin>/runs.tsv`, beside `players.tsv`, which keeps its format. The
//! file is the kit's (`creator-kit runs 1`); a file of 0.1.2 (`backrooms-demo runs 1`) is read
//! once through [`load`] with every one of its old rules, and the next save writes the kit's.

pub use creator_kit::runs::{Continue, ReturnAs};
use creator_kit::runs::{RunLimits, RunRecord};

use crate::data::{Id, parse_id};
use crate::geom::{Level, Section};
use crate::spectate::Stop;

/// The first line of a 0.1.2 runs file.
pub const OLD_HEADER: &str = "backrooms-demo runs 1";
/// At most this many runs are kept; past it the one kept longest ago goes first.
pub const MAX_RUNS: usize = 100_000;
/// A group is at most a lobby party (`party::MAX_PARTNERS` and the player).
pub const MAX_MEMBERS: usize = 8;
/// A file larger than this is refused.
pub const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;

/// The game's bounds for the kit's runs.
pub const LIMITS: RunLimits = RunLimits {
    max_members: MAX_MEMBERS,
    max_runs: MAX_RUNS,
    max_bytes: MAX_FILE_BYTES,
};

/// Every kept run of the server.
pub type Runs = creator_kit::runs::Runs<Seat>;
/// A kept run.
pub type Run = creator_kit::runs::Run<Seat>;

/// No kept run yet, with the game's bounds.
#[must_use]
pub fn empty() -> Runs {
    Runs::with_limits(LIMITS)
}

/// One member's place in a kept run: his level flags and where he was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    pub l0_done: bool,
    pub l37_done: bool,
    pub story_completed: bool,
    pub stop: Stop,
    /// His party's last checkpoint in `stop`, an index of `kit::checkpoint_spot`; in
    /// Level 37 it is also the party's valve count. 0, the stop's start, in a seat saved before.
    pub checkpoint: u8,
}

impl Seat {
    /// Whether the run got anywhere: a level done, or a stop past Level 0.
    #[must_use]
    pub fn progressed(&self) -> bool {
        self.l0_done || self.l37_done || self.story_completed || self.stop != Stop::Level(Level::L0)
    }

    const fn flags(&self) -> u8 {
        (self.l0_done as u8) | (self.l37_done as u8) << 1 | (self.story_completed as u8) << 2
    }

    fn of(flags: &str, stop: &str) -> Option<Self> {
        let flags: u8 = flags.parse().ok().filter(|f| *f < 8)?;
        Some(Self {
            l0_done: flags & 1 != 0,
            l37_done: flags & 2 != 0,
            story_completed: flags & 4 != 0,
            stop: parse_stop(stop)?,
            checkpoint: 0,
        })
    }
}

impl creator_kit::runs::Seat for Seat {
    fn progressed(&self) -> bool {
        Self::progressed(self)
    }

    /// `<flags> <stop>`: the flags as before (bit 0 Level 0, 1 Level 37, 2 the story), the stop's
    /// name; then ` <checkpoint>` when the seat is past its stop's start, so a seat at
    /// a start is written as before.
    fn to_field(&self) -> String {
        let field = format!("{} {}", self.flags(), stop_token(self.stop));
        if self.checkpoint == 0 {
            field
        } else {
            format!("{field} {}", self.checkpoint)
        }
    }

    /// A field of [`Self::to_field`], or one written before checkpoints (none: the stop's
    /// start).
    fn from_field(field: &str) -> Option<Self> {
        let mut parts = field.split(' ');
        let (flags, stop) = (parts.next()?, parts.next()?);
        let checkpoint = match parts.next() {
            None => 0,
            Some(n) => n.parse().ok().filter(|n| *n > 0)?,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            checkpoint,
            ..Self::of(flags, stop)?
        })
    }
}

/// The game's shared int key, 1 while the lobby's `/continue` has somewhere to send him: he dropped
/// out of a party game his friends still play, or he has a kept seat. The game declares
/// and writes it; the lobby only reads it (between two servers; in one server the game answers the
/// lobby's `/continue` itself).
pub const CONTINUE_GROUP: &str = creator_kit::lobby::bridge::CONTINUE_GROUP;

/// "The very start": his party is in Level 0 and has found none of its events yet (the Manila key,
/// the dead man's door, his body; `story::party_l0_events`).
#[must_use]
pub fn very_start(party_stop: Stop, l0_events: u8) -> bool {
    party_stop == Stop::Level(Level::L0) && l0_events == 0
}

/// The rule for a player coming back (the kit's `plan_return`): dead stays dead; at the very
/// start alive at once; later a spectator until the next stop, but alive at once when nobody of
/// his party is alive there to watch (`anyone_alive`: he never died, and waiting on an all-dead
/// party would block his run).
#[must_use]
pub fn back_as(dead: bool, party_stop: Stop, l0_events: u8, anyone_alive: bool) -> ReturnAs {
    creator_kit::runs::plan_return(dead, very_start(party_stop, l0_events) || !anyone_alive)
}

/// Whether a join reads that his friends' game ended: his `continue_group` key says he dropped out
/// of one (the lobby sent him with `/continue`), and this game could not take him back to it (a
/// restart lost its record) nor already told him.
/// A key at 1 for a kept seat of his own (`has_seat`) is no game of friends that ended.
#[must_use]
pub fn continue_ended(key: Option<i64>, settled: bool, has_seat: bool) -> bool {
    key == Some(1) && !settled && !has_seat
}

/// [`CONTINUE_GROUP`] at a join and after a run is taken up: 1 while he has a kept seat.
#[must_use]
pub const fn continue_key(has_seat: bool) -> i64 {
    if has_seat { 1 } else { 0 }
}

// ------------------------------------------------------------ `/continue` in the lobby

/// How long a `/continue` typed in the lobby waits for the rest of its run's group: 5 minutes.
pub const WAIT_TICKS: u64 = 5 * 60 * 20;

/// The players who typed `/continue` in the lobby and wait for the rest of their run's group.
#[derive(Debug, Clone, Default)]
pub struct Waits {
    /// Who waits: his run and when he typed it.
    pressed: std::collections::HashMap<Id, (u64, u64)>,
}

impl Waits {
    /// `id` waits for the group of `run` from `now`.
    pub fn press(&mut self, id: Id, run: u64, now: u64) {
        self.pressed.insert(id, (run, now));
    }

    /// He waits no more (he went in, or left).
    pub fn forget(&mut self, id: Id) {
        self.pressed.remove(&id);
    }

    /// The members of `run` waiting at `now`: typed within [`WAIT_TICKS`] and still in the lobby
    /// (`here`), in id order.
    #[must_use]
    pub fn waiting(&self, run: u64, now: u64, here: &dyn Fn(Id) -> bool) -> Vec<Id> {
        let mut out: Vec<Id> = self
            .pressed
            .iter()
            .filter(|(id, (r, at))| *r == run && now.saturating_sub(*at) < WAIT_TICKS && here(**id))
            .map(|(id, _)| *id)
            .collect();
        out.sort_unstable();
        out
    }
}

/// What the lobby's `/continue` does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FromLobby {
    /// He has no kept run.
    Nothing,
    /// A member of his run still plays it: he goes in alone, back into that session.
    Rejoin,
    /// These members of his run must come first (type `/continue` in the lobby too): he waits.
    Wait(Vec<Id>),
    /// The whole group is here: `members` go in together and take up `run`.
    Go { run: u64, members: Vec<Id> },
}

/// The lobby's `/continue` of `id` at `now`: his run goes on where it was left, only with
/// the same group. His party is the members of his run who wait in the lobby (`here`: still
/// there); `playing` says whether a session still plays it. A press that waits is remembered.
pub fn from_lobby(
    runs: &Runs,
    waits: &mut Waits,
    id: Id,
    now: u64,
    here: &dyn Fn(Id) -> bool,
    playing: &dyn Fn(u64) -> bool,
) -> FromLobby {
    let Some(run) = runs.of(id) else {
        waits.forget(id);
        return FromLobby::Nothing;
    };
    let waiting: Vec<Id> = waits
        .waiting(run, now, here)
        .into_iter()
        .filter(|m| *m != id)
        .collect();
    match runs.check(id, &waiting, playing) {
        Continue::Nothing | Continue::Strangers { .. } => {
            waits.forget(id);
            FromLobby::Nothing
        }
        Continue::Rejoin { .. } => {
            waits.forget(id);
            FromLobby::Rejoin
        }
        Continue::Missing(missing) => {
            waits.press(id, run, now);
            FromLobby::Wait(missing)
        }
        Continue::Resume(run) => {
            let mut members = waiting;
            members.push(id);
            members.sort_unstable();
            for m in &members {
                waits.forget(*m);
            }
            FromLobby::Go { run, members }
        }
    }
}

/// The session of a group that takes up `run` together: an id no lobby ticket gives (its top bit
/// set; a ticket's is random), the same for every member.
#[must_use]
pub fn resume_group(run: u64, members: &[Id]) -> crate::settings::Group {
    crate::settings::Group {
        id: (1_u128 << 127) | u128::from(run),
        members: members.to_vec(),
    }
}

/// The game's runs file read (`runs.tsv`): the kit's format, or once a 0.1.2 file. Anything wrong
/// refuses it whole (the game keeps it and writes nothing over it).
///
/// # Errors
/// The first problem found.
pub fn load(text: &str) -> Result<Runs, String> {
    if text.lines().next().map(str::trim_end) == Some(OLD_HEADER) {
        let records = old_records(text)?;
        return Runs::from_records(records, LIMITS);
    }
    Runs::from_text(text, LIMITS)
}

/// The game's runs file written (the kit's format).
#[must_use]
pub fn save_text(runs: &Runs) -> String {
    runs.to_text()
}

/// A 0.1.2 file's runs, with the old reader's rules: an `r` line (id, kept at, the dashed ids of
/// its members) before its `s` lines (id, member, flags, stop); a run id 0 or twice, no member or
/// more than [`MAX_MEMBERS`], too many runs, a seat of a non-member or twice, a player with two
/// seats, bad flags or a stop not known refuse the whole file. A run whose line names a member
/// twice counts him once, as the old reader did.
fn old_records(text: &str) -> Result<Vec<RunRecord<Seat>>, String> {
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("the file is larger than {MAX_FILE_BYTES} bytes"));
    }
    let mut records: Vec<RunRecord<Seat>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (n, line) in text.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let bad = || format!("line {} is malformed", n + 1);
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["r", id, kept, members] => {
                let id: u64 = id.parse().map_err(|_| bad())?;
                let kept_at: u64 = kept.parse().map_err(|_| bad())?;
                let members = members
                    .split(',')
                    .map(parse_id)
                    .collect::<Option<std::collections::BTreeSet<Id>>>()
                    .ok_or_else(bad)?;
                if id == 0
                    || members.is_empty()
                    || members.len() > MAX_MEMBERS
                    || records.iter().any(|r| r.id == id)
                    || records.len() >= MAX_RUNS
                {
                    return Err(bad());
                }
                records.push(RunRecord {
                    id,
                    kept_at,
                    members: members.into_iter().collect(),
                    seats: Vec::new(),
                });
            }
            ["s", id, member, flags, stop] => {
                let id: u64 = id.parse().map_err(|_| bad())?;
                let member = parse_id(member).ok_or_else(bad)?;
                let seat = Seat::of(flags, stop).ok_or_else(bad)?;
                let r = records.iter_mut().find(|r| r.id == id).ok_or_else(bad)?;
                if !r.members.contains(&member) || r.seats.iter().any(|(m, _)| *m == member) {
                    return Err(bad());
                }
                if !seen.insert(member) {
                    return Err(format!("line {}: a player with two seats", n + 1));
                }
                r.seats.push((member, seat));
            }
            _ => return Err(bad()),
        }
    }
    Ok(records)
}

/// A stop's name in the file.
#[must_use]
pub const fn stop_token(stop: Stop) -> &'static str {
    match stop {
        Stop::Level(level) => level.id(),
        Stop::Section(Section::EchoMaze) => "echo_maze",
    }
}

fn parse_stop(token: &str) -> Option<Stop> {
    Level::ALL
        .into_iter()
        .map(Stop::Level)
        .chain(Section::ALL.into_iter().map(Stop::Section))
        .find(|s| stop_token(*s) == token)
        .or_else(|| left_stop(token))
}

/// A run kept in one of the two rooms that left the path goes on at the stop that came
/// after it: the room after Level 37 at Level 4, the one after Level 4 at Level 188. Their names
/// are spelled in parts, so no source names them.
fn left_stop(token: &str) -> Option<Stop> {
    if token == ["closing", "_room"].concat() {
        Some(Stop::Level(Level::L4))
    } else if token == ["switch", "board"].concat() {
        Some(Stop::Level(Level::L188))
    } else {
        None
    }
}

#[cfg(test)]
mod tests;

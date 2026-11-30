//! What survives a restart: per player the four level flags,
//! the first activation of each node (kept from the original game, as the trigger of a later
//! reward) and the Pool chat tag; plus the last name seen, so operators can name offline players.
//! Kept in `plugins/data/<plugin>/players.tsv`, written atomically and off the tick. The format is
//! versioned; there is no older format, so "migrating" means: no file yet is an empty store, and
//! the first save writes version 1.

use std::collections::{BTreeSet, HashMap};

use creator_kit::respawn::Saved;
use creator_kit::sdk::respawn;
#[cfg(test)]
use strawberry_plugin_api::purchases::AppliedOrders;
use strawberry_plugin_api::purchases::{OrderSet, forget_acknowledged_with};

/// The file's first line.
pub const HEADER: &str = "backrooms-demo players 1";
/// A file larger than this is refused (100,000 players take about 8 MB).
pub const MAX_FILE_BYTES: usize = 16 * 1024 * 1024;
/// At most this many players are kept; past it the one seen longest ago goes first.
pub const MAX_PLAYERS: usize = 100_000;

const UNLOCKED: u8 = 1;
const L0_DONE: u8 = 2;
const L37_DONE: u8 = 4;
const STORY: u8 = 8;
const POOL: u8 = 16;
/// The story finished. Older saves set the same bit when the questions at the story's old end
/// were answered, or, before them, when the Visitor certificate was given.
const FINISHED: u8 = 32;

/// One player's saved progress.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub unlocked: bool,
    pub l0_done: bool,
    pub l37_done: bool,
    pub story_completed: bool,
    /// The Pool chat tag (all five valves claimed).
    pub pool: bool,
    /// He went through the story's last door: the Backrooms finished.
    pub finished: bool,
    /// One bit per node first activated: Level 0 bits 0..3, Level 37 bits 4..8 (the server is not
    /// live yet, so the layout of five valves needs no migration). Bits 9..11 were Level 4's old
    /// tasks, which left the game: an old save keeps them, read and written back as they
    /// are, and nothing reads them.
    pub claims: u16,
    pub name: String,
    /// Seconds since 1970 of the last join.
    pub last_seen: u64,
}

impl Progress {
    fn flags(&self) -> u8 {
        let mut f = 0;
        for (on, bit) in [
            (self.unlocked, UNLOCKED),
            (self.l0_done, L0_DONE),
            (self.l37_done, L37_DONE),
            (self.story_completed, STORY),
            (self.pool, POOL),
            (self.finished, FINISHED),
        ] {
            if on {
                f |= bit;
            }
        }
        f
    }

    /// The claim bit of a node.
    #[must_use]
    pub fn claim_bit(level: crate::geom::Level, node: &str) -> Option<u16> {
        let base = match level {
            crate::geom::Level::L0 => 0,
            crate::geom::Level::L37 => 4,
            crate::geom::Level::L4 => 9,
            // The city's tasks get their bits when they are added.
            crate::geom::Level::L188 => 12,
        };
        // Level 0's bits are saved, so they keep their places by name: the key 0, the door 2, the
        // body 3; bit 1 (a task that has since left) is never given again. The next level's
        // bits start at 4.
        if level == crate::geom::Level::L0 {
            let bit = match node {
                "manila_key" => 0,
                "door" => 2,
                "body" => 3,
                _ => return None,
            };
            return level.nodes().contains(&node).then_some(1 << bit);
        }
        let width = match level {
            crate::geom::Level::L0 => 4,
            crate::geom::Level::L37 => 5,
            crate::geom::Level::L4 => 3,
            crate::geom::Level::L188 => 0,
        };
        let i = level.nodes().iter().position(|n| *n == node)?;
        (i < width).then(|| 1 << (base + i))
    }

    /// Records the first activation of a node; true when it is new.
    pub fn claim(&mut self, level: crate::geom::Level, node: &str) -> bool {
        let Some(bit) = Self::claim_bit(level, node) else {
            return false;
        };
        let new = self.claims & bit == 0;
        self.claims |= bit;
        new
    }

    /// All five valves claimed.
    #[must_use]
    pub fn all_valves_claimed(&self) -> bool {
        self.claims & 0b1_1111_0000 == 0b1_1111_0000
    }
}

/// A player id: the UUID as a number.
pub type Id = u128;

/// Formats an id as `8-4-4-4-12` lowercase hex.
#[must_use]
pub fn id_to_string(id: Id) -> String {
    let h = format!("{id:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// Parses the `8-4-4-4-12` form strictly.
#[must_use]
pub fn parse_id(text: &str) -> Option<Id> {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 5 || parts.iter().map(|p| p.len()).ne([8, 4, 4, 4, 12]) {
        return None;
    }
    let hex: String = parts.concat();
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok()
}

/// A player's name. Java: 1 to 16 letters, digits and `_`. Bedrock: `.` and the gamertag, 16
/// characters in all, in any script, and never a space (the server writes `_`) or a control
/// character.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    if let Some(gamertag) = name.strip_prefix('.') {
        return (1..=15).contains(&gamertag.chars().count())
            && gamertag
                .chars()
                .all(|c| !c.is_whitespace() && !c.is_control());
    }
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Every saved player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Store {
    players: HashMap<Id, Progress>,
}

impl Store {
    #[must_use]
    pub fn get(&self, id: Id) -> Option<&Progress> {
        self.players.get(&id)
    }

    /// The player's progress, created on first use (oldest player dropped past [`MAX_PLAYERS`]).
    pub fn entry(&mut self, id: Id) -> &mut Progress {
        if !self.players.contains_key(&id) && self.players.len() >= MAX_PLAYERS {
            let oldest = self
                .players
                .iter()
                .min_by_key(|(_, p)| p.last_seen)
                .map(|(k, _)| *k);
            if let Some(oldest) = oldest {
                self.players.remove(&oldest);
            }
        }
        self.players.entry(id).or_default()
    }

    /// Forgets a player's progress; the name stays for later lookups.
    pub fn reset(&mut self, id: Id) -> bool {
        let Some(p) = self.players.get_mut(&id) else {
            return false;
        };
        let before = p.clone();
        *p = Progress {
            name: before.name.clone(),
            last_seen: before.last_seen,
            ..Progress::default()
        };
        *p != before
    }

    /// The id of a name: exact (any case) first, then a unique prefix.
    #[must_use]
    pub fn find_name(&self, name: &str) -> Option<Id> {
        let lower = name.to_ascii_lowercase();
        if lower.is_empty() {
            return None;
        }
        if let Some((id, _)) = self
            .players
            .iter()
            .find(|(_, p)| p.name.eq_ignore_ascii_case(name))
        {
            return Some(*id);
        }
        let mut found = self
            .players
            .iter()
            .filter(|(_, p)| p.name.to_ascii_lowercase().starts_with(&lower));
        let first = found.next()?;
        found.next().is_none().then_some(*first.0)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.players.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    /// The file text: header, then one tab-separated line per player, sorted by id.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut ids: Vec<&Id> = self.players.keys().collect();
        ids.sort_unstable();
        let mut out = String::with_capacity(64 + ids.len() * 80);
        out.push_str(HEADER);
        out.push('\n');
        for id in ids {
            let p = &self.players[id];
            out.push_str(&format!(
                "p\t{}\t{:02x}\t{:04x}\t{}\t{}\n",
                id_to_string(*id),
                p.flags(),
                p.claims,
                p.last_seen,
                p.name
            ));
        }
        out
    }

    /// Reads a file. Anything malformed refuses the whole file, so a damaged file is never
    /// replaced by a smaller store.
    ///
    /// # Errors
    /// The first problem found, with its line number.
    pub fn from_text(text: &str) -> Result<Self, String> {
        if text.len() > MAX_FILE_BYTES {
            return Err(format!("the file is larger than {MAX_FILE_BYTES} bytes"));
        }
        let mut lines = text.lines();
        if lines.next().map(str::trim_end) != Some(HEADER) {
            return Err("the first line is not the expected header".into());
        }
        let mut store = Self::default();
        for (n, line) in lines.enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            let bad = || format!("line {} is malformed", n + 2);
            let [kind, id, flags, claims, seen, name] = fields.as_slice() else {
                return Err(bad());
            };
            if *kind != "p" {
                return Err(bad());
            }
            let id = parse_id(id).ok_or_else(bad)?;
            let flags = u8::from_str_radix(flags, 16).map_err(|_| bad())?;
            let claims = u16::from_str_radix(claims, 16).map_err(|_| bad())?;
            let last_seen = seen.parse::<u64>().map_err(|_| bad())?;
            // Six flags, `UNLOCKED` to `FINISHED` (the reader once refused `FINISHED`).
            if !(name.is_empty() || valid_name(name)) || flags >= 1 << 6 || claims >= 1 << 12 {
                return Err(bad());
            }
            if store.players.len() >= MAX_PLAYERS {
                return Err(format!("more than {MAX_PLAYERS} players"));
            }
            let progress = Progress {
                unlocked: flags & UNLOCKED != 0,
                l0_done: flags & L0_DONE != 0,
                l37_done: flags & L37_DONE != 0,
                story_completed: flags & STORY != 0,
                pool: flags & POOL != 0,
                finished: flags & FINISHED != 0,
                claims,
                name: (*name).to_owned(),
                last_seen,
            };
            if store.players.insert(id, progress).is_some() {
                return Err(format!("line {} repeats a player", n + 2));
            }
        }
        Ok(store)
    }
}

/// The first line of a 0.1.2 paid file (`backrooms-demo paid 1`); the file is the kit's paid
/// ledger now (`creator-kit paid 1`), and an old one is read once with every old rule.
pub const PAID_HEADER: &str = "backrooms-demo paid 1";
/// The line before the applied orders' ids.
const ORDERS_LINE: &str = "orders";

/// What players paid for: each player's saved respawns, and the ids of the orders applied so far,
/// in ONE file written at once, so an order and its respawn are saved together or not at all: the
/// Creator Kit's paid ledger (`sdk::respawn`). Neither a run's end nor `/backrooms reset` touches
/// it: they are paid for.
#[derive(Debug, Clone, Default)]
pub struct Paid {
    saved: Saved,
    orders: OrderSet,
    /// Where it is written; empty when it cannot be (a damaged file at load is kept as it is):
    /// then every commit fails, and the server hands each order over again later.
    pub file: String,
    /// The size of its text as last read or written (room for one more order).
    bytes: usize,
    /// The orders this run answered (`purchases.applied`) whose ids are still kept: each
    /// is asked about (`purchases.order-acknowledged`) at the next saves until the server has
    /// acknowledged it, then its id goes. Never saved: an order answered before a restart is not
    /// acknowledged to the next run, and its id stays (the safe side).
    answered: BTreeSet<String>,
    /// A failed write of dropped ids was logged; nothing more is logged until one works.
    forget_failed: bool,
}

/// The most players with saved respawns the ledger holds: the kit's bound, the same for a 0.1.2
/// file, a kit file and a write.
pub const MAX_PAID_PLAYERS: usize = respawn::MAX_LEDGER_PLAYERS;

/// Two ledgers are equal by what they hold and where they are written (the size of the text it
/// was read from, and the orders this run still asks about, are no part of it).
impl PartialEq for Paid {
    fn eq(&self, other: &Self) -> bool {
        self.saved == other.saved && self.orders == other.orders && self.file == other.file
    }
}

impl Eq for Paid {}

/// Room a new order takes in the file: its id (at most 128 bytes) and a new player's line.
const ORDER_ROOM: usize = 256;

/// The line a ledger past [`MAX_PAID_PLAYERS`] is refused with, read or written.
fn over_the_bound() -> String {
    format!("more than {MAX_PAID_PLAYERS} players with saved respawns, the most the ledger holds")
}

/// Writes the ledger durably (one temporary file renamed over the old one). Never one it could not
/// read back: past [`MAX_PAID_PLAYERS`], or larger than the reader takes
/// ([`respawn::MAX_LEDGER_BYTES`]), the write is refused (the caller rolls
/// back; an order comes again later, no credit is lost). Durably (`game::save_durably`):
/// a credit the file holds when the server is told is on the disk, so the server's
/// acknowledgement, which stops the order for good, never outlives it. An applied order's id is
/// what stops a replay: it goes only after the server acknowledged the order
/// ([`Paid::forget_acknowledged`]).
fn write_ledger(
    file: &str,
    saved: &Saved,
    orders: &OrderSet,
    bytes: &mut usize,
) -> Result<(), String> {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if file.is_empty() {
        return Err("the paid respawns' file cannot be written".into());
    }
    if saved.len() > MAX_PAID_PLAYERS {
        return Err(over_the_bound());
    }
    let text = respawn::encode(saved, orders);
    if text.len() > respawn::MAX_LEDGER_BYTES {
        let line = format!(
            "the paid respawns' file would be {} bytes, more than the {} its reader takes; nothing \
             is written and the order is handed over again",
            text.len(),
            respawn::MAX_LEDGER_BYTES
        );
        if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            crate::game::host::log_error(&format!("Backrooms Demo: {line}"));
        }
        return Err(line);
    }
    crate::game::save_durably(file, &text)?;
    *bytes = text.len();
    Ok(())
}

impl Paid {
    /// The saved respawns of a player.
    #[must_use]
    pub fn respawns(&self, id: Id) -> u32 {
        self.saved.get(id)
    }

    /// One more saved respawn (tests; a paid order adds one through the kit's `deliver`).
    #[cfg(test)]
    pub fn add_respawn(&mut self, id: Id) {
        self.saved.add(id);
    }

    /// Takes one saved respawn; false when he has none (tests; a use goes through the kit's
    /// `consume`).
    #[cfg(test)]
    pub fn take_respawn(&mut self, id: Id) -> bool {
        self.saved.use_one(id)
    }

    /// Whether a new order can be written now: a file to write (none after a damaged
    /// one at load), a player more within the bound, and room for its line. While it cannot, the
    /// paid respawn is not sold (a sold order would only wait, unapplied).
    #[must_use]
    pub fn may_sell(&self) -> bool {
        !self.file.is_empty()
            && self.saved.len() < MAX_PAID_PLAYERS
            && self.bytes + ORDER_ROOM <= respawn::MAX_LEDGER_BYTES
    }

    /// The ledger with its commit (the kit's `PaidSave`), for `f`.
    pub fn with_save<R>(&mut self, f: impl FnOnce(&mut respawn::PaidSave<'_>) -> R) -> R {
        let Self {
            saved,
            orders,
            file,
            bytes,
            ..
        } = self;
        let file: &str = file;
        let mut commit = |s: &Saved, o: &OrderSet| write_ledger(file, s, o, bytes);
        f(&mut respawn::PaidSave {
            saved,
            orders,
            commit: &mut commit,
        })
    }

    /// The file text: the kit's ledger.
    #[must_use]
    pub fn to_text(&self) -> String {
        respawn::encode(&self.saved, &self.orders)
    }

    /// Reads a file, the kit's ledger or a 0.1.2 one (its `file` stays empty). Anything
    /// malformed refuses the whole file.
    ///
    /// # Errors
    /// The first problem found.
    pub fn from_text(text: &str) -> Result<Self, String> {
        let text = if text.lines().next().map(str::trim_end) == Some(PAID_HEADER) {
            old_ledger(text)?
        } else {
            text.to_owned()
        };
        // One bound, one line, whichever format the file is in.
        let players = text
            .lines()
            .take_while(|l| l.trim_end() != ORDERS_LINE)
            .filter(|l| l.starts_with("r	"))
            .count();
        if players > MAX_PAID_PLAYERS {
            return Err(over_the_bound());
        }
        let (saved, orders) = respawn::decode(&text)?;
        Ok(Self {
            saved,
            orders,
            file: String::new(),
            bytes: text.len(),
            answered: BTreeSet::new(),
            forget_failed: false,
        })
    }

    /// The server was told the order `order_id` is applied (a fresh delivery or a replay
    /// skipped by its id): its id is asked about at the next saves ([`Self::forget_acknowledged`]).
    pub fn note_answered(&mut self, order_id: &str) {
        if self.orders.contains(order_id) {
            self.answered.insert(order_id.to_owned());
        }
    }

    /// Drops the ids of the orders this run answered that the
    /// server has acknowledged (`acknowledged`: `purchases::order_acknowledged`), through the
    /// SDK's `forget_acknowledged_with`, and writes the ledger at once. Only ids go, never a saved
    /// respawn; an id the server has not acknowledged stays and still skips a replay. A failed
    /// write puts every id back (the file still holds them) and they are asked about again at the
    /// next save. Asks nothing when no answered order waits (the usual case: no host call). The
    /// line to log: the first failure only, until a write works again.
    pub fn forget_acknowledged(&mut self, acknowledged: impl Fn(&str) -> bool) -> Option<String> {
        if self.answered.is_empty() {
            return None;
        }
        let asked: Vec<String> = self.answered.iter().cloned().collect();
        let before = self.orders.clone();
        let dropped = self.with_save(|save| forget_acknowledged_with(save, &asked, &acknowledged));
        if dropped == 0 {
            return None;
        }
        match write_ledger(&self.file, &self.saved, &self.orders, &mut self.bytes) {
            Ok(()) => {
                let orders = &self.orders;
                self.answered.retain(|id| orders.contains(id));
                self.forget_failed = false;
                None
            }
            Err(e) => {
                self.orders = before;
                let first = !std::mem::replace(&mut self.forget_failed, true);
                first.then(|| {
                    format!(
                        "Backrooms Demo: the ids of {dropped} acknowledged orders could not be \
                         dropped from the paid file ({e}); they stay and are tried again"
                    )
                })
            }
        }
    }

    /// The order ids the ledger keeps (tests).
    #[cfg(test)]
    #[must_use]
    pub fn keeps_order(&self, order_id: &str) -> bool {
        self.orders.contains(order_id)
    }

    /// The orders this run still asks about (tests).
    #[cfg(test)]
    #[must_use]
    pub fn waits_for_acknowledgement(&self, order_id: &str) -> bool {
        self.answered.contains(order_id)
    }

    /// Whether an order id can be kept in the file (one line, no tab).
    #[must_use]
    pub fn valid_order_id(order_id: &str) -> bool {
        (1..=128).contains(&order_id.len())
            && order_id.bytes().all(|b| b.is_ascii_graphic())
            && order_id != ORDERS_LINE
    }
}

/// A 0.1.2 paid file as the kit's ledger text: the same lines, each player's dashed id as the
/// kit's 32 hex digits (a malformed id refuses the file, as before); the kit's reader then keeps
/// the old rules (a count of 0, a player twice, no orders line: refused).
fn old_ledger(text: &str) -> Result<String, String> {
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("the file is larger than {MAX_FILE_BYTES} bytes"));
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(respawn::LEDGER_HEADER);
    out.push('\n');
    let mut orders = false;
    for (n, line) in text.lines().enumerate().skip(1) {
        if !orders && line.trim_end() != ORDERS_LINE {
            let bad = || format!("line {} is malformed", n + 1);
            let [kind, id, count] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(bad());
            };
            let id = parse_id(id).ok_or_else(bad)?;
            out.push_str(&format!("{kind}\t{id:032x}\t{count}\n"));
            continue;
        }
        orders = true;
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}

/// The game's paid file read (`paid.tsv`): anything wrong refuses it whole.
///
/// # Errors
/// The first problem found.
pub fn load_paid(text: &str) -> Result<Paid, String> {
    Paid::from_text(text)
}

/// The game's paid file written.
#[must_use]
pub fn paid_text(paid: &Paid) -> String {
    paid.to_text()
}

/// The ledger as the SDK's applied orders (tests: the kit's `deliver` applies the real ones).
#[cfg(test)]
impl AppliedOrders for Paid {
    fn has_applied(&self, order_id: &str) -> bool {
        self.orders.contains(order_id)
    }

    fn record_applied(&mut self, order_id: &str) {
        self.orders.insert(order_id);
    }

    fn forget_applied(&mut self, order_id: &str) {
        self.orders.remove(order_id);
    }

    /// Writes the saved respawns and the order ids together, atomically, at once.
    fn commit(&mut self) -> Result<(), String> {
        write_ledger(&self.file, &self.saved, &self.orders, &mut self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Bedrock name is `.` and a gamertag: it is saved, found and read back like any other.
    #[test]
    fn a_bedrock_name_with_its_dot_is_a_name() {
        for name in [
            ".Name_1",
            ".Steve",
            ".a",
            ".abcdefghijklmno",
            ".名前",
            ".Tag#1234",
        ] {
            assert!(valid_name(name), "{name}");
        }
        for name in [
            ".",
            "..",
            ".abcdefghijklmnop",
            ". a",
            ".a b",
            ".a\tb",
            ".a\nb",
            "a.b",
            "Name.",
            "",
            "abcdefghijklmnopq",
        ] {
            assert_eq!(valid_name(name), name == "..", "{name:?}");
        }
        let mut store = Store::default();
        store.entry(5).name = ".Name_1".into();
        store.entry(6).name = "Steve".into();
        assert_eq!(store.find_name(".name_1"), Some(5), "any case");
        assert_eq!(store.find_name(".Na"), Some(5), "a unique prefix");
        let back = Store::from_text(&store.to_text()).unwrap();
        assert_eq!(back.get(5).unwrap().name, ".Name_1");
    }
    use crate::geom::Level;

    const STEVE: Id = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5;

    #[test]
    fn ids_round_trip_and_are_parsed_strictly() {
        assert_eq!(id_to_string(STEVE), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        assert_eq!(
            parse_id("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"),
            Some(STEVE)
        );
        assert_eq!(parse_id("069a79f444e94726a5befca90e38aaf5"), None);
        assert_eq!(parse_id("069a79f4-44e9-4726-a5be-fca90e38aaf"), None);
        assert_eq!(parse_id("069a79f4-44e9-4726-a5be-fca90e38aag5"), None);
        assert_eq!(parse_id("+69a79f4-44e9-4726-a5be-fca90e38aaf5"), None);
    }

    #[test]
    fn no_file_is_an_empty_store_and_round_trips() {
        let mut store = Store::from_text(&Store::default().to_text()).unwrap();
        assert!(store.is_empty());
        let p = store.entry(STEVE);
        p.unlocked = true;
        p.l0_done = true;
        p.name = "Steve".into();
        p.last_seen = 1_790_000_000;
        assert!(p.claim(Level::L37, "valve_2"));
        assert!(!p.claim(Level::L37, "valve_2"));
        let text = store.to_text();
        assert_eq!(Store::from_text(&text).unwrap(), store);
        assert!(text.starts_with(HEADER));
    }

    #[test]
    fn a_damaged_file_is_refused_whole() {
        let good = format!("{HEADER}\np\t{}\t03\t0010\t5\tSteve\n", id_to_string(STEVE));
        assert!(Store::from_text(&good).is_ok());
        for bad in [
            "backrooms.yml\n".to_owned(),
            good.replace("\t03\t", "\tzz\t"),
            good.replace("Steve", "Ste ve"),
            good.replace("\t5\t", "\t-5\t"),
            good.replace("p\t", "q\t"),
            format!("{good}p\t{}\t03\t0010\t5\tSteve\n", id_to_string(STEVE)),
            good.replace("\t0010\t", "\tffff\t"),
        ] {
            assert!(Store::from_text(&bad).is_err(), "{bad:?}");
        }
    }

    /// A player who finished the story is written with the bit 32 (`FINISHED`, the same
    /// bit in older builds); the reader refused every flag from 32 up, so the file of a server
    /// where someone had finished was kept and nothing was saved over it. The old line is read.
    #[test]
    fn a_finished_players_line_is_read() {
        for flags in ["20", "21", "2f", "3f"] {
            let text = format!(
                "{HEADER}\np\t{}\t{flags}\t000d\t1794990000\tSteve\n",
                id_to_string(STEVE)
            );
            let store = Store::from_text(&text).unwrap_or_else(|e| panic!("{flags}: {e}"));
            let p = store.get(STEVE).unwrap();
            assert!(p.finished, "{flags}");
            assert_eq!(store.to_text(), text, "written back as it was");
        }
        // A saved player line as the game writes it, with a made-up id.
        let live = "backrooms-demo players 1\np\t11111111-2222-4333-8444-555555555555\t31\t0fff\t1794487180\tPlayer\n";
        let store = Store::from_text(live).unwrap();
        let p = store
            .get(parse_id("11111111-2222-4333-8444-555555555555").unwrap())
            .unwrap();
        assert!(p.unlocked && p.pool && p.finished && !p.l0_done);
        assert_eq!((p.claims, p.last_seen), (0x0fff, 1_794_487_180));
        assert_eq!(store.to_text(), live);
        let all = format!("{HEADER}\np\t{}\t40\t0000\t1\tSteve\n", id_to_string(STEVE));
        assert!(Store::from_text(&all).is_err(), "no seventh flag");
    }

    /// A save of the old Level 4 tasks (bits 9..11) is still read, and kept as it was.
    #[test]
    fn an_old_save_with_level4s_old_bits_is_read() {
        let mut store = Store::default();
        let id = 7;
        store.entry(id).claims = 0b1110_0001_0000;
        store.entry(id).name = "Ada".into();
        let back = Store::from_text(&store.to_text()).unwrap();
        assert_eq!(back.get(id).map(|p| p.claims), Some(0b1110_0001_0000));
        assert!(back.get(id).is_some_and(|p| !p.all_valves_claimed()));
    }

    #[test]
    fn claims_and_the_pool_tag() {
        let mut p = Progress::default();
        assert_eq!(Progress::claim_bit(Level::L0, "body"), Some(1 << 3));
        assert_eq!(Progress::claim_bit(Level::L37, "valve_5"), Some(1 << 8));
        // Level 4 has no node, so no claim.
        assert_eq!(Progress::claim_bit(Level::L4, "any"), None);
        assert_eq!(Progress::claim_bit(Level::L4, "valve_1"), None);
        // Level 0's saved bits keep their places; bit 1 is never given again.
        assert_eq!(Progress::claim_bit(Level::L0, "manila_key"), Some(1));
        assert_eq!(Progress::claim_bit(Level::L0, "door"), Some(1 << 2));
        let l0 = Level::L0
            .nodes()
            .iter()
            .filter_map(|n| Progress::claim_bit(Level::L0, n))
            .fold(0, |a, b| a | b);
        assert_eq!(l0, 0b1101);
        p.claim(Level::L37, "valve_1");
        p.claim(Level::L37, "valve_3");
        p.claim(Level::L37, "valve_2");
        assert!(!p.all_valves_claimed(), "the Pool tag needs all five");
        p.claim(Level::L37, "valve_4");
        assert!(!p.claim(Level::L4, "valve_5"));
        assert!(!p.all_valves_claimed());
        p.claim(Level::L37, "valve_5");
        assert!(p.all_valves_claimed());
    }

    /// The same order handed over twice gives one saved respawn; the order id and the respawn are
    /// in one file, written at once, and read back.
    #[test]
    fn the_same_order_twice_gives_one_saved_respawn() {
        use strawberry_plugin_api::purchases::{Applied, apply_once_with};
        let dir = std::env::temp_dir().join(format!("brpaid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("paid.tsv").to_string_lossy().into_owned();
        let mut paid = Paid {
            file: file.clone(),
            ..Paid::default()
        };
        let mut answered = Vec::new();
        for expect in [Applied::Now, Applied::Before] {
            let done = apply_once_with(
                &mut paid,
                "01JA2B3C4D5E6F7G8H9J0K1M2Q",
                |p| {
                    p.add_respawn(STEVE);
                    Ok(())
                },
                |id| answered.push(id.to_owned()),
            )
            .unwrap();
            assert_eq!(done, expect);
        }
        assert_eq!(paid.respawns(STEVE), 1, "one order, one respawn");
        assert_eq!(answered.len(), 2, "the server is answered each time");
        let back = Paid::from_text(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(back.respawns(STEVE), 1);
        assert!(back.has_applied("01JA2B3C4D5E6F7G8H9J0K1M2Q"));
        std::fs::remove_dir_all(&dir).unwrap();
        // A save that cannot be written answers nothing (the order comes again).
        let mut blocked = Paid::default();
        let mut told = false;
        assert!(
            apply_once_with(
                &mut blocked,
                "O2",
                |p| {
                    p.add_respawn(STEVE);
                    Ok(())
                },
                |_| told = true
            )
            .is_err()
        );
        assert!(!told);
    }

    /// Saved respawns survive the file's round trip; using one takes one; a damaged file is
    /// refused whole.
    #[test]
    fn saved_respawns_round_trip() {
        let mut paid = Paid::default();
        paid.add_respawn(STEVE);
        paid.add_respawn(STEVE);
        paid.add_respawn(7);
        paid.record_applied("A1");
        paid.record_applied("B2");
        let text = paid.to_text();
        assert!(text.starts_with(respawn::LEDGER_HEADER), "the kit's ledger");
        let mut back = Paid::from_text(&text).unwrap();
        assert_eq!(back, paid);
        assert_eq!(back.respawns(STEVE), 2);
        assert!(back.take_respawn(STEVE));
        assert!(back.take_respawn(STEVE));
        assert!(!back.take_respawn(STEVE), "none left");
        assert_eq!(back.respawns(7), 1);
        assert!(back.has_applied("B2") && !back.has_applied("C3"));
        assert_eq!(
            Paid::from_text(&Paid::default().to_text()).unwrap(),
            Paid::default()
        );
        for bad in [
            text.replace(respawn::LEDGER_HEADER, "backrooms-demo paid 9"),
            text.replace("\t2\n", "\t0\n"),
            text.replace("\t2\n", "\tx\n"),
            text.replace("orders\n", ""),
            text.replace("r\t", "q\t"),
        ] {
            assert!(Paid::from_text(&bad).is_err(), "{bad:?}");
        }
        assert!(Paid::valid_order_id("01JA2B3C4D5E6F7G8H9J0K1M2Q"));
        for bad in ["", "a b", "a\tb", "orders", &"x".repeat(129)] {
            assert!(!Paid::valid_order_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn names_reset_and_the_cap() {
        let mut store = Store::default();
        for (i, name) in ["Alex", "alexander", "Steve"].iter().enumerate() {
            let p = store.entry(i as Id);
            p.name = (*name).to_owned();
            p.unlocked = true;
            p.last_seen = i as u64;
        }
        assert_eq!(store.find_name("ALEX"), Some(0));
        assert_eq!(store.find_name("ale"), None, "two prefixes");
        assert_eq!(store.find_name("st"), Some(2));
        assert!(store.reset(2));
        assert_eq!(store.get(2).unwrap().name, "Steve");
        assert!(!store.get(2).unwrap().unlocked);
        assert!(!store.reset(2), "nothing left to reset");
    }

    /// The ledger's one bound is the kit's, the same for a 0.1.2 file, a kit file and a write:
    /// 100,000 players load from either format; one more is refused whole with the same line (the
    /// file is kept, never written over); and the game never writes a ledger it could not read back
    /// (the order is rolled back and handed over again, no credit is lost). A write whose text is
    /// larger than the ledger's own reader takes (`MAX_LEDGER_BYTES`) is refused; exactly that size
    /// is written and reads back.
    #[test]
    fn a_ledger_write_past_the_readers_size_is_refused_and_rolled_back() {
        use creator_kit::sdk::respawn::{self, MAX_LEDGER_BYTES};
        let new_order = "o-edge";
        let player = 0x2000_0000_0000_0000_0000_0000_0000_0001_u128;
        // A ledger whose next delivery (one player line, one order line) makes it `extra` bytes
        // longer than the reader takes.
        let filled = |extra: usize| {
            let mut paid = Paid::default();
            let line = respawn::encode(&Saved::default(), &OrderSet::default()).len();
            let player_line = format!("r\t{player:032x}\t1\n").len();
            let fill = MAX_LEDGER_BYTES + extra - line - player_line - (new_order.len() + 1);
            let whole = fill / 1000 - 1;
            for n in 0..whole {
                paid.orders.insert(&format!("{n:08}{}", "x".repeat(991)));
            }
            let rest = fill - whole * 1000;
            paid.orders.insert(&format!("last{}", "y".repeat(rest - 5)));
            assert_eq!(
                paid.to_text().len() + player_line + new_order.len() + 1,
                MAX_LEDGER_BYTES + extra
            );
            paid
        };
        let dir = std::env::temp_dir().join(format!("brpaid-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // Exactly the reader's size: written, and it reads back.
        let mut paid = filled(0);
        paid.file = dir.join("fits.tsv").to_string_lossy().into_owned();
        let done = paid.with_save(|save| respawn::deliver(save, new_order, player, |_| {}));
        assert!(done.is_ok(), "{done:?}");
        let written = std::fs::read_to_string(&paid.file).unwrap();
        assert_eq!(written.len(), MAX_LEDGER_BYTES);
        let back = Paid::from_text(&written).expect("the reader takes it");
        assert_eq!(back.respawns(player), 1);
        assert!(back.has_applied(new_order));

        // One byte more: refused, rolled back, nothing written; the order comes again later.
        let mut paid = filled(1);
        paid.file = dir.join("over.tsv").to_string_lossy().into_owned();
        let refused = paid.with_save(|save| respawn::deliver(save, new_order, player, |_| {}));
        let reason = refused.unwrap_err();
        assert!(reason.contains(&MAX_LEDGER_BYTES.to_string()), "{reason}");
        assert_eq!(paid.respawns(player), 0, "rolled back");
        assert!(!paid.has_applied(new_order), "the order comes again");
        assert!(
            !std::path::Path::new(&paid.file).exists(),
            "nothing written"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Order ids guard against a replay; one is dropped only after the
    /// server acknowledged its order, and the ids answered before a restart stay, so the size
    /// bound above is still what keeps a ledger readable.
    #[test]
    fn the_ledgers_player_bound_is_the_same_for_old_files_new_files_and_writes() {
        let id = |n: usize| 0x1000_0000_0000_0000_0000_0000_0000_0000_u128 + n as u128;
        let old = |players: usize| {
            let mut t = String::from(
                "backrooms-demo paid 1
",
            );
            for n in 0..players {
                t.push_str(&format!(
                    "r	{}	1
",
                    id_to_string(id(n))
                ));
            }
            t.push_str(
                "orders
o1
",
            );
            t
        };
        let full = Paid::from_text(&old(MAX_PAID_PLAYERS)).expect("the most it holds");
        assert_eq!(full.respawns(id(MAX_PAID_PLAYERS - 1)), 1);
        let new = full.to_text();
        assert!(
            Paid::from_text(&new).is_ok(),
            "and back in the kit's format"
        );
        let over_old = Paid::from_text(&old(MAX_PAID_PLAYERS + 1)).unwrap_err();
        let over_new = Paid::from_text(&format!(
            "{}r	{:032x}	1
orders
",
            new.split(
                "orders
"
            )
            .next()
            .unwrap_or_default(),
            id(MAX_PAID_PLAYERS)
        ))
        .unwrap_err();
        assert_eq!(over_old, over_new, "one line for both formats");
        assert!(over_old.contains("100000"), "{over_old}");
        // A write past the bound is refused: the order is not applied, nothing is written.
        let dir = std::env::temp_dir().join(format!("brpaid-cap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("paid.tsv").to_string_lossy().into_owned();
        let mut paid = full;
        paid.file = file.clone();
        let refused = paid.with_save(|save| {
            creator_kit::sdk::respawn::deliver(save, "o-new", id(MAX_PAID_PLAYERS), |_| {})
        });
        assert!(refused.is_err());
        assert_eq!(paid.respawns(id(MAX_PAID_PLAYERS)), 0, "rolled back");
        assert!(!paid.has_applied("o-new"));
        assert!(!std::path::Path::new(&file).exists(), "nothing written");
        // A player already in it still gets his order.
        let kept =
            paid.with_save(|save| creator_kit::sdk::respawn::deliver(save, "o-old", id(7), |_| {}));
        assert!(kept.is_ok());
        assert_eq!(paid.respawns(id(7)), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // -------------------------------------------------------------- acknowledged orders

    use strawberry_plugin_api::purchases::Applied;

    /// A ledger written to its own temporary folder.
    fn ledger(name: &str) -> (Paid, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("brpaid51-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("paid.tsv").to_string_lossy().into_owned();
        let paid = Paid {
            file,
            ..Paid::default()
        };
        (paid, dir)
    }

    /// The game's delivery of an order (the kit's `deliver` in `with_save`, then noted as
    /// answered, as `game::shop::deliver` does).
    fn deliver(paid: &mut Paid, order_id: &str) -> strawberry_plugin_api::purchases::Applied {
        let done = paid
            .with_save(|s| creator_kit::sdk::respawn::deliver(s, order_id, STEVE, |_| {}))
            .unwrap()
            .applied;
        paid.note_answered(order_id);
        done
    }

    /// What the file holds now.
    fn on_disk(paid: &Paid) -> Paid {
        Paid::from_text(&std::fs::read_to_string(&paid.file).unwrap()).unwrap()
    }

    /// An order's id stays while the server has not acknowledged the order, and goes (from memory
    /// and from the file) once it has; the saved respawn never goes. With no answered order
    /// waiting, nothing is asked.
    #[test]
    fn an_order_id_is_kept_until_the_server_acknowledged_it_and_dropped_after() {
        let (mut paid, dir) = ledger("ack");
        assert_eq!(deliver(&mut paid, "o-1"), Applied::Now);
        assert!(paid.forget_acknowledged(|_| false).is_none());
        assert!(paid.keeps_order("o-1") && paid.waits_for_acknowledgement("o-1"));
        assert!(on_disk(&paid).has_applied("o-1"), "kept in the file");
        assert!(paid.forget_acknowledged(|id| id == "o-1").is_none());
        assert!(!paid.keeps_order("o-1") && !paid.waits_for_acknowledgement("o-1"));
        let disk = on_disk(&paid);
        assert!(!disk.has_applied("o-1"), "dropped from the file too");
        assert_eq!(disk.respawns(STEVE), 1, "the credit stays");
        assert_eq!(paid.respawns(STEVE), 1);
        let asked = std::cell::Cell::new(0);
        assert!(paid.forget_acknowledged(|_| {
            asked.set(asked.get() + 1);
            true
        })
        .is_none());
        assert_eq!(asked.get(), 0, "nothing waits: no host call");
        // Only an order the ledger holds is asked about (a failed delivery answers nothing).
        paid.note_answered("never-applied");
        assert!(!paid.waits_for_acknowledgement("never-applied"));
        // The game wires it: the delivery notes the answer, the save asks the server.
        let shop = include_str!("game/shop.rs");
        assert!(shop.contains("g.paid.note_answered(order_id);"));
        let lib = include_str!("lib.rs");
        assert!(lib.contains("g.paid.forget_acknowledged(") && lib.contains("order_acknowledged(id)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An order handed over again before the server acknowledged it is skipped by its kept id:
    /// one saved respawn, not two; it is answered again and still waits.
    #[test]
    fn an_order_handed_over_again_before_its_acknowledgement_is_not_applied_twice() {
        let (mut paid, dir) = ledger("again");
        assert_eq!(deliver(&mut paid, "o-2"), Applied::Now);
        assert!(paid.forget_acknowledged(|_| false).is_none());
        assert_eq!(deliver(&mut paid, "o-2"), Applied::Before, "skipped by its id");
        assert_eq!(paid.respawns(STEVE), 1);
        assert_eq!(on_disk(&paid).respawns(STEVE), 1);
        assert!(paid.waits_for_acknowledgement("o-2"));
        // A restart before the acknowledgement: the id is read back and still skips it.
        let mut restarted = on_disk(&paid);
        restarted.file.clone_from(&paid.file);
        assert_eq!(deliver(&mut restarted, "o-2"), Applied::Before);
        assert_eq!(restarted.respawns(STEVE), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A write of dropped ids that fails puts every id back (the file still holds them), says it
    /// once, and the ids are tried again at the next save.
    #[test]
    fn a_failed_write_of_dropped_ids_keeps_them() {
        let (mut paid, dir) = ledger("fail");
        deliver(&mut paid, "o-3");
        let file = std::mem::take(&mut paid.file);
        let line = paid.forget_acknowledged(|_| true);
        assert!(line.is_some_and(|l| l.contains("tried again")));
        assert!(paid.keeps_order("o-3") && paid.waits_for_acknowledgement("o-3"));
        assert!(paid.forget_acknowledged(|_| true).is_none(), "said once");
        assert!(paid.keeps_order("o-3"));
        paid.file = file;
        assert!(paid.forget_acknowledged(|_| true).is_none());
        assert!(!paid.keeps_order("o-3") && !on_disk(&paid).has_applied("o-3"));
        assert_eq!(on_disk(&paid).respawns(STEVE), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

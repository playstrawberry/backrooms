//! The survey's trail (`design/survey.md`), pure: the party's kit, the log, and the four
//! kinds of lock the survey left, with their rules. Nothing here talks to the server.
//!
//! - **Kit** ([`Kit`]): the four custom items, their tags and their numbers.
//! - **Log** ([`PAGES`]): nine pages; a player's found pages are a bit each ([`page_bit`]).
//! - **Locks**: [`Locker`] (Level 0, three dials), [`Gauges`] (Level 37, three needles and three
//!   wheels), [`Office`] (Level 4, the department clocks and the panel), [`Winches`] (Level 188,
//!   one symbol a front). Each is drawn from the party's own random numbers and can always be
//!   solved.
//! - Where everything stands and what is shown is `crate::survey_scene`.

/// The symbols of the survey's dials and marks.
pub const SYMBOLS: [&str; 6] = ["\u{25b2}", "\u{25a0}", "\u{25cf}", "\u{25c6}", "\u{2605}", "\u{271a}"];

/// A uniform number below `n`, from the caller.
pub type Rng<'a> = dyn FnMut(u64) -> u64 + 'a;

fn below(rng: &mut Rng, n: u8) -> u8 {
    u8::try_from(rng(u64::from(n))).unwrap_or(0)
}

// ------------------------------------------------------------------ the kit

/// The party's custom items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kit {
    Lamp,
    Clock,
    Handle,
    Umbrella,
}

/// All of them.
pub const KIT: [Kit; 4] = [Kit::Lamp, Kit::Clock, Kit::Handle, Kit::Umbrella];

impl Kit {
    /// The item as the game describes it.
    #[must_use]
    pub const fn item(self) -> crate::items::Item {
        match self {
            Self::Lamp => crate::items::Item::SurveyLamp,
            Self::Clock => crate::items::Item::WindupClock,
            Self::Handle => crate::items::Item::ValveHandle,
            Self::Umbrella => crate::items::Item::BlackUmbrella,
        }
    }

    /// The name of its model in `custom-models` (the script's own, `<script>.<name>`).
    #[must_use]
    pub const fn model(self) -> &'static str {
        match self {
            Self::Lamp => "survey_lamp",
            Self::Clock => "windup_clock",
            Self::Handle => "valve_handle",
            Self::Umbrella => "black_umbrella",
        }
    }

    /// The custom data tag that tells it from anything else.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Lamp => "kit_lamp",
            Self::Clock => "kit_clock",
            Self::Handle => "kit_handle",
            Self::Umbrella => "kit_umbrella",
        }
    }

    /// Its texture, drawn by `pack/survey-items.cjs`.
    #[must_use]
    pub const fn texture(self) -> &'static [u8] {
        match self {
            Self::Lamp => include_bytes!("../pack/textures/item/survey_lamp.png"),
            Self::Clock => include_bytes!("../pack/textures/item/windup_clock.png"),
            Self::Handle => include_bytes!("../pack/textures/item/valve_handle.png"),
            Self::Umbrella => include_bytes!("../pack/textures/item/black_umbrella.png"),
        }
    }

    /// Whether the kit's item stacks.
    #[must_use]
    pub const fn stack(self) -> u8 {
        match self {
            Self::Clock => MAX_CLOCKS,
            _ => 1,
        }
    }
}

/// A member holds at most this many wind-up clocks.
pub const MAX_CLOCKS: u8 = 3;
/// A clock rings this long.
pub const RING_TICKS: u64 = 160;
/// It strikes every fifth tick while it rings.
pub const STRIKE_TICKS: u64 = 5;
/// A Level 0 creature this close to a ringing clock goes to it.
pub const LURE_REACH: f64 = 24.0;
/// A member this close to a ringing clock is not seen by the city's windows.
pub const CLOCK_COVER: f64 = 6.0;
/// The umbrella's points: one for each second in which it protects someone.
pub const UMBRELLA_USES: u32 = 60;
/// A friend this close to an umbrella's holder is covered too.
pub const UMBRELLA_REACH: f64 = 2.5;
/// Within this of a lamp-holder, the survey's ink shows and stays shown for the party.
pub const LAMP_REACH: f64 = 6.0;
/// A clock circle in the office and a winch mark are read across a room, from farther.
pub const INK_REACH: f64 = 10.0;

/// What a placed clock does to `at`: whether it still rings at `now` and is within `reach`.
#[must_use]
pub fn rings_near(
    clock: (f64, f64, f64),
    until: u64,
    now: u64,
    at: (f64, f64, f64),
    reach: f64,
) -> bool {
    let (dx, dy, dz) = (clock.0 - at.0, clock.1 - at.1, clock.2 - at.2);
    now < until && dx * dx + dy * dy + dz * dz <= reach * reach
}

/// Whether `member` (his feet) is covered: he holds an open umbrella, or a holder is beside him.
#[must_use]
pub fn covered_by(holders: &[(f64, f64, f64)], member: (f64, f64, f64)) -> Option<usize> {
    holders.iter().position(|h| {
        let (dx, dy, dz) = (h.0 - member.0, h.1 - member.1, h.2 - member.2);
        dx * dx + dy * dy + dz * dz <= UMBRELLA_REACH * UMBRELLA_REACH
    })
}

// ------------------------------------------------------------------ the log

/// The pages, in the story's order. Page `n` is `n` here and `backrooms.survey.page.<n>` in the
/// language files.
pub const PAGES: u8 = 9;
/// The last page is given on finishing.
pub const LAST_PAGE: u8 = 9;

/// A page's bit in a player's record.
#[must_use]
pub const fn page_bit(page: u8) -> u16 {
    if page >= 1 && page <= PAGES {
        1 << (page - 1)
    } else {
        0
    }
}

/// How many of the pages a player's bits hold.
#[must_use]
pub const fn pages_of(bits: u16) -> u32 {
    (bits & ((1 << PAGES) - 1)).count_ones()
}

// ------------------------------------------------------------------ Level 0, the locker

/// The locker beside the survey's first post: three dials of ten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locker {
    pub code: [u8; 3],
    pub dials: [u8; 3],
    pub open: bool,
}

impl Locker {
    /// A code that is never all noughts (the dials start there).
    #[must_use]
    pub fn new(rng: &mut Rng) -> Self {
        let mut code = [0; 3];
        for c in &mut code {
            *c = below(rng, 10);
        }
        if code == [0; 3] {
            code[1] = 1 + below(rng, 9);
        }
        Self {
            code,
            dials: [0; 3],
            open: false,
        }
    }

    /// Dial `i` one step on; true when that opened it now.
    pub fn turn(&mut self, i: usize) -> bool {
        if self.open {
            return false;
        }
        if let Some(d) = self.dials.get_mut(i) {
            *d = (*d + 1) % 10;
        }
        self.open = self.dials == self.code;
        self.open
    }
}

// ------------------------------------------------------------------ Level 37, the gauges

/// The needles' range: 0..=4, shown as 1 to 5.
pub const NEEDLE_STEPS: u8 = 5;
/// Level: the middle mark.
pub const LEVEL_MARK: u8 = 2;
/// The two needles each wheel lifts.
pub const WHEELS: [[usize; 2]; 3] = [[0, 1], [1, 2], [2, 0]];
/// The gauges start at least this many turns from level.
pub const FEWEST_TURNS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauges {
    pub needles: [u8; 3],
    pub level: bool,
}

/// The fewest turns that level `needles`, trying every count of each wheel (125).
#[must_use]
pub fn turns_to_level(needles: [u8; 3]) -> Option<u8> {
    let mut best: Option<u8> = None;
    for a in 0..NEEDLE_STEPS {
        for b in 0..NEEDLE_STEPS {
            for c in 0..NEEDLE_STEPS {
                let mut n = needles;
                for (turns, wheel) in [a, b, c].into_iter().zip(WHEELS) {
                    for needle in wheel {
                        n[needle] = (n[needle] + turns) % NEEDLE_STEPS;
                    }
                }
                if n == [LEVEL_MARK; 3] {
                    let total = a + b + c;
                    best = Some(best.map_or(total, |t| t.min(total)));
                }
            }
        }
    }
    best
}

impl Gauges {
    /// A start that is not level and at least [`FEWEST_TURNS`] turns away. The wheels' matrix has
    /// determinant 2, which is a unit modulo 5, so every start can be levelled.
    #[must_use]
    pub fn new(rng: &mut Rng) -> Self {
        for _ in 0..64 {
            let needles = [
                below(rng, NEEDLE_STEPS),
                below(rng, NEEDLE_STEPS),
                below(rng, NEEDLE_STEPS),
            ];
            if turns_to_level(needles).is_some_and(|t| t >= FEWEST_TURNS) {
                return Self {
                    needles,
                    level: false,
                };
            }
        }
        // Unreachable with a fair source; a fixed start that needs five turns.
        Self {
            needles: [0, 1, 4],
            level: false,
        }
    }

    /// Wheel `w` once; true when that levelled the needles now.
    pub fn turn(&mut self, w: usize) -> bool {
        if self.level {
            return false;
        }
        let Some(wheel) = WHEELS.get(w) else {
            return false;
        };
        for &n in wheel {
            self.needles[n] = (self.needles[n] + 1) % NEEDLE_STEPS;
        }
        self.level = self.needles == [LEVEL_MARK; 3];
        self.level
    }
}

// ------------------------------------------------------------------ Level 4, the office

/// The departments in the panel's order, each with its field's symbol (`SYMBOLS`' first four).
pub const DEPARTMENTS: usize = 4;
/// Clocks a department shows; one is true.
pub const CLOCKS_EACH: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Office {
    /// Each clock's hour, 1 to 12.
    pub clocks: [[u8; CLOCKS_EACH]; DEPARTMENTS],
    /// Which of a department's clocks the survey circled.
    pub circled: [usize; DEPARTMENTS],
    /// The panel's dials, 1 to 12.
    pub dials: [u8; DEPARTMENTS],
    pub powered: bool,
}

/// What a pull of the panel's lever did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// The signs have power now.
    Powered,
    /// Nothing: a dial is wrong.
    Wrong,
    /// The signs had it already.
    Already,
}

impl Office {
    #[must_use]
    pub fn new(rng: &mut Rng) -> Self {
        let mut clocks = [[1; CLOCKS_EACH]; DEPARTMENTS];
        let mut circled = [0; DEPARTMENTS];
        for (department, row) in clocks.iter_mut().enumerate() {
            // Three different hours, so a decoy never shows the true hour by chance.
            let mut taken = Vec::with_capacity(CLOCKS_EACH);
            for hour in row.iter_mut() {
                let mut h = 1 + below(rng, 12);
                while taken.contains(&h) {
                    h = h % 12 + 1;
                }
                taken.push(h);
                *hour = h;
            }
            circled[department] = usize::from(below(rng, 3));
        }
        Self {
            clocks,
            circled,
            dials: [12; DEPARTMENTS],
            powered: false,
        }
    }

    /// The hours the panel wants: each department's circled clock.
    #[must_use]
    pub fn code(&self) -> [u8; DEPARTMENTS] {
        std::array::from_fn(|d| self.clocks[d][self.circled[d]])
    }

    /// Dial `i` one hour on.
    pub fn turn(&mut self, i: usize) {
        if self.powered {
            return;
        }
        if let Some(d) = self.dials.get_mut(i) {
            *d = *d % 12 + 1;
        }
    }

    pub fn pull(&mut self) -> Pull {
        if self.powered {
            Pull::Already
        } else if self.dials == self.code() {
            self.powered = true;
            Pull::Powered
        } else {
            Pull::Wrong
        }
    }
}

// ------------------------------------------------------------------ Level 188, the winches

/// The front across the court from front `i` (the map's order: west, south, east, north).
#[must_use]
pub const fn opposite(front: usize) -> usize {
    (front + 2) % 4
}

/// The mind a wrong pull costs.
pub const WRONG_PULL_MIND: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Winches {
    /// Each front's symbol, an index into [`SYMBOLS`].
    pub marks: [u8; 4],
    /// Each winch's dial.
    pub dials: [u8; 4],
}

impl Winches {
    /// Four different symbols of the six.
    #[must_use]
    pub fn new(rng: &mut Rng) -> Self {
        let mut pool: Vec<u8> = (0..6).collect();
        let mut marks = [0; 4];
        for mark in &mut marks {
            let at = usize::try_from(rng(pool.len() as u64)).unwrap_or(0);
            *mark = pool.remove(at.min(pool.len() - 1));
        }
        Self {
            marks,
            dials: [0; 4],
        }
    }

    /// Winch `front`'s dial one symbol on.
    pub fn turn(&mut self, front: usize) {
        if let Some(d) = self.dials.get_mut(front) {
            *d = (*d + 1) % 6;
        }
    }

    /// Whether front `front`'s dial shows its mark.
    #[must_use]
    pub fn right(&self, front: usize) -> bool {
        match (self.dials.get(front), self.marks.get(front)) {
            (Some(d), Some(m)) => d == m,
            _ => false,
        }
    }
}

/// A silence between the city's waves, `shut` fronts shut: shorter by a sixth for each.
#[must_use]
pub fn hungry_silence(ticks: u64, shut: u64) -> u64 {
    ticks - ticks * shut.min(4) / 6
}

/// The music of a wave, `shut` fronts shut: a second longer for each.
#[must_use]
pub fn hungry_music(ticks: u64, shut: u64) -> u64 {
    ticks + 20 * shut.min(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A counter that walks the range: the same numbers every time.
    fn seq(mut seed: u64) -> impl FnMut(u64) -> u64 {
        move |n| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) % n.max(1)
        }
    }

    #[test]
    fn a_locker_opens_only_on_its_code_and_stays_open() {
        for seed in 0..40 {
            let mut locker = Locker::new(&mut seq(seed));
            assert_ne!(locker.code, [0; 3], "never the dials' start");
            assert!(!locker.open);
            let code = locker.code;
            let mut opened = 0;
            for i in 0..3 {
                for _ in 0..code[i] {
                    opened += usize::from(locker.turn(i));
                }
            }
            assert_eq!(opened, 1, "{code:?}");
            assert!(locker.open);
            assert!(!locker.turn(0), "an open locker does not turn");
            assert_eq!(locker.dials, code);
        }
    }

    #[test]
    fn every_start_of_the_gauges_can_be_levelled_and_a_party_starts_far_from_it() {
        // Every one of the 125 states: the wheels' matrix is invertible modulo 5.
        for a in 0..5 {
            for b in 0..5 {
                for c in 0..5 {
                    assert!(turns_to_level([a, b, c]).is_some(), "{a}{b}{c}");
                }
            }
        }
        for seed in 0..40 {
            let gauges = Gauges::new(&mut seq(seed));
            assert!(turns_to_level(gauges.needles).unwrap() >= FEWEST_TURNS);
            assert!(!gauges.level);
        }
    }

    #[test]
    fn a_wheel_lifts_two_needles_and_the_level_mark_locks_the_board() {
        let mut gauges = Gauges {
            needles: [1, 1, 2],
            level: false,
        };
        // Wheel A lifts I and II to the mark: the third needle is there.
        assert!(gauges.turn(0));
        assert_eq!(gauges.needles, [2, 2, 2]);
        assert!(gauges.level);
        assert!(!gauges.turn(1), "a level board does not turn");
        assert_eq!(gauges.needles, [2, 2, 2]);
        let mut other = Gauges {
            needles: [4, 0, 4],
            level: false,
        };
        other.turn(2);
        assert_eq!(other.needles, [0, 0, 0], "five wraps to one");
    }

    #[test]
    fn the_office_wants_each_departments_circled_hour() {
        for seed in 0..40 {
            let mut office = Office::new(&mut seq(seed));
            for row in office.clocks {
                assert!(row.iter().all(|h| (1..=12).contains(h)));
                assert!(row[0] != row[1] && row[1] != row[2] && row[0] != row[2]);
            }
            assert_eq!(office.pull(), Pull::Wrong);
            let code = office.code();
            for (i, hour) in code.into_iter().enumerate() {
                while office.dials[i] != hour {
                    office.turn(i);
                }
            }
            assert_eq!(office.pull(), Pull::Powered);
            assert_eq!(office.pull(), Pull::Already);
            office.turn(0);
            assert_eq!(office.dials[0], code[0], "a powered panel is still");
        }
    }

    #[test]
    fn the_winches_marks_differ_and_each_is_read_from_across() {
        for seed in 0..60 {
            let winches = Winches::new(&mut seq(seed));
            let mut marks = winches.marks.to_vec();
            marks.sort_unstable();
            marks.dedup();
            assert_eq!(marks.len(), 4, "{:?}", winches.marks);
            assert!(winches.marks.iter().all(|&m| m < 6));
        }
        for front in 0..4 {
            assert_ne!(opposite(front), front);
            assert_eq!(opposite(opposite(front)), front);
        }
        let mut winches = Winches {
            marks: [3, 0, 1, 2],
            dials: [0; 4],
        };
        assert!(!winches.right(0));
        for _ in 0..3 {
            winches.turn(0);
        }
        assert!(winches.right(0));
        assert!(winches.right(1), "its mark is the first symbol");
        assert!(!winches.right(4), "no such front");
    }

    #[test]
    fn pages_are_nine_bits_of_a_players_record() {
        let all = (1..=PAGES).fold(0, |a, p| a | page_bit(p));
        assert_eq!(pages_of(all), 9);
        assert_eq!(page_bit(0), 0);
        assert_eq!(page_bit(10), 0);
        assert_eq!(pages_of(u16::MAX), 9);
    }

    #[test]
    fn a_clock_and_an_umbrella_reach_only_those_beside_them() {
        let clock = (10.0, 65.0, 10.0);
        assert!(rings_near(clock, 100, 99, (13.0, 65.0, 10.0), CLOCK_COVER));
        assert!(!rings_near(clock, 100, 100, (13.0, 65.0, 10.0), CLOCK_COVER));
        assert!(!rings_near(clock, 100, 99, (17.0, 65.0, 10.0), CLOCK_COVER));
        let holders = [(0.0, 65.0, 0.0)];
        assert_eq!(covered_by(&holders, (2.0, 65.0, 1.0)), Some(0));
        assert_eq!(covered_by(&holders, (3.0, 65.0, 0.0)), None);
    }

    #[test]
    fn the_city_grows_hungrier_with_every_front_shut() {
        assert_eq!(hungry_silence(360, 0), 360);
        assert_eq!(hungry_silence(360, 3), 180);
        assert_eq!(hungry_music(180, 4), 260);
    }
}

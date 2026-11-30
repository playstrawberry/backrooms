//! The periodic save's writes, done by the server off the tick and off the plugin's call
//! (`files::write_atomic`) and polled at the next save.
//!
//! - **One unfinished write per file.** A file whose write still runs stays dirty and is taken at
//!   a later save ([`super::Game::snapshot_except`] with [`Writes::busy`]): no second job for it,
//!   and a write in the plugin's own call never runs while a job of the same file may still land.
//! - **Polled once a save.** `Ok`: the file is replaced whole and on the disk for good. `Err` (or a
//!   job the server would not start): the file is marked dirty again ([`Writes::take_redo`]) and
//!   written at the next save; the failure is logged once, until a write of that file works.
//! - **Too large for one job.** A text over [`MAX_JOB_BYTES`] (only the runs file may be: it takes
//!   up to 32 MiB) is written in the plugin's call as before ([`super::save`]).
//! - **At unload** see [`at_unload`].

use std::collections::BTreeSet;

/// The most bytes one server write takes (`files::write_atomic`: 16 MiB a write; a plugin has at
/// most 16 writes and 32 MiB unfinished, which the game's two files at one job each stay within).
pub const MAX_JOB_BYTES: usize = 16 * 1024 * 1024;

/// A write the server does: `None` while it runs, then its answer (the same at every poll).
pub trait Job {
    fn poll(&self) -> Option<Result<(), String>>;
}

impl Job for strawberry_plugin_api::files::FileJob {
    fn poll(&self) -> Option<Result<(), String>> {
        strawberry_plugin_api::files::FileJob::poll(self)
    }
}

/// Whether a text of `len` bytes can be one server write.
#[must_use]
pub const fn by_job(len: usize) -> bool {
    len <= MAX_JOB_BYTES
}

/// The name a server write takes for one of the game's files. To `std::fs` the data folder is the
/// path `data`, so the game's files are `data/<name>`; a write job names a file from inside the
/// data folder (`<name>`). `None` for a path outside it.
#[must_use]
pub fn job_path(path: &str) -> Option<&str> {
    path.strip_prefix("data/").filter(|name| !name.is_empty())
}

/// How the last save at unload writes one file. An answer that comes after unload goes to no one
/// (the server finishes a started job, but the plugin is gone), so the unload writes in its own
/// call wherever it safely can: the result is known and logged, and the file is on the disk for
/// good (`save_durably`) before the server stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Last {
    /// No job of the file runs, or one runs with the same text (nothing changed since it
    /// started; whichever write lands last, the file holds that text): written in the call,
    /// durably; its result is known.
    InCall,
    /// A job of the file still runs with older bytes: a write in the call could be overtaken by
    /// it, so the new bytes go as one more job, which the server runs after the older one (jobs
    /// of one plugin run in the order made). Its answer is not known.
    Queued,
    /// A job still runs and the text is too large for a job: written in the call anyway (never
    /// worse than not writing), and logged, since the older job may still land after it.
    InCallOverRunning,
}

/// [`Last`] for a file: whether a job of it runs, whether the file changed since that job
/// started, and its text's size.
#[must_use]
pub const fn at_unload(busy: bool, changed: bool, len: usize) -> Last {
    match (busy && changed, by_job(len)) {
        (false, _) => Last::InCall,
        (true, true) => Last::Queued,
        (true, false) => Last::InCallOverRunning,
    }
}

/// A line for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// An error (a write failed); otherwise information (a write works again).
    pub error: bool,
    pub text: String,
}

/// The writes the server is doing for the save, and the files to write again.
pub struct Writes<J> {
    /// The unfinished writes: the game's path of the file, and its job.
    running: Vec<(String, J)>,
    /// Files whose write failed and that are not marked dirty again yet.
    redo: Vec<String>,
    /// Files whose last write failed: the failure was logged, and is not again until one works.
    failing: BTreeSet<String>,
}

impl<J> Default for Writes<J> {
    fn default() -> Self {
        Self::new()
    }
}

impl<J> Writes<J> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            running: Vec::new(),
            redo: Vec::new(),
            failing: BTreeSet::new(),
        }
    }

    /// Whether a write of `path` is still running.
    #[must_use]
    pub fn busy(&self, path: &str) -> bool {
        self.running.iter().any(|(p, _)| p == path)
    }

    /// How many writes are still running.
    #[must_use]
    pub fn running(&self) -> usize {
        self.running.len()
    }

    /// The files to mark dirty again (their write failed). Give them back with
    /// [`Self::give_back`] when the game could not take them.
    pub fn take_redo(&mut self) -> Vec<String> {
        std::mem::take(&mut self.redo)
    }

    /// Files [`Self::take_redo`] gave that were not marked dirty: kept for the next save.
    pub fn give_back(&mut self, paths: Vec<String>) {
        for path in paths {
            if !self.redo.contains(&path) {
                self.redo.push(path);
            }
        }
    }

    /// A write of `path` ended (a job's answer, or a write in the plugin's call): a failure puts
    /// the file in the redo list. The line to log: the first failure, and the first success after
    /// failures.
    pub fn ended(&mut self, path: String, result: Result<(), String>) -> Option<Line> {
        match result {
            Ok(()) => self.failing.remove(&path).then(|| Line {
                error: false,
                text: format!("Backrooms Demo: {path} is saved again"),
            }),
            Err(e) => {
                let first = self.failing.insert(path.clone());
                let line = first.then(|| Line {
                    error: true,
                    text: format!(
                        "Backrooms Demo: could not save {path} ({e}); it is written again at each \
                         save until it works"
                    ),
                });
                self.give_back(vec![path]);
                line
            }
        }
    }

    /// Starts the write of `text` to the game's file `path` as a server job (`start`:
    /// `files::write_atomic`). A refused start counts as a failed write.
    pub fn start(
        &mut self,
        path: String,
        text: &str,
        start: impl FnOnce(&str, &[u8]) -> Result<J, String>,
    ) -> Option<Line> {
        let started = match job_path(&path) {
            Some(name) => start(name, text.as_bytes()),
            None => Err("not a file of the data folder".to_owned()),
        };
        match started {
            Ok(job) => {
                self.running.push((path, job));
                None
            }
            Err(e) => self.ended(path, Err(e)),
        }
    }
}

impl<J: Job> Writes<J> {
    /// Polls every running write once; a finished one leaves the list (see [`Self::ended`]).
    pub fn poll(&mut self) -> Vec<Line> {
        let mut answers = Vec::new();
        let mut still = Vec::with_capacity(self.running.len());
        for (path, job) in std::mem::take(&mut self.running) {
            match job.poll() {
                None => still.push((path, job)),
                Some(result) => answers.push((path, result)),
            }
        }
        self.running = still;
        answers
            .into_iter()
            .filter_map(|(path, result)| self.ended(path, result))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// A job whose answer the test sets.
    #[derive(Clone, Default)]
    struct Fake(Rc<RefCell<Option<Result<(), String>>>>);

    impl Fake {
        fn answer(&self, result: Result<(), String>) {
            *self.0.borrow_mut() = Some(result);
        }
    }

    impl Job for Fake {
        fn poll(&self) -> Option<Result<(), String>> {
            self.0.borrow().clone()
        }
    }

    /// A start that hands out `job` and notes the name and the bytes.
    fn starting(
        job: &Fake,
        seen: &RefCell<Vec<(String, usize)>>,
    ) -> impl FnOnce(&str, &[u8]) -> Result<Fake, String> {
        let job = job.clone();
        move |name: &str, bytes: &[u8]| {
            seen.borrow_mut().push((name.to_owned(), bytes.len()));
            Ok(job)
        }
    }

    /// A job still running keeps its file busy (the snapshot leaves it dirty) and no second job
    /// starts for it; its answer frees it.
    #[test]
    fn a_running_job_keeps_its_file_busy_until_it_answers() {
        let mut w: Writes<Fake> = Writes::new();
        let job = Fake::default();
        let seen = RefCell::new(Vec::new());
        assert!(w.start("data/players.tsv".into(), "abc", starting(&job, &seen)).is_none());
        assert_eq!(*seen.borrow(), [("players.tsv".to_owned(), 3)], "named from the data folder");
        assert!(w.poll().is_empty());
        assert!(w.busy("data/players.tsv") && !w.busy("data/runs.tsv"));
        assert_eq!(w.running(), 1);
        job.answer(Ok(()));
        assert!(w.poll().is_empty(), "a write that worked says nothing");
        assert!(!w.busy("data/players.tsv"));
        assert!(w.take_redo().is_empty());
    }

    /// A failed job puts its file on the redo list (written again at the next save), logged once
    /// until a write of it works; then that is said once.
    #[test]
    fn a_failed_job_is_written_again_and_logged_once() {
        let mut w: Writes<Fake> = Writes::new();
        let seen = RefCell::new(Vec::new());
        for round in 0..2 {
            let job = Fake::default();
            w.start("data/runs.tsv".into(), "r", starting(&job, &seen));
            job.answer(Err("disk full".into()));
            let lines = w.poll();
            assert_eq!(w.take_redo(), ["data/runs.tsv"], "round {round}");
            if round == 0 {
                assert!(lines.len() == 1 && lines[0].error, "{lines:?}");
                assert!(lines[0].text.contains("disk full"), "{lines:?}");
            } else {
                assert!(lines.is_empty(), "logged once: {lines:?}");
            }
        }
        let job = Fake::default();
        w.start("data/runs.tsv".into(), "r", starting(&job, &seen));
        job.answer(Ok(()));
        let lines = w.poll();
        assert!(lines.len() == 1 && !lines[0].error, "{lines:?}");
        assert!(w.take_redo().is_empty());
    }

    /// A start the server refuses (too many writes, no permission) counts as a failed write; a
    /// path outside the data folder is never handed to the server.
    #[test]
    fn a_refused_start_is_a_failed_write() {
        let mut w: Writes<Fake> = Writes::new();
        let line = w.start("data/players.tsv".into(), "p", |_, _| {
            Err::<Fake, _>("too many writes".into())
        });
        assert!(line.is_some_and(|l| l.error));
        assert_eq!(w.take_redo(), ["data/players.tsv"]);
        let mut asked = false;
        let line = w.start("players.tsv".into(), "p", |_, _| {
            asked = true;
            Ok(Fake::default())
        });
        assert!(!asked && line.is_some());
        assert_eq!(w.running(), 0);
        assert_eq!(job_path("data/a/b.tsv"), Some("a/b.tsv"));
        assert_eq!(job_path("data/"), None);
    }

    /// The redo list survives a save that could not take it.
    #[test]
    fn redo_given_back_is_kept_once() {
        let mut w: Writes<Fake> = Writes::new();
        w.ended("data/x".into(), Err("e".into()));
        let redo = w.take_redo();
        w.give_back(redo);
        w.ended("data/x".into(), Err("e".into()));
        assert_eq!(w.take_redo(), ["data/x"]);
    }

    /// One server write takes 16 MiB: the runs file's larger texts are written in the call.
    #[test]
    fn a_text_over_one_job_is_written_in_the_call() {
        assert!(by_job(MAX_JOB_BYTES));
        assert!(!by_job(MAX_JOB_BYTES + 1));
        // The players file is always one job.
        const { assert!(crate::data::MAX_FILE_BYTES <= MAX_JOB_BYTES) };
        let lib = include_str!("../lib.rs");
        let save = lib
            .split("fn save_now() {")
            .nth(1)
            .and_then(|r| r.split("\n}\n").next())
            .expect("save_now");
        assert!(save.contains("by_job(") && save.contains("write_atomic"), "{save}");
    }

    /// At unload a file with no running job, or with one carrying the same text, is written in
    /// the call (its result known); one that changed since its running job started goes after it
    /// as a job, so the older bytes never land last.
    #[test]
    fn the_unload_writes_in_its_call_unless_an_older_job_could_land_after() {
        assert_eq!(at_unload(false, true, 10), Last::InCall);
        assert_eq!(at_unload(false, true, MAX_JOB_BYTES + 1), Last::InCall);
        assert_eq!(at_unload(true, false, 10), Last::InCall, "the same text");
        assert_eq!(at_unload(true, true, 10), Last::Queued);
        assert_eq!(at_unload(true, true, MAX_JOB_BYTES + 1), Last::InCallOverRunning);
    }
}

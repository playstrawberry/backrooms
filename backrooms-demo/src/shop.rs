//! The paid respawn's shop, pure: the registered product, the one registration job, the open
//! purchases (one per player), the presses that wait for the registration's answer, and what a
//! click on "Respawn" does. The game (`game::shop`)
//! holds one `Shop` with the platform's jobs and polls them from one task that runs only while a
//! job is open.
//!
//! The platform sells the product and shows its own confirmation; the plugin only asks, and the
//! respawn itself comes with the paid order ("purchase-paid"), applied once.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Id;

/// The product's key, name and price (the button says the same price).
pub const KEY: &str = "respawn";
pub const NAME: &str = "Respawn in the Backrooms";
pub const PRICE: u32 = crate::death::PRICE_BERRY_POINTS;
/// The open jobs are polled this often (only while one is open).
pub const POLL_TICKS: u64 = 4;
/// A registration with no answer after this long is given up (60 s): "no answer".
pub const REGISTER_TIMEOUT_TICKS: u64 = 1_200;
/// A purchase answers within its request's 10 minutes; one still open after 11 is given up.
pub const PURCHASE_TIMEOUT_TICKS: u64 = 11 * 60 * 20;

/// What a click on "Respawn" does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Click {
    /// He has a saved respawn: it is used, with no purchase.
    UseSaved,
    /// No product registered yet: the press waits for the registration's answer and then sells
    /// (or says it is not available). `register`: none runs, so one is started (one at a time).
    AwaitProduct { register: bool },
    /// His purchase is open: it waits for his confirmation on the platform's screen.
    Waiting,
    /// A purchase of this product id.
    Buy(String),
    /// The ledger cannot write what would be sold (a damaged file, or at its bound): no
    /// purchase starts, and he reads that the paid respawn is not available.
    Unavailable,
}

/// How the registration stands.
#[derive(Debug)]
pub enum Product<P> {
    /// Its job, and the tick it started.
    Registering(P, u64),
    /// Registered: the product's id.
    Ready(String),
    /// It failed (not allowed, unavailable, no answer): the next click tries once more and waits
    /// for that answer.
    Failed,
}

/// The shop: the product and the open purchases (`J`: a purchase job, `P`: a registration job).
#[derive(Debug)]
pub struct Shop<J, P> {
    pub product: Product<P>,
    open: BTreeMap<Id, (J, u64)>,
    /// The players whose press waits for the registration's answer.
    waiting: BTreeSet<Id>,
    /// A failure was logged: the next ones are not, until it is registered.
    pub logged: bool,
}

impl<J, P> Default for Shop<J, P> {
    fn default() -> Self {
        Self {
            product: Product::Failed,
            open: BTreeMap::new(),
            waiting: BTreeSet::new(),
            logged: false,
        }
    }
}

impl<J, P> Shop<J, P> {
    /// What a click of `id`, who has `saved` respawns, does; `may_sell`: the ledger can write a
    /// new order now.
    #[must_use]
    pub fn click(&self, id: Id, saved: u32, may_sell: bool) -> Click {
        if saved > 0 {
            return Click::UseSaved;
        }
        if !may_sell {
            return Click::Unavailable;
        }
        match &self.product {
            Product::Ready(_) if self.open.contains_key(&id) => Click::Waiting,
            Product::Ready(product) => Click::Buy(product.clone()),
            Product::Registering(..) => Click::AwaitProduct { register: false },
            Product::Failed => Click::AwaitProduct { register: true },
        }
    }

    /// `id`'s press waits for the registration's answer; false when it waits already.
    pub fn await_product(&mut self, id: Id) -> bool {
        self.waiting.insert(id)
    }

    /// The presses that waited, once the registration answered (they wait no more).
    pub fn take_waiting(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.waiting).into_iter().collect()
    }

    /// Whether `id` has a purchase open.
    #[must_use]
    pub fn is_open(&self, id: Id) -> bool {
        self.open.contains_key(&id)
    }

    /// Opens `id`'s purchase; false (and the job is dropped) when one is open already.
    pub fn open(&mut self, id: Id, job: J, tick: u64) -> bool {
        if self.open.contains_key(&id) {
            return false;
        }
        self.open.insert(id, (job, tick));
        true
    }

    /// Whether anything waits for an answer (the poll task runs only then).
    #[must_use]
    pub fn busy(&self) -> bool {
        !self.open.is_empty() || matches!(self.product, Product::Registering(..))
    }

    /// Polls every open purchase; the answered ones (and the ones open too long, as `None`) are
    /// closed and returned.
    pub fn poll_purchases<A>(
        &mut self,
        tick: u64,
        mut poll: impl FnMut(&J) -> Option<A>,
    ) -> Vec<(Id, Option<A>)> {
        let mut done = Vec::new();
        for (id, (job, started)) in &self.open {
            if let Some(answer) = poll(job) {
                done.push((*id, Some(answer)));
            } else if tick.saturating_sub(*started) > PURCHASE_TIMEOUT_TICKS {
                done.push((*id, None));
            }
        }
        for (id, _) in &done {
            self.open.remove(id);
        }
        done
    }

    /// Polls the registration: `Some(Ok(id))` once registered, `Some(Err(why))` once it failed
    /// (also when it had no answer in time), `None` while it waits or when none is open.
    pub fn poll_product<E>(
        &mut self,
        tick: u64,
        poll: impl FnOnce(&P) -> Option<Result<String, E>>,
    ) -> Option<Result<String, Option<E>>> {
        let Product::Registering(job, started) = &self.product else {
            return None;
        };
        let answer = match poll(job) {
            Some(Ok(id)) => Ok(id),
            Some(Err(e)) => Err(Some(e)),
            None if tick.saturating_sub(*started) > REGISTER_TIMEOUT_TICKS => Err(None),
            None => return None,
        };
        self.product = match &answer {
            Ok(id) => {
                self.logged = false;
                Product::Ready(id.clone())
            }
            Err(_) => Product::Failed,
        };
        Some(answer)
    }

    /// A failure to log: true only for the first since the product was last registered.
    pub fn log_failure(&mut self) -> bool {
        !std::mem::replace(&mut self.logged, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under the newer rule: the paid respawn puts him beside his party, else
    /// where he fell, else at the checkpoint. Nothing that sells or offers it (the product's name
    /// on the platform's confirmation, the lines without the bar) promises "the last checkpoint".
    #[test]
    fn the_respawn_promises_no_checkpoint() {
        assert!(!NAME.to_lowercase().contains("checkpoint"), "{NAME}");
        for (text, word) in [
            (include_str!("../lang/en.lang"), "checkpoint"),
            (include_str!("../lang/fr.lang"), "point de passage"),
            (include_str!("../lang/es.lang"), "punto de control"),
            (include_str!("../lang/tr.lang"), "kontrol nokta"),
        ] {
            // The two keys' common start, put together so that the key check reads no key here.
            let start = ["backrooms", "death", "no_bar_"].join(".");
            let lines: Vec<&str> = text.lines().filter(|l| l.starts_with(&start)).collect();
            assert_eq!(lines.len(), 2);
            for line in lines {
                assert!(!line.to_lowercase().contains(word), "{line}");
            }
        }
    }

    type TestShop = Shop<&'static str, &'static str>;

    fn ready() -> TestShop {
        Shop {
            product: Product::Ready("P1".into()),
            ..Shop::default()
        }
    }

    /// A saved respawn is used with no purchase, also while a purchase is open or no product is
    /// registered.
    #[test]
    fn a_click_with_a_saved_respawn_makes_no_purchase() {
        let mut shop = ready();
        assert_eq!(shop.click(1, 1, true), Click::UseSaved);
        assert_eq!(shop.click(1, 3, true), Click::UseSaved);
        assert!(shop.open(1, "job", 0));
        assert_eq!(shop.click(1, 1, true), Click::UseSaved);
        let none = TestShop::default();
        assert_eq!(none.click(1, 1, true), Click::UseSaved);
        assert_eq!(shop.click(2, 0, true), Click::Buy("P1".into()));
    }

    /// While the ledger cannot be written (a damaged file, or at its bound) no purchase
    /// starts: the press says the paid respawn is not available. A saved respawn is still used.
    #[test]
    fn no_purchase_while_the_ledger_cannot_be_written() {
        let shop = ready();
        assert_eq!(shop.click(1, 0, false), Click::Unavailable);
        assert_eq!(shop.click(1, 2, false), Click::UseSaved);
        let none = TestShop::default();
        assert_eq!(
            none.click(1, 0, false),
            Click::Unavailable,
            "nor a registration"
        );
    }

    /// One open purchase per player: a second click waits; another player buys his own.
    #[test]
    fn one_open_job_per_player() {
        let mut shop = ready();
        assert_eq!(shop.click(1, 0, true), Click::Buy("P1".into()));
        assert!(shop.open(1, "first", 10));
        assert_eq!(shop.click(1, 0, true), Click::Waiting);
        assert!(!shop.open(1, "second", 11), "never a second job");
        assert!(shop.open(2, "other", 11));
        assert!(shop.busy());
        let polled: Vec<_> = shop.poll_purchases(12, |j| (*j == "first").then_some(*j));
        assert_eq!(polled, vec![(1, Some("first"))], "his first job answered");
        assert_eq!(shop.click(1, 0, true), Click::Buy("P1".into()));
        assert_eq!(shop.click(2, 0, true), Click::Waiting);
        let polled: Vec<(Id, Option<&str>)> =
            shop.poll_purchases(12 + PURCHASE_TIMEOUT_TICKS, |_| None);
        assert_eq!(polled, vec![(2, None)], "given up after its time");
        assert!(!shop.busy(), "nothing open: the poll task stops");
    }

    /// No product: the click waits for the registration; a failed registration is tried once more
    /// by the next click, never while one runs; a failure is logged once.
    #[test]
    fn the_registration_and_its_retry() {
        let mut shop: TestShop = Shop {
            product: Product::Registering("reg", 0),
            ..Shop::default()
        };
        assert_eq!(
            shop.click(1, 0, true),
            Click::AwaitProduct { register: false }
        );
        assert!(shop.busy());
        assert_eq!(shop.poll_product::<()>(5, |_| None), None);
        assert_eq!(
            shop.poll_product::<&str>(6, |_| Some(Err("unavailable"))),
            Some(Err(Some("unavailable")))
        );
        assert!(shop.log_failure());
        assert!(!shop.log_failure(), "logged once");
        assert_eq!(
            shop.click(1, 0, true),
            Click::AwaitProduct { register: true }
        );
        assert!(!shop.busy());
        shop.product = Product::Registering("again", 100);
        assert_eq!(
            shop.poll_product::<()>(101 + REGISTER_TIMEOUT_TICKS, |_| None),
            Some(Err(None)),
            "no answer"
        );
        shop.product = Product::Registering("third", 200);
        assert_eq!(
            shop.poll_product::<()>(201, |_| Some(Ok("P9".into()))),
            Some(Ok("P9".into()))
        );
        assert_eq!(shop.click(1, 0, true), Click::Buy("P9".into()));
        assert!(
            shop.log_failure(),
            "registered: a later failure is logged again"
        );
    }

    /// The press that starts the registration (or comes while it runs) waits for its answer: on
    /// success the waiting presses sell, on failure they hear "not available" once; one
    /// registration job at a time, and nothing is busy once it answered.
    #[test]
    fn a_press_waits_for_the_registration() {
        let mut shop = TestShop::default();
        assert_eq!(
            shop.click(1, 0, true),
            Click::AwaitProduct { register: true }
        );
        assert!(shop.await_product(1));
        shop.product = Product::Registering("reg", 0);
        assert!(shop.busy(), "the poll task runs while it registers");
        assert_eq!(
            shop.click(1, 0, true),
            Click::AwaitProduct { register: false }
        );
        assert!(!shop.await_product(1), "a second press waits once");
        assert_eq!(
            shop.click(2, 0, true),
            Click::AwaitProduct { register: false }
        );
        assert!(shop.await_product(2));
        assert_eq!(shop.poll_product::<()>(4, |_| None), None);
        assert_eq!(
            shop.poll_product::<()>(8, |_| Some(Ok("P1".into()))),
            Some(Ok("P1".into()))
        );
        assert_eq!(shop.take_waiting(), vec![1, 2]);
        assert!(shop.take_waiting().is_empty(), "taken once");
        assert_eq!(
            shop.click(1, 0, true),
            Click::Buy("P1".into()),
            "the waiting press sells"
        );
        assert!(!shop.busy());

        let mut failed = TestShop::default();
        assert!(failed.await_product(3));
        failed.product = Product::Registering("reg", 0);
        assert_eq!(
            failed.poll_product::<&str>(8, |_| Some(Err("not-allowed"))),
            Some(Err(Some("not-allowed")))
        );
        assert_eq!(failed.take_waiting(), vec![3], "told: not available");
        assert!(!failed.busy(), "nothing open: the poll task stops");
        assert_eq!(
            failed.click(3, 0, true),
            Click::AwaitProduct { register: true }
        );
    }
}

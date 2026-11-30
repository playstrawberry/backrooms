//! The paid respawn at run time: the product registered at enable, the purchase a press on "Respawn
//! (39 Berry Points)" starts, and the paid order applied once.
//!
//! - **The product** is registered once at enable ([`register`]); a failed registration is logged
//!   once, and the next press tries once more (at most one job at a time). It is never removed.
//!   A press while no product is registered waits for the registration's answer: it sells on
//!   success and says "not available" on failure.
//! - **A press** uses a saved respawn when he has one, with no purchase; otherwise it asks the
//!   platform ([`purchases::purchase`]), one open purchase per player. The platform shows its own
//!   confirmation; nothing here looks like it.
//! - **The jobs** are polled from ONE task that runs only while a job is open ([`poll`]); with none
//!   open nothing runs.
//! - **The order** ("purchase-paid", [`on_paid`]) adds one saved respawn in `paid.tsv` together
//!   with its id ([`purchases::apply_once`]): an order handed over twice gives one. On his death bar
//!   it is used at once; otherwise at his next death. The id is dropped (never the
//!   respawn) only once the server has acknowledged the order, which it then never hands over
//!   again (`purchases.order-acknowledged`, asked at the next saves).

use strawberry_plugin_api::Server;
use strawberry_plugin_api::common::NamedColor;
use strawberry_plugin_api::logging::{LogLevel, log};
use strawberry_plugin_api::purchases::{
    self, Applied, ProductJob, ProductSpec, PurchaseAnswer, PurchaseJob,
};
use strawberry_plugin_api::text::TextComponent;
use strawberry_plugin_api::wit::strawberry::plugin::event::ExtensionEvent;
use strawberry_plugin_api::{Player, scheduler};

use super::flow::player;
use super::{Game, host};
use crate::data::{Id, Paid, parse_id};
use crate::death::Answer;
use crate::shop::{Click, KEY, NAME, POLL_TICKS, PRICE, Product, Shop};

/// An open purchase: the platform's job.
#[derive(Debug)]
pub struct Pending(PurchaseJob);

impl Pending {
    fn poll(&self) -> Option<Answer> {
        self.0.poll().map(|answer| match answer {
            PurchaseAnswer::Paid(order) => Answer::Paid(order),
            PurchaseAnswer::NotEnoughBerryPoints => Answer::NotEnoughBerryPoints,
            PurchaseAnswer::NeedsClient(link) => Answer::NeedsClient(link),
            PurchaseAnswer::Refused => Answer::Refused,
        })
    }
}

/// The game's shop: open purchases and the product's registration.
pub type GameShop = Shop<Pending, ProductJob>;

/// Registers the product (at enable, and once more on a press after a failure).
pub fn register(g: &mut Game) {
    if matches!(g.shop.product, Product::Registering(..)) {
        return;
    }
    let job = purchases::add_product(&ProductSpec {
        key: KEY.into(),
        name: NAME.into(),
        price_bp: PRICE,
        duration_days: None,
        limit_per_player: None,
    });
    g.shop.product = Product::Registering(job, g.tick);
    start_polling(g);
}

/// Starts the poll task when a job is open and none runs.
fn start_polling(g: &mut Game) {
    if g.shop_task.is_some() || !g.shop.busy() {
        return;
    }
    g.shop_task = Some(scheduler::schedule_repeating_task(
        POLL_TICKS,
        POLL_TICKS,
        |server| {
            super::with_game(|g| poll(g, &server));
        },
    ));
}

/// The poll task: the registration and every open purchase; it ends when nothing is open.
pub fn poll(g: &mut Game, server: &Server) {
    let tick = g.tick;
    if let Some(answer) = g
        .shop
        .poll_product(tick, |job| job.poll().map(|r| r.map(|p| p.id)))
    {
        let registered = answer.is_ok();
        match answer {
            Ok(id) => log(
                LogLevel::Info,
                &format!("Backrooms Demo: the paid respawn is product {id}"),
            ),
            Err(why) => {
                if g.shop.log_failure() {
                    let why = why.map_or_else(|| "no answer".to_string(), |e| format!("{e:?}"));
                    log(
                        LogLevel::Warn,
                        &format!(
                            "Backrooms Demo: the paid respawn could not be registered ({why}); the next press tries again"
                        ),
                    );
                }
            }
        }
        for id in g.shop.take_waiting() {
            answer_waiting(g, server, id, registered);
        }
    }
    for (id, answer) in g.shop.poll_purchases(tick, Pending::poll) {
        answered(g, server, id, answer.unwrap_or(Answer::Refused));
    }
    if !g.shop.busy()
        && let Some(task) = g.shop_task.take()
    {
        scheduler::cancel_task(task);
    }
}

/// The registration answered a press that waited for it: on success the press goes on (a purchase,
/// or his saved respawn), on failure "not available". Only while he is still on his death bar.
fn answer_waiting(g: &mut Game, server: &Server, id: Id, registered: bool) {
    let Some(p) = player(server, id).filter(|_| on_bar(g, id)) else {
        return;
    };
    if registered {
        press(g, server, &p, id);
    } else {
        host::say(&p, g.lang(id), "backrooms.death.unavailable", &[]);
    }
}

/// A purchase answered: `paid` waits for its order; the others say why not. The bar stays open.
fn answered(g: &Game, server: &Server, id: Id, answer: Answer) {
    let (Some(key), Some(p)) = (answer.message(), player(server, id)) else {
        return;
    };
    let mut text = host::text(g.lang(id), key, &[]);
    if let Some(link) = answer.link() {
        let mut shown = TextComponent::text(link)
            .color_named(NamedColor::White)
            .underlined(true);
        if link.starts_with("https://") || link.starts_with("http://") {
            shown = shown.click_open_url(link);
        }
        text = text.add_child(TextComponent::text(" ")).add_child(shown);
    }
    p.send_system_message(text, false);
}

/// A refused sale (the ledger cannot be written) is logged once.
static LEDGER_BLOCKED_SAID: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// A press on "Respawn": a saved respawn, else a purchase (see the module text).
pub fn press(g: &mut Game, server: &Server, p: &Player, id: Id) {
    match g.shop.click(id, g.paid.respawns(id), g.paid.may_sell()) {
        Click::UseSaved => use_saved(g, server, p, id),
        Click::AwaitProduct { register: start } => {
            g.shop.await_product(id);
            if start {
                register(g);
            }
        }
        Click::Waiting => host::say(p, g.lang(id), "backrooms.death.waiting", &[]),
        Click::Unavailable => {
            if !LEDGER_BLOCKED_SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log(
                    LogLevel::Error,
                    &format!(
                        "Backrooms Demo: the paid respawn is not sold: {} cannot be written (damaged at load and kept, or at its bound)",
                        super::PAID_FILE
                    ),
                );
            }
            host::say(p, g.lang(id), "backrooms.death.unavailable", &[]);
        }
        Click::Buy(product) => {
            let job = Pending(purchases::purchase(p, &product));
            let tick = g.tick;
            g.shop.open(id, job, tick);
            start_polling(g);
        }
    }
}

/// What spending a saved respawn did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spend {
    /// He has none.
    NoneSaved,
    /// One is used and its use is written: he may come back.
    Spent,
    /// Its use could not be written: no revive, the credit is back, and he reads this line.
    Failed(&'static str),
}

/// A failed write of a used respawn is logged once, until a write works again.
static WRITE_FAILED_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Takes one of his saved respawns and writes that at once (fail closed). A use that cannot be
/// written is no use: the credit goes back in memory (nothing was written), there is no revive, and
/// the next press tries again. The second value is the error line to log: only the first failure
/// until a write works again.
pub fn spend_saved(g: &mut Game, id: Id) -> (Spend, Option<String>) {
    use std::sync::atomic::Ordering;
    // The kit's consume: the use counts only once it is written; a failed write puts the credit
    // back (nothing was written).
    match g
        .paid
        .with_save(|save| creator_kit::sdk::respawn::consume(save, id))
    {
        Ok(false) => (Spend::NoneSaved, None),
        Ok(true) => {
            WRITE_FAILED_SAID.store(false, Ordering::Relaxed);
            (Spend::Spent, None)
        }
        Err(e) => {
            let first = !WRITE_FAILED_SAID.swap(true, Ordering::Relaxed);
            let line = first.then(|| {
                format!(
                    "Backrooms Demo: a used respawn could not be saved ({e}); it is not used, the player keeps it"
                )
            });
            (Spend::Failed("backrooms.death.saved_failed"), line)
        }
    }
}

/// Uses one of his saved respawns: only a use that is written brings him back.
fn use_saved(g: &mut Game, server: &Server, p: &Player, id: Id) {
    let (spend, error) = spend_saved(g, id);
    if let Some(line) = error {
        log(LogLevel::Error, &line);
    }
    match spend {
        Spend::Spent => super::death::respawn_paid(g, server, p, id),
        Spend::Failed(key) => host::say(p, g.lang(id), key, &[]),
        Spend::NoneSaved => {}
    }
}

/// "purchase-paid": a paid order of this plugin's product.
pub fn on_paid(server: Server, event: &ExtensionEvent) {
    let Some(order) = purchases::paid(event) else {
        return;
    };
    super::with_game(|g| {
        deliver(
            g,
            &server,
            &order.order_id,
            &order.key,
            &order.player_uuid,
            purchases::applied,
        )
    });
}

/// Applies an order once: one saved
/// respawn for its player, kept with the order id in one write; `answer` tells the server. On his
/// death bar it is used at once. `None`: an order that is not ours to apply (never answered).
pub fn deliver(
    g: &mut Game,
    server: &Server,
    order_id: &str,
    key: &str,
    player_uuid: &str,
    answer: impl FnOnce(&str),
) -> Option<Applied> {
    let player_id = parse_id(player_uuid);
    let Some(id) = player_id.filter(|_| key == KEY && Paid::valid_order_id(order_id)) else {
        log(
            LogLevel::Warn,
            &format!(
                "Backrooms Demo: order {order_id:.64} of key {key:.48} for {player_uuid:.40} is not ours to apply"
            ),
        );
        return None;
    };
    // The kit's delivery: one saved respawn and the order id in one write, the server answered;
    // a replay adds nothing; a failed write puts both back and answers nothing.
    let done = match g
        .paid
        .with_save(|save| creator_kit::sdk::respawn::deliver(save, order_id, id, answer))
    {
        Ok(delivery) => {
            // Answered (fresh or a replay): its id is dropped once the server has
            // acknowledged it, never before (`Paid::forget_acknowledged`, at the next saves).
            g.paid.note_answered(order_id);
            delivery.applied
        }
        Err(e) => {
            // Nothing was answered: the server hands it over again; the save is as it was.
            log(
                LogLevel::Error,
                &format!(
                    "Backrooms Demo: order {order_id} could not be saved ({e}); it comes again"
                ),
            );
            return None;
        }
    };
    if done == Applied::Now
        && let Some(p) = player(server, id)
    {
        if on_bar(g, id) {
            use_saved(g, server, &p, id);
        } else {
            host::say(&p, g.lang(id), "backrooms.death.saved", &[]);
        }
    }
    Some(done)
}

/// Dead and able to respawn now: fallen and respawned as a spectator, on his death bar or watching
/// his party (he pays from where he watches, `/backrooms respawn`).
pub(super) fn on_bar(g: &Game, id: Id) -> bool {
    g.fallen.contains_key(&id)
        && g.online.get(&id).is_some_and(|o| !o.dead)
        // On the way to the lobby a respawn is kept, never used: it would leave with them.
        && !super::server_move::leaving(g, id)
}

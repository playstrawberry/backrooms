//! The death bar (pure): no death screen; the dead player stays a spectator where he died, and two
//! buttons near the bottom of his screen ask what next.
//!
//! - **Respawn (39 Berry Points)**: the only way back alive (no free life anywhere). The platform
//!   sells it and shows its own confirmation; the plugin only asks ([`Answer`]), and the respawn
//!   comes with the paid order, applied once (`crate::shop`). A respawn he has saved (bought
//!   earlier, or on the website) reads "Respawn (1 saved)" and is used with no purchase. It puts
//!   him beside an alive party member, else where he died if that is safe, else at his last
//!   checkpoint ([`place`], [`safe`]); his inventory stays and every bad effect goes.
//! - **Return to hub** when nobody of his group is left alive in that stop, or **Spectate** when
//!   one is: the game's spectating, his own group only.
//!
//! The bar is a page of the `user_interface` plugin (its page API, over plugin messages); the JSON
//! it takes and sends is made and read here, with no JSON library.

use crate::lang::{self, Lang};

/// The plugin that shows pages.
pub const UI_PLUGIN: &str = "user_interface";
/// The bar's page id.
pub const PAGE_ID: &str = "backrooms_death";
/// The buttons' element ids.
pub const RESPAWN: &str = "respawn";
pub const LOBBY: &str = "lobby";
pub const SPECTATE: &str = "spectate";
/// A paid respawn is invulnerable for 20 s (400 game ticks: the kit's recovery).
pub const INVULNERABLE_TICKS: u64 = creator_kit::respawn::INVULNERABLE_TICKS;
/// What a respawn costs, as the button says (the platform's price; the plugin charges nothing).
pub const PRICE_BERRY_POINTS: u32 = 39;

/// The canvas is 1920 x 1080: a one-line title centred at `TITLE_Y`, and two buttons of 580 x 110
/// under it, 360 from each side and 40 apart (equal gutters), 70 above the bottom edge. Nothing
/// else is drawn: the world stays in view. The buttons carry no `size`: `user_interface` fits each
/// label to its button, and the labels are short so that size stays large.
pub const BUTTON_W: u32 = 580;
pub const BUTTON_H: u32 = 110;
pub const BUTTON_Y: u32 = 900;
pub const LEFT_X: u32 = 360;
pub const RIGHT_X: u32 = LEFT_X + BUTTON_W + 40;
/// The title's line (twice the chat size), above the buttons.
pub const TITLE_Y: u32 = 820;

/// The second button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Second {
    /// Nobody of his group is alive in the stop: back to the lobby server.
    Lobby,
    /// A member of his group is alive there: watch him.
    Spectate,
}

impl Second {
    /// The second button for a death with `living` other members of his group alive in the stop.
    #[must_use]
    pub const fn for_living(living: usize) -> Self {
        if living == 0 {
            Self::Lobby
        } else {
            Self::Spectate
        }
    }

    #[must_use]
    pub const fn element(self) -> &'static str {
        match self {
            Self::Lobby => LOBBY,
            Self::Spectate => SPECTATE,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Lobby => "backrooms.death.lobby",
            Self::Spectate => "backrooms.death.spectate",
        }
    }
}

/// The platform's answer to a purchase of the respawn (WIT `purchases.purchase-answer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// He confirmed and paid; the order's id. The respawn comes with the order ("purchase-paid"):
    /// this answer alone gives nothing.
    Paid(String),
    NotEnoughBerryPoints,
    /// He needs the Strawberry client, signed in: the page to send him to.
    NeedsClient(String),
    /// He said no on the platform's screen, or the platform refused.
    Refused,
}

impl Answer {
    /// What he is told: nothing for `paid` (the order respawns him).
    #[must_use]
    pub const fn message(&self) -> Option<&'static str> {
        match self {
            Self::Paid(_) => None,
            Self::NotEnoughBerryPoints => Some("backrooms.death.not_enough"),
            Self::NeedsClient(_) => Some("backrooms.death.needs_client"),
            Self::Refused => Some("backrooms.death.refused"),
        }
    }

    /// The page a `needs_client` answer sends him to (shown clickable after its message).
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        match self {
            Self::NeedsClient(link) => Some(link),
            _ => None,
        }
    }
}

/// A JSON string, quoted and escaped.
#[must_use]
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn button(id: &str, x: u32, color: &str, hover: &str, label: &str) -> String {
    format!(
        r#"{{"type":"button","id":"{id}","x":{x},"y":{BUTTON_Y},"w":{BUTTON_W},"h":{BUTTON_H},"color":"{color}","hover":"{hover}","label":{},"layer":1}}"#,
        quote(label)
    )
}

/// The page, in the player's language: a one-line title ("You died") above the buttons, the
/// respawn button on the left (berry), the second on the right (ink). It cannot be closed by
/// sneaking: he chooses with the buttons. With `saved` respawns the first button reads
/// "Respawn (1 saved)" (or the count): a press uses one, with no purchase. The page's `title` is kept too: a Bedrock player gets the
/// two buttons as a two-button form under it, and the narrator reads it. The pointer takes
/// `user_interface`'s default size, the same on every page.
///
/// The respawn is offered only before he goes back to the lobby; without it (`respawn`
/// false) the second button stands alone in the middle.
#[must_use]
pub fn page(lang: Lang, second: Second, saved: u32, respawn: bool) -> String {
    let other = lang::text(lang, second.key(), &[]);
    let title = quote(&lang::text(lang, "backrooms.death.title", &[]));
    let buttons = if respawn {
        format!(
            "{},{}",
            button(
                RESPAWN,
                LEFT_X,
                "#ce2853",
                "#e0456d",
                &respawn_label(lang, saved)
            ),
            button(second.element(), RIGHT_X, "#25272a", "#3d4045", &other),
        )
    } else {
        button(
            second.element(),
            960 - BUTTON_W / 2,
            "#25272a",
            "#3d4045",
            &other,
        )
    };
    format!(
        r#"{{"id":"{PAGE_ID}","title":{title},"can_close":false,"pointer":{{"text":"+","color":"white","sweep":80}},"elements":[{{"type":"text","id":"title","x":960,"y":{TITLE_Y},"align":"center","size":2,"text":{title},"layer":1}},{buttons}]}}"#,
    )
}

/// The respawn button's label: the price, or the saved respawns he has.
#[must_use]
pub fn respawn_label(lang: Lang, saved: u32) -> String {
    if saved > 0 {
        lang::text(
            lang,
            "backrooms.death.respawn_saved",
            &[("count", &saved.to_string())],
        )
    } else {
        let price = PRICE_BERRY_POINTS.to_string();
        lang::text(lang, "backrooms.death.respawn", &[("price", &price)])
    }
}

/// The `page.open` request for a player (`uuid`: the `8-4-4-4-12` form).
#[must_use]
pub fn open_request(uuid: &str, lang: Lang, second: Second, saved: u32, respawn: bool) -> String {
    format!(
        r#"{{"op":"page.open","player":{},"page":{}}}"#,
        quote(uuid),
        page(lang, second, saved, respawn)
    )
}

/// The `page.close` request.
#[must_use]
pub fn close_request(uuid: &str) -> String {
    format!(r#"{{"op":"page.close","player":{}}}"#, quote(uuid))
}

/// A value of a flat JSON object: a string, a number, `true`/`false`/`null`; a nested value is
/// kept as its text.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Nested,
}

/// Reads one JSON object's top-level keys. `None` for anything that is not one object.
#[must_use]
pub fn object(text: &str) -> Option<Vec<(String, Value)>> {
    let mut r = Reader {
        s: text.trim().as_bytes(),
        i: 0,
    };
    r.eat(b'{')?;
    let mut out = Vec::new();
    r.ws();
    if r.peek() == Some(b'}') {
        r.i += 1;
        return r.done().then_some(out);
    }
    loop {
        r.ws();
        let key = r.string()?;
        r.ws();
        r.eat(b':')?;
        r.ws();
        let value = r.value()?;
        out.push((key, value));
        r.ws();
        match r.next()? {
            b',' => {}
            b'}' => return r.done().then_some(out),
            _ => return None,
        }
        if out.len() > 64 {
            return None;
        }
    }
}

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn next(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.i += 1;
        Some(c)
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.next()? == c).then_some(())
    }
    fn ws(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn done(&mut self) -> bool {
        self.ws();
        self.i == self.s.len()
    }
    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut out = Vec::new();
        loop {
            match self.next()? {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => match self.next()? {
                    b'"' => out.push(b'"'),
                    b'\\' => out.push(b'\\'),
                    b'/' => out.push(b'/'),
                    b'n' => out.push(b'\n'),
                    b't' => out.push(b'\t'),
                    b'r' => out.push(b'\r'),
                    b'b' | b'f' => {}
                    b'u' => {
                        let hex = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?;
                        self.i += 4;
                        let c = char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('?');
                        out.extend_from_slice(c.to_string().as_bytes());
                    }
                    _ => return None,
                },
                c => out.push(c),
            }
        }
    }
    fn value(&mut self) -> Option<Value> {
        match self.peek()? {
            b'"' => self.string().map(Value::Str),
            b'{' | b'[' => self.skip_nested().map(|()| Value::Nested),
            b't' => self.word("true").map(|()| Value::Bool(true)),
            b'f' => self.word("false").map(|()| Value::Bool(false)),
            b'n' => self.word("null").map(|()| Value::Null),
            _ => {
                let start = self.i;
                while self
                    .peek()
                    .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(&c))
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[start..self.i])
                    .ok()?
                    .parse()
                    .ok()
                    .map(Value::Num)
            }
        }
    }
    fn word(&mut self, w: &str) -> Option<()> {
        let end = self.i + w.len();
        (self.s.get(self.i..end)? == w.as_bytes()).then(|| self.i = end)
    }
    fn skip_nested(&mut self) -> Option<()> {
        let mut depth = 0usize;
        loop {
            match self.peek()? {
                b'"' => {
                    self.string()?;
                    continue;
                }
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        self.i += 1;
                        return Some(());
                    }
                }
                _ => {}
            }
            self.i += 1;
        }
    }
}

/// What the `user_interface` plugin told the game about the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    /// A button was pressed (a page click, or a Bedrock form's button).
    Click {
        player: String,
        element: String,
        generation: u64,
    },
    /// The page closed: `death`, `world`, `quit`, `request` or `replaced`.
    Close { player: String, reason: String },
}

fn get<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn get_str<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a str> {
    match get(fields, key)? {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

/// Reads an event about the bar; anything else (another page, a malformed message) is `None`.
#[must_use]
pub fn ui_event(message: &[u8]) -> Option<UiEvent> {
    let fields = object(std::str::from_utf8(message).ok()?)?;
    if get_str(&fields, "page") != Some(PAGE_ID) {
        return None;
    }
    let player = get_str(&fields, "player")?.to_owned();
    match get_str(&fields, "event")? {
        "page_click" => {
            let generation = match get(&fields, "generation") {
                Some(Value::Num(n)) if *n >= 0.0 && n.fract() == 0.0 => *n as u64,
                _ => 0,
            };
            Some(UiEvent::Click {
                player,
                element: get_str(&fields, "element")?.to_owned(),
                generation,
            })
        }
        "page_close" => Some(UiEvent::Close {
            player,
            reason: get_str(&fields, "reason").unwrap_or("").to_owned(),
        }),
        _ => None,
    }
}

/// The answer to `page.open`: the page's generation when it was shown.
///
/// # Errors
/// The plugin's refusal, or an answer that is not one.
pub fn opened(answer: &[u8]) -> Result<u64, String> {
    let text = std::str::from_utf8(answer).map_err(|e| e.to_string())?;
    let fields = object(text).ok_or_else(|| format!("not an answer: {text:.200}"))?;
    if get(&fields, "ok") != Some(&Value::Bool(true)) {
        return Err(get_str(&fields, "error").unwrap_or("refused").to_owned());
    }
    match get(&fields, "generation") {
        Some(Value::Num(n)) if *n >= 0.0 => Ok(*n as u64),
        _ => Ok(0),
    }
}

// ------------------------------------------------------------------ the paid respawn

/// What stands at a spot, as the world's own blocks (palette indexes): the block under his feet,
/// at his feet and at his head; whether the spot is inside the stop he respawns in (outside it, or
/// under the world, is the void); and the nearest hunting stalker's distance squared, if any.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub floor: u8,
    pub feet: u8,
    pub head: u8,
    pub inside: bool,
    pub hunter_d2: Option<f64>,
    /// In a red zone's middle: a respawned player is not red.
    pub red_middle: bool,
}

/// No respawn within this many blocks of a hunting stalker (the kit's rule).
pub const HUNTER_CLEAR: f64 = creator_kit::respawn::HUNTER_CLEAR;

/// Whether a respawn may put him at a spot (the kit's `ground_safe` on the game's materials): a
/// solid floor (not air, water, a cobweb, a lever or magma, the game's only hot block: no lava is
/// built), two blocks of air above it (a wall lever takes no room), no water at his feet or head
/// (no deep water), inside the stop (no void), and no hunting stalker within [`HUNTER_CLEAR`]
/// blocks.
#[must_use]
pub fn safe(ground: Ground) -> bool {
    use crate::palette::{AIR, COBWEB, LEVER_N, MAGMA_BLOCK, WATER, kind};
    let room = |b: u8| matches!(kind(b), AIR | LEVER_N);
    // The kit's rule on the game's materials, and no respawn in a red zone's middle.
    creator_kit::respawn::ground_safe(
        creator_kit::respawn::Ground {
            safe_floor: !matches!(
                kind(ground.floor),
                AIR | WATER | COBWEB | LEVER_N | MAGMA_BLOCK
            ),
            feet_room: room(ground.feet),
            head_room: room(ground.head),
            inside: ground.inside,
            hunter_d2: ground.hunter_d2,
        },
        HUNTER_CLEAR,
    ) && !ground.red_middle
}

/// The blocks beside a member where a respawn tries to put him, nearest first: the 8 around him
/// on his level, then the same a block up and a block down (a step, a slab). The kit's.
pub use creator_kit::respawn::beside_offsets as beside;

/// Where a paid respawn puts him (the kit's `choose_place`): beside an alive party member when a
/// safe block is found beside one (the first in the order given), else his death spot if it is
/// safe, else his last checkpoint.
pub use creator_kit::respawn::{Friend, Place, choose_place};

#[cfg(test)]
mod tests;

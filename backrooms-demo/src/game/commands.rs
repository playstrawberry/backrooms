//! `/backrooms` and `/party`.

use strawberry_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, CommandSuggestion,
    CommandSuggestions, ConsumedArgs, StringType, SuggestionRequest,
};
use strawberry_plugin_api::commands::{CommandHandler, CommandSuggestionHandler};
use strawberry_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
use strawberry_plugin_api::wit::strawberry::plugin::common::Locale;
use strawberry_plugin_api::{Context, Player, Result, Server};

use super::host::{self, id_of};
use super::{Area, Game, flow, menu, rebuild, with_game};
use crate::data::{Id, valid_name};
use crate::geom::Level;
use crate::lang::Lang;
use crate::party::PartyError;

pub const USE_NODE: &str = "backrooms-demo:use";
pub const ADMIN_NODE: &str = "backrooms-demo:admin";

fn lang_of(sender: &CommandSender) -> Lang {
    sender_lang(sender.get_locale())
}

/// The language of a command sender's locale (the enum of every Minecraft locale).
const fn sender_lang(locale: Locale) -> Lang {
    match locale {
        Locale::FrFr | Locale::FrCa => Lang::Fr,
        Locale::EsAr
        | Locale::EsCl
        | Locale::EsEc
        | Locale::EsEs
        | Locale::EsMx
        | Locale::EsUy
        | Locale::EsVe
        | Locale::Esan => Lang::Es,
        Locale::TrTr => Lang::Tr,
        _ => Lang::En,
    }
}

fn say(sender: &CommandSender, key: &str, args: &[(&str, &str)]) {
    sender.send_message(host::text(lang_of(sender), key, args));
}

fn name_arg(args: &ConsumedArgs, key: &str) -> Option<String> {
    match args.get_value(key) {
        Arg::Simple(v) => Some(v),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Sub {
    Menu,
    Exit,
    /// The notebook's Leave: out of the run; behind a lobby, to the lobby.
    Leave,
    /// The notebook's Read notes: the notes the party has found, again.
    Notes,
    Level(Level),
    Unlock,
    Reset,
    Rebuild,
    /// An operator's test of the lights out in Level 0.
    LightsOut,
    /// A spectator goes on to the next member of his party.
    Next,
    /// The death bar's choices, as commands (a client without the bar, and tests).
    Bar(&'static str),
}

struct Backrooms(Sub);

/// The subcommands only `backrooms-demo:admin` may use (`rebuild` too; it
/// fences a level and moves everyone in it out).
const fn needs_admin(sub: Sub) -> bool {
    matches!(
        sub,
        Sub::Unlock | Sub::Reset | Sub::LightsOut | Sub::Rebuild
    )
}

impl CommandHandler for Backrooms {
    fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if needs_admin(self.0) && !sender.has_permission(&server, ADMIN_NODE) {
            say(&sender, "backrooms.admin.no_permission", &[]);
            return Ok(0);
        }
        match self.0 {
            Sub::Unlock | Sub::Reset => {
                let Some(name) = name_arg(&args, "player") else {
                    return Ok(0);
                };
                with_game(|g| admin(g, &server, &sender, &name, matches!(self.0, Sub::Reset)));
                return Ok(1);
            }
            Sub::LightsOut => {
                let Some(p) = sender.as_player() else {
                    say(&sender, "backrooms.only_players", &[]);
                    return Ok(0);
                };
                if let Some(key) = with_game(|g| {
                    let id = flow::ensure_online(g, &p)?;
                    Some(flow::lights_out_now(g, id))
                })
                .flatten()
                {
                    say(&sender, key, &[]);
                }
                return Ok(1);
            }
            Sub::Rebuild => {
                // The console may run it too (no player: nobody is named as its starter).
                let token = name_arg(&args, "level").unwrap_or_default();
                // The city has no built grid: the generator makes it again by itself.
                let Some(level) = Level::from_reset_token(&token).filter(|l| l.built()) else {
                    say(&sender, "backrooms.reset.invalid_level", &[]);
                    return Ok(0);
                };
                let by = sender.as_player().map(|p| id_of(p.get_id()));
                let started = with_game(|g| rebuild::start(g, &server, level, by));
                match started {
                    Some(Ok(())) => say(
                        &sender,
                        "backrooms.reset.started",
                        &[("level", level.token())],
                    ),
                    Some(Err(key)) => say(&sender, key, &[("level", level.token())]),
                    None => {}
                }
                return Ok(1);
            }
            _ => {}
        }
        let Some(p) = sender.as_player() else {
            say(&sender, "backrooms.only_players", &[]);
            return Ok(0);
        };
        with_game(|g| {
            // A player in the lobby's world (one server) is not the game's.
            let Some(id) = flow::ensure_online(g, &p) else {
                return;
            };
            if let Sub::Bar(choice) = self.0 {
                super::death::choose(g, &server, &p, id, choice);
                return;
            }
            if g.is_fallen(id) && matches!(self.0, Sub::Menu | Sub::Level(_)) {
                host::say(&p, g.lang(id), "backrooms.death.use_bar", &[]);
                return;
            }
            if g.spectators.is_spectating(id) && matches!(self.0, Sub::Menu | Sub::Level(_)) {
                host::say(&p, g.lang(id), "backrooms.spectate.refused", &[]);
                return;
            }
            match self.0 {
                Sub::Menu => {
                    if g.progress(id).unlocked {
                        menu::open_travel(g, &p, id);
                    } else {
                        flow::enter(g, &p, id);
                    }
                }
                Sub::Exit if g.lobby.is_some() => leave(g, &server, &p, id),
                Sub::Exit => flow::exit(g, &server, &p, id),
                Sub::Leave => leave(g, &server, &p, id),
                Sub::Notes => super::notebook::read(g, &p, id),
                Sub::Next => flow::spectate_next(g, &server, &p, id),
                Sub::Level(level) => {
                    if !super::one_stop::may_travel(g, id) {
                        // A party travels together, through its exits.
                        host::say(&p, g.lang(id), super::one_stop::TRAVELS_TOGETHER, &[]);
                    } else if g.progress(id).unlocked {
                        flow::teleport_to_level(g, &p, id, level);
                    } else {
                        host::say(&p, g.lang(id), "backrooms.locked", &[]);
                    }
                }
                _ => {}
            }
        });
        Ok(1)
    }
}

/// Where the notebook's Leave takes a player: behind a lobby (a lobby target set, or
/// the lobby in this same server) to the lobby; on a server of its own to reality, as `exit`.
#[must_use]
const fn leaves_to_lobby(behind_a_lobby: bool, one_server: bool) -> bool {
    behind_a_lobby || one_server
}

/// `/backrooms leave` (the notebook's second asking, "Your party goes on without you"): out of the
/// Backrooms as `exit` (his party's bookkeeping), then, behind a lobby, to the lobby as the death
/// bar's "Return to hub" sends him: his run is over, so his leave is no drop. A fallen player is
/// told to use his bar, as `exit` tells him.
fn leave(g: &mut Game, server: &Server, p: &Player, id: Id) {
    if g.is_fallen(id) || !leaves_to_lobby(g.lobby.is_some(), g.one_server.is_some()) {
        flow::exit(g, server, p, id);
        return;
    }
    if g.one_server.is_some() && g.area(id).in_backrooms() {
        flow::exit(g, server, p, id);
    }
    super::death::to_lobby(g, server, p, id);
}

/// `/backrooms unlock|reset <player>`: online name, a known offline name, or a unique prefix.
fn admin(g: &mut Game, server: &Server, sender: &CommandSender, name: &str, reset: bool) {
    let online = server.get_player_by_name(name).map(|p| id_of(p.get_id()));
    let Some(id) = online.or_else(|| g.store.find_name(name)) else {
        say(
            sender,
            "backrooms.admin.unknown_player",
            &[("player", name)],
        );
        return;
    };
    let shown = g.store.get(id).map_or_else(
        || name.to_owned(),
        |p| {
            if p.name.is_empty() {
                name.to_owned()
            } else {
                p.name.clone()
            }
        },
    );
    if !reset {
        // No celebration.
        let entry = g.progress_mut(id);
        if !entry.unlocked {
            entry.unlocked = true;
            g.mark_players_dirty();
        }
        say(sender, "backrooms.admin.unlocked", &[("player", &shown)]);
        return;
    }
    if g.reset_progress(id) {
        g.mark_players_dirty();
    }
    g.stories.remove(&id);
    if let Some(p) = flow::player(server, id) {
        if g.area(id).in_backrooms() {
            flow::exit(g, server, &p, id);
        }
        flow::cleanup_runtime(g, server, id);
        flow::hide_bar(g, id);
        host::say(&p, g.lang(id), "backrooms.admin.reset_player_notify", &[]);
    }
    say(sender, "backrooms.admin.reset", &[("player", &shown)]);
}

#[derive(Clone, Copy)]
enum PartySub {
    List,
    Invite,
    Accept,
    Leave,
    /// With tickets required: the session the lobby made.
    Session,
    SessionLeave,
}

struct PartyCmd(PartySub);

impl CommandHandler for PartyCmd {
    fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(p) = sender.as_player() else {
            say(&sender, "backrooms.only_players", &[]);
            return Ok(0);
        };
        let target = name_arg(&args, "player");
        with_game(|g| party(g, &server, &p, self.0, target.as_deref()));
        Ok(1)
    }
}

fn party(g: &mut Game, server: &Server, p: &Player, sub: PartySub, target: Option<&str>) {
    let Some(id) = flow::ensure_online(g, p) else {
        return;
    };
    let lang = g.lang(id);
    if g.spectators.is_spectating(id) {
        // `/party leave` is a spectator's way out, as `/backrooms exit`; the rest waits.
        if !matches!(sub, PartySub::Leave | PartySub::SessionLeave) {
            host::say(p, lang, "backrooms.spectate.refused", &[]);
            return;
        }
        flow::exit(g, server, p, id);
    }
    match sub {
        PartySub::List => {
            let names: Vec<String> = g
                .parties
                .partners_of(id)
                .into_iter()
                .filter_map(|m| g.name_of(m))
                .collect();
            if names.is_empty() {
                host::say(p, lang, "backrooms.party.cmd.no_party", &[]);
            } else {
                host::say(
                    p,
                    lang,
                    "backrooms.party.cmd.list",
                    &[("players", &names.join(", "))],
                );
            }
            host::say(p, lang, "backrooms.party.cmd.usage", &[]);
        }
        PartySub::Invite => {
            let Some(name) = target.filter(|n| valid_name(n)) else {
                host::say(p, lang, "backrooms.party.cmd.usage", &[]);
                return;
            };
            if g.area(id).in_backrooms() {
                host::say(p, lang, "backrooms.party.cmd.in_backrooms", &[]);
                return;
            }
            let Some(other) = online_named(g, name) else {
                host::say(
                    p,
                    lang,
                    "backrooms.admin.unknown_player",
                    &[("player", name)],
                );
                return;
            };
            let other_name = g.name_of(other).unwrap_or_else(|| name.to_owned());
            let tick = g.tick;
            match g
                .parties
                .invite(id, other, tick, g.area(other) == Area::Office)
            {
                Ok(()) => {
                    host::say(
                        p,
                        lang,
                        "backrooms.party.cmd.invited",
                        &[("player", &other_name)],
                    );
                    if let Some(op) = flow::player(server, other) {
                        let me = g.name_of(id).unwrap_or_default();
                        host::say(
                            &op,
                            g.lang(other),
                            "backrooms.party.cmd.invite_received",
                            &[("player", &me)],
                        );
                    }
                }
                Err(e) => party_error(p, lang, e, &other_name),
            }
        }
        PartySub::Accept => {
            let tick = g.tick;
            match g.parties.accept(id, tick) {
                Ok(inviter) => {
                    let inviter_name = g.name_of(inviter).unwrap_or_default();
                    host::say(
                        p,
                        lang,
                        "backrooms.party.cmd.joined",
                        &[("player", &inviter_name)],
                    );
                    if let Some(ip) = flow::player(server, inviter) {
                        let me = g.name_of(id).unwrap_or_default();
                        host::say(
                            &ip,
                            g.lang(inviter),
                            "backrooms.party.cmd.joined",
                            &[("player", &me)],
                        );
                    }
                }
                Err(e) => party_error(p, lang, e, ""),
            }
        }
        PartySub::Leave => match g.parties.leave_party(id) {
            Ok(former) => {
                host::say(p, lang, "backrooms.party.cmd.left", &[]);
                let me = g.name_of(id).unwrap_or_default();
                for m in former {
                    if let Some(mp) = flow::player(server, m) {
                        host::say(
                            &mp,
                            g.lang(m),
                            "backrooms.party.cmd.partner_left",
                            &[("player", &me)],
                        );
                    }
                }
            }
            Err(e) => party_error(p, lang, e, ""),
        },
        PartySub::Session => {
            let names: Vec<String> = g
                .parties
                .ticket_order(id)
                .into_iter()
                .filter(|m| *m != id)
                .filter_map(|m| g.name_of(m))
                .collect();
            if names.is_empty() {
                host::say(p, lang, "backrooms.party.cmd.session_alone", &[]);
            } else {
                host::say(
                    p,
                    lang,
                    "backrooms.party.cmd.session",
                    &[("players", &names.join(", "))],
                );
            }
            host::say(p, lang, "backrooms.party.cmd.session_usage", &[]);
        }
        PartySub::SessionLeave => {
            let others: Vec<Id> = g
                .parties
                .session_members(id)
                .into_iter()
                .filter(|m| *m != id)
                .collect();
            if others.is_empty() {
                host::say(p, lang, "backrooms.party.cmd.session_alone", &[]);
                return;
            }
            g.parties.leave_session(id);
            g.parties.ensure_solo(id);
            host::say(p, lang, "backrooms.party.cmd.session_left", &[]);
            let me = g.name_of(id).unwrap_or_default();
            for m in others {
                if let Some(mp) = flow::player(server, m) {
                    host::say(
                        &mp,
                        g.lang(m),
                        "backrooms.party.cmd.partner_left",
                        &[("player", &me)],
                    );
                }
            }
            flow::sync_visibility(g, server, id);
        }
    }
}

/// The online player of that name, in any case, with or without a Bedrock name's dot as he has it.
fn online_named(g: &Game, name: &str) -> Option<Id> {
    g.online
        .iter()
        .find(|(_, o)| o.name.eq_ignore_ascii_case(name))
        .map(|(k, _)| *k)
}

fn party_error(p: &Player, lang: Lang, e: PartyError, name: &str) {
    let key = match e {
        PartyError::SelfInvite => "backrooms.party.cmd.self",
        PartyError::AlreadyPartners => "backrooms.party.cmd.already",
        PartyError::Full => "backrooms.party.cmd.full",
        PartyError::NotAvailable => "backrooms.party.cmd.unavailable",
        PartyError::NoInvite => "backrooms.party.cmd.no_invite",
        PartyError::NoPartners => "backrooms.party.cmd.no_party",
    };
    host::say(p, lang, key, &[("player", name)]);
}

/// Online names for a player argument (Brigadier cannot offer offline names). A player
/// is offered only the names of his own session (himself included), never a stranger's; staff and
/// the console get every online name.
struct Names;

/// Whose names a suggestion may offer: `None` for everyone (staff, the console), else the
/// player's own session.
fn suggestion_scope(g: &Game, asker: Option<Id>) -> Option<Vec<Id>> {
    asker.map(|id| g.parties.session_members(id))
}

/// The online names that start with `prefix`, of `scope` only when there is one.
fn suggested_names(g: &Game, scope: Option<&[Id]>, prefix: &str) -> Vec<String> {
    g.online
        .iter()
        .filter(|(id, _)| scope.is_none_or(|s| s.contains(id)))
        .filter(|(_, o)| o.name.to_ascii_lowercase().starts_with(prefix))
        .map(|(_, o)| o.name.clone())
        .collect()
}

impl CommandSuggestionHandler for Names {
    fn suggest(
        &self,
        sender: CommandSender,
        _server: Server,
        request: SuggestionRequest,
    ) -> CommandSuggestions {
        let start = request.start as usize;
        let prefix = request
            .input
            .get(start..)
            .unwrap_or("")
            .to_ascii_lowercase();
        // A player without the admin node: his session only (fails closed: with the game busy
        // or not loaded, nothing is offered).
        let asker = sender
            .as_player()
            .filter(|p| !p.has_permission(ADMIN_NODE))
            .map(|p| id_of(p.get_id()));
        let mut values: Vec<CommandSuggestion> = with_game(|g| {
            let scope = suggestion_scope(g, asker);
            suggested_names(g, scope.as_deref(), &prefix)
                .into_iter()
                .map(|value| CommandSuggestion {
                    value,
                    tooltip: None,
                })
                .collect()
        })
        .unwrap_or_default();
        values.truncate(100);
        CommandSuggestions {
            start: request.start,
            length: u32::try_from(request.input.len().saturating_sub(start)).unwrap_or(0),
            values,
        }
    }
}

/// Registers the permissions and both commands; `require_ticket` (behind a lobby: tickets
/// required, or one server) picks the `/party` of the public game server (the lobby
/// forms the parties) or of a dev server.
///
/// # Errors
/// A permission the server refused.
pub fn register(context: &Context, require_ticket: bool) -> Result<()> {
    for (node, description, default) in [
        (
            USE_NODE,
            "Use /backrooms and /party",
            PermissionDefault::Allow,
        ),
        (
            ADMIN_NODE,
            "Unlock or reset a player's Backrooms progress, rebuild a level, test the lights out",
            PermissionDefault::Op(PermissionLevel::Two),
        ),
        (
            super::events::BUILD_NODE,
            "Change blocks in the Backrooms and the office",
            PermissionDefault::Op(PermissionLevel::Two),
        ),
    ] {
        context.register_permission(&Permission {
            node: node.into(),
            description: description.into(),
            default,
            children: Vec::new(),
        })?;
    }
    let word = || ArgumentType::String(StringType::SingleWord);
    let mut root = Command::new(
        &["backrooms".to_string(), "bakrum".to_string()],
        "The Backrooms: levels, exit, admin tools.",
    )
    .execute(Backrooms(Sub::Menu));
    for name in ["levels", "level", "travel"] {
        root = root.then(CommandNode::literal(name).execute(Backrooms(Sub::Menu)));
    }
    for name in ["exit", "out"] {
        root = root.then(CommandNode::literal(name).execute(Backrooms(Sub::Exit)));
    }
    root = root.then(CommandNode::literal("leave").execute(Backrooms(Sub::Leave)));
    root = root.then(CommandNode::literal("notes").execute(Backrooms(Sub::Notes)));
    for (names, level) in [
        (["level0", "l0"], Level::L0),
        (["level37", "l37"], Level::L37),
        (["level4", "l4"], Level::L4),
    ] {
        for name in names {
            root = root.then(CommandNode::literal(name).execute(Backrooms(Sub::Level(level))));
        }
    }
    for (name, sub) in [("unlock", Sub::Unlock), ("reset", Sub::Reset)] {
        root = root.then(
            CommandNode::literal(name).then(
                CommandNode::argument("player", &word())
                    .suggest(Names)
                    .execute(Backrooms(sub)),
            ),
        );
    }
    root = root.then(CommandNode::literal("next").execute(Backrooms(Sub::Next)));
    for choice in [
        crate::death::RESPAWN,
        crate::death::LOBBY,
        crate::death::SPECTATE,
    ] {
        root = root.then(CommandNode::literal(choice).execute(Backrooms(Sub::Bar(choice))));
    }
    root = root.then(CommandNode::literal("lightsout").execute(Backrooms(Sub::LightsOut)));
    root = root.then(
        CommandNode::literal("rebuild")
            .then(CommandNode::argument("level", &word()).execute(Backrooms(Sub::Rebuild))),
    );
    context.register_command(root, USE_NODE);

    let party = Command::new(
        &["party".to_string()],
        "Explore the Backrooms with partners.",
    );
    // With tickets required the lobby forms the parties: `/party` lists the session and
    // `/party leave` goes on alone. Without them (a dev server), the office flow.
    let party = if require_ticket {
        party
            .execute(PartyCmd(PartySub::Session))
            .then(CommandNode::literal("leave").execute(PartyCmd(PartySub::SessionLeave)))
    } else {
        party
            .execute(PartyCmd(PartySub::List))
            .then(
                CommandNode::literal("invite").then(
                    CommandNode::argument("player", &word())
                        .suggest(Names)
                        .execute(PartyCmd(PartySub::Invite)),
                ),
            )
            .then(CommandNode::literal("accept").execute(PartyCmd(PartySub::Accept)))
            .then(CommandNode::literal("leave").execute(PartyCmd(PartySub::Leave)))
    };
    context.register_command(party, USE_NODE);
    // No `/continue` here; it is the lobby's only.
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rebuild` (it fences a level and moves everyone in it out) needs
    /// `backrooms-demo:admin`, the same as unlock, reset and lightsout; the player commands do not.
    /// The one check is the handler's first step, before any subcommand runs.
    #[test]
    fn rebuild_needs_the_admin_node_as_the_other_admin_actions() {
        for sub in [Sub::Unlock, Sub::Reset, Sub::LightsOut, Sub::Rebuild] {
            assert!(needs_admin(sub));
        }
        for sub in [
            Sub::Menu,
            Sub::Exit,
            Sub::Leave,
            Sub::Notes,
            Sub::Level(Level::L0),
            Sub::Next,
            Sub::Bar(crate::death::RESPAWN),
        ] {
            assert!(!needs_admin(sub));
        }
        let src = include_str!("commands.rs");
        let handle = src
            .split("impl CommandHandler for Backrooms {")
            .nth(1)
            .unwrap();
        let first = handle.split("match self.0").next().unwrap();
        assert!(
            first.contains("needs_admin(self.0) && !sender.has_permission(&server, ADMIN_NODE)"),
            "the check comes first"
        );
        assert!(!src.contains(&["has_permission_level(SenderLevel::", "One)"].concat()));
    }

    /// A player's name suggestions offer only his own session, never a stranger's;
    /// staff and the console get every online name.
    #[test]
    fn a_player_is_offered_only_his_own_partys_names() {
        let states: Vec<u16> = (0..u16::try_from(crate::palette::COUNT).unwrap()).collect();
        let mut g = Game::new(
            std::sync::Arc::new(crate::build::Template::build()),
            states,
            "minecraft:overworld".into(),
            crate::data::Store::default(),
            "data/x".into(),
        );
        for (id, name) in [(1, "Ada"), (2, "Abe"), (3, "Al")] {
            g.online.insert(
                id,
                super::super::Online::new(
                    name.into(),
                    Lang::En,
                    i32::try_from(id).unwrap(),
                    Area::Office,
                ),
            );
        }
        g.parties.start_group(1, 0x77, &[1, 2], 0);
        g.parties.start_group(2, 0x77, &[1, 2], 0);
        g.parties.ensure_solo(3);
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        let scope = suggestion_scope(&g, Some(1));
        assert_eq!(
            sorted(suggested_names(&g, scope.as_deref(), "a")),
            ["Abe", "Ada"],
            "his party, not the stranger Al"
        );
        let scope = suggestion_scope(&g, Some(3));
        assert_eq!(
            suggested_names(&g, scope.as_deref(), ""),
            ["Al"],
            "alone: himself"
        );
        assert_eq!(
            sorted(suggested_names(&g, None, "a")),
            ["Abe", "Ada", "Al"],
            "staff and the console: everyone"
        );
    }

    /// The notebook's Leave goes to the lobby wherever there is one, to reality otherwise.
    #[test]
    fn leave_goes_to_the_lobby_behind_one() {
        assert!(leaves_to_lobby(true, false));
        assert!(leaves_to_lobby(false, true));
        assert!(!leaves_to_lobby(false, false));
    }

    /// Command replies (unlock, reset, rebuild) are in the sender's language, as player texts are.
    #[test]
    fn a_senders_locale_picks_its_language() {
        assert_eq!(sender_lang(Locale::TrTr), Lang::Tr);
        assert_eq!(sender_lang(Locale::FrFr), Lang::Fr);
        assert_eq!(sender_lang(Locale::FrCa), Lang::Fr);
        assert_eq!(sender_lang(Locale::EsMx), Lang::Es);
        assert_eq!(sender_lang(Locale::Esan), Lang::Es, "Andalusian Spanish");
        assert_eq!(
            sender_lang(Locale::FraDe),
            Lang::En,
            "East Franconian is German"
        );
        assert_eq!(sender_lang(Locale::EnUs), Lang::En);
        assert_eq!(sender_lang(Locale::DeDe), Lang::En);
    }
}

//! The game's menus (pure), each described once: what it asks and what each button does. A Java
//! client draws them as a chest or a dialog, a Bedrock client as a form (`game::menu`); a pressed
//! button runs the same [`Action`] from either.

use crate::data::Id;
use crate::geom::Level;

/// One menu on a player's screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The three levels and the way back to reality.
    Travel,
    /// The party's question: the leader's choice, or a partner's answer to his invitation.
    Choice {
        leader_choice: bool,
        leader: Id,
        request: u64,
    },
}

/// What a pressed button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Travel(Level),
    Exit,
    Answer {
        leader_choice: bool,
        leader: Id,
        request: u64,
        yes: bool,
    },
}

/// One button: its line in the language files, and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub key: String,
    pub action: Action,
}

/// The party's question in the words of the two who can be asked it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceLines {
    pub title: &'static str,
    pub body: &'static str,
    pub yes: &'static str,
    pub yes_tooltip: &'static str,
    pub no: &'static str,
    pub no_tooltip: &'static str,
}

/// The lines of the party's question.
#[must_use]
pub const fn choice_lines(leader_choice: bool) -> ChoiceLines {
    if leader_choice {
        ChoiceLines {
            title: "backrooms.party.leader_title",
            body: "backrooms.party.leader_body",
            yes: "backrooms.party.invite_partners",
            yes_tooltip: "backrooms.party.invite_partners_tooltip",
            no: "backrooms.party.enter_solo",
            no_tooltip: "backrooms.party.enter_solo_tooltip",
        }
    } else {
        ChoiceLines {
            title: "backrooms.party.invite_title",
            body: "backrooms.party.invite_body",
            yes: "backrooms.party.accept",
            yes_tooltip: "backrooms.party.accept_tooltip",
            no: "backrooms.party.decline",
            no_tooltip: "backrooms.party.decline_tooltip",
        }
    }
}

impl Screen {
    /// Its heading in the language files.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Travel => "menu.backrooms.travel_title",
            Self::Choice { leader_choice, .. } => choice_lines(leader_choice).title,
        }
    }

    /// Whether it is a yes-or-no question (Bedrock's modal form).
    #[must_use]
    pub const fn is_yes_or_no(self) -> bool {
        matches!(self, Self::Choice { .. })
    }

    /// Its buttons, in the order they are drawn. A locked level's button stays: pressing it gives
    /// the player the reason.
    #[must_use]
    pub fn buttons(self) -> Vec<Button> {
        let button = |key: &str, action| Button {
            key: key.to_owned(),
            action,
        };
        match self {
            Self::Travel => vec![
                button(Level::L0.title_key(), Action::Travel(Level::L0)),
                button(Level::L37.title_key(), Action::Travel(Level::L37)),
                button(Level::L4.title_key(), Action::Travel(Level::L4)),
                button("menu.backrooms.exit_name", Action::Exit),
            ],
            Self::Choice {
                leader_choice,
                leader,
                request,
            } => {
                let lines = choice_lines(leader_choice);
                let answer = |yes| Action::Answer {
                    leader_choice,
                    leader,
                    request,
                    yes,
                };
                vec![
                    button(lines.yes, answer(true)),
                    button(lines.no, answer(false)),
                ]
            }
        }
    }
}

/// A form's answer longer than this is no answer of ours: a form we send holds at most four buttons.
pub const MAX_ANSWER_BYTES: usize = 32;

/// What a form's answer means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answered {
    /// A button: run this.
    Run(Action),
    /// The player closed the form, as Esc closes a dialog.
    Closed,
    /// Not an answer to the form on his screen: nothing happens, and that form stays his.
    Ignored,
}

/// Reads the answer `data` to the form `form_id`, against the form the player has open (its id and
/// screen). `None` for `data` is a form closed without an answer. The answer is a client's word: a
/// wrong id, a button that form does not have, or anything longer or other than its form's kind of
/// answer is ignored. The caller looks at the rest: a party's request that ended drops by its id.
#[must_use]
pub fn read_answer(open: Option<(u32, Screen)>, form_id: u32, data: Option<&str>) -> Answered {
    let Some((_, screen)) = open.filter(|(id, _)| *id == form_id) else {
        return Answered::Ignored;
    };
    let Some(data) = data else {
        return Answered::Closed;
    };
    if data.len() > MAX_ANSWER_BYTES {
        return Answered::Ignored;
    }
    let word = data.trim();
    if word == "null" {
        return Answered::Closed;
    }
    let index = if screen.is_yes_or_no() {
        match word {
            "true" => Some(0),
            "false" => Some(1),
            _ => None,
        }
    } else if word.bytes().all(|b| b.is_ascii_digit()) {
        word.parse::<usize>().ok()
    } else {
        None
    };
    index
        .and_then(|i| screen.buttons().into_iter().nth(i))
        .map_or(Answered::Ignored, |button| Answered::Run(button.action))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::{Lang, raw};

    const CHOICE: Screen = Screen::Choice {
        leader_choice: true,
        leader: 7,
        request: 3,
    };

    /// Every button of every screen runs the action it says.
    #[test]
    fn every_button_runs_its_action() {
        let read = |screen: Screen, word: &str| read_answer(Some((5, screen)), 5, Some(word));
        for (word, action) in [
            ("0", Action::Travel(Level::L0)),
            ("1", Action::Travel(Level::L37)),
            ("2", Action::Travel(Level::L4)),
            ("3", Action::Exit),
        ] {
            assert_eq!(read(Screen::Travel, word), Answered::Run(action), "{word}");
        }
        for (word, yes) in [("true", true), ("false", false)] {
            assert_eq!(
                read(CHOICE, word),
                Answered::Run(Action::Answer {
                    leader_choice: true,
                    leader: 7,
                    request: 3,
                    yes
                }),
                "{word}"
            );
        }
        assert_eq!(
            read(Screen::Travel, "1\n"),
            Answered::Run(Action::Travel(Level::L37)),
            "the client's line end"
        );
    }

    /// A wrong form, a button that form lacks, too long a text, the other kind of form's answer and
    /// any other word do nothing.
    #[test]
    fn anything_but_an_answer_to_the_form_on_screen_is_ignored() {
        let travel = Some((5, Screen::Travel));
        assert_eq!(read_answer(travel, 6, Some("0")), Answered::Ignored);
        assert_eq!(read_answer(None, 5, Some("0")), Answered::Ignored);
        for word in [
            "4",
            "-1",
            "1.0",
            "true",
            "",
            "[0]",
            "{}",
            "99999999999999999999",
        ] {
            assert_eq!(
                read_answer(travel, 5, Some(word)),
                Answered::Ignored,
                "{word}"
            );
        }
        for word in ["0", "1", "maybe"] {
            assert_eq!(
                read_answer(Some((5, CHOICE)), 5, Some(word)),
                Answered::Ignored,
                "{word}"
            );
        }
        let long = "0".repeat(MAX_ANSWER_BYTES + 1);
        assert_eq!(read_answer(travel, 5, Some(&long)), Answered::Ignored);
    }

    /// An empty answer is a form closed: the same as Esc on a dialog.
    #[test]
    fn an_empty_answer_closes_the_form() {
        let travel = Some((5, Screen::Travel));
        assert_eq!(read_answer(travel, 5, None), Answered::Closed);
        assert_eq!(read_answer(travel, 5, Some("null\n")), Answered::Closed);
        assert_eq!(read_answer(travel, 6, None), Answered::Ignored, "not his");
    }

    /// Every line a screen names is in every language.
    #[test]
    fn every_line_of_every_screen_is_there() {
        let screens = [
            Screen::Travel,
            CHOICE,
            Screen::Choice {
                leader_choice: false,
                leader: 7,
                request: 3,
            },
        ];
        for screen in screens {
            for lang in [Lang::En, Lang::Fr, Lang::Es, Lang::Tr] {
                assert_ne!(raw(lang, screen.title()), screen.title());
                for button in screen.buttons() {
                    assert_ne!(raw(lang, &button.key), button.key);
                }
            }
        }
    }
}

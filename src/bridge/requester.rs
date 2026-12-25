use std::time::Instant;

use super::{Action, Card, Chat, Core, Interaction, MessageRef, Response};

// Who asked for a command, which decides where each form of its answer goes. A command gives its
// answer here and never asks who asked.
#[derive(Clone)]
pub(super) struct Requester(Origin);

#[derive(Clone)]
enum Origin {
    // A player in guild chat or officer chat.
    Game(Chat),
    // A player in the game while the switch for commands in the game is off, who gets no answer.
    Unanswered,
    // A member with the prefix in a bridge channel, whose message a card replies to.
    Prefix(Chat, MessageRef),
    // A slash command, with the paired chat of a bridge channel, or a press. One that has its
    // first response, deferred or not, gets the answer as an edit of it.
    Slash {
        interaction: Interaction,
        chat: Option<Chat>,
        responded: bool,
    },
}

// A member command's answer in its two forms, which show the same facts: one line in the game,
// and a card on Discord. Only help can need more than one line.
pub(super) struct CommandAnswer {
    lines: Vec<String>,
    card: Option<Card>,
    // Only the member sees the card, and the paired chat gets no line.
    private: bool,
    // A list that a player in the game gets on Discord too, and the line for when no channel
    // takes it.
    unlisted: Option<String>,
    // The line holds text of an outside service, so Discord shows its markdown as typed, and the
    // game gets its links encoded.
    outside: bool,
}

impl CommandAnswer {
    pub(super) fn new(line: String, card: Card) -> Self {
        Self::of(vec![line], Some(card))
    }

    pub(super) fn in_lines(lines: Vec<String>, card: Card) -> Self {
        Self::of(lines, Some(card))
    }

    pub(super) fn in_game(line: String) -> Self {
        Self::of(vec![line], None)
    }

    pub(super) fn on_discord(card: Card) -> Self {
        Self::of(vec![], Some(card))
    }

    fn of(lines: Vec<String>, card: Option<Card>) -> Self {
        Self {
            lines,
            card,
            private: false,
            unlisted: None,
            outside: false,
        }
    }

    pub(super) fn private(self) -> Self {
        Self {
            private: true,
            ..self
        }
    }

    pub(super) fn outside(self) -> Self {
        Self {
            outside: true,
            ..self
        }
    }

    // The game never gets the list, so a player in the game gets the card in the guild channel,
    // and a member with the prefix gets it as a reply.
    pub(super) fn listed(self, unlisted: String) -> Self {
        Self {
            unlisted: Some(unlisted),
            ..self
        }
    }
}

impl Requester {
    pub(super) fn game(chat: Chat) -> Self {
        Self(Origin::Game(chat))
    }

    pub(super) fn unanswered() -> Self {
        Self(Origin::Unanswered)
    }

    pub(super) fn prefix(chat: Chat, message: MessageRef) -> Self {
        Self(Origin::Prefix(chat, message))
    }

    pub(super) fn slash(interaction: Interaction, chat: Option<Chat>) -> Self {
        Self(Origin::Slash {
            interaction,
            chat,
            responded: false,
        })
    }

    // A press answers as a slash command from outside the bridge channels does.
    pub(super) fn press(interaction: Interaction) -> Self {
        Self::slash(interaction, None)
    }

    // The answer comes later, so a slash command gets a deferred response now, which the answer
    // then edits. Only the member sees a private one.
    pub(super) fn waits(self, private: bool) -> (Option<Action>, Requester) {
        let wait = match &self.0 {
            Origin::Slash {
                interaction,
                responded: false,
                ..
            } => Some(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: private },
            }),
            _ => None,
        };
        (wait, self.responded())
    }

    fn responded(self) -> Self {
        match self.0 {
            Origin::Slash {
                interaction, chat, ..
            } => Self(Origin::Slash {
                interaction,
                chat,
                responded: true,
            }),
            origin => Self(origin),
        }
    }
}

impl Core {
    pub(super) fn answer(
        &mut self,
        requester: Requester,
        answer: CommandAnswer,
        _now: Instant,
    ) -> Vec<Action> {
        let CommandAnswer {
            lines,
            card,
            private,
            unlisted,
            outside,
        } = answer;
        match requester.0 {
            Origin::Game(chat) => {
                let posted = unlisted.as_ref().and(self.access().guild_channel());
                let lines = match unlisted {
                    Some(unlisted) if posted.is_none() => vec![unlisted],
                    _ => lines,
                };
                let card = posted
                    .zip(card)
                    .map(|(channel, card)| Action::PostCard { channel, card });
                self.answer_lines(chat, lines, outside, card)
            }
            Origin::Unanswered => vec![],
            Origin::Prefix(chat, message) => {
                let card = unlisted.and(card).map(|card| message.reply(card));
                self.answer_lines(chat, lines, outside, card)
            }
            Origin::Slash {
                interaction,
                chat,
                responded,
            } => {
                if let Some(chat) = chat.filter(|_| !private) {
                    for line in lines {
                        let line = self.answer_game_line(chat, &line, outside);
                        self.send_queue.push_reply(chat, line, None);
                    }
                }
                let Some(card) = card else {
                    return vec![];
                };
                vec![match (responded, private) {
                    (true, _) => Action::EditResponse { interaction, card },
                    (false, true) => Action::Respond {
                        interaction,
                        response: Response::PrivateCard(card),
                    },
                    (false, false) => Action::Respond {
                        interaction,
                        response: Response::Card(card),
                    },
                }]
            }
        }
    }

    // The answer now, and the requester whose next answer replaces it, such as the card of a
    // link code, which the use of the code replaces.
    pub(super) fn answer_kept(
        &mut self,
        requester: Requester,
        answer: CommandAnswer,
        now: Instant,
    ) -> (Vec<Action>, Requester) {
        let later = requester.clone().responded();
        (self.answer(requester, answer, now), later)
    }

    // Discord's interaction token is a secret that only the member who asked sees, from which
    // an answer such as a link code comes. A requester without one, such as a player in the game,
    // gets the line instead.
    pub(super) fn answer_secret(
        &mut self,
        requester: Requester,
        line: String,
        now: Instant,
        with_secret: impl FnOnce(&mut Core, &str, Requester) -> Vec<Action>,
    ) -> Vec<Action> {
        match &requester.0 {
            Origin::Slash { interaction, .. } => {
                let token = interaction.token.clone();
                with_secret(self, &token, requester)
            }
            Origin::Game(_) | Origin::Unanswered | Origin::Prefix(..) => {
                self.answer(requester, CommandAnswer::in_game(line), now)
            }
        }
    }

    // The card goes with the last line, or at once when the answer has no line.
    fn answer_lines(
        &mut self,
        chat: Chat,
        lines: Vec<String>,
        outside: bool,
        mut card: Option<Action>,
    ) -> Vec<Action> {
        let count = lines.len();
        for (index, line) in lines.into_iter().enumerate() {
            let card = card.take_if(|_| index + 1 == count);
            self.reply_in_game(chat, line, outside, card);
        }
        card.into_iter().collect()
    }
}

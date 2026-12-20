use std::time::Instant;

use super::{Action, Card, Chat, Core, Interaction, MessageRef, Response};

// Who asked for a member command, which decides where each form of its answer goes. A command
// gives its answer here and never asks who asked.
pub(super) struct Requester(Origin);

enum Origin {
    // A player in guild chat or officer chat.
    Game(Chat),
    // A member with the prefix in a bridge channel, whose message a card replies to.
    Prefix(Chat, MessageRef),
    // A slash command, with the paired chat of a bridge channel. A deferred one already has its
    // first response, so the answer edits it.
    Slash {
        interaction: Interaction,
        chat: Option<Chat>,
        deferred: bool,
    },
}

// A member command's answer in its two forms, which show the same facts: one line in the game,
// and a card on Discord.
pub(super) struct CommandAnswer {
    line: Option<String>,
    card: Option<Card>,
    // Only the member sees the card, and the paired chat gets no line.
    private: bool,
    // A list that a player in the game gets on Discord too, and the line for when no channel
    // takes it.
    unlisted: Option<String>,
}

impl CommandAnswer {
    pub(super) fn new(line: String, card: Card) -> Self {
        Self::of(Some(line), Some(card))
    }

    pub(super) fn in_game(line: String) -> Self {
        Self::of(Some(line), None)
    }

    pub(super) fn on_discord(card: Card) -> Self {
        Self::of(None, Some(card))
    }

    fn of(line: Option<String>, card: Option<Card>) -> Self {
        Self {
            line,
            card,
            private: false,
            unlisted: None,
        }
    }

    pub(super) fn private(self) -> Self {
        Self {
            private: true,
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

    pub(super) fn prefix(chat: Chat, message: MessageRef) -> Self {
        Self(Origin::Prefix(chat, message))
    }

    pub(super) fn slash(interaction: Interaction, chat: Option<Chat>) -> Self {
        Self(Origin::Slash {
            interaction,
            chat,
            deferred: false,
        })
    }

    // The answer comes later, so a slash command gets a deferred response now, which the answer
    // then edits. Only the member sees a private one.
    pub(super) fn waits(self, private: bool) -> (Option<Action>, Requester) {
        match self.0 {
            Origin::Slash {
                interaction,
                chat,
                deferred: false,
            } => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Deferred { ephemeral: private },
                }),
                Self(Origin::Slash {
                    interaction,
                    chat,
                    deferred: true,
                }),
            ),
            origin => (None, Self(origin)),
        }
    }

    // A command on Discord only, whose own flow answers the interaction, such as a link code.
    pub(super) fn into_interaction(self) -> Option<Interaction> {
        match self.0 {
            Origin::Slash { interaction, .. } => Some(interaction),
            Origin::Game(_) | Origin::Prefix(..) => None,
        }
    }
}

impl Core {
    pub(super) fn answer(
        &mut self,
        requester: Requester,
        answer: CommandAnswer,
        now: Instant,
    ) -> Vec<Action> {
        let CommandAnswer {
            line,
            card,
            private,
            unlisted,
        } = answer;
        match requester.0 {
            Origin::Game(chat) => {
                let posted = unlisted.as_ref().and(self.access().guild_channel());
                let line = if posted.is_some() {
                    line
                } else {
                    unlisted.or(line)
                };
                let mut actions = self.answer_line(chat, line, now);
                if let (Some(channel), Some(card)) = (posted, card) {
                    actions.push(Action::PostCard { channel, card });
                }
                actions
            }
            Origin::Prefix(chat, message) => {
                let mut actions = self.answer_line(chat, line, now);
                if let (Some(_), Some(card)) = (unlisted, card) {
                    actions.push(message.reply(card));
                }
                actions
            }
            Origin::Slash {
                interaction,
                chat,
                deferred,
            } => {
                if !private && let Some(line) = line {
                    self.answer_in_game(chat, line);
                }
                let Some(card) = card else {
                    return vec![];
                };
                vec![match (deferred, private) {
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

    fn answer_line(&mut self, chat: Chat, line: Option<String>, now: Instant) -> Vec<Action> {
        line.map_or_else(Vec::new, |line| self.reply_in_game(chat, line, now))
    }
}

use std::fmt;
use std::num::NonZeroU64;

use super::bold::{on_discord, without_bold};
use super::cards::hypixel_read;
use super::data_ages::DataAge;
use super::directory::Player;
use super::{Action, Card, Chat, Core, Interaction, MessageRef, PlayerUuid, Response};

#[derive(Clone)]
pub(super) enum Caller {
    // After the player directory named the author of the chat line.
    Game(Player),
    Discord(NonZeroU64),
}

// Discord text, for an audit entry.
impl fmt::Display for Caller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Caller::Game(player) => player.name.fmt(f),
            Caller::Discord(member) => write!(f, "<@{member}>"),
        }
    }
}

// Whose cooldown a command starts. A player's is kept by UUID, so a name change keeps it.
#[derive(PartialEq, Eq, Hash)]
pub(super) enum CooldownOwner {
    Member(NonZeroU64),
    Player(PlayerUuid),
}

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
    // A member with the prefix in a bridge channel, whose message a card replies to. The game gets
    // no line of the answer when it did not get the message.
    Prefix {
        chat: Chat,
        message: MessageRef,
        in_game: bool,
    },
    // A slash command, with the paired chat of a bridge channel, or a press. One that has its
    // first response, deferred or not, gets the answer as an edit of it.
    Slash {
        interaction: Interaction,
        chat: Option<Chat>,
        responded: bool,
        // Only the member sees each answer, also one that a slash command shows to everybody.
        private: bool,
    },
}

// A member command's answer in its two forms: one line in the game, and a card on Discord. They
// show the same facts, except for help, whose card shows more.
pub(super) struct CommandAnswer {
    // Its bold parts come from `bold`, and only the bridge channel shows them.
    line: Option<String>,
    // Discord text, escaped already, which the bridge channel shows in place of the line.
    post: Option<String>,
    card: Option<Card>,
    // Only the member sees the card, and the paired chat gets no line.
    private: bool,
    // A list that a player in the game gets on Discord too, and the line for when no channel
    // takes it.
    unlisted: Option<String>,
    // The line holds text that the bridge did not write, so the game gets its links encoded.
    outside: bool,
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
            post: None,
            card,
            private: false,
            unlisted: None,
            outside: false,
        }
    }

    // The bridge channel shows this text, unless the filter or the game changes the answer.
    // docs/standards/answers.md says what the text may add to the line.
    pub(super) fn posted_as(self, post: String) -> Self {
        Self {
            post: Some(post),
            ..self
        }
    }

    // One more line, in small text, of an answer that has its own text for the bridge channel.
    pub(super) fn with_detail(mut self, detail: &str) -> Self {
        if let Some(post) = &mut self.post {
            post.push_str(&format!("\n-# {detail}"));
        }
        self
    }

    // The bridge channel shows when Hypixel gave the data. The line in the game ends with the age of
    // data that stands in for a failed read, and has no room for more. None for an answer without
    // data from Hypixel, such as a failed read, or with fresh data.
    pub(super) fn read_at(mut self, age: Option<DataAge>) -> Self {
        let post = (self.post.clone()).or_else(|| self.line.as_deref().map(on_discord));
        let (Some(age), Some(post)) = (age, post) else {
            return self;
        };
        let last = post.lines().next_back().unwrap_or_default();
        let joint = if last.starts_with("-# ") {
            ". "
        } else {
            "\n-# "
        };
        let updated = hypixel_read(age.read_at);
        // Not in the text for the channel, which has the time.
        if let Some(line) = &mut self.line {
            line.push_str(&age.ending());
        }
        self.posted_as(format!("{post}{joint}{updated}"))
    }

    pub(super) fn private(self) -> Self {
        Self {
            private: true,
            ..self
        }
    }

    // The text of the card, for another card that holds this answer too.
    pub(super) fn card_text(&self) -> String {
        (self.card.as_ref()).map_or_else(String::new, |card| card.sections.join("\n"))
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

    pub(super) fn prefix(chat: Chat, message: MessageRef, in_game: bool) -> Self {
        Self(Origin::Prefix {
            chat,
            message,
            in_game,
        })
    }

    pub(super) fn slash(interaction: Interaction, chat: Option<Chat>) -> Self {
        Self(Origin::Slash {
            interaction,
            chat,
            responded: false,
            private: false,
        })
    }

    // A press answers as a slash command from outside the bridge channels does.
    pub(super) fn press(interaction: Interaction) -> Self {
        Self::slash(interaction, None)
    }

    // Only the member sees each answer, also one that the command shows to everybody.
    pub(super) fn private_press(interaction: Interaction) -> Self {
        Self::press(interaction).private()
    }

    pub(super) fn private(mut self) -> Self {
        if let Origin::Slash { private, .. } = &mut self.0 {
            *private = true;
        }
        self
    }

    // The ID that the buttons of the answer's card name it by. None where the answer is a line.
    pub(super) fn card(&self) -> Option<NonZeroU64> {
        match &self.0 {
            Origin::Slash { interaction, .. } => Some(interaction.id),
            Origin::Game(_) | Origin::Unanswered | Origin::Prefix { .. } => None,
        }
    }

    // The answer comes later, so a slash command gets a deferred response now, which the answer
    // then edits. Only the member sees a private one.
    pub(super) fn waits(self, private: bool) -> (Option<Action>, Requester) {
        let wait = match &self.0 {
            Origin::Slash {
                interaction,
                responded: false,
                private: all_answers_private,
                ..
            } => Some(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred {
                    ephemeral: private || *all_answers_private,
                },
            }),
            _ => None,
        };
        (wait, self.responded())
    }

    fn responded(self) -> Self {
        match self.0 {
            Origin::Slash {
                interaction,
                chat,
                private,
                ..
            } => Self(Origin::Slash {
                interaction,
                chat,
                responded: true,
                private,
            }),
            origin => Self(origin),
        }
    }
}

impl Core {
    pub(super) fn answer(&mut self, requester: Requester, answer: CommandAnswer) -> Vec<Action> {
        let CommandAnswer {
            line,
            post,
            card,
            private,
            unlisted,
            outside,
        } = answer;
        match requester.0 {
            Origin::Game(chat) => {
                let posted = unlisted.as_ref().and(self.access().guild_channel());
                let (line, post) = match unlisted {
                    Some(unlisted) if posted.is_none() => (Some(unlisted), None),
                    _ => (line, post),
                };
                let card = posted
                    .zip(card)
                    .map(|(channel, card)| Action::PostCard { channel, card });
                self.answer_line(chat, line, post, outside, card, true)
            }
            Origin::Unanswered => vec![],
            Origin::Prefix {
                chat,
                message,
                in_game,
            } => {
                let card = unlisted.and(card).map(|card| message.reply(card));
                self.answer_line(chat, line, post, outside, card, in_game)
            }
            Origin::Slash {
                interaction,
                chat,
                responded,
                private: all_answers_private,
            } => {
                if let Some(chat) = chat.filter(|_| !private)
                    && let Some(line) = line
                {
                    let line = self.answer_game_line(chat, &without_bold(&line), outside);
                    self.send_queue.push_reply(chat, line, None);
                }
                let Some(card) = card else {
                    return vec![];
                };
                vec![match (responded, private || all_answers_private) {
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
    ) -> (Vec<Action>, Requester) {
        let later = requester.clone().responded();
        (self.answer(requester, answer), later)
    }

    // Discord's interaction token is a secret that only the member who asked sees, from which
    // an answer such as a link code comes. A requester without one, such as a player in the game,
    // gets the line instead.
    pub(super) fn answer_secret(
        &mut self,
        requester: Requester,
        line: String,
        with_secret: impl FnOnce(&mut Core, &str, Requester) -> Vec<Action>,
    ) -> Vec<Action> {
        match &requester.0 {
            Origin::Slash { interaction, .. } => {
                let token = interaction.token.clone();
                with_secret(self, &token, requester)
            }
            Origin::Game(_) | Origin::Unanswered | Origin::Prefix { .. } => {
                self.answer(requester, CommandAnswer::in_game(line))
            }
        }
    }

    // The card goes with the line, or at once when the answer has no line.
    fn answer_line(
        &mut self,
        chat: Chat,
        line: Option<String>,
        post: Option<String>,
        outside: bool,
        card: Option<Action>,
        in_game: bool,
    ) -> Vec<Action> {
        let Some(line) = line else {
            return card.into_iter().collect();
        };
        self.reply_in_game(chat, &line, post, outside, card, in_game);
        vec![]
    }
}

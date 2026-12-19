use std::num::NonZeroU64;

use super::cards::YELLOW;
use super::commands::guild;
use super::officer_actions::OfficerAction;
use super::{Action, Card, Core, Interaction, MessageRef, Response};

// Where the officer hears how one pass through the gates ended. Each stage of an officer action
// answers through the table below, which names every origin, so a new origin decides each stage.
#[derive(Clone)]
pub(super) enum Reply {
    // A slash command, a member card button or form, or the Bans page, with no answer yet.
    New(Interaction),
    // The name check form, whose answer replaces the question.
    NameCheck(Interaction),
    // A second officer's press on the approval request, whose answer replaces the request.
    Approved(Interaction),
    // A response that was deferred or already shown, which the answer edits.
    Deferred(Interaction),
    // A command with the prefix in a bridge channel, which a reply in the channel answers.
    Message(MessageRef),
    // The purge, which hears the outcome of each kick itself.
    Purge,
    // A button or form of the member card on a panel, whose answer shows on the card.
    Card {
        interaction: Interaction,
        panel: NonZeroU64,
        // An answer that comes after another pick on the panel stays off the new card.
        card: NonZeroU64,
    },
}

impl Reply {
    // The ID that a question or an approval request waits under. None for an origin that cannot
    // ask, because no interaction carries its buttons: a command with the prefix, which only
    // /g invite is and which asks nothing, and the purge, whose kicks ask nothing.
    pub(super) fn asks(&self) -> Option<NonZeroU64> {
        match self {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Approved(interaction)
            | Reply::Deferred(interaction)
            | Reply::Card { interaction, .. } => Some(interaction.id),
            Reply::Message(_) | Reply::Purge => None,
        }
    }

    // A wait for Mojang, the member list, or the guild's name. A new slash command waits with a
    // deferred response, which the answer then edits. A name check and an approval never wait,
    // because the player and the rank passed before the question and the request.
    pub(super) fn waits(self) -> (Option<Action>, Reply) {
        match self {
            Reply::New(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Deferred { ephemeral: true },
                }),
                Reply::Deferred(interaction),
            ),
            Reply::NameCheck(_)
            | Reply::Approved(_)
            | Reply::Deferred(_)
            | Reply::Message(_)
            | Reply::Purge
            | Reply::Card { .. } => (None, self),
        }
    }

    // As runs_now, but a new slash command defers, because the outcome comes later from the
    // game.
    pub(super) fn runs_in_game(self, action: &OfficerAction) -> (Option<Action>, Reply) {
        if let Reply::New(_) = self {
            return self.waits();
        }
        self.runs_now(action)
    }

    // The line while the action runs, which replaces the name check's question or the approval
    // request, and the reply that its outcome goes to.
    pub(super) fn runs_now(self, action: &OfficerAction) -> (Option<Action>, Reply) {
        let title = action.definition.title;
        let replace = |interaction: Interaction, text: &str| {
            let running = Action::Respond {
                interaction: interaction.clone(),
                response: Response::UpdateCard(Card::titled(title, text, YELLOW)),
            };
            (Some(running), Reply::Deferred(interaction))
        };
        match self {
            Reply::NameCheck(interaction) => {
                let check = guild::of(action.definition)
                    .name_check
                    .as_ref()
                    .expect("only commands with a name check ask first");
                replace(
                    interaction,
                    &format!(
                        "{} **{}**…",
                        check.doing,
                        super::cards::escaped(&action.player)
                    ),
                )
            }
            Reply::Approved(interaction) => replace(interaction, &action.running()),
            Reply::New(_)
            | Reply::Deferred(_)
            | Reply::Message(_)
            | Reply::Purge
            | Reply::Card { .. } => (None, self),
        }
    }

    // The answer goes to a second officer, who did not ask.
    pub(super) fn to_approver(&self) -> bool {
        match self {
            Reply::Approved(_) => true,
            Reply::New(_)
            | Reply::NameCheck(_)
            | Reply::Deferred(_)
            | Reply::Message(_)
            | Reply::Purge
            | Reply::Card { .. } => false,
        }
    }
}

impl Core {
    // The question before the action runs, with Confirm and Cancel under `id`. The member card
    // draws its own buttons under its line.
    pub(super) fn ask_officer(
        &mut self,
        reply: Reply,
        id: NonZeroU64,
        title: &'static str,
        question: Card,
    ) -> Option<Action> {
        match reply {
            Reply::New(interaction) => Some(Action::Respond {
                interaction,
                response: Response::PrivateCard(question),
            }),
            Reply::NameCheck(interaction) | Reply::Approved(interaction) => Some(Action::Respond {
                interaction,
                response: Response::UpdateCard(question),
            }),
            Reply::Deferred(interaction) => Some(Action::EditResponse {
                token: interaction.token,
                card: question,
            }),
            Reply::Card { panel, card, .. } => {
                self.card_asks(panel, card, id, title, &question);
                None
            }
            Reply::Message(_) | Reply::Purge => None,
        }
    }

    // An answer in place of the question or the form, such as the wait for an approval or the
    // logout's line, and the reply that a later answer edits.
    pub(super) fn answer_in_place(&mut self, reply: Reply, card: Card) -> (Option<Action>, Reply) {
        match reply {
            Reply::New(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::PrivateCard(card),
                }),
                Reply::Deferred(interaction),
            ),
            Reply::NameCheck(interaction) | Reply::Approved(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::UpdateCard(card),
                }),
                Reply::Deferred(interaction),
            ),
            Reply::Deferred(interaction) => (
                Some(Action::EditResponse {
                    token: interaction.token.clone(),
                    card,
                }),
                Reply::Deferred(interaction),
            ),
            Reply::Message(origin) => (Some(origin.reply(card)), reply),
            Reply::Purge => (None, reply),
            Reply::Card {
                panel,
                card: opened,
                ..
            } => {
                self.card_answered(panel, opened, &card);
                (None, reply)
            }
        }
    }

    // The final answer, or a refusal at any gate. A refusal after the name check, such as a
    // wrong name, keeps the question, so the officer can type the name again.
    pub(super) fn answer_officer(&mut self, reply: Reply, card: Card) -> Option<Action> {
        match reply {
            Reply::New(interaction) | Reply::NameCheck(interaction) => Some(Action::Respond {
                interaction,
                response: Response::PrivateCard(card),
            }),
            Reply::Approved(interaction) => Some(Action::Respond {
                interaction,
                response: Response::UpdateCard(card),
            }),
            Reply::Deferred(interaction) => Some(Action::EditResponse {
                token: interaction.token,
                card,
            }),
            Reply::Message(origin) => Some(origin.reply(card)),
            Reply::Purge => None,
            Reply::Card {
                panel,
                card: opened,
                ..
            } => {
                self.card_answered(panel, opened, &card);
                None
            }
        }
    }
}

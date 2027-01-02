use std::num::NonZeroU64;

use super::cards::YELLOW;
use super::commands::guild;
use super::guild_commands::Outcome;
use super::head_emojis::HEAD_GAP;
use super::officer_actions::OfficerAction;
use super::officer_answers::{Refusal, answer_card};
use super::refusals::HOURGLASS;
use super::{Action, Card, Core, Interaction, MessageRef, Response};

// Where the officer hears how one pass through the gates ended. Each stage of an officer action
// answers through the table below, which names every origin, so a new origin decides each stage.
#[derive(Clone)]
pub(super) enum Reply {
    // A slash command, a member card button or form, or the Bans page, with no answer yet.
    New(Interaction),
    // The name check form, or the red button of a question without one, whose answer replaces
    // the question.
    NameCheck(Interaction),
    // The approval request with this ID, which a second officer approved. Its card shows how the
    // action ends.
    Approved(NonZeroU64),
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
    // /g invite is and which asks nothing, and the purge and an approved request, whose actions
    // ask nothing.
    pub(super) fn asks(&self) -> Option<NonZeroU64> {
        match self {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Deferred(interaction)
            | Reply::Card { interaction, .. } => Some(interaction.id),
            Reply::Approved(_) | Reply::Message(_) | Reply::Purge => None,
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
}

impl Core {
    // The line while the action runs in the game, and the reply that its outcome goes to. A new
    // slash command defers, because the outcome comes later. The line replaces the question of
    // the name check, and shows on the card of an approved request.
    pub(super) fn runs_in_game(
        &mut self,
        reply: Reply,
        action: &OfficerAction,
    ) -> (Option<Action>, Reply) {
        match reply {
            Reply::New(_) => reply.waits(),
            Reply::NameCheck(interaction) => {
                let doing = guild::name_check(action.definition).doing;
                let text = format!("{HOURGLASS}{HEAD_GAP}{doing} {}…", action.shown_player());
                let running = Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::UpdateCard(answer_card(text, YELLOW)),
                };
                (Some(running), Reply::Deferred(interaction))
            }
            Reply::Approved(id) => (self.approved_runs(id), reply),
            Reply::Deferred(_) | Reply::Message(_) | Reply::Purge | Reply::Card { .. } => {
                (None, reply)
            }
        }
    }

    // The question before the action runs, with its red button and Cancel under `id`. The member card
    // draws its own buttons under its line.
    pub(super) fn ask_officer(
        &mut self,
        reply: Reply,
        id: NonZeroU64,
        command: &'static str,
        question: Card,
    ) -> Option<Action> {
        match reply {
            Reply::New(interaction) => Some(Action::Respond {
                interaction,
                response: Response::PrivateCard(question),
            }),
            Reply::NameCheck(interaction) => Some(Action::Respond {
                interaction,
                response: Response::UpdateCard(question),
            }),
            Reply::Deferred(interaction) => Some(Action::EditResponse {
                interaction,
                card: question,
            }),
            Reply::Card { panel, card, .. } => {
                self.card_asks(panel, card, id, command, &question);
                None
            }
            Reply::Approved(_) | Reply::Message(_) | Reply::Purge => None,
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
            Reply::NameCheck(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::UpdateCard(card),
                }),
                Reply::Deferred(interaction),
            ),
            Reply::Deferred(interaction) => (
                Some(Action::EditResponse {
                    interaction: interaction.clone(),
                    card,
                }),
                Reply::Deferred(interaction),
            ),
            Reply::Message(origin) => (Some(origin.reply(card)), reply),
            Reply::Approved(_) | Reply::Purge => (None, reply),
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
            Reply::Deferred(interaction) => Some(Action::EditResponse { interaction, card }),
            Reply::Message(origin) => Some(origin.reply(card)),
            // The card of an approved request ends through `refuse_officer`, `answer_outcome`, and
            // `run_ban`, because it has its own look.
            Reply::Approved(_) | Reply::Purge => None,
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

    pub(super) fn refuse_officer(&mut self, reply: Reply, refusal: Refusal) -> Option<Action> {
        if let Reply::Approved(id) = reply {
            return self.approved_failed(id, refusal.logged);
        }
        let card = self.refusal(refusal);
        self.answer_officer(reply, card)
    }

    // The outcome in the game, with Hypixel's own line if there is one.
    pub(super) fn answer_outcome(
        &mut self,
        reply: Reply,
        action: &OfficerAction,
        line: &str,
        outcome: &Outcome,
    ) -> Option<Action> {
        if let Reply::Approved(id) = reply {
            return self.approved_answered(id, action, line, outcome);
        }
        let card = self.outcome_card(action, line, outcome);
        self.answer_officer(reply, card)
    }
}

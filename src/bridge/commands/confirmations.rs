use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::guild::{self, LOGOUT};
use crate::bridge::cards::{GREEN, RED, YELLOW};
use crate::bridge::commands::{self};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::officer_actions::{OfficerAction, Reply};
use crate::bridge::{Action, Button, ButtonPress, Card, Core, Interaction, ModalSubmit, Response};

// An officer who does not confirm a kick in this time runs /kick again.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
pub(in crate::bridge) const EXPIRED: &str = "Nobody confirmed it within a minute.";
pub(in crate::bridge) const CANCELLED: &str = "Cancelled before it ran.";
const CONFIRM: &str = "confirm:";
const CANCEL: &str = "cancel:";
// The form that asks for the player's name before a kick, a leave, or a logout.
const CHECK: &str = "check:";

// Whether the button confirms or cancels, and the ID of the confirmation.
pub(in crate::bridge) fn confirmation_button(id: &str) -> Option<(bool, &str)> {
    id.strip_prefix(CONFIRM)
        .map(|id| (true, id))
        .or_else(|| Some((false, id.strip_prefix(CANCEL)?)))
}

pub(in crate::bridge) fn check_form(id: &str) -> Option<NonZeroU64> {
    id.strip_prefix(CHECK)?.parse().ok()
}

impl Core {
    // The question comes as the answer to the officer's command, or in place of a deferred one.
    pub(in crate::bridge) fn ask_to_confirm(
        &mut self,
        action: OfficerAction,
        question: &str,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Some(interaction) = reply.interaction().cloned() else {
            return vec![];
        };
        let id = interaction.id;
        let title = action.definition.title;
        if let Reply::Card { panel, card, .. } = reply {
            self.moderation
                .confirmations
                .insert(id, (action, now + CONFIRM_TIMEOUT));
            self.card_asks(panel, card, id, title, question);
            return vec![];
        }
        let card = Card::titled(title, question, YELLOW);
        let buttons = vec![
            Button {
                id: format!("{CONFIRM}{id}"),
                label: "Confirm",
                danger: true,
                emoji: None,
                disabled: false,
            },
            Button {
                id: format!("{CANCEL}{id}"),
                label: "Cancel",
                danger: false,
                emoji: None,
                disabled: false,
            },
        ];
        self.moderation
            .confirmations
            .insert(id, (action, now + CONFIRM_TIMEOUT));
        vec![match reply {
            Reply::New(_) => Action::Respond {
                interaction,
                response: Response::PrivateCard(Card { buttons, ..card }),
            },
            _ => Action::EditResponse {
                token: interaction.token,
                card: Card { buttons, ..card },
            },
        }]
    }

    pub(in crate::bridge) fn confirmation_pressed(
        &mut self,
        press: ButtonPress,
        confirmed: bool,
        id: &str,
        now: Instant,
    ) -> Vec<Action> {
        let interaction = press.interaction;
        let update = |card| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::UpdateCard(card),
            }]
        };
        let confirmation = id
            .parse()
            .ok()
            .and_then(|id| self.moderation.confirmations.remove(&id));
        let Some((request, expires)) = confirmation else {
            return update(commands::failure_card(
                "Expired",
                "This confirmation expired. Run the command again.",
            ));
        };
        let title = request.definition.title;
        if now >= expires {
            let text = format!(
                "This confirmation expired. Run /{} again.",
                request.definition.name
            );
            let mut actions = update(commands::failure_card(title, &text));
            actions.push(request.audit(EXPIRED, YELLOW));
            return actions;
        }
        if !confirmed {
            let mut actions = update(Card::titled(title, "Cancelled.", YELLOW));
            actions.push(request.audit(CANCELLED, YELLOW));
            return actions;
        }
        // A kick, a leave, or a logout cannot be undone from Discord, so the member types the name.
        let response = check_modal(format!("{CHECK}{id}"), &request);
        self.moderation
            .confirmations
            .insert(id.parse().expect("the ID parsed above"), (request, expires));
        vec![Action::Respond {
            interaction,
            response,
        }]
    }

    pub(in crate::bridge) fn name_check_submitted(
        &mut self,
        submit: ModalSubmit,
        id: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        let ModalSubmit {
            interaction,
            values,
            ..
        } = submit;
        let value = values.first().map_or("", String::as_str);
        if !self.moderation.confirmations.contains_key(&id) {
            return vec![Action::Respond {
                interaction,
                response: Response::UpdateCard(commands::failure_card(
                    "Expired",
                    "This confirmation expired. Run the command again.",
                )),
            }];
        }
        self.check_name(id, value, Reply::NameCheck(interaction), now)
    }

    // A refusal answers the reply, and a confirmation whose name was right runs with it.
    pub(in crate::bridge) fn check_name(
        &mut self,
        id: NonZeroU64,
        value: &str,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Some((request, expires)) = self.moderation.confirmations.remove(&id) else {
            return vec![];
        };
        let title = request.definition.title;
        let refuse = |text: &str| reply.clone().answer(commands::failure_card(title, text));
        if now >= expires {
            let text = format!(
                "This confirmation expired. Run /{} again.",
                request.definition.name
            );
            let refused = refuse(&text);
            return refused
                .into_iter()
                .chain([request.audit(EXPIRED, YELLOW)])
                .collect();
        }
        let check = guild::of(request.definition)
            .name_check
            .as_ref()
            .expect("only name checks open a modal");
        if !value.trim().eq_ignore_ascii_case(&request.player) {
            let text = format!(
                "That is not the {}. Type **{}** to {}.",
                check.wrong, request.player, check.action
            );
            let refused = refuse(&text);
            self.moderation.confirmations.insert(id, (request, expires));
            return refused.into_iter().collect();
        }
        if request.definition.name == LOGOUT.name
            && let Reply::NameCheck(interaction) = reply
        {
            return self.log_out(request, interaction);
        }
        if !self.connections.minecraft() {
            let refused = refuse(NOT_CONNECTED);
            return refused
                .into_iter()
                .chain([request.audit(NOT_CONNECTED, RED)])
                .collect();
        }
        self.pass_gates(request, reply, now)
    }

    // The login link goes to this reply too, so the admin can stay in their channel.
    fn log_out(&mut self, request: OfficerAction, interaction: Interaction) -> Vec<Action> {
        self.connections.plan_reconnect();
        self.bridge_account.logged_out();
        self.logout_reply = Some(interaction.token.clone());
        let text = format!(
            "Logging out **{}**. The login link follows here and in the log channel.",
            request.player
        );
        let card = Card::titled(request.definition.title, &text, YELLOW);
        vec![
            Action::Respond {
                interaction,
                response: Response::UpdateCard(card),
            },
            request.audit("Logged out. A new login starts.", GREEN),
            Action::Logout,
        ]
    }

    pub(in crate::bridge) fn expired_confirmations(&mut self, now: Instant) -> Vec<Action> {
        let expired: Vec<NonZeroU64> = self
            .moderation
            .confirmations
            .iter()
            .filter(|(_, (_, expires))| now >= *expires)
            .map(|(&id, _)| id)
            .collect();
        expired
            .into_iter()
            .filter_map(|id| self.moderation.confirmations.remove(&id))
            .map(|(request, _)| request.audit(EXPIRED, YELLOW))
            .collect()
    }
}

// The form that asks for the player's name before the action runs.
pub(in crate::bridge) fn check_modal(id: String, request: &OfficerAction) -> Response {
    let check = guild::of(request.definition)
        .name_check
        .as_ref()
        .expect("only commands with a name check ask first");
    Response::Modal {
        id,
        title: check.title.into(),
        label: check.label.into(),
        description: format!("Type {} to {}.", request.player, check.action),
    }
}

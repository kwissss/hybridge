use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::guild::{self, LOGOUT};
use crate::bridge::commands::{self, result_embed};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::embeds::{GREEN, RED, YELLOW};
use crate::bridge::officer_actions::{OfficerAction, Reply};
use crate::bridge::{Action, Button, ButtonPress, Core, Interaction, ModalSubmit, Response};

// An officer who does not confirm a kick in this time runs /kick again.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
const EXPIRED: &str = "Nobody confirmed it within a minute.";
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
        let embed = result_embed(action.definition.title, question, YELLOW);
        let buttons = vec![
            Button {
                id: format!("{CONFIRM}{id}"),
                label: "Confirm",
                danger: true,
            },
            Button {
                id: format!("{CANCEL}{id}"),
                label: "Cancel",
                danger: false,
            },
        ];
        self.moderation
            .confirmations
            .insert(id, (action, now + CONFIRM_TIMEOUT));
        vec![match reply {
            Reply::New(_) => Action::Respond {
                interaction,
                response: Response::Buttons { embed, buttons },
            },
            _ => Action::EditButtons {
                token: interaction.token,
                embed,
                buttons,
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
        let update = |embed| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::Update { embed },
            }]
        };
        let confirmation = id
            .parse()
            .ok()
            .and_then(|id| self.moderation.confirmations.remove(&id));
        let Some((request, expires)) = confirmation else {
            return update(commands::failure_embed(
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
            let mut actions = update(commands::failure_embed(title, &text));
            actions.push(request.audit(EXPIRED, YELLOW));
            return actions;
        }
        if !confirmed {
            let mut actions = update(result_embed(title, "Cancelled.", YELLOW));
            actions.push(request.audit("Cancelled before it ran.", YELLOW));
            return actions;
        }
        // A kick, a leave, or a logout cannot be undone from Discord, so the member types the name.
        let check = guild::of(request.definition)
            .name_check
            .as_ref()
            .expect("only commands with a name check ask first");
        let response = Response::Modal {
            id: format!("{CHECK}{id}"),
            title: check.title.into(),
            label: check.label.into(),
            description: format!("Type {} to {}.", request.player, check.action),
        };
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
        let Some((request, expires)) = self.moderation.confirmations.remove(&id) else {
            return vec![Action::Respond {
                interaction,
                response: Response::Update {
                    embed: commands::failure_embed(
                        "Expired",
                        "This confirmation expired. Run the command again.",
                    ),
                },
            }];
        };
        let title = request.definition.title;
        let refuse = |text: &str, interaction: Interaction| Action::Respond {
            interaction,
            response: Response::Embed {
                embed: commands::failure_embed(title, text),
                ephemeral: true,
            },
        };
        if now >= expires {
            let text = format!(
                "This confirmation expired. Run /{} again.",
                request.definition.name
            );
            return vec![refuse(&text, interaction), request.audit(EXPIRED, YELLOW)];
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
            self.moderation.confirmations.insert(id, (request, expires));
            return vec![refuse(&text, interaction)];
        }
        if request.definition.name == LOGOUT.name {
            return self.log_out(request, interaction);
        }
        if !self.connections.minecraft() {
            return vec![
                refuse(NOT_CONNECTED, interaction),
                request.audit(NOT_CONNECTED, RED),
            ];
        }
        self.pass_gates(request, Reply::NameCheck(interaction), now)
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
        let embed = result_embed(request.definition.title, &text, YELLOW);
        vec![
            Action::Respond {
                interaction,
                response: Response::Update { embed },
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

use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::approvals::{Approval, ApprovalRequest};
use super::guild::{self, LOGOUT};
use crate::bridge::commands::moderation::{ModerationRequest, audit};
use crate::bridge::commands::{self, result_embed};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::embeds::Embed;
use crate::bridge::embeds::{GREEN, RED, YELLOW};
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
    pub(in crate::bridge) fn ask_to_confirm(
        &mut self,
        request: ModerationRequest,
        question: &str,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let (embed, buttons) = self.confirmation(request, question, interaction.id, now);
        vec![Action::Respond {
            interaction,
            response: Response::Buttons { embed, buttons },
        }]
    }

    // The slash command was deferred while Hypixel showed the guild's name.
    pub(in crate::bridge) fn confirm_leave(
        &mut self,
        request: ModerationRequest,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let question = guild::leave_question(&request.player, "");
        let (embed, buttons) = self.confirmation(request, &question, interaction.id, now);
        vec![Action::EditButtons {
            token: interaction.token,
            embed,
            buttons,
        }]
    }

    // The reply was deferred while Hybridge looked something up, such as the UUID for a ban.
    pub(in crate::bridge) fn confirm_later(
        &mut self,
        request: ModerationRequest,
        question: &str,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let (embed, buttons) = self.confirmation(request, question, interaction.id, now);
        vec![Action::EditButtons {
            token: interaction.token,
            embed,
            buttons,
        }]
    }

    fn confirmation(
        &mut self,
        request: ModerationRequest,
        question: &str,
        id: NonZeroU64,
        now: Instant,
    ) -> (Embed, Vec<Button>) {
        let embed = result_embed(request.definition.title, question, YELLOW);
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
            .insert(id, (request, now + CONFIRM_TIMEOUT));
        (embed, buttons)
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
            actions.push(audit(&request, EXPIRED, YELLOW));
            return actions;
        }
        if !confirmed {
            let mut actions = update(result_embed(title, "Cancelled.", YELLOW));
            actions.push(audit(&request, "Cancelled before it ran.", YELLOW));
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
        let Some((mut request, expires)) = self.moderation.confirmations.remove(&id) else {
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
            return vec![refuse(&text, interaction), audit(&request, EXPIRED, YELLOW)];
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
                audit(&request, NOT_CONNECTED, RED),
            ];
        }
        // Other actions of the officer may have run since the question.
        if let Some((text, alert)) =
            self.over_limit(request.officer, request.limit, &request.command, now)
        {
            return vec![
                refuse(&text, interaction),
                audit(&request, &text, RED),
                alert,
            ];
        }
        if request.approval == Approval::Needed {
            let update = |embed| Response::Update { embed };
            return self.ask_approval(ApprovalRequest::Guild(request), interaction, update, now);
        }
        let counted = self.count_use(request.officer, request.limit, now);
        let embed = result_embed(
            title,
            &format!("{} **{}**…", check.doing, request.player),
            YELLOW,
        );
        request.reply_token = interaction.token.clone();
        self.queue_moderation(request);
        let mut actions = vec![Action::Respond {
            interaction,
            response: Response::Update { embed },
        }];
        actions.extend(counted);
        actions
    }

    // The login link goes to this reply too, so the admin can stay in their channel.
    fn log_out(&mut self, request: ModerationRequest, interaction: Interaction) -> Vec<Action> {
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
            audit(&request, "Logged out. A new login starts.", GREEN),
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
            .map(|(request, _)| audit(&request, EXPIRED, YELLOW))
            .collect()
    }
}

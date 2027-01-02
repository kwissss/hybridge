use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::guild;
use crate::bridge::cards::{GREEN, RED, YELLOW};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::officer_actions::{OfficerAction, Work};
use crate::bridge::officer_answers::{HOURGLASS, answer_card};
use crate::bridge::officer_replies::Reply;
use crate::bridge::outage::Outage;
use crate::bridge::{Action, Button, Card, Core, Logout, Press, Response};

// An officer who does not confirm a kick in this time runs /kick again.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
pub(in crate::bridge) const EXPIRED: &str = "Nobody confirmed it within a minute.";
pub(in crate::bridge) const CANCELLED: &str = "Cancelled before it ran.";
const CONFIRM: &str = "confirm:";
const CANCEL: &str = "cancel:";
// The form that asks for the player's name before a kick, a leave, or a logout.
const CHECK: &str = "check:";

// The question that a button or a form belongs to, as its ID names it: `600:kick`. The command
// tells the officer what to run again once the question expired.
#[derive(Clone, Copy)]
pub(in crate::bridge) struct QuestionId<'a> {
    id: Option<NonZeroU64>,
    // None on a question from before the IDs had it.
    command: Option<&'a str>,
}

impl<'a> QuestionId<'a> {
    fn parse(text: &'a str) -> Self {
        let (id, command) = match text.split_once(':') {
            Some((id, command)) => (id, Some(command)),
            None => (text, None),
        };
        Self {
            id: id.parse().ok(),
            command,
        }
    }
}

// Whether the button confirms or cancels, and its question.
pub(in crate::bridge) fn confirmation_button(id: &str) -> Option<(bool, QuestionId<'_>)> {
    id.strip_prefix(CONFIRM)
        .map(|id| (true, QuestionId::parse(id)))
        .or_else(|| Some((false, QuestionId::parse(id.strip_prefix(CANCEL)?))))
}

pub(in crate::bridge) fn check_form(id: &str) -> Option<QuestionId<'_>> {
    Some(QuestionId::parse(id.strip_prefix(CHECK)?))
}

impl Core {
    // The question comes as the answer to the officer's command, or in place of a deferred one.
    pub(in crate::bridge) fn ask_to_confirm(
        &mut self,
        action: OfficerAction,
        question: guild::Question,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Some(id) = reply.asks() else {
            return vec![];
        };
        let command = action.definition.name;
        let buttons = vec![
            Button {
                id: format!("{CONFIRM}{id}:{command}"),
                label: action.confirm_label(),
                danger: true,
                emoji: None,
                disabled: false,
            },
            Button {
                id: format!("{CANCEL}{id}:{command}"),
                label: "Cancel",
                danger: false,
                emoji: None,
                disabled: false,
            },
        ];
        let card = Card {
            buttons,
            undivided_buttons: true,
            ..answer_card(question(&action), YELLOW)
        };
        self.moderation
            .confirmations
            .insert(id, (action, now + CONFIRM_TIMEOUT));
        self.ask_officer(reply, id, command, card)
            .into_iter()
            .collect()
    }

    pub(in crate::bridge) fn confirmation_pressed(
        &mut self,
        press: Press,
        confirmed: bool,
        question: QuestionId,
        now: Instant,
    ) -> Vec<Action> {
        let interaction = press.interaction;
        let update = |card| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::UpdateCard(card),
            }]
        };
        let confirmation = question
            .id
            .and_then(|id| Some((id, self.moderation.confirmations.remove(&id)?)));
        let Some((id, (request, expires))) = confirmation else {
            return update(self.expired_question(question.command));
        };
        let command = request.definition.name;
        if now >= expires {
            let mut actions = update(self.expired_question(Some(command)));
            actions.push(self.confirmation_expired(&request));
            return actions;
        }
        if !confirmed {
            let mut actions = update(request.cancelled());
            actions.push(request.audit(CANCELLED, YELLOW));
            return actions;
        }
        // The name of the account is not known, so nobody can type it.
        if matches!(request.work, Work::RemoveSavedLogin) {
            return self.pass_gates(request, Reply::NameCheck(interaction), now);
        }
        // A kick, a leave, or a logout cannot be undone from Discord, so the member types the name.
        let response = check_modal(format!("{CHECK}{id}:{command}"), &request);
        self.moderation.confirmations.insert(id, (request, expires));
        vec![Action::Respond {
            interaction,
            response,
        }]
    }

    pub(in crate::bridge) fn name_check_submitted(
        &mut self,
        submit: Press,
        question: QuestionId,
        now: Instant,
    ) -> Vec<Action> {
        let Press {
            interaction,
            values,
            ..
        } = submit;
        let value = values.first().map_or("", String::as_str);
        let asked = |id: &NonZeroU64| self.moderation.confirmations.contains_key(id);
        let Some(id) = question.id.filter(asked) else {
            return vec![Action::Respond {
                interaction,
                response: Response::UpdateCard(self.expired_question(question.command)),
            }];
        };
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
        let refuse = |core: &mut Core, text: &str| {
            let card = core.refusal(text);
            core.answer_officer(reply.clone(), card)
        };
        if now >= expires {
            let card = self.expired_question(Some(request.definition.name));
            let refused = self.answer_officer(reply, card);
            return refused
                .into_iter()
                .chain([self.confirmation_expired(&request)])
                .collect();
        }
        let check = guild::name_check(request.definition);
        if !value.trim().eq_ignore_ascii_case(&request.player) {
            let text = format!(
                "That is not the {}. Type **{}** to {}.",
                check.wrong,
                OutsideText::from(&request.player),
                check.action
            );
            let refused = refuse(self, &text);
            self.moderation.confirmations.insert(id, (request, expires));
            return refused.into_iter().collect();
        }
        if guild::of(request.definition).logs_out {
            return self.log_out(request, reply);
        }
        if !self.connections.minecraft() {
            let refused = refuse(self, NOT_CONNECTED);
            self.left_open(&request);
            return refused
                .into_iter()
                .chain([request.audit(NOT_CONNECTED, RED)])
                .collect();
        }
        self.pass_gates(request, reply, now)
    }

    // The login link goes to this reply too, so the admin can stay in their channel.
    fn log_out(&mut self, request: OfficerAction, reply: Reply) -> Vec<Action> {
        self.connections.plan_reconnect();
        self.connections.end_stop();
        self.connections.try_started();
        self.connections.outage = Outage::default();
        self.bridge_account.logged_out();
        let text = format!(
            "{HOURGLASS} Logging out **{}**. {}",
            OutsideText::from(&request.player),
            self.link_follows()
        );
        let card = answer_card(text, YELLOW);
        let (answer, reply) = self.answer_in_place(reply, card);
        self.logout_reply = Some((Logout::Account, reply));
        answer
            .into_iter()
            .chain([
                request.audit("Logged out. A new login starts.", GREEN),
                Action::Logout(Logout::Account),
            ])
            .collect()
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
            .filter_map(|id| {
                let (request, _) = self.moderation.confirmations.remove(&id)?;
                Some(self.confirmation_expired(&request))
            })
            .collect()
    }

    fn confirmation_expired(&mut self, request: &OfficerAction) -> Action {
        self.left_open(request);
        request.audit(EXPIRED, YELLOW)
    }
}

// The form that asks for the player's name before the action runs.
pub(in crate::bridge) fn check_modal(id: String, request: &OfficerAction) -> Response {
    let check = guild::name_check(request.definition);
    Response::Modal {
        id,
        title: check.title.into(),
        label: check.label.into(),
        description: format!("Type {} to {}.", request.player, check.action),
    }
}

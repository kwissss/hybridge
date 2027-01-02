use std::time::Instant;

use super::accounts::{LINK_CODE_BUTTON, UNLINK_BUTTON};
use super::ban_cards::ban_kick_button;
use super::commands::Level;
use super::commands::approvals::approval_button;
use super::commands::confirmations::{check_form, confirmation_button};
use super::commands::help::help_button;
use super::commands::invitation::invitation_button;
use super::competitions::auto_links::UndoAutoLink;
use super::competitions::cards::competition_button;
use super::full_standings::standings_button;
use super::guild_question::guild_button;
use super::join_cards::{accept_button, invite_button};
use super::join_denials::deny_button;
use super::link_message::link_message_button;
use super::link_notice::{NoticeButton, old_notice_button};
use super::panel::is_panel_control;
use super::profile_links::again_button;

use super::still_away::still_away_control;
use super::waitlist::{offer_button, sign_up_button};
use super::{Action, Core, Event, Interaction, Press, Requester, Response};

// The panel and each feature read the IDs of their own controls and forms, so the router asks
// the panel first and then each feature in turn.
impl Core {
    pub(super) fn pressed(&mut self, press: Press, now: Instant) -> Vec<Action> {
        let id = press.control.clone();
        if let Some(server) = press.server
            && is_panel_control(&id)
        {
            return self.panel_press(press, server, now);
        }
        // The form opens from a confirmation button, which passed the server check.
        if let Some(question) = check_form(&id) {
            return self.name_check_submitted(press, question, now);
        }
        if let Some(refusal) = self.refuse_other_server(press.server, &press.interaction) {
            return refusal;
        }
        if id == LINK_CODE_BUTTON {
            return self.start_link(
                press.user,
                &press.username,
                None,
                Requester::press(press.interaction),
                now,
            );
        }
        if id == UNLINK_BUTTON {
            let requester = Requester::press(press.interaction);
            return self.unlink(press.user, Level::Everyone, None, requester, now);
        }
        if let Some((fallback, uuid)) = again_button(&id) {
            return self.link_again_pressed(press, fallback, uuid, now);
        }
        if let Some(pressed) = NoticeButton::parse(&id) {
            return self.notice_pressed(press, pressed);
        }
        if let Some(member) = old_notice_button(&id) {
            return self.old_notice_pressed(press, member, now);
        }
        if let Some(control) = still_away_control(&id) {
            return self.still_away_pressed(press, control, now);
        }
        if let Some(player) = accept_button(&id) {
            return self.accept_pressed(press, player.into(), now);
        }
        if let Some(player) = deny_button(&id) {
            return self.deny_pressed(press, player, now);
        }
        if let Some(player) = invite_button(&id) {
            return self.join_invite_pressed(press, player.into(), now);
        }
        if let Some(inviter) = invitation_button(&id) {
            return self.invitation_pressed(press, inviter.into(), now);
        }
        if let Some(guild) = guild_button(&id) {
            return self.guild_confirm_pressed(press, guild, now);
        }
        if let Some(player) = ban_kick_button(&id) {
            return self.ban_kick_pressed(press, player, now);
        }
        if let Some(action) = sign_up_button(&id) {
            return self.waitlist_pressed(press, action, now);
        }
        if let Some(action) = link_message_button(&id) {
            return self.link_message_pressed(press, action, now);
        }
        if let Some(action) = offer_button(&id) {
            return self.offer_pressed(press, action, now);
        }
        if let Some((competition, action)) = competition_button(&id) {
            return self.competition_pressed(press, competition, action, now);
        }
        if let Some(undo) = UndoAutoLink::parse(&id) {
            return self.undo_auto_link(press, undo, now);
        }
        if let Some(pressed) = standings_button(&id) {
            return self.standings_pressed(press, pressed, now);
        }
        if let Some(turn) = help_button(&id) {
            return self.help_turned(press, turn, now);
        }
        if let Some((approved, request)) = approval_button(&id) {
            return self.approval_pressed(press, approved, request, now);
        }
        if let Some((confirmed, confirmation)) = confirmation_button(&id) {
            return self.confirmation_pressed(press, confirmed, confirmation, now);
        }
        vec![]
    }
}

// A press, a menu pick, or a form. /config opens a panel, which is no press.
pub(super) fn pressed(event: &Event) -> Option<Interaction> {
    match event {
        Event::Press(press) => Some(press.interaction.clone()),
        _ => None,
    }
}

// Discord shows "This interaction failed" under a press without an answer within 3 seconds,
// such as a button from an older build whose ID no feature reads.
pub(super) fn answer_unanswered(actions: &mut Vec<Action>, pressed: Option<Interaction>) {
    let Some(pressed) = pressed else {
        return;
    };
    let answered = actions.iter().any(|action| match action {
        Action::Respond { interaction, .. } | Action::PanelRespond { interaction, .. } => {
            interaction.id == pressed.id
        }
        _ => false,
    });
    if !answered {
        actions.push(Action::Respond {
            interaction: pressed,
            response: Response::Unchanged,
        });
    }
}

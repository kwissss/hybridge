use std::time::Instant;

use super::accounts::{LINK_CODE_BUTTON, UNLINK_BUTTON};
use super::auto_link::notice_button;
use super::commands::Level;
use super::commands::approvals::approval_button;
use super::commands::confirmations::{check_form, confirmation_button};
use super::commands::moderation::invitation_button;
use super::join_cards::accept_button;
use super::member_card::card_button;
use super::offers::offer_button;
use super::waitlist::sign_up_button;
use super::{Action, ButtonPress, Core, ModalSubmit};

// Each feature reads the IDs of its own buttons and forms, so the router asks each in turn.
impl Core {
    pub(super) fn button_pressed(&mut self, press: ButtonPress, now: Instant) -> Vec<Action> {
        let id = press.button.clone();
        if id == LINK_CODE_BUTTON {
            return self.start_link(press.user, press.interaction, now);
        }
        if id == UNLINK_BUTTON {
            return self.unlink(press.user, Level::Everyone, None, press.interaction, now);
        }
        if let Some(member) = notice_button(&id) {
            return self.notice_unlink_pressed(press, member, now);
        }
        if let Some(player) = accept_button(&id) {
            return self.accept_pressed(press, player.into(), now);
        }
        if let Some(inviter) = invitation_button(&id) {
            return self.invitation_pressed(press, inviter.into(), now);
        }
        if let Some(action) = sign_up_button(&id) {
            return self.waitlist_pressed(press, action, now);
        }
        if let Some(action) = offer_button(&id) {
            return self.offer_pressed(press, action, now);
        }
        if let Some((approved, request)) = approval_button(&id) {
            return self.approval_pressed(press, approved, request, now);
        }
        if let Some(action) = card_button(&id) {
            return self.member_button_pressed(press, action, now);
        }
        if let Some((confirmed, confirmation)) = confirmation_button(&id) {
            return self.confirmation_pressed(press, confirmed, confirmation, now);
        }
        vec![]
    }

    pub(super) fn modal_submitted(&mut self, submit: ModalSubmit, now: Instant) -> Vec<Action> {
        let id = submit.modal.clone();
        if let Some(action) = card_button(&id) {
            return self.member_form_submitted(submit, action, now);
        }
        if let Some(confirmation) = check_form(&id) {
            return self.name_check_submitted(submit, confirmation, now);
        }
        vec![]
    }
}

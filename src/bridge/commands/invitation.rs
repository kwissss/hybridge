use std::time::Instant;

use super::accept::accept_line;
use super::guild::{Credited, Guild, officer, plain};
use super::join::joined;
use super::{Definition, Level, PLAYER};
use crate::bridge::bridge_account::Accept;
use crate::bridge::cards::YELLOW;
use crate::bridge::chat_line::Invitation;
use crate::bridge::officer_actions::{Asker, Via};
use crate::bridge::{Action, AlertKind, Button, ButtonKind, Card, Core, Press};

const INVITATION_ACCEPT: &str = "invitation-accept:";

// What the Accept button of an invitation runs. It is no command, but it runs as an officer
// action, which takes a definition. Its name is the game line, which the audit entry shows.
const INVITATION: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "g accept",
        "Accept invitation",
        "Make the bridge account join the guild that invited it",
        &[PLAYER],
        Guild {
            credit: Credited::Nobody,
            done: Some("Invitation accepted"),
            changes_guild: false,
            ..plain("g accept", accept_line, joined)
        },
    )
};

// The invitation that the Accept button accepts, as `invitation_alert` writes it.
pub(in crate::bridge) fn invitation_button(id: &str) -> Option<&str> {
    id.strip_prefix(INVITATION_ACCEPT)
}

// Asks the admins, because only they know whether the guild is theirs.
pub(in crate::bridge) fn invitation_alert(invitation: &Invitation) -> Action {
    let text = format!(
        "**{}** invited the bridge account to join **{}**. Accept only if it's your guild.",
        invitation.inviter, invitation.guild
    );
    let button = Button {
        // Player names hold no colons, and the guild's name goes last. The button carries the
        // invitation, so its audit entry names it after a restart too.
        id: format!(
            "{INVITATION_ACCEPT}{}:{}:{}",
            invitation.accept_as,
            invitation.inviter.plain(),
            invitation.guild.plain()
        ),
        label: "Accept",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    };
    let card = Card {
        buttons: vec![button],
        ..Card::titled("Invitation", &text, YELLOW)
    };
    Action::alert(AlertKind::Invitation, card)
}

impl Core {
    // The invitation is in the log channel, which officers may read too.
    pub(in crate::bridge) fn invitation_pressed(
        &mut self,
        press: Press,
        button: String,
        now: Instant,
    ) -> Vec<Action> {
        let mut parts = button.splitn(3, ':');
        let invitation = Invitation {
            accept_as: parts.next().unwrap_or_default().into(),
            inviter: parts.next().unwrap_or_default().into(),
            guild: parts.next().unwrap_or_default().into(),
        };
        let Press {
            interaction,
            user,
            name,
            roles,
            manager,
            ..
        } = press;
        let asker = Asker {
            id: user,
            name,
            roles,
            via: Via::Panel { manager },
        };
        let refusal = "Only admins can accept an invitation.";
        // An Accept from before a join or a restart must not take a join request instead.
        let misplaced = self.bridge_account.may_accept(Accept::Invitation).err();
        let definition = &INVITATION;
        let refusals = (refusal, misplaced);
        let player = (invitation.accept_as.clone(), Some(invitation));
        self.accept(definition, asker, interaction, player, refusals, now)
    }
}

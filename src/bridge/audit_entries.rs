use std::time::SystemTime;

use super::cards::{GREEN, escaped, unix};
use super::commands::approvals::Approval;
use super::commands::{audit_entry, guild};
use super::officer_actions::{OfficerAction, Work};
use super::runner::Outcome;
use super::{Action, Card, CardHead, PlayerUuid};

// A moderation entry beside the player's head, with the player's UUID in the footer.
pub(super) fn moderation_entry(
    title: &str,
    text: &str,
    color: u32,
    player: Option<PlayerUuid>,
    facts: &[(&str, String)],
) -> Action {
    let footer = player.map(|uuid| uuid.to_string()).unwrap_or_default();
    let head = player.map(CardHead::Thumbnail);
    Action::audit(Card::entry(color, head, title, text, facts, &footer))
}

// The entry of a guild command that the bridge runs on its own, such as an auto-accept, which
// names no officer.
pub(super) fn own_entry(
    titles: (&str, &str),
    player: &str,
    uuid: Option<PlayerUuid>,
    reason: String,
    outcome: Outcome,
) -> Action {
    let (reply, color) = outcome.reply();
    let title = if color == GREEN { titles.1 } else { titles.0 };
    let facts = [("Player", escaped(player)), ("Reason", reason)];
    moderation_entry(title, &escaped(&reply), color, uuid, &facts)
}

impl OfficerAction {
    pub(super) fn audit(&self, reply: &str, color: u32) -> Action {
        self.entry(reply, color, None)
    }

    // A mute that worked shows when it ends.
    pub(super) fn entry(&self, reply: &str, color: u32, at: Option<SystemTime>) -> Action {
        let done = match self.work {
            Work::Ban { .. } => Some("Player banned"),
            _ => guild::of(self.definition).done,
        };
        let Some(done) = done else {
            let card = audit_entry(
                self.definition.title,
                self.officer.asker.id,
                &self.command,
                reply,
                color,
            );
            return Action::audit(card);
        };
        let title = if color == GREEN {
            done
        } else {
            self.definition.title
        };
        let mut facts = match &self.invitation {
            Some(invitation) => vec![
                ("Inviter", escaped(&invitation.inviter)),
                ("Guild", escaped(&invitation.guild)),
            ],
            None => vec![("Player", escaped(&self.player))],
        };
        facts.push(("By", format!("<@{}>", self.officer.asker.id)));
        if !self.reason.is_empty() {
            facts.push(("Reason", self.reason.clone()));
        }
        if let (Some(at), Some(length)) = (at.filter(|_| color == GREEN), self.length) {
            facts.push(("Until", format!("<t:{}:f>", unix(at + length))));
        }
        if let Work::Invite {
            rank: Some(rank), ..
        } = &self.work
        {
            facts.push(("Rank", rank.to_string()));
        }
        if let Approval::By(approver) = self.approval {
            facts.push(("Approved by", format!("<@{approver}>")));
        }
        let player = match self.invitation {
            Some(_) => None,
            None => self.player_uuid(),
        };
        moderation_entry(title, reply, color, player, &facts)
    }
}

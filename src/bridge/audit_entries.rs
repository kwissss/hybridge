use std::time::{Instant, SystemTime};

use super::cards::{GREEN, unix};
use super::commands::approvals::Approval;
use super::commands::{Definition, audit_entry, guild};
use super::discord_text::OutsideText;
use super::guild_commands::{EntryCommand, Outcome};
use super::officer_actions::{OfficerAction, Work};
use super::requester::Caller;
use super::{Action, Card, CardHead, Core, PlayerUuid};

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

// A guild command that the bridge runs on its own and only audits, such as an auto-accept, for
// a valid player.
pub(super) struct OwnAudited {
    pub(super) definition: &'static Definition,
    // The titles of the entry, and of a success.
    pub(super) titles: (&'static str, &'static str),
    pub(super) player: String,
    pub(super) uuid: Option<PlayerUuid>,
    // Whoever asked for it, if anyone did.
    pub(super) by: Option<Caller>,
    pub(super) reason: String,
}

impl EntryCommand for OwnAudited {
    fn definition(&self) -> &'static Definition {
        self.definition
    }

    fn player(&self) -> &str {
        &self.player
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        self.uuid
    }

    fn answered(self: Box<Self>, _: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        let (failed, done) = self.titles;
        let title = match outcome {
            Outcome::Answered(_) => done,
            _ => failed,
        };
        let (reply, color) = outcome.reply();
        let mut facts = vec![("Player", OutsideText::from(&self.player).to_string())];
        facts.extend(self.by.map(|by| ("By", by.to_string())));
        facts.push(("Reason", self.reason));
        vec![moderation_entry(
            title,
            &reply.to_string(),
            color,
            self.uuid,
            &facts,
        )]
    }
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
                &self.command.to_string(),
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
                (
                    "Inviter",
                    OutsideText::from(&invitation.inviter.name).to_string(),
                ),
                ("Guild", invitation.guild.to_string()),
            ],
            None => vec![("Player", OutsideText::from(&self.player).to_string())],
        };
        facts.push(("By", format!("<@{}>", self.officer.asker.id)));
        if !self.reason.is_empty() {
            facts.push(("Reason", OutsideText::from(&self.reason).to_string()));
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

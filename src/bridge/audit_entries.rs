use std::time::{Instant, SystemTime};

use super::cards::{GREEN, unix};
use super::chat_line::ClassifiedLine;
use super::commands::approvals::Approval;
use super::commands::{Definition, audit_entry, guild};
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::officer_actions::{OfficerAction, Work};
use super::runner::{GuildCommand, Outcome, entry_reply};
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
// a valid player. Its entry names no officer.
pub(super) struct OwnAudited {
    pub(super) definition: &'static Definition,
    pub(super) line: String,
    // The titles of the entry, and of a success.
    pub(super) titles: (&'static str, &'static str),
    pub(super) player: String,
    pub(super) uuid: Option<PlayerUuid>,
    pub(super) reason: String,
}

impl GuildCommand for OwnAudited {
    fn line(&self) -> String {
        self.line.clone()
    }

    fn kind(&self) -> &'static str {
        guild::of(self.definition).kind
    }

    fn read(
        &self,
        line: &ClassifiedLine,
        account: Option<&str>,
        own_join: bool,
    ) -> Option<Outcome> {
        entry_reply(self.definition, &self.player, line, account, own_join)
    }

    fn permission(&self) -> Option<GamePermission> {
        guild::of(self.definition).permission
    }

    fn answered(self: Box<Self>, _: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        let (reply, color) = outcome.reply();
        let (failed, done) = self.titles;
        let title = if color == GREEN { done } else { failed };
        let facts = [
            ("Player", OutsideText::from(&self.player).to_string()),
            ("Reason", self.reason),
        ];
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
                ("Inviter", invitation.inviter.to_string()),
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

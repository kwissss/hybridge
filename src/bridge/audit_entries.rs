use std::fmt::Display;
use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::accounts::Link;
use super::cards::{GREEN, RED, YELLOW, unix};
use super::commands::approvals::Approval;
use super::commands::guild::{self, Done};
use super::commands::{self, Definition, Kind};
use super::discord_text::OutsideText;
use super::guild_commands::{EntryCommand, Outcome};
use super::guild_ranks::GuildRanks;
use super::log_entry::LogEntry;
use super::mentions::mention;
use super::officer_actions::{OfficerAction, Work};
use super::typed_uuids::typed_uuid;
use super::{Action, Card, Core, Mark, PlayerUuid, Rank};

// A guild command or a ban as the log channel names it. As an `EntryCommand`, it is one that the
// bridge runs on its own and only audits, such as an auto-accept, for a valid player.
pub(super) struct CommandEntry {
    pub(super) definition: &'static Definition,
    pub(super) command: OutsideText,
    pub(super) player: String,
    pub(super) uuid: Option<PlayerUuid>,
    // The member or the feature, as Discord text.
    pub(super) by: String,
    approved_by: Option<NonZeroU64>,
    until: Option<SystemTime>,
    // Discord text. Only the entry of a success shows it.
    reason: String,
    rank: Option<Rank>,
}

impl CommandEntry {
    // For the command that would do the same, with the second argument that it takes, if any.
    pub(super) fn own(
        definition: &'static Definition,
        player: &str,
        second: &str,
        uuid: PlayerUuid,
        by: String,
        reason: String,
    ) -> Self {
        let arguments: Vec<String> = [player, second]
            .into_iter()
            .filter(|argument| !argument.is_empty())
            .map(String::from)
            .collect();
        Self {
            definition,
            command: commands::written(definition, &arguments).into(),
            player: player.into(),
            uuid: Some(uuid),
            by,
            approved_by: None,
            until: None,
            reason,
            rank: None,
        }
    }

    pub(super) fn outcome_entry(&self, outcome: Outcome, ranks: &GuildRanks) -> LogEntry {
        match outcome {
            Outcome::Answered(reply) => self.worked(&reply, ranks),
            refused => self.refused(&refused.reply().0.to_string()),
        }
    }

    fn worked(&self, reply: &str, ranks: &GuildRanks) -> LogEntry {
        let guild = guild::of(self.definition);
        let everyone = (guild.everyone)
            .filter(|_| self.uuid.is_none() && self.player.eq_ignore_ascii_case("everyone"));
        let player = OutsideText::from(&self.player);
        let entry = match &guild.done {
            Some(Done::Entry {
                header,
                icon,
                color,
            }) => match everyone {
                Some(header) => LogEntry::new(*icon, header, *color),
                None => LogEntry::new(*icon, header, *color)
                    .about(self.uuid)
                    .fact("Player", player),
            },
            Some(Done::RankChange) => match rank_change(reply, ranks) {
                Some((change, from, to)) => change.entry(self.uuid, player, from, to),
                None => return self.ran(reply),
            },
            None => return self.ran(reply),
        };
        let until = self.until.map(|until| format!("<t:{}:f>", unix(until)));
        entry
            .fact("By", &self.by)
            .fact_if("Approved by", self.approved_by.map(|by| format!("<@{by}>")))
            .fact_if("Until", until)
            .fact("Reason", &self.reason)
            .fact_if("Rank", self.rank.as_ref())
    }

    // For a command without a header of its own.
    fn ran(&self, answer: &str) -> LogEntry {
        ran(&self.command, &self.by).fact("Answer", OutsideText::from(answer))
    }

    // The reason is Discord text.
    fn refused(&self, reason: &str) -> LogEntry {
        refused(&self.command.to_string(), &self.by, reason).uuid(self.uuid)
    }

    fn with_command(&self, icon: Mark, header: &'static str, color: u32) -> LogEntry {
        LogEntry::new(icon, header, color)
            .uuid(self.uuid)
            .fact("Command", &self.command)
            .fact("By", &self.by)
    }
}

impl EntryCommand for CommandEntry {
    fn definition(&self) -> &'static Definition {
        self.definition
    }

    fn player(&self) -> &str {
        &self.player
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        self.uuid
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        let entry = self.outcome_entry(outcome, core.guild_ranks());
        vec![Action::audit(entry)]
    }
}

// The command and the reason are Discord text.
pub(super) fn refused(command: &str, by: &str, reason: &str) -> LogEntry {
    LogEntry::new(Mark::Error, "Command refused", RED)
        .fact("Command", command)
        .fact("By", by)
        .fact("Reason", reason)
}

pub(super) fn ran(command: &OutsideText, by: &str) -> LogEntry {
    LogEntry::new(Mark::PageCommands, "Command run", YELLOW)
        .fact("Command", command)
        .fact("By", by)
}

// A request that nobody can answer any more.
pub(super) fn request_expired(
    command: &OutsideText,
    officer: NonZeroU64,
    uuid: Option<PlayerUuid>,
    why: &str,
) -> Action {
    let entry = LogEntry::new(Mark::PageCommands, "Request expired", YELLOW)
        .uuid(uuid)
        .fact("Command", command)
        .fact("By", format!("<@{officer}>"))
        .fact("Reason", why);
    Action::audit(entry)
}

#[derive(Clone, Copy)]
pub(super) enum RankMove {
    Up,
    Down,
}

impl RankMove {
    pub(super) fn entry(
        self,
        uuid: Option<PlayerUuid>,
        player: impl Display,
        from: Rank,
        to: Rank,
    ) -> LogEntry {
        let (header, color) = match self {
            RankMove::Up => ("Member promoted", GREEN),
            RankMove::Down => ("Member demoted", RED),
        };
        LogEntry::new(Mark::PageAutoRanks, header, color)
            .about(uuid)
            .fact("Player", player)
            .fact("Before", from)
            .fact("After", to)
    }
}

// Reads `[VIP] Steve was promoted from Member to Officer`. A rank name can hold " to " too, so the
// guild's own ranks decide where the first one ends.
fn rank_change(reply: &str, ranks: &GuildRanks) -> Option<(RankMove, Rank, Rank)> {
    let (change, named) = match reply.split_once(" was promoted from ") {
        Some((_, named)) => (RankMove::Up, named),
        None => (RankMove::Down, reply.split_once(" was demoted from ")?.1),
    };
    let splits: Vec<(Rank, Rank)> = (named.match_indices(" to "))
        .map(|(at, word)| (named[..at].into(), named[at + word.len()..].into()))
        .collect();
    let known =
        |(from, to): &&(Rank, Rank)| ranks.place(from).is_some() && ranks.place(to).is_some();
    let (from, to) = splits.iter().find(known).or(splits.first())?.clone();
    Some((change, from, to))
}

// The argument of another command, such as the guild of /join, can have the name of a player.
fn names_player(definition: &Definition) -> bool {
    (definition.arguments.first())
        .is_some_and(|argument| matches!(argument.kind, Kind::Player | Kind::GuildMember))
}

impl OfficerAction {
    pub(super) fn logged_uuid(&self) -> Option<PlayerUuid> {
        (self.player_uuid().or(self.named)).filter(|_| names_player(self.definition))
    }

    fn log_entry(&self) -> CommandEntry {
        let officer = format!("<@{}>", self.officer.asker.id);
        CommandEntry {
            definition: self.definition,
            command: self.command.clone(),
            player: self.player.clone(),
            uuid: self.logged_uuid(),
            by: match self.of_purge {
                true => format!("Purge, started by {officer}"),
                false => officer,
            },
            approved_by: match self.approval {
                Approval::By(approver) => Some(approver),
                _ => None,
            },
            until: None,
            reason: OutsideText::from(&self.reason).to_string(),
            rank: match &self.work {
                Work::Invite { rank, .. } => rank.clone(),
                _ => None,
            },
        }
    }

    // The entry about the answer in the game, which came at this time. A mute that worked shows when
    // it ends.
    pub(super) fn outcome_entry(
        &self,
        outcome: Outcome,
        ranks: &GuildRanks,
        at: SystemTime,
    ) -> Action {
        if let (Some(invitation), Outcome::Answered(reply)) = (&self.invitation, &outcome) {
            let facts = [
                (
                    "Inviter",
                    OutsideText::from(&invitation.inviter.name).to_string(),
                ),
                ("Guild", invitation.guild.to_string()),
                ("By", format!("<@{}>", self.officer.asker.id)),
            ];
            let reply = OutsideText::from(reply).to_string();
            let title = "Invitation accepted";
            return Action::audit(Card::entry(GREEN, None, title, &reply, &facts, ""));
        }
        let entry = CommandEntry {
            until: self.length.map(|length| at + length),
            ..self.log_entry()
        };
        Action::audit(entry.outcome_entry(outcome, ranks))
    }

    // The reason is Discord text.
    pub(super) fn refused_entry(&self, reason: &str) -> Action {
        Action::audit(self.log_entry().refused(reason))
    }

    pub(super) fn ran_entry(&self, answer: &str) -> Action {
        Action::audit(self.log_entry().ran(answer))
    }

    pub(super) fn cancelled_entry(&self) -> Action {
        let entry = self.log_entry();
        Action::audit(entry.with_command(Mark::PageCommands, "Command cancelled", YELLOW))
    }

    pub(super) fn expired_entry(&self) -> Action {
        let entry = self.log_entry();
        Action::audit(entry.with_command(Mark::PageCommands, "Command expired", YELLOW))
    }

    pub(super) fn denied_entry(&self, by: NonZeroU64) -> Action {
        let entry = self.log_entry();
        let denied = entry
            .with_command(Mark::Error, "Request denied", RED)
            .fact("Denied by", format!("<@{by}>"))
            .fact("Reason", &entry.reason);
        Action::audit(denied)
    }
}

impl Core {
    // A command that stopped before it became an officer action. `player` is the UUID that the
    // command was given with the name, because the name can belong to another player by now.
    pub(super) fn refused_command(
        &self,
        definition: &Definition,
        arguments: &[String],
        player: Option<PlayerUuid>,
        by: NonZeroU64,
        reason: &str,
    ) -> Action {
        let escaped = |text: &str| OutsideText::from(text).to_string();
        let mut written = escaped(&commands::written(definition, arguments));
        // Discord shows an escaped mention as an ID, not as the name of the member.
        if let Some(first) = arguments.first()
            && let Some(member) = mention(first)
        {
            written = written.replacen(&escaped(first), &format!("<@{member}>"), 1);
        }
        let player = player.or_else(|| self.named_player_uuid(definition, arguments));
        Action::audit(refused(&written, &format!("<@{by}>"), reason).uuid(player))
    }

    pub(super) fn named_player_uuid(
        &self,
        definition: &Definition,
        arguments: &[String],
    ) -> Option<PlayerUuid> {
        let named = (arguments.first()).filter(|_| names_player(definition))?;
        if let Some(uuid) = typed_uuid(definition, arguments) {
            return Some(uuid);
        }
        match mention(named) {
            Some(member) => self.links.of_discord(member).map(|link| link.uuid),
            None if named.eq_ignore_ascii_case("everyone") => None,
            None => self.uuid_of(named),
        }
    }

    // `replaced` are the older links that the new one ended. An automatic link has a reason.
    pub(super) fn linked_entry(
        &self,
        link: &Link,
        replaced: &[Link],
        by: &str,
        reason: &str,
    ) -> Action {
        let replaced: Vec<String> = (replaced.iter())
            .map(|old| format!("{} (<@{}>)", self.link_name(old), old.discord))
            .collect();
        let entry = LogEntry::new(Mark::Link, "Account linked", GREEN)
            .about(Some(link.uuid))
            .fact("Player", self.link_name(link))
            .fact("Member", format!("<@{}>", link.discord))
            .fact("Replaces", replaced.join(", "))
            .fact("By", by)
            .fact("Reason", reason);
        Action::audit(entry)
    }
}

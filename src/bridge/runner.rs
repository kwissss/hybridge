use std::any::Any;
use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::audit_entries::own_entry;
use super::cards::{GREEN, RED, YELLOW};
use super::chat_line::{ChatLine, ClassifiedLine, MotdReply, Notification};
use super::commands::moderation::Credit;
use super::commands::{Definition, boop, guild, replies};
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::guild_reads::{Answer, Framed, GuildRead};
use super::officer_actions::OfficerAction;
use super::{Action, Core, PlayerUuid, Rank, Requester, motd};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const NO_ANSWER: &str = "Hypixel did not answer.";

// How a guild command in flight reads Hypixel's lines.
pub(super) enum Reader {
    // One reply, as the command's entry in guild.rs reads it.
    Reply {
        definition: &'static Definition,
        player: String,
    },
    // A MOTD line can hold a colon, so the reply is read without the colon rule for chat.
    Motd(MotdReply),
    // A boop, with the player as the member wrote the name.
    Boop(String),
}

impl Reader {
    pub(super) fn reply(definition: &'static Definition, player: &str) -> Self {
        Reader::Reply {
            definition,
            player: player.into(),
        }
    }

    fn read(
        &mut self,
        line: &ClassifiedLine,
        account: Option<&str>,
        own_join: bool,
    ) -> Option<Outcome> {
        match self {
            Reader::Reply { definition, player } => {
                let guild = guild::of(definition);
                let (reply, success) =
                    replies::answer(guild.succeeded, player, line, account, own_join)?;
                let forbidden = !success && replies::lacks_permission(&reply);
                let reply = (guild.explain)(player, reply);
                Some(match (success, forbidden) {
                    (true, _) => Outcome::Answered(reply),
                    (false, true) => Outcome::Forbidden(reply),
                    (false, false) => Outcome::Failed(reply),
                })
            }
            Reader::Motd(wanted) => motd::read_reply(*wanted, line),
            Reader::Boop(player) => boop::read(player, &line.text),
        }
    }

    // What the game line is, for the trace of its send.
    fn kind(&self) -> &'static str {
        match self {
            Reader::Reply { definition, .. } => guild::of(definition).kind,
            Reader::Motd(_) => "g motd",
            Reader::Boop(_) => "boop",
        }
    }

    // The guild permission that the game line needs, which Hypixel's refusal shows the bridge
    // account's rank lacks.
    fn permission(&self) -> Option<GamePermission> {
        match self {
            Reader::Reply { definition, .. } => guild::of(definition).permission,
            Reader::Motd(_) => Some(GamePermission::ModifyMotd),
            Reader::Boop(_) => None,
        }
    }
}

// What the owner of a guild command in flight gets once.
pub(super) enum Outcome {
    // Hypixel's reply, in Hybridge's words where the guild.rs entry has its own.
    Answered(String),
    // Hypixel's rejection.
    Failed(String),
    // Hypixel's refusal for a guild permission that the bridge account's rank lacks.
    Forbidden(String),
    NoAnswer,
}

impl Outcome {
    // The reply as an audit entry shows it, with its color.
    pub(super) fn reply(self) -> (OutsideText, u32) {
        match self {
            Outcome::Answered(reply) => (reply.into(), GREEN),
            Outcome::Failed(reply) | Outcome::Forbidden(reply) => (reply.into(), RED),
            Outcome::NoAnswer => (NO_ANSWER.into(), YELLOW),
        }
    }
}

// Who gets the outcome of a guild command in flight.
pub(super) enum Owner {
    // An officer's command, whose outcome edits the officer's response.
    Officer(OfficerAction),
    Purge(OfficerAction),
    // A guild command that the bridge runs on its own and only audits, such as an auto-accept,
    // with the titles of its audit entry, and of a success.
    Audit {
        titles: (&'static str, &'static str),
        player: String,
        uuid: Option<PlayerUuid>,
        reason: String,
    },
    // The rank of an officer's invite, once the player joined.
    InviteRank {
        player: String,
        uuid: PlayerUuid,
        officer: NonZeroU64,
        rank: Rank,
    },
    // The invite of a waitlist offer.
    Offer {
        player: String,
        member: NonZeroU64,
    },
    // The oldest step of the MOTD save, which keeps the steps.
    MotdStep,
    Boop(Requester),
}

impl Owner {
    // The guild notification of the same line names the officer instead of the bridge account.
    fn credit(&self, outcome: &Outcome) -> Option<Credit> {
        match (self, outcome) {
            (Owner::Officer(request) | Owner::Purge(request), Outcome::Answered(_)) => {
                request.credit()
            }
            _ => None,
        }
    }
}

struct Entry {
    line: String,
    work: Work,
    // Set once the line goes out, so time in the send queue does not count.
    sent: Option<Instant>,
}

// What a guild command in flight waits for.
enum Work {
    // One reply for the owner, which other lines and the reply itself also take their usual way.
    Command {
        reader: Reader,
        owner: Box<Owner>,
        outcome: Option<Outcome>,
    },
    // A guild read's answer, which goes nowhere else.
    Read {
        read: Box<dyn GuildRead>,
        framed: Framed,
    },
}

impl Work {
    // Some(true) once the line ended the wait.
    fn read(
        &mut self,
        line: &ClassifiedLine,
        account: Option<&str>,
        own_join: bool,
    ) -> Option<bool> {
        match self {
            Work::Command {
                reader, outcome, ..
            } => {
                *outcome = Some(reader.read(line, account, own_join)?);
                Some(true)
            }
            Work::Read { read, framed } => framed.read(read.as_ref(), line),
        }
    }

    fn swallows(&self) -> bool {
        matches!(self, Work::Read { .. })
    }

    // A wait that ran out leaves no outcome.
    fn settled(self) -> Settled {
        match self {
            Work::Command {
                reader,
                owner,
                outcome,
            } => Settled::Command {
                permission: reader.permission(),
                owner,
                outcome: outcome.unwrap_or(Outcome::NoAnswer),
            },
            Work::Read { read, framed } => Settled::Read(read, framed.answer()),
        }
    }
}

enum Settled {
    Command {
        owner: Box<Owner>,
        // The guild permission that a refusal shows the bridge account's rank lacks.
        permission: Option<GamePermission>,
        outcome: Outcome,
    },
    Read(Box<dyn GuildRead>, Option<Answer>),
}

// Hypixel answers guild commands in order, so a line goes to the first command that went out
// and takes it.
#[derive(Default)]
pub(super) struct Runner {
    entries: VecDeque<Entry>,
}

struct Taken {
    // With the time that the line went out.
    settled: Option<(Instant, Settled)>,
    used_up: bool,
}

impl Runner {
    pub(super) fn sent(&mut self, line: &str, now: Instant) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.sent.is_none() && entry.line == line)
        {
            entry.sent = Some(now);
        }
    }

    fn read(
        &mut self,
        line: &ClassifiedLine,
        account: Option<&str>,
        own_join: bool,
    ) -> Option<Taken> {
        let (index, sent, done) = self
            .entries
            .iter_mut()
            .enumerate()
            .filter(|(_, entry)| line.may_answer() || !entry.work.swallows())
            .find_map(|(index, entry)| {
                let sent = entry.sent?;
                Some((index, sent, entry.work.read(line, account, own_join)?))
            })?;
        let used_up = self.entries[index].work.swallows();
        let settled = done.then(|| {
            let entry = self.entries.remove(index).expect("the entry read the line");
            (sent, entry.work.settled())
        });
        Some(Taken { settled, used_up })
    }

    // With the time that each line went out.
    fn expired(&mut self, now: Instant) -> Vec<(Instant, Settled)> {
        let (late, waiting): (VecDeque<Entry>, _) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| entry.sent.is_some_and(|sent| now >= sent + REPLY_TIMEOUT));
        self.entries = waiting;
        late.into_iter()
            .filter_map(|entry| Some((entry.sent?, entry.work.settled())))
            .collect()
    }

    fn push(&mut self, line: String, work: Work) {
        self.entries.push_back(Entry {
            line,
            work,
            sent: None,
        });
    }

    // Ahead of the lines that wait, so its reply comes before theirs.
    fn push_first(&mut self, line: String, work: Work) {
        let unsent = (self.entries.iter())
            .position(|entry| entry.sent.is_none())
            .unwrap_or(self.entries.len());
        let entry = Entry {
            line,
            work,
            sent: None,
        };
        self.entries.insert(unsent, entry);
    }
}

fn guild_read(read: impl GuildRead) -> Work {
    Work::Read {
        read: Box::new(read),
        framed: Framed::default(),
    }
}

impl Core {
    // The line goes out through the send queue, and its owner gets one outcome.
    pub(super) fn run_in_game(&mut self, line: String, reader: Reader, owner: Owner) {
        self.send_queue.push(reader.kind(), line.clone());
        let work = Work::Command {
            reader,
            owner: Box::new(owner),
            outcome: None,
        };
        self.runner.push(line, work);
    }

    pub(super) fn read_in_game(&mut self, read: impl GuildRead) {
        let line = read.line();
        self.send_queue.push(read.kind(), line.clone());
        self.runner.push(line, guild_read(read));
    }

    // Ahead of the lines that wait, so its answer comes before theirs.
    pub(super) fn read_first(&mut self, read: impl GuildRead) {
        let line = read.line();
        self.send_queue.push_first(read.kind(), &line);
        self.runner.push_first(line, guild_read(read));
    }

    // A read of this kind that has not answered yet, which a new request can join.
    pub(super) fn read_in_flight<R: GuildRead>(&mut self) -> Option<&mut R> {
        self.runner
            .entries
            .iter_mut()
            .find_map(|entry| match &mut entry.work {
                Work::Read { read, .. } => (read.as_mut() as &mut dyn Any).downcast_mut(),
                Work::Command { .. } => None,
            })
    }

    // A guild command that the bridge runs on its own, for a valid player.
    pub(super) fn run_on_own(
        &mut self,
        definition: &'static Definition,
        player: &str,
        second: &str,
        owner: Owner,
    ) {
        let line = self.guild_line(definition, player, second);
        self.run_in_game(line, Reader::reply(definition, player), owner);
    }

    // None when no guild command in flight takes the line.
    pub(super) fn in_flight_line(
        &mut self,
        line: &ClassifiedLine,
        now: Instant,
    ) -> Option<Vec<Action>> {
        let own_join = matches!(
            &line.chat,
            Some(ChatLine::GuildNotification {
                kind: Notification::JoinedGuild,
                player: Some(player),
                ..
            }) if self.bridge_account_named(player)
        );
        let taken = self.runner.read(
            line,
            self.bridge_account.name().map(OutsideText::plain),
            own_join,
        )?;
        let (sent, settled) = taken.settled.unzip();
        let (mut actions, credit) = match settled {
            Some(Settled::Command {
                owner,
                permission,
                outcome,
            }) => {
                let credit = owner.credit(&outcome);
                if let (Some(permission), Outcome::Forbidden(_)) = (permission, &outcome) {
                    self.forbidden_in_game(permission, now);
                }
                (self.answer_owner(*owner, outcome, now), credit)
            }
            Some(settled) => (self.settle(settled, now), None),
            None => (vec![], None),
        };
        self.trace.ended.extend(sent);
        if !taken.used_up {
            actions.extend(self.chat_line(line.clone(), credit, now));
        }
        Some(actions)
    }

    pub(super) fn in_flight_expired(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for (sent, settled) in self.runner.expired(now) {
            actions.extend(self.settle(settled, now));
            self.trace.ended.push(sent);
        }
        actions
    }

    fn settle(&mut self, settled: Settled, now: Instant) -> Vec<Action> {
        match settled {
            Settled::Command { owner, outcome, .. } => self.answer_owner(*owner, outcome, now),
            Settled::Read(read, answer) => read.answered(self, answer, now),
        }
    }

    fn answer_owner(&mut self, owner: Owner, outcome: Outcome, now: Instant) -> Vec<Action> {
        match owner {
            Owner::Officer(request) => {
                let saved = self.keep_invite(&request, &outcome, now);
                let (reply, card, audit) = request.answered(outcome, self.wall_time(now));
                let answer = reply.and_then(|reply| self.answer_officer(reply, card));
                answer.into_iter().chain([audit]).chain(saved).collect()
            }
            Owner::Purge(kick) => self.purge_answered(kick, outcome, now),
            Owner::Audit {
                titles,
                player,
                uuid,
                reason,
            } => vec![own_entry(titles, &player, uuid, reason, outcome)],
            Owner::InviteRank {
                player,
                uuid,
                officer,
                rank,
            } => vec![super::invites::invite_rank_audit(
                player, uuid, officer, &rank, outcome,
            )],
            Owner::Offer { player, member } => self.invite_answered(member, &player, outcome),
            Owner::MotdStep => self.motd_step_answered(outcome),
            Owner::Boop(requester) => self.boop_answered(requester, outcome, now),
        }
    }
}

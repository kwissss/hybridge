use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::chat_line::{ChatLine, ClassifiedLine, Notification};
use super::commands::moderation::Credit;
use super::commands::{Definition, guild, replies};
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::guild_reads::{Answer, Framed, GuildRead};
use super::{Action, Core};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const NO_ANSWER: &str = "Hypixel did not answer.";

// A guild command in flight that waits for one reply to its game line, such as a kick, a boop,
// or a MOTD step. It knows how it reads Hypixel's reply, the guild permission that a refusal
// shows is missing, and what its outcome feeds. Its reply and other lines also take their usual
// way.
pub(super) trait GuildCommand: Send + 'static {
    // What the game line is, for the trace of its send, such as `g kick`.
    fn kind(&self) -> &'static str;

    // None when the line is not the reply.
    fn read(&self, line: &ReplyLine) -> Option<Outcome>;

    // The guild permission that the game line needs, which Hypixel's refusal shows the bridge
    // account's rank lacks.
    fn permission(&self) -> Option<GamePermission> {
        None
    }

    // The guild notification of the same line names the officer instead of the bridge account.
    fn credit(&self, _outcome: &Outcome) -> Option<Credit> {
        None
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action>;
}

// A chat line as a guild command in flight reads it for its reply.
pub(super) struct ReplyLine<'a> {
    pub(super) line: &'a ClassifiedLine,
    // The bridge account's name, which a reply names when the account did it.
    pub(super) account: Option<&'a str>,
    // The line is the guild's join line of the bridge account, by the player's UUID.
    pub(super) own_join: bool,
}

// A guild command of an entry in guild.rs, which gives its kind, how it reads Hypixel's one
// reply, and the guild permission that its game line needs.
pub(super) trait EntryCommand: Send + 'static {
    fn definition(&self) -> &'static Definition;

    // The player as the game line names them.
    fn player(&self) -> &str;

    fn credit(&self, _outcome: &Outcome) -> Option<Credit> {
        None
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action>;
}

impl<T: EntryCommand> GuildCommand for T {
    fn kind(&self) -> &'static str {
        guild::of(self.definition()).kind
    }

    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        let guild = guild::of(self.definition());
        let player = self.player();
        let (reply, success) = replies::answer(guild.succeeded, player, line)?;
        let forbidden = !success && replies::lacks_permission(&reply);
        let reply = (guild.explain)(player, reply);
        Some(match (success, forbidden) {
            (true, _) => Outcome::Answered(reply),
            (false, true) => Outcome::Forbidden(reply),
            (false, false) => Outcome::Failed(reply),
        })
    }

    fn permission(&self) -> Option<GamePermission> {
        guild::of(self.definition()).permission
    }

    fn credit(&self, outcome: &Outcome) -> Option<Credit> {
        EntryCommand::credit(self, outcome)
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        EntryCommand::answered(self, core, outcome, now)
    }
}

// What a guild command in flight gets once.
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

struct Entry {
    line: String,
    work: Work,
    // Set once the line goes out, so time in the send queue does not count.
    sent: Option<Instant>,
}

// What a guild command in flight waits for.
enum Work {
    // One reply, which other lines and the reply itself also take their usual way.
    Command {
        command: Box<dyn GuildCommand>,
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
    fn read(&mut self, line: &ReplyLine) -> Option<bool> {
        match self {
            Work::Command { command, outcome } => {
                *outcome = Some(command.read(line)?);
                Some(true)
            }
            Work::Read { read, framed } => framed.read(read.as_ref(), line.line),
        }
    }

    fn swallows(&self) -> bool {
        matches!(self, Work::Read { .. })
    }

    // A wait that ran out leaves no outcome.
    fn settled(self) -> Settled {
        match self {
            Work::Command { command, outcome } => {
                Settled::Command(command, outcome.unwrap_or(Outcome::NoAnswer))
            }
            Work::Read { read, framed } => Settled::Read(read, framed.answer()),
        }
    }
}

enum Settled {
    Command(Box<dyn GuildCommand>, Outcome),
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

    fn read(&mut self, line: &ReplyLine) -> Option<Taken> {
        let (index, sent, done) = self
            .entries
            .iter_mut()
            .enumerate()
            .filter(|(_, entry)| line.line.may_answer() || !entry.work.swallows())
            .find_map(|(index, entry)| {
                let sent = entry.sent?;
                Some((index, sent, entry.work.read(line)?))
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
    // The line goes out through the send queue, and the command's kind gets one outcome.
    pub(super) fn run_in_game(&mut self, line: String, command: impl GuildCommand) {
        self.send_queue.push(command.kind(), line.clone());
        let work = Work::Command {
            command: Box::new(command),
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
        let taken = self.runner.read(&ReplyLine {
            line,
            account: self.bridge_account.name().map(OutsideText::plain),
            own_join,
        })?;
        let (sent, settled) = taken.settled.unzip();
        let (mut actions, credit) = match settled {
            Some(Settled::Command(command, outcome)) => {
                let credit = command.credit(&outcome);
                if let (Some(permission), Outcome::Forbidden(_)) = (command.permission(), &outcome)
                {
                    self.forbidden_in_game(permission, now);
                }
                (command.answered(self, outcome, now), credit)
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
            Settled::Command(command, outcome) => command.answered(self, outcome, now),
            Settled::Read(read, answer) => read.answered(self, answer, now),
        }
    }
}

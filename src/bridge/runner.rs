use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::chat_line::{ChatLine, ClassifiedLine, Notification};
use super::commands::guild::{LineError, Reply};
use super::commands::moderation::Credit;
use super::commands::{Definition, guild, replies};
use super::connection::NOT_CONNECTED;
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::guild_reads::{Framed, GuildRead};
use super::in_game::GameLine;
use super::send_queue::LineId;
use super::{Action, Core};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const NO_ANSWER: &str = "Hypixel did not answer.";
pub(super) const STOPPED: &str = "The bridge stopped before Hypixel answered.";
const TOOK_TOO_LONG: &str = "The bridge took too long to send it. Try again.";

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

    // The plain words for Hypixel's refusal of a repeated message. None for a line that sends no
    // message.
    fn repeat_refusal(&self) -> Option<&'static str> {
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

// A guild command of a definition with a `Guild`, which gives its kind, how it reads Hypixel's one
// reply, and the guild permission that its game line needs.
pub(super) trait EntryCommand: Send + 'static {
    fn definition(&self) -> &'static Definition;

    // The player as the game line names them.
    fn player(&self) -> &str;

    // Whether a reply of Hypixel's shows that the command worked.
    fn succeeded(&self, reply: &Reply) -> bool {
        (guild::of(self.definition()).succeeded)(reply)
    }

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
        let (reply, success) = replies::answer(|reply| self.succeeded(reply), player, line)?;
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
    // Hypixel's reply, in Hybridge's words where the command's `Guild` has its own.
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

pub(super) struct Entry {
    // The line, which the send queue keeps until it goes out.
    queued: LineId,
    work: Work,
    // Set once the line goes out, so time in the send queue does not count.
    sent: Option<WentOut>,
    // Hypixel refused the line for speed once, or the command was withdrawn after its line went
    // out, so the next refusal for speed fails it.
    retried: bool,
}

// A line that went out, which the entry keeps for a second try.
struct WentOut {
    at: Instant,
    line: GameLine,
    // When the send queue first got the line, which a second try keeps.
    written: Option<Instant>,
}

impl Entry {
    fn sent_at(&self) -> Option<Instant> {
        self.sent.as_ref().map(|sent| sent.at)
    }

    pub(super) fn fail(self, core: &mut Core, reason: &str, now: Instant) -> Vec<Action> {
        core.trace.ended.extend(self.sent_at());
        self.work.fail_with(core, reason, now)
    }
}

// A guild command's line that goes again.
pub(super) struct Retry {
    pub(super) kind: &'static str,
    pub(super) line: GameLine,
    pub(super) written: Option<Instant>,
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
    fn kind(&self) -> &'static str {
        match self {
            Work::Command { command, .. } => command.kind(),
            Work::Read { read, .. } => read.kind(),
        }
    }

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

    // A guild read keeps what it read so far.
    fn fail(mut self, reason: &str) -> Self {
        if let Work::Command { outcome, .. } = &mut self {
            *outcome = Some(Outcome::Failed(reason.into()));
        }
        self
    }

    fn repeat_refusal(&self) -> Option<&'static str> {
        match self {
            Work::Command { command, .. } => command.repeat_refusal(),
            Work::Read { .. } => None,
        }
    }

    fn swallows(&self) -> bool {
        matches!(self, Work::Read { .. })
    }

    // Whether the entry fails once its line waited too long. A read that only feeds the bridge
    // waits for the connection instead.
    fn asked(&self) -> bool {
        match self {
            Work::Command { .. } => true,
            Work::Read { read, .. } => read.asked(),
        }
    }

    // A read that only feeds the bridge takes what it read so far, as when its wait runs out.
    fn fail_with(self, core: &mut Core, reason: &str, now: Instant) -> Vec<Action> {
        match self {
            Work::Read { read, .. } if read.asked() => read.failed(core, reason, now),
            work => work.fail(reason).settle(core, now).0,
        }
    }

    // With the credit for the line that settled a command. A wait that ran out leaves no
    // outcome.
    fn settle(self, core: &mut Core, now: Instant) -> (Vec<Action>, Option<Credit>) {
        match self {
            Work::Command { command, outcome } => {
                let outcome = outcome.unwrap_or(Outcome::NoAnswer);
                let credit = command.credit(&outcome);
                if let (Some(permission), Outcome::Forbidden(_)) = (command.permission(), &outcome)
                {
                    core.forbidden_in_game(permission, now);
                }
                (command.answered(core, outcome, now), credit)
            }
            Work::Read { read, framed } => (read.answered(core, framed.answer(), now), None),
        }
    }
}

// Hypixel answers guild commands in order, so a line goes to the first command that went out
// and takes it.
#[derive(Default)]
pub(super) struct Runner {
    entries: VecDeque<Entry>,
    // When the last line of each kind went out.
    last_sent: HashMap<&'static str, Instant>,
}

struct Taken {
    // With the time that the line went out.
    settled: Option<(Instant, Work)>,
    used_up: bool,
}

impl Runner {
    // A line that the runner does not know, such as a raw line, has no entry.
    pub(super) fn sent(
        &mut self,
        queued: LineId,
        line: GameLine,
        written: Option<Instant>,
        now: Instant,
    ) {
        if let Some(entry) = (self.entries.iter_mut()).find(|entry| entry.queued == queued) {
            entry.sent = Some(WentOut {
                at: now,
                line,
                written,
            });
            self.last_sent.insert(entry.work.kind(), now);
        }
    }

    // Whether a line of this kind waits to go out, or went out less than `gap` ago.
    pub(super) fn waits_or_went_out_within(&self, kind: &str, gap: Duration, now: Instant) -> bool {
        (self.entries.iter()).any(|entry| entry.sent.is_none() && entry.work.kind() == kind)
            || (self.last_sent.get(kind)).is_some_and(|&sent| now < sent + gap)
    }

    fn read(&mut self, line: &ReplyLine) -> Option<Taken> {
        let (index, sent, done) = self
            .entries
            .iter_mut()
            .enumerate()
            .filter(|(_, entry)| line.line.may_answer() || !entry.work.swallows())
            .find_map(|(index, entry)| {
                let sent = entry.sent_at()?;
                Some((index, sent, entry.work.read(line)?))
            })?;
        let used_up = self.entries[index].work.swallows();
        let settled = done.then(|| {
            let entry = self.entries.remove(index).expect("the entry read the line");
            (sent, entry.work)
        });
        Some(Taken { settled, used_up })
    }

    // With the time that each line went out.
    fn expired(&mut self, now: Instant) -> Vec<(Instant, Work)> {
        let (late, waiting): (VecDeque<Entry>, _) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| (entry.sent_at()).is_some_and(|sent| now >= sent + REPLY_TIMEOUT));
        self.entries = waiting;
        late.into_iter()
            .filter_map(|entry| Some((entry.sent_at()?, entry.work)))
            .collect()
    }

    // The guild commands and the reads that someone waits for, whose lines did not go out.
    fn unsent_asked(&mut self, lines: &[LineId]) -> VecDeque<Entry> {
        let (unsent, rest) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| {
                entry.sent.is_none() && entry.work.asked() && lines.contains(&entry.queued)
            });
        self.entries = rest;
        unsent
    }

    fn push(&mut self, queued: LineId, work: Work) {
        self.entries.push_back(Entry {
            queued,
            work,
            sent: None,
            retried: false,
        });
    }

    // Ahead of the lines that wait, so its reply comes before theirs.
    fn push_first(&mut self, queued: LineId, work: Work) {
        self.insert_unsent(Entry {
            queued,
            work,
            sent: None,
            retried: false,
        });
    }

    fn insert_unsent(&mut self, entry: Entry) {
        let unsent = (self.entries.iter())
            .position(|entry| entry.sent.is_none())
            .unwrap_or(self.entries.len());
        self.entries.insert(unsent, entry);
    }

    // Oldest first, with the time that each line went out.
    pub(super) fn went_out(&self) -> impl Iterator<Item = (LineId, Instant)> {
        (self.entries.iter()).filter_map(|entry| Some((entry.queued, entry.sent_at()?)))
    }

    // Whether the command's line waits to go out or has no answer yet.
    pub(super) fn in_flight(&self, queued: LineId) -> bool {
        (self.entries.iter()).any(|entry| entry.queued == queued)
    }

    pub(super) fn waits_to_go_out(&self, queued: LineId) -> bool {
        (self.entries.iter()).any(|entry| entry.queued == queued && entry.sent.is_none())
    }

    // The oldest command in flight that sends a message, and whose answer can still come, with
    // its words for the refusal of a repeat.
    pub(super) fn take_repeated(
        &mut self,
        waits: impl Fn(Instant) -> bool,
    ) -> Option<(Entry, &'static str)> {
        let (index, text) = (self.entries.iter().enumerate()).find_map(|(index, entry)| {
            entry.sent_at().filter(|&sent| waits(sent))?;
            Some((index, entry.work.repeat_refusal()?))
        })?;
        Some((self.entries.remove(index)?, text))
    }

    pub(super) fn take(&mut self, queued: LineId) -> Option<Entry> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.queued == queued)?;
        self.entries.remove(index)
    }

    // The line goes again after the lines that went before it. None when it went twice already.
    pub(super) fn retry(&mut self, queued: LineId) -> Option<Retry> {
        let index = (self.entries.iter())
            .position(|entry| entry.queued == queued && entry.sent.is_some() && !entry.retried)?;
        let mut entry = self.entries.remove(index)?;
        let WentOut { line, written, .. } = entry.sent.take()?;
        entry.retried = true;
        let retry = Retry {
            kind: entry.work.kind(),
            line,
            written,
        };
        self.insert_unsent(entry);
        Some(retry)
    }
}

fn guild_read(read: impl GuildRead) -> Work {
    Work::Read {
        read: Box::new(read),
        framed: Framed::default(),
    }
}

impl Core {
    // The line goes out through the send queue, and the command's kind gets one outcome, unless
    // `withdraw` takes the line back.
    pub(super) fn run_in_game(&mut self, line: GameLine, command: impl GuildCommand) -> LineId {
        let queued = self.send_queue.push_command(command.kind(), line);
        let work = Work::Command {
            command: Box::new(command),
            outcome: None,
        };
        self.runner.push(queued, work);
        queued
    }

    // The command gets no outcome while its line waits. A line that went out still gets its
    // answer, but a refusal for speed does not send it again.
    pub(super) fn withdraw(&mut self, queued: LineId) {
        let mut entries = self.runner.entries.iter_mut();
        match entries.find(|entry| entry.queued == queued) {
            Some(entry) if entry.sent.is_some() => entry.retried = true,
            _ => {
                self.runner.take(queued);
                self.send_queue.remove(queued);
            }
        }
    }

    // Without a line, nothing goes into the game, and the command fails at once with the reason.
    pub(super) fn run_or_fail(
        &mut self,
        line: Result<GameLine, LineError>,
        command: impl GuildCommand,
        now: Instant,
    ) -> Vec<Action> {
        match line {
            Ok(line) => {
                self.run_in_game(line, command);
                vec![]
            }
            Err(error) => {
                let outcome = Outcome::Failed(error.text().into());
                Box::new(command).answered(self, outcome, now)
            }
        }
    }

    pub(super) fn read_in_game(&mut self, read: impl GuildRead) {
        let queued = self.send_queue.push_command(read.kind(), read.line());
        self.runner.push(queued, guild_read(read));
    }

    // Ahead of the lines that wait, so its answer comes before theirs.
    pub(super) fn read_first(&mut self, read: impl GuildRead) {
        let queued = (self.send_queue).push_command_first(read.kind(), read.line());
        self.runner.push_first(queued, guild_read(read));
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
            Some(work) => work.settle(self, now),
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
        for (sent, work) in self.runner.expired(now) {
            actions.extend(work.settle(self, now).0);
            self.trace.ended.push(sent);
        }
        actions
    }

    // Hypixel answers none of them, sent or not.
    pub(super) fn in_flight_stopped(&mut self, now: Instant) -> Vec<Action> {
        let entries = std::mem::take(&mut self.runner.entries);
        self.fail_in_flight(entries, STOPPED, now)
    }

    // A command whose line waited too long could run when its officer gave up or did it by hand.
    // A command that went out gets its own timeout.
    pub(super) fn in_flight_late(&mut self, now: Instant) -> Vec<Action> {
        let late = self.send_queue.late(now);
        let reason = self.late_reason();
        let mut actions = Vec::new();
        for entry in self.runner.unsent_asked(&late) {
            self.send_queue.remove(entry.queued);
            actions.extend(entry.fail(self, reason, now));
        }
        actions
    }

    pub(super) fn late_reason(&self) -> &'static str {
        if self.connections.minecraft() {
            TOOK_TOO_LONG
        } else {
            NOT_CONNECTED
        }
    }

    fn fail_in_flight(
        &mut self,
        entries: VecDeque<Entry>,
        reason: &str,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for entry in entries {
            let sent = entry.sent_at();
            actions.extend(entry.work.fail(reason).settle(self, now).0);
            self.trace.ended.extend(sent);
        }
        actions
    }
}

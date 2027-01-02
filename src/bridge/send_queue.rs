use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::game_answers::AfterLine;
use super::in_game::GameLine;
use super::late_answers::{LateAnswers, UnansweredLine};
use super::lost_messages::{LostReplies, Origin, refusal_reply};
pub(super) use super::queued_line::LineId;
use super::queued_line::{GUILD_CHAT_TOGGLE, Line, Sort};
use super::repeat_endings::RepeatEndings;
use super::{Action, Chat, Core, LostReason, Mark, ReactionEmoji, Rejection, SentLine};

// Hypixel publishes no rate limit. Measured live for a VIP+ account: commands go through 0.25 s
// apart and are refused at about 8 in a second, and about 10 chat lines in 2.5 s are refused as
// spam, while 20 chat lines 0.5 s apart all went through.
pub const SEND_INTERVAL: Duration = Duration::from_millis(500);

// Hypixel can take more than SEND_INTERVAL to answer a chat line, and it drops some lines with no
// answer at all.
const ANSWER_WAIT: Duration = Duration::from_secs(4);

// Hypixel drops lines of guild chat for a moment after a login, also while the account is still in
// the lobby. Measured live over 13 logins: 12 lost no line that went out later than 1.3 s after
// the login, and one lost lines up to 3.45 s after it. Guild commands got their answers.
const LOGIN_HOLD: Duration = Duration::from_secs(2);

// The last send, unless the runner took its line. An echo or a rejection belongs to it. After a
// chat line, the next line waits for one of them, so that the answer cannot land on the next line.
struct InFlight {
    line: Line,
    sent: Instant,
    answer_due: Option<Instant>,
}

pub(super) struct Sent {
    id: LineId,
    pub(super) kind: &'static str,
    pub(super) line: GameLine,
    // An online line on its first try, whose text the core sets now. A second try keeps it.
    new_probe: bool,
    pub(super) written: Option<Instant>,
}

pub(super) struct Rejected {
    pub(super) actions: Vec<Action>,
}

// Lines for the game, one per SEND_INTERVAL, with the Discord messages that wait for them.
#[derive(Default)]
pub(super) struct SendQueue {
    pub(super) lines: VecDeque<Line>,
    // Nobody waits for a reaction line, so each one goes after all the other lines. One that goes
    // again is among the other lines.
    pub(super) reaction_lines: VecDeque<Line>,
    last_send: Option<Instant>,
    // No chat line goes out before it.
    chat_from: Option<Instant>,
    in_flight: Option<InFlight>,
    late_answers: LateAnswers,
    lost_replies: LostReplies,
    repeat_endings: RepeatEndings,
    // The time of the event that the core handles, which names that event.
    pub(super) event: Option<Instant>,
    pub(super) next_id: u64,
    // What follows the lines that the queue is done with, which the core takes.
    after_lines: Vec<AfterLine>,
}

impl SendQueue {
    pub(super) fn event(&mut self, now: Instant) {
        self.event = Some(now);
    }

    // What follows a line that never goes out, because the account cannot speak.
    pub(super) fn skip_line(&mut self, after: AfterLine) {
        self.after_lines.push(after);
    }

    pub(super) fn after_lines(&mut self) -> Vec<AfterLine> {
        std::mem::take(&mut self.after_lines)
    }

    // No chat line but a reaction line waits ahead of the probe.
    pub(super) fn probe_waits_first(&self) -> bool {
        (self.lines.iter())
            .find(|line| line.sort.is_chat() && line.reaction.is_none())
            .is_some_and(|line| line.sort == Sort::Probe)
    }

    pub(super) fn probe_waits_last(&self) -> bool {
        (self.lines.iter())
            .rfind(|line| line.reaction.is_none())
            .is_some_and(|line| line.sort == Sort::Probe)
    }

    // A message in parts counts once.
    pub(super) fn messages(&self) -> usize {
        self.lines
            .iter()
            .filter(|line| line.origin.is_some() && line.last_part)
            .count()
    }

    // A chat line that Hypixel did not answer in time failed like a rejected one.
    pub(super) fn unanswered(&mut self, now: Instant, error: ReactionEmoji) -> Vec<Action> {
        let Some(InFlight { line, sent, .. }) = self
            .in_flight
            .take_if(|sent| sent.answer_due.is_some_and(|due| now >= due))
        else {
            return Vec::new();
        };
        self.late_answers.remember(UnansweredLine {
            text: line.text.clone(),
            origin: line.origin,
            last_part: line.last_part,
            error,
            sent,
            given_up: now,
        });
        // A lost message and a reaction line have log lines of their own.
        let own = line.origin.is_none() && line.reaction.is_none();
        let unanswered = own.then_some(Action::LineUnanswered { kind: line.kind });
        let mut actions: Vec<Action> = unanswered.into_iter().collect();
        actions.extend(self.lose_line(line, LostReason::NoAnswer, error, now));
        actions
    }

    // Hypixel answers no line of a lost connection. The next login brings an online line of its own,
    // which shows whether guild chat is still off, so no toggle goes out before it.
    pub(super) fn connection_lost(&mut self, error: ReactionEmoji, now: Instant) -> Vec<Action> {
        self.late_answers.clear();
        (self.lines).retain(|line| line.kind != GUILD_CHAT_TOGGLE && line.sort != Sort::Probe);
        let Some(InFlight { line, .. }) = self.in_flight.take_if(|sent| sent.answer_due.is_some())
        else {
            return Vec::new();
        };
        self.lose_line(line, LostReason::Disconnected, error, now)
    }

    pub(super) fn late(&self, now: Instant) -> Vec<LineId> {
        let late = self.lines.iter().filter(|line| line.late(now));
        late.map(|line| line.id).collect()
    }

    // The parts of a message were queued together, so they are late together.
    pub(super) fn drop_late_chat(&mut self, now: Instant, error: ReactionEmoji) -> Vec<Action> {
        let is_late = |line: &Line| line.sort == Sort::Chat && line.late(now);
        let mut late = VecDeque::new();
        for lines in [&mut self.lines, &mut self.reaction_lines] {
            let (gone, kept): (VecDeque<Line>, _) =
                std::mem::take(lines).into_iter().partition(is_late);
            *lines = kept;
            late.extend(gone);
        }
        self.unsent(late, LostReason::TooOld, error, now)
    }

    // The message was too old when it came, so no line of it waits in the queue.
    pub(super) fn came_too_late(
        &mut self,
        origin: Origin,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let reason = LostReason::TooOld;
        (self.lost_replies).lost(origin, reason, reason.reply(), error, now)
    }

    pub(super) fn logged_in(&mut self, now: Instant) {
        self.chat_from = Some(now + LOGIN_HOLD);
    }

    fn take_next(&mut self, commands_held: bool, waiting: &[LineId], now: Instant) -> Option<Line> {
        let chat_held = self.chat_from.is_some_and(|from| now < from);
        let next = (self.lines.iter()).position(|line| match line.sort {
            Sort::Chat | Sort::Probe => !chat_held,
            Sort::Command | Sort::Other => !commands_held && !waiting.contains(&line.id),
            Sort::Move => true,
        });
        if let Some(next) = next {
            return self.lines.remove(next);
        }
        if chat_held {
            return None;
        }
        self.reaction_lines.pop_front()
    }

    // The lines in `waiting` stay, and the others pass them.
    pub(super) fn next(
        &mut self,
        commands_held: bool,
        waiting: &[LineId],
        now: Instant,
    ) -> Option<Sent> {
        if self
            .last_send
            .is_some_and(|last| now.duration_since(last) < SEND_INTERVAL)
            || self.chat_line_in_flight()
        {
            return None;
        }
        let mut line = self.take_next(commands_held, waiting, now)?;
        line.went_out = true;
        self.last_send = Some(now);
        let answer_due = line.sort.is_chat().then_some(now + ANSWER_WAIT);
        let sent = Sent {
            id: line.id,
            kind: line.kind,
            line: line.text.clone(),
            new_probe: line.sort == Sort::Probe && !line.retried,
            written: line.written,
        };
        self.in_flight = (line.sort != Sort::Command).then_some(InFlight {
            line,
            sent: now,
            answer_due,
        });
        Some(sent)
    }

    pub(super) fn other_line_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    pub(super) fn chat_line_in_flight(&self) -> bool {
        (self.in_flight.as_ref()).is_some_and(|sent| sent.answer_due.is_some())
    }

    fn set_text_in_flight(&mut self, text: GameLine) {
        if let Some(sent) = &mut self.in_flight {
            sent.line.text = text;
        }
    }

    // Hypixel answers in order, so a guild command that went out longer than the answer wait ago
    // got its answer, read or not, once a later line went out.
    pub(super) fn may_get_answer(&self, sent: Instant, now: Instant) -> bool {
        now < sent + ANSWER_WAIT || self.last_send.is_none_or(|last| last <= sent)
    }

    // The line in flight goes again first, once, and a second refusal fails it.
    pub(super) fn line_refused_for_speed(
        &mut self,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let Some(InFlight { mut line, .. }) = self.in_flight.take() else {
            return Vec::new();
        };
        if line.retried {
            return self.lose_line(line, LostReason::TooFast, error, now);
        }
        line.retried = true;
        self.push_front(line);
        Vec::new()
    }

    // The bridge account's own line came back from the game.
    pub(super) fn delivered(&mut self, chat: Chat, text: &str, now: Instant) -> Vec<Action> {
        let shown = GameLine::in_chat(chat, text);
        let of_line_in_flight =
            (self.in_flight.as_ref()).is_some_and(|sent| sent.line.text.sent() == shown);
        if !of_line_in_flight && let Some(actions) = self.late_answers.answered(&shown, now) {
            return actions;
        }
        // Hypixel can change a text, so a line that matches none is the answer to the line in
        // flight.
        let Some(InFlight { line, .. }) = self.in_flight.take() else {
            return Vec::new();
        };
        let shown = line.reaction_done(None, now);
        self.after_lines.extend(line.after);
        let relayed = (line.origin).and_then(|origin| origin.relayed(line.last_part));
        relayed.into_iter().chain(shown).collect()
    }

    // The rest of a rejected message is dropped. A repeated reply goes again once, and so does a
    // repeated part of a message, which the parts after it follow.
    pub(super) fn rejected(
        &mut self,
        rejection: Rejection,
        error: ReactionEmoji,
        now: Instant,
    ) -> Rejected {
        let Some(InFlight { mut line, .. }) = self.in_flight.take() else {
            return Rejected {
                actions: Vec::new(),
            };
        };
        let repeat = rejection == Rejection::Repeat;
        if repeat
            && line.goes_again
            && let Some(with_ending) = self.repeat_endings.with_ending(&line)
        {
            let repeat = Line {
                origin: line.origin,
                last_part: line.last_part,
                after: line.after.take(),
                reaction: line.reaction.take(),
                written: line.written,
                age: line.age,
                went_out: true,
                ..self.line(line.kind, line.sort, with_ending)
            };
            self.push_front(repeat);
            return Rejected {
                actions: Vec::new(),
            };
        }
        let reason = if repeat {
            LostReason::Repeat
        } else {
            LostReason::Refused
        };
        Rejected {
            actions: self.lose_line_with(line, reason, refusal_reply(rejection), error, now),
        }
    }

    fn lose_line(
        &mut self,
        line: Line,
        reason: LostReason,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        self.lose_line_with(line, reason, reason.reply(), error, now)
    }

    // The rest of a failed message never goes. A reaction line that is lost gets no error mark.
    fn lose_line_with(
        &mut self,
        line: Line,
        reason: LostReason,
        reply: Option<&'static str>,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let reaction = line.reaction_done(Some(reason), now);
        self.after_lines.extend(line.after);
        let Some(origin) = line.origin else {
            return reaction.into_iter().collect();
        };
        self.lines.retain(|line| line.origin != Some(origin));
        self.lost_replies.lost(origin, reason, reply, error, now)
    }

    // Queued messages never reach the game, so their senders learn it. A message whose last line is
    // on its way does not count as lost, because nobody knows whether it arrives.
    pub(super) fn drop_all(&mut self, error: ReactionEmoji, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Some(InFlight { line, .. }) = &mut self.in_flight {
            self.after_lines.extend(line.after.take());
            // Each reaction line gets one outcome, and no later answer brings it.
            actions.extend(line.reaction_done(Some(LostReason::Stopping), now));
            line.reaction = None;
        }
        let mut queued = std::mem::take(&mut self.lines);
        queued.append(&mut self.reaction_lines);
        actions.extend(self.unsent(queued, LostReason::Stopping, error, now));
        actions
    }

    // No reaction line goes out from now on, and none gets an outcome.
    pub(super) fn drop_reaction_lines(&mut self) {
        self.reaction_lines.clear();
        self.lines.retain(|line| line.reaction.is_none());
        // Hypixel can still show or refuse the line on its way.
        if let Some(InFlight { line, .. }) = &mut self.in_flight
            && line.reaction.take().is_some()
        {
            line.goes_again = false;
            line.retried = true;
        }
    }

    // The queue forgets the Discord messages that were deleted, so no later answer marks one.
    pub(super) fn drop_deleted(&mut self, messages: &[NonZeroU64]) {
        let deleted = |origin: &Origin| messages.contains(&origin.message.message);
        (self.lines).retain(|line| !line.origin.as_ref().is_some_and(deleted));
        self.late_answers.forget_origins(deleted);
        // Hypixel can still show or refuse the line on its way.
        if let Some(InFlight { line, .. }) = &mut self.in_flight
            && line.origin.take_if(|origin| deleted(origin)).is_some()
        {
            line.goes_again = false;
            line.retried = true;
        }
    }

    pub(super) fn has(&self, id: LineId) -> bool {
        self.lines.iter().any(|line| line.id == id)
    }

    pub(super) fn remove(&mut self, id: LineId) {
        self.lines.retain(|line| line.id != id);
    }

    // A message in parts is lost once.
    fn unsent(
        &mut self,
        lines: VecDeque<Line>,
        reason: LostReason,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let mut origins: Vec<Origin> = Vec::new();
        let mut actions = Vec::new();
        for line in lines {
            actions.extend(line.reaction_done(Some(reason), now));
            self.after_lines.extend(match line.after {
                Some(AfterLine::Competition(id, _)) if !line.went_out => {
                    Some(AfterLine::CompetitionUnsent(id))
                }
                after => after,
            });
            if let Some(origin) = line.origin
                && !origins.contains(&origin)
            {
                origins.push(origin);
            }
        }
        // An earlier part can still wait for its answer, which must not lose the message again.
        if let Some(sent) = &mut self.in_flight {
            sent.line.origin.take_if(|origin| origins.contains(origin));
        }
        for origin in origins {
            let reply = reason.reply();
            actions.extend(self.lost_replies.lost(origin, reason, reply, error, now));
        }
        actions
    }
}

impl Core {
    pub(super) fn send_next(&mut self, now: Instant) -> Vec<Action> {
        let error = self.mark_reaction(Mark::Error);
        let mut actions = self.send_queue.unanswered(now, error);
        actions.extend(self.in_flight_late(now));
        actions.extend(self.in_flight_unconfirmed(now));
        actions.extend(self.send_queue.drop_late_chat(now, error));
        actions.extend(self.after_lines(now));
        if !self.connections.minecraft() || self.login_language.waits() {
            return actions;
        }
        let commands_held = self.message_privacy.holds_commands();
        let waiting = self.guild_lines_waiting();
        let Some(mut sent) = self.send_queue.next(commands_held, &waiting, now) else {
            return actions;
        };
        let mut version_save = None;
        if sent.new_probe {
            (sent.line, version_save) = self.online_line_sent();
            self.send_queue.set_text_in_flight(sent.line.clone());
        }
        self.raw_lines.sent(sent.id, now);
        self.message_privacy.sent(sent.id, now);
        self.trace.sent = Some(SentLine {
            kind: sent.kind,
            // Only when an earlier event queued the line.
            queued: sent.written.filter(|&written| written != now),
        });
        actions.push(Action::SendInGame(sent.line.sent()));
        self.runner.sent(sent.id, sent.line, sent.written, now);
        actions.extend(version_save);
        actions
    }
}

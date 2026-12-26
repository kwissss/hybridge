use std::time::Instant;

use super::chat_line::ClassifiedLine;
use super::{Action, Core, Mark, Rejection};

const COMMANDS_TOO_FAST: &str = "Hypixel got commands too fast. Try again in a few seconds.";
const MESSAGES_TOO_FAST: &str = "Hypixel got messages too fast. Try again in a few seconds.";

// Hypixel's refusals that can belong to a guild command in flight, whatever its kind reads.
impl Core {
    // Hypixel answers in order, so the refusal belongs to the oldest guild command that waits for
    // its answer, or else to the last line, unless that is the line of a finished guild command.
    pub(super) fn refused_for_speed(
        &mut self,
        rejection: Rejection,
        line: ClassifiedLine,
        now: Instant,
    ) -> Vec<Action> {
        let command = (self.runner.went_out())
            .find(|&(_, sent)| self.send_queue.may_get_answer(sent, now))
            .map(|(command, _)| command);
        let Some(command) = command else {
            if !self.send_queue.other_line_in_flight() {
                return self.unhandled.came(line, now).into_iter().collect();
            }
            let error = self.mark_reaction(Mark::Error);
            let mut actions = self.send_queue.line_refused_for_speed(error, now);
            actions.extend(self.answer_posts(now));
            return actions;
        };
        if let Some(retry) = self.runner.retry(command) {
            self.send_queue.retry_command(command, retry);
            return Vec::new();
        }
        self.send_queue.forget(command);
        let Some(entry) = self.runner.take(command) else {
            return Vec::new();
        };
        // The command's own kind may not read a refusal, such as `g online`, so the refusal
        // fails it here, and no later command takes it.
        let reason = match rejection {
            Rejection::Spam => MESSAGES_TOO_FAST,
            _ => COMMANDS_TOO_FAST,
        };
        entry.fail(self, reason, now)
    }

    // None when the refusal belongs to no command in flight, so that a chat line can take it.
    pub(super) fn in_flight_repeated(&mut self, now: Instant) -> Option<Vec<Action>> {
        let queue = &self.send_queue;
        let (entry, text) = (self.runner).take_repeated(|sent| queue.may_get_answer(sent, now))?;
        Some(entry.fail(self, text, now))
    }
}

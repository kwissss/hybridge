use std::time::Instant;

use super::send_queue::LineId;
use super::{Action, Core, Rejection};

const COMMANDS_TOO_FAST: &str = "Hypixel got commands too fast. Try again in a few seconds.";
const MESSAGES_TOO_FAST: &str = "Hypixel got messages too fast. Try again in a few seconds.";

// Hypixel's refusals of a line that fail the guild command in flight, whatever its kind reads.
impl Core {
    // The command's own kind may not read a refusal, such as `g online`, so the refusal fails it
    // here, and no later command takes it.
    pub(super) fn in_flight_refused_twice(
        &mut self,
        queued: LineId,
        rejection: Rejection,
        now: Instant,
    ) -> Vec<Action> {
        let Some(entry) = self.runner.take(queued) else {
            return Vec::new();
        };
        self.trace.ended.extend(entry.sent);
        let reason = match rejection {
            Rejection::Spam => MESSAGES_TOO_FAST,
            _ => COMMANDS_TOO_FAST,
        };
        entry.work.fail_with(self, reason, now)
    }

    // None when the refusal belongs to no command in flight, so that a chat line can take it.
    pub(super) fn in_flight_repeated(&mut self, now: Instant) -> Option<Vec<Action>> {
        let queue = &self.send_queue;
        let (entry, text) = (self.runner).take_repeated(|sent| queue.may_get_answer(sent, now))?;
        self.trace.ended.extend(entry.sent);
        Some(entry.work.fail_with(self, text, now))
    }
}

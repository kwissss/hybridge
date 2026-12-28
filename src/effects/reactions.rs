use tracing::info;

use crate::bridge::{ReactionLineOutcome, SeenReaction};
use crate::instruments::{Instruments, chat_name, reaction_outcome};

// tracing leaves a field with the value None out of the line.
pub(super) fn seen(instruments: &Instruments, seen: &SeenReaction) {
    info!(
        chat = chat_name(seen.chat),
        message_id = %seen.message,
        result = seen.result.name(),
        message_age_ms = seen.message_age.as_millis() as u64,
        newer_lines = seen.newer_lines,
        since_first_ms = seen.since_first.map(|since| since.as_millis() as u64),
        "a member reacted to a player's line"
    );
    instruments.reaction(seen.chat, seen.result);
}

pub(super) fn line_done(instruments: &Instruments, done: &ReactionLineOutcome) {
    info!(
        chat = chat_name(done.chat),
        message_id = %done.message,
        outcome = reaction_outcome(done.lost),
        reactions = done.reactions,
        second_try = done.second_try,
        since_first_ms = done.since_first.as_millis() as u64,
        "the send queue is done with a reaction line"
    );
    instruments.reaction_line(done);
}

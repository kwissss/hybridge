use std::time::Duration;

use tracing::{info, warn};

use crate::bridge::{LostMessage, MessageRef};
use crate::instruments::{Instruments, chat_name};

pub(super) fn message_lost(instruments: &Instruments, lost: &LostMessage) {
    info!(
        reason = lost.reason.name(),
        chat = chat_name(lost.chat),
        message_id = %lost.message.message,
        "gave up on a Discord message for the game"
    );
    instruments.lost(lost.chat, lost.reason);
}

pub(super) fn answered_late(message: MessageRef, after: Duration) {
    info!(
        message_id = %message.message,
        after_ms = after.as_millis() as u64,
        "the game showed a Discord message late"
    );
}

pub(super) fn unanswered(kind: &'static str) {
    warn!(kind, "Hypixel did not answer a line of the bridge");
}

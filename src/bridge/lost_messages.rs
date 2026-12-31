use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Action, Chat, MessageRef, ReactionEmoji, Rejection, small_lines};

// A member gets one reply in this time, so a lost connection does not fill the chat.
const REPLY_EVERY: Duration = Duration::from_secs(60);

// The Discord message that a line is a part of, its author, and the chat that it goes to.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Origin {
    pub(super) message: MessageRef,
    pub(super) member: NonZeroU64,
    pub(super) chat: Chat,
}

impl Origin {
    // The game showed a line of the message. The message counts once, with its last part. When the
    // bridge gave up on an earlier part, the parts after it never went, so the message stays lost.
    pub(super) fn relayed(self, last_part: bool) -> Option<Action> {
        last_part.then_some(Action::RelayedToGame(self.chat))
    }
}

// The members who got a reply to a lost message, with the time of the reply.
#[derive(Default)]
pub(super) struct LostReplies(HashMap<NonZeroU64, Instant>);

impl LostReplies {
    pub(super) fn lost(
        &mut self,
        origin: Origin,
        reason: LostReason,
        reply: Option<&'static str>,
        error: ReactionEmoji,
        now: Instant,
    ) -> Vec<Action> {
        let Origin {
            message,
            member,
            chat,
        } = origin;
        let lost = LostMessage {
            message,
            chat,
            reason,
        };
        let mut actions = vec![message.react(error), Action::MessageLost(lost)];
        if let Some(text) = reply
            && self.due(member, now)
        {
            actions.push(message.reply(small_lines(&[format!("-# {text}")])));
        }
        actions
    }

    fn due(&mut self, member: NonZeroU64, now: Instant) -> bool {
        (self.0).retain(|_, at| now.saturating_duration_since(*at) < REPLY_EVERY);
        match self.0.entry(member) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(now);
                true
            }
        }
    }
}

// A Discord message that the bridge gave up on. When only Hypixel's answer is missing, the game can
// still show it. A message that a mute or a ban of its author keeps out is no lost message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LostMessage {
    pub message: MessageRef,
    pub chat: Chat,
    pub reason: LostReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LostReason {
    Repeat,
    // Hypixel refused a line for speed twice.
    TooFast,
    Refused,
    NoAnswer,
    TooOld,
    // The connection to Hypixel was lost while a line was on its way.
    Disconnected,
    Stopping,
}

impl LostReason {
    // The names label a metric and log lines, so a new name breaks dashboards and alerts.
    pub fn name(self) -> &'static str {
        match self {
            LostReason::Repeat => "repeat",
            LostReason::TooFast => "too_fast",
            LostReason::Refused => "refused",
            LostReason::NoAnswer => "no_answer",
            LostReason::TooOld => "too_old",
            LostReason::Disconnected => "disconnected",
            LostReason::Stopping => "stopping",
        }
    }

    // The text for the author. The game can still show a message that got no answer, so that one
    // has none.
    pub(super) fn reply(self) -> Option<&'static str> {
        match self {
            // Hypixel's own text for it.
            LostReason::Repeat => Some("You cannot say the same message twice!"),
            LostReason::Refused => Some("Hypixel refused this message, so the game didn't get it."),
            LostReason::TooFast => Some(
                "Too many messages at once, so the game didn't get this one. Send it again in a moment.",
            ),
            LostReason::TooOld => {
                Some("This message waited too long, so the game didn't get it. Send it again.")
            }
            LostReason::Disconnected => {
                Some("The connection to Hypixel was lost, so the game may not have this message.")
            }
            LostReason::NoAnswer | LostReason::Stopping => None,
        }
    }
}

// The text for the author of a message that Hypixel refused.
pub(super) fn refusal_reply(rejection: Rejection) -> Option<&'static str> {
    match rejection {
        Rejection::Advertising => Some(
            "Hypixel took this message for advertising, so the game didn't get it. Leave out links and server names.",
        ),
        Rejection::Blocked => Some(
            "Hypixel's chat filter blocked this message, so the game didn't get it. Try other words.",
        ),
        Rejection::NoOfficerChat => Some(
            "The bridge account can't write in officer chat. Give its guild rank the Officer Chat permission.",
        ),
        Rejection::Repeat => LostReason::Repeat.reply(),
        _ => LostReason::Refused.reply(),
    }
}

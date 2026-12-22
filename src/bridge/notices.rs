use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::ChannelPermission::ReadMessageHistory;
use super::cards::{small_lines, unix};
use super::head_emojis::{HEAD_GAP, made};
use super::{Action, Core, Mark, MessageRef};

pub(super) const ONLINE: &str = "Bridge is online.";
pub(super) const OFFLINE: &str = "Bridge is offline.";
pub(super) const RECONNECTING: &str = "The bridge is reconnecting.";

// Discord limits the edits of a message older than an hour (error 30046).
const EDITABLE: Duration = Duration::from_secs(3600);

// The newest message of a channel. It has a text only when it is a card of the bot.
#[derive(Debug, Clone, PartialEq)]
pub struct NewestMessage {
    pub message: NonZeroU64,
    pub text: Option<String>,
}

impl Core {
    // The online notice first looks for the offline notice, which the bridge can have posted
    // before a restart.
    pub(super) fn notice(&mut self, text: &'static str, now: Instant) -> Vec<Action> {
        self.connections.noticed(text);
        let Some(channel) = self.settings.guild_channel() else {
            return vec![];
        };
        if text == ONLINE
            && self.access().can_post(channel)
            && self.access().has_in(channel, ReadMessageHistory)
        {
            return vec![Action::ReadNewestMessage { channel }];
        }
        self.post_card(channel, small_lines(&[self.notice_line(text, now)]))
    }

    pub(super) fn newest_message_read(
        &self,
        channel: NonZeroU64,
        newest: Option<NewestMessage>,
        now: Instant,
    ) -> Vec<Action> {
        // The connection was lost again meanwhile, and that has a notice of its own.
        if !self.connections.ready() {
            return vec![];
        }
        let online = self.notice_line(ONLINE, now);
        let down = newest.and_then(|newest| {
            let line = newest.text.filter(|text| is_down_notice(text))?;
            let age = self.wall_time(now).duration_since(made(newest.message));
            // An error is a clock behind Discord's, so the message is new.
            let old = age.is_ok_and(|age| age >= EDITABLE);
            (!old).then_some((newest.message, line))
        });
        match down {
            Some((message, line)) => vec![Action::EditMessage {
                message: MessageRef { channel, message },
                card: small_lines(&[line, online]),
                enabled: true,
            }],
            None => self.post_card(channel, small_lines(&[online])),
        }
    }

    fn notice_line(&self, text: &str, now: Instant) -> String {
        let time = unix(self.wall_time(now));
        let mark = match text {
            ONLINE => self.mark(Mark::Online) + HEAD_GAP,
            OFFLINE => self.mark(Mark::Offline) + HEAD_GAP,
            _ => String::new(),
        };
        format!("-# <t:{time}:t>{HEAD_GAP}{mark}{text}")
    }
}

// A notice that already got its online line has two lines.
fn is_down_notice(text: &str) -> bool {
    text.starts_with("-# <t:")
        && !text.contains('\n')
        && [OFFLINE, RECONNECTING]
            .iter()
            .any(|down| text.ends_with(down))
}

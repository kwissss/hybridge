use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::posts::Owner;
use super::{Action, Card, Core, MessageRef, PlayerUuid, Post, PostTag};

// A newer notice of the same player replaces one younger than this.
const REPLACES: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoginNotices {
    On,
    // One post takes the notices by edits, which do not mark the channel unread.
    Grouped,
    Off,
    // Each player's notice deletes their previous one from the last hour.
    Latest,
}

// "Steve joined." with the name in bold.
pub(super) fn login_text(player: &str, text: &str) -> String {
    let rest = text.strip_prefix(player).unwrap_or(text);
    format!("**{}**{rest}", OutsideText::from(player))
}

#[derive(Default)]
pub(super) struct LoginNoticeState {
    // By UUID, the player's newest notice.
    newest: HashMap<PlayerUuid, PostTag>,
    notices: HashMap<PostTag, Notice>,
}

struct Notice {
    at: Instant,
    // None until Discord names the post's message.
    message: Option<MessageRef>,
    // A newer notice replaced it before Discord named its message.
    replaced: bool,
}

impl Core {
    // The tag goes to login_notice_found once the lookup of the player answers.
    pub(super) fn login_notice(
        &mut self,
        channel: NonZeroU64,
        card: Card,
        now: Instant,
    ) -> (PostTag, Vec<Action>) {
        let state = &mut self.login_notices;
        state
            .notices
            .retain(|_, notice| now.duration_since(notice.at) < REPLACES);
        let notices = &state.notices;
        state.newest.retain(|_, tag| notices.contains_key(tag));
        let post = Post::Card { channel, card };
        let (tag, post) = self.posts.post(Owner::LoginNotice, post);
        let notice = Notice {
            at: now,
            message: None,
            replaced: false,
        };
        self.login_notices.notices.insert(tag, notice);
        (tag, self.post_where_allowed(channel, post))
    }

    // A player whom Mojang cannot name keeps every notice.
    pub(super) fn login_notice_found(
        &mut self,
        tag: PostTag,
        at: Instant,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        let state = &mut self.login_notices;
        let Ok(player) = found else {
            state.notices.remove(&tag);
            return vec![];
        };
        let Some(previous) = state.newest.insert(player.uuid, tag) else {
            return vec![];
        };
        let Some(notice) = state.notices.get_mut(&previous) else {
            return vec![];
        };
        if at.duration_since(notice.at) >= REPLACES {
            state.notices.remove(&previous);
            return vec![];
        }
        match notice.message {
            Some(message) => {
                state.notices.remove(&previous);
                self.forget_blank_mark(previous, message);
                vec![Action::DeleteMessage { message }]
            }
            None => {
                notice.replaced = true;
                vec![]
            }
        }
    }

    pub(super) fn login_notice_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let notices = &mut self.login_notices.notices;
        let Some(notice) = notices.get_mut(&tag) else {
            return vec![];
        };
        match message {
            Some(message) if notice.replaced => {
                notices.remove(&tag);
                self.forget_blank_mark(tag, message);
                vec![Action::DeleteMessage { message }]
            }
            Some(message) => {
                notice.message = Some(message);
                vec![]
            }
            None => {
                notices.remove(&tag);
                vec![]
            }
        }
    }
}

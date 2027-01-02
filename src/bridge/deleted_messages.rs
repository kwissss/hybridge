use std::num::NonZeroU64;
use std::time::Instant;

use super::link_message::LinkMessage;
use super::waitlist::Waitlist;
use super::{Action, Core, MessageRef};

impl Core {
    // Discord sends the delete of each message that the bot can see, so most belong to no feature.
    pub(super) fn messages_deleted(
        &mut self,
        messages: &[NonZeroU64],
        now: Instant,
    ) -> Vec<Action> {
        self.send_queue.drop_deleted(messages);
        self.join_cards_deleted(messages);
        self.invitations_deleted(messages);
        self.grouped_notices_deleted(messages);
        self.notice_replies_deleted(messages);
        let mut actions = self.approval_posts_deleted(messages);
        actions.extend(self.ban_cards_deleted(messages));
        actions.extend(self.offer_dms_deleted(messages, now));
        actions.extend(self.standing_deleted::<Waitlist>(messages, now));
        actions.extend(self.standing_deleted::<LinkMessage>(messages, now));
        actions.extend(self.competition_cards_deleted(messages));
        actions
    }
}

// Whether one of the posts was deleted.
pub(super) fn forget_deleted<'a>(
    posts: impl Iterator<Item = &'a mut Option<MessageRef>>,
    messages: &[NonZeroU64],
) -> bool {
    let mut forgot = false;
    for post in posts {
        if post.is_some_and(|post| messages.contains(&post.message)) {
            *post = None;
            forgot = true;
        }
    }
    forgot
}

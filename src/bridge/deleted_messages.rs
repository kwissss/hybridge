use std::num::NonZeroU64;
use std::time::Instant;

use super::{Action, Core};

impl Core {
    // Only a message that a feature keeps changes anything.
    pub(super) fn messages_deleted(
        &mut self,
        messages: &[NonZeroU64],
        now: Instant,
    ) -> Vec<Action> {
        self.join_cards_deleted(messages);
        let mut actions = self.approval_posts_deleted(messages);
        actions.extend(self.offer_dms_deleted(messages, now));
        actions.extend(self.sign_up_deleted(messages, now));
        actions
    }
}

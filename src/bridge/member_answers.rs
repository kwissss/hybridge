use std::time::Instant;

use super::member_searches::MemberSearches;
use super::shared_searches::SharedSearches;
use super::{Action, Core, MemberSearch};

impl Core {
    // Each feature takes the answer by the username that it waits for. None is an answer that does
    // not count, which still ends the wait.
    pub(super) fn member_found(
        &mut self,
        username: &str,
        search: MemberSearch,
        now: Instant,
    ) -> Vec<Action> {
        let search = self.counted_answer(username, search);
        let mut actions = self.link_members_found(username, search.as_ref(), now);
        actions.extend(self.auto_link_found(username, search.as_ref(), now));
        actions
    }

    // The searches and their answers are about the members of a server that is no longer the
    // bridge's.
    pub(super) fn forget_member_searches(&mut self) {
        self.shared_searches = SharedSearches::default();
        self.member_searches = MemberSearches::default();
        self.auto_links.forget_search();
    }
}

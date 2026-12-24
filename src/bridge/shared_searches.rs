use std::collections::HashSet;

use super::{Action, Core, MemberSearch};

// The searches on their way for a member of the bridge's server, by Discord username. An answer
// goes to every feature in `src/bridge/member_answers.rs`, so one search for a name is enough.
#[derive(Default)]
pub struct SharedSearches(HashSet<String>);

impl Core {
    // None while a search for the username is on its way, whose answer comes to the caller too.
    pub(super) fn find_member(&mut self, username: &str) -> Option<Action> {
        let new = self.shared_searches.0.insert(username.into());
        new.then(|| Action::FindMember {
            server: None,
            username: username.into(),
        })
    }

    // None for an answer that does not count. After a move away and back, an answer from before
    // the move can come, and nobody waits for it. An answer from before the bot's return to the
    // server says nothing about the members after it.
    pub(super) fn counted_answer(
        &mut self,
        username: &str,
        search: MemberSearch,
    ) -> Option<MemberSearch> {
        let awaited = self.shared_searches.0.remove(username);
        (awaited && !self.server_left()).then_some(search)
    }
}

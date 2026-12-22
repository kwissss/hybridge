use std::num::NonZeroU64;
use std::time::Instant;

use super::link_suggestions::ServerMemberRead;
use super::{Action, Core, NicknameRead, Part};

// The bridge's server after the bot was removed from it. The bridge keeps the server and its
// settings until the bot is back there, or until the first /config on another server.
impl Core {
    pub(super) fn server_left(&self) -> bool {
        let left = self.discord_access.left;
        left.is_some() && left == self.bridge_server()
    }

    pub(super) fn server_can_change(&self) -> bool {
        self.server_left() && self.settings.server().is_none()
    }

    pub(super) fn removed_from_server(&mut self, server: NonZeroU64) -> Vec<Action> {
        if !self.is_other_server(server) {
            self.end_groups();
        }
        // The access can be what names the bridge's server, so this reads it first.
        let bridge = self.bridge_server();
        self.discord_access.servers.remove(&server);
        self.discord_access.commands.remove(&server);
        if bridge != Some(server) || self.discord_access.left == bridge {
            return vec![];
        }
        self.discord_access.left = bridge;
        // A read that waits in the role sync queue does not leave now, so no answer comes.
        self.nicknames_read(NicknameRead::Failed);
        self.server_members_read(ServerMemberRead::Failed);
        let mut actions = self.cut_sync_run();
        // Discord names the bot's servers at each start, and no other server can take over from a
        // variable's.
        if self.settings.server().is_none() {
            actions.push(Action::Save(Part::LeftServer(bridge)));
            actions.extend(self.close_all_panels());
        }
        actions
    }

    // Every server that the bot is in. A removal while the gateway was down brings no event of
    // its own.
    pub(super) fn servers_listed(&mut self, listed: &[NonZeroU64]) -> Vec<Action> {
        let mut gone: Vec<_> = (self.discord_access.servers.keys().copied())
            .chain(self.bridge_server())
            .filter(|server| !listed.contains(server))
            .collect();
        gone.sort();
        gone.dedup();
        gone.into_iter()
            .flat_map(|server| self.removed_from_server(server))
            .collect()
    }

    pub(super) fn server_returned(&mut self, server: NonZeroU64) -> Option<Action> {
        self.discord_access.left.take_if(|left| *left == server)?;
        Some(Action::Save(Part::LeftServer(None)))
    }

    // The first /config on another server makes that server the bridge's, so the settings of the
    // left one go.
    pub(super) fn leave_for(&mut self, server: NonZeroU64, now: Instant) -> Vec<Action> {
        if !self.server_can_change() || !self.is_other_server(server) {
            return vec![];
        }
        self.discord_access.pinned = None;
        self.discord_access.left = None;
        let mut actions = vec![Action::Save(Part::LeftServer(None))];
        actions.extend(self.forget_server(false, now));
        actions
    }

    // Discord refuses every request about a server that the bot left, and a DM to a member who
    // shares no other server with the bot. An alert and an audit entry still go to the log. The
    // owner of a post acts as on a failed one.
    pub(super) fn without_left_server(
        &mut self,
        actions: Vec<Action>,
        now: Instant,
    ) -> Vec<Action> {
        if !self.server_left() {
            return actions;
        }
        let mut out = Vec::with_capacity(actions.len());
        for mut action in actions {
            match &mut action {
                Action::SyncRoles { .. }
                | Action::ReadNicknames { .. }
                | Action::ReadServerMembers { .. }
                | Action::FindMember { .. }
                | Action::PostChat(_)
                | Action::PostCard { .. }
                | Action::PrepareWebhook(_)
                | Action::Reply { .. }
                | Action::AddReaction { .. }
                | Action::LinkNotice { .. }
                | Action::DirectMessage { .. }
                | Action::EditMessage { .. }
                | Action::DeleteMessage { .. } => {}
                Action::Post { tag, .. } => out.extend(self.posted(*tag, None, now)),
                Action::Alert { channel, .. } | Action::Audit { channel, .. } => {
                    *channel = None;
                    out.push(action);
                }
                _ => out.push(action),
            }
        }
        out
    }
}

use std::num::NonZeroU64;

use super::disabled::Feature;
use super::member_list::Membership;
use super::setting::{KEYS, Key};
use super::sync_reasons;
use super::sync_runs::{RunKind, SyncRun};
use super::{Action, Core, Link, MemberSync, PlayerUuid, Settings};

// Each role and the nicknames of role sync are off without their setting.
impl Settings {
    pub(super) fn role_sync_on(&self) -> bool {
        self.syncs_roles() || self.sync_nicknames()
    }

    // Unlike role_sync_on, false while only the nicknames sync.
    pub(super) fn syncs_roles(&self) -> bool {
        self.managed_roles().next().is_some() || !self.join_roles().is_empty()
    }

    pub(super) fn managed_roles(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.verified_role()
            .into_iter()
            .chain(self.guild_member_roles().iter().copied())
            .chain(self.rank_roles().iter().map(|(_, role)| *role))
    }
}

impl Action {
    // Core::handle names the bridge's server, the bot reach fills the roles that keep the nickname,
    // and a sync run marks its own.
    pub(super) fn sync_roles(
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
        reason: String,
    ) -> Action {
        Action::SyncRoles(MemberSync {
            server: None,
            member,
            add,
            remove,
            nickname,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason,
        })
    }
}

#[derive(Default)]
pub struct RoleSync {
    // The Discord members whom Discord refused to rename, until a restart.
    pub(super) refused: Vec<NonZeroU64>,
    // The linked members whose rename waits for the bot's access.
    held_renames: Vec<NonZeroU64>,
    pub(super) run: Option<SyncRun>,
}

impl Core {
    // The full sync, after each member list. Unlike a sync run, it has no progress and no summary.
    // The leaving roles, such as those of the members that a stopped sync run did not reach, go
    // with it, and those that failed go again.
    pub(super) fn sync_all_links(&mut self) -> Vec<Action> {
        self.trace.full_sync = true;
        let mut dropped = Vec::new();
        // The outbox names the server and the members.
        let mut actions = vec![Action::ReadLinkedMembers {
            server: None,
            members: Vec::new(),
        }];
        actions.extend(self.try_removals_again(&mut dropped));
        actions.extend(self.keep_dropped_for_links(&dropped));
        let links: Vec<Link> = self.links.all().to_vec();
        actions.extend(self.sync_links(&links, &dropped));
        actions
    }

    // The members whom a list did not show lose their roles once the bridge knows that they are
    // outside the guild. A sync run that was there before kept a dropped role that is a join role
    // now, so it goes here.
    pub(super) fn sync_unlisted_links(&mut self) -> Vec<Action> {
        let links: Vec<Link> = (self.links.all().iter())
            .filter(|link| self.sure_membership(link.uuid) == Membership::Outside)
            .cloned()
            .collect();
        let dropped = self.role_records.run_dropped().to_vec();
        self.sync_links(&links, &dropped)
    }

    pub(super) fn sync_link_of(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        let link = self.link_of_uuid(uuid).cloned();
        link.map(|link| self.sync_link(&link)).unwrap_or_default()
    }

    pub(super) fn sync_link(&mut self, link: &Link) -> Vec<Action> {
        self.sync_links(std::slice::from_ref(link), &[])
    }

    pub(super) fn joined_server(
        &mut self,
        server: NonZeroU64,
        member: NonZeroU64,
        username: &str,
        bot: bool,
    ) -> Vec<Action> {
        if self.bridge_server() != Some(server) {
            return Vec::new();
        }
        let link = self.links.of_discord(member).cloned();
        let mut actions = match bot {
            true => Vec::new(),
            false => self.account_found(member, username),
        };
        let Some(link) = link else {
            return actions;
        };
        actions.extend(self.join_roles_go_again(&link));
        actions.extend(self.sync_link(&link));
        actions
    }

    // The roles that a linked member should have, against the roles that the bridge manages.
    // A join role goes to a member in the guild only once, and leaves with them. `again` holds the
    // given join roles that go once more, because staff can have taken them by hand.
    pub(super) fn link_sync(
        &mut self,
        link: &Link,
        dropped: &[NonZeroU64],
        again: &[(NonZeroU64, NonZeroU64)],
    ) -> Vec<Action> {
        let roles = self.can_run(Feature::RoleSync);
        let dropped = if roles { dropped } else { &[] };
        if !self.settings.role_sync_on() {
            // A sync run counts a member only when a role can leave them.
            let reach = self.bot_reach();
            return dropped
                .iter()
                .any(|&role| reach.can_change(role))
                .then(|| {
                    let reason = sync_reasons::NO_LONGER_MANAGED.into();
                    Action::sync_roles(link.discord, Vec::new(), dropped.to_vec(), None, reason)
                })
                .into_iter()
                .collect();
        }
        let membership = self.sure_membership(link.uuid);
        let listed = membership == Membership::In;
        let known = membership != Membership::Unknown;
        let rank = self.listed_rank(link.uuid);
        let sync = &self.settings;
        let mut add: Vec<NonZeroU64> = sync.verified_role().into_iter().collect();
        let mut remove = Vec::new();
        if !roles {
            add.clear();
        } else if known {
            if listed {
                add.extend(sync.guild_member_roles());
            }
            add.extend(
                sync.rank_roles()
                    .iter()
                    .filter(|(name, _)| rank == Some(name))
                    .map(|(_, role)| *role),
            );
            // A join role stays while the member is in the guild, also when it is the role of
            // another rank.
            remove.extend(sync.managed_roles().filter(|role| {
                !add.contains(role) && !(listed && sync.join_roles().contains(role))
            }));
            if listed {
                add.extend(self.new_join_roles(link, again));
            } else {
                self.join_roles_end(link);
            }
        }
        self.join_roles_on_their_way(link, &add);
        // An admin can set a dropped role as a join role, which only the guild members keep. A
        // member whom the bridge can't place yet keeps it as a leaving role of their own.
        let dropped =
            (dropped.iter().copied()).filter(|&role| self.link_gives(link, role) == Some(false));
        let leaving = self.removals_with_sync(link.discord);
        for role in dropped.chain(leaving) {
            if !add.contains(&role) && !remove.contains(&role) {
                remove.push(role);
            }
        }
        let nickname = self.link_rename(link);
        let reason = self.membership_reason(link.uuid);
        vec![Action::sync_roles(
            link.discord,
            add,
            remove,
            nickname,
            reason,
        )]
    }

    pub(super) fn membership_reason(&self, uuid: PlayerUuid) -> String {
        let name = self.shown_name(&uuid);
        sync_reasons::membership(&name, self.sure_membership(uuid), self.listed_rank(uuid))
    }

    // Whether the link gives its member this role, or None before the bridge knows whether the
    // player is in the guild.
    pub(super) fn link_gives(&self, link: &Link, role: NonZeroU64) -> Option<bool> {
        let sync = &self.settings;
        if sync.verified_role() == Some(role) {
            return Some(true);
        }
        let to_everyone =
            sync.guild_member_roles().contains(&role) || sync.join_roles().contains(&role);
        let mut ranks = (sync.rank_roles().iter())
            .filter(|(_, of)| *of == role)
            .map(|(rank, _)| rank)
            .peekable();
        if !to_everyone && ranks.peek().is_none() {
            return Some(false);
        }
        match self.sure_membership(link.uuid) {
            Membership::Unknown => None,
            Membership::Outside => Some(false),
            Membership::In => {
                let rank = self.listed_rank(link.uuid);
                Some(to_everyone || ranks.any(|of| rank == Some(of)))
            }
        }
    }

    // The nickname that a sync of the link sets. Until the bot's access is known, the rename waits
    // for it.
    fn link_rename(&mut self, link: &Link) -> Option<String> {
        if !self.settings.sync_nicknames() || !self.can_run(Feature::NicknameSync) {
            return None;
        }
        let reach = self.bot_reach();
        if !reach.known() {
            if !self.role_sync.held_renames.contains(&link.discord) {
                self.role_sync.held_renames.push(link.discord);
            }
            return None;
        }
        if !reach.can_rename(link.discord, None) {
            return None;
        }
        Some(self.link_name(link).plain().to_string())
    }

    pub(super) fn send_held_renames(&mut self) -> Vec<Action> {
        if !self.access().known() {
            return Vec::new();
        }
        let held = std::mem::take(&mut self.role_sync.held_renames);
        let mut actions = Vec::new();
        for member in held {
            let Some(link) = self.links.of_discord(member).cloned() else {
                continue;
            };
            if let Some(nickname) = self.link_rename(&link) {
                let reason = sync_reasons::linked(&self.link_name(&link));
                actions.push(Action::sync_roles(
                    member,
                    Vec::new(),
                    Vec::new(),
                    Some(nickname),
                    reason,
                ));
            }
        }
        actions
    }

    // A sync of the member's nickname to the linked name, with no role change.
    pub(super) fn sync_nickname(&self, member: NonZeroU64, link: &Link) -> Action {
        let name = self.link_name(link);
        let nickname = Some(name.plain().to_string());
        let reason = sync_reasons::linked(&name);
        Action::sync_roles(member, Vec::new(), Vec::new(), nickname, reason)
    }

    pub(super) fn nickname_refused(&mut self, member: NonZeroU64) {
        if !self.role_sync.refused.contains(&member) {
            self.role_sync.refused.push(member);
        }
    }

    pub(super) fn forget_nickname_refusals(&mut self) {
        self.role_sync.refused.clear();
    }

    // The role jobs that wait in the core, the records of the roles, and the refused renames belong
    // to the bridge's old server.
    pub(super) fn forget_server_roles(&mut self) -> Vec<Action> {
        self.role_queue.forget_waiting();
        self.role_sync = RoleSync::default();
        self.forget_role_records()
    }

    // After a role sync setting changes, roles that the bridge no longer manages leave too.
    // Without Manage Roles, a run would change no roles, so only the nicknames sync.
    pub(super) fn resync_all(&mut self, dropped: &[NonZeroU64]) -> Vec<Action> {
        if !self.can_run(Feature::RoleSync) {
            let mut actions: Vec<Action> =
                self.keep_dropped_for_later(dropped).into_iter().collect();
            let links = self.links.all().to_vec();
            actions.extend(self.sync_links(&links, &[]));
            return actions;
        }
        let members = self.links.all().iter().map(|link| link.discord).collect();
        self.start_sync_run(RunKind::Roles, members, dropped)
    }

    // A role that waited above the bot's role goes with a run once the bot's role moves above
    // it. `above` holds the roles that were above the bot's before the move.
    pub(super) fn sync_roles_below_bot(&mut self, above: &[NonZeroU64]) -> Vec<Action> {
        let still = self.bot_reach().synced_roles_out_of_reach();
        if !self.can_run(Feature::RoleSync) || above.iter().all(|role| still.contains(role)) {
            return Vec::new();
        }
        let members = self.links.all().iter().map(|link| link.discord).collect();
        self.start_sync_run(RunKind::Roles, members, &[])
    }

    // Role sync starts again with the settings that it runs with now. With Manage Roles, the
    // roles that waited for it leave.
    pub(super) fn resync(&mut self, before: &Settings) -> Vec<Action> {
        let mut dropped: Vec<NonZeroU64> = before
            .managed_roles()
            .filter(|role| !self.settings.managed_roles().any(|now| now == *role))
            .collect();
        let mut actions = self.try_removals_again(&mut dropped);
        // Nickname sync turns on with its own run over the members that its preview renames, and
        // turning it off renames nobody.
        let nicknames_only = KEYS
            .into_iter()
            .filter(|&key| key.role_sync())
            .all(|key| key == Key::SyncNicknames || before.get(key) == self.settings.get(key))
            && before.sync_nicknames() != self.settings.sync_nicknames();
        if !nicknames_only || !dropped.is_empty() {
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    // After /unlink, the member keeps no role that only a link gives. No later sync covers a
    // member without a link, so the roles are saved before the first request.
    pub(super) fn unsync(&mut self, link: &Link) -> Vec<Action> {
        if !self.settings.role_sync_on() && self.role_records.dropped().is_empty() {
            return Vec::new();
        }
        let (remove, mut actions) = self.link_ended(link);
        if self.can_run(Feature::RoleSync) {
            let reason = sync_reasons::unlinked(&self.link_name(link));
            actions.push(Action::sync_roles(
                link.discord,
                Vec::new(),
                remove,
                None,
                reason,
            ));
        }
        actions
    }
}

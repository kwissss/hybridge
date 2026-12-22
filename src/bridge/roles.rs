use std::num::NonZeroU64;

use super::disabled::Feature;
use super::member_list::Membership;
use super::role_queue::Pending;
use super::setting::{KEYS, Key};
use super::sync_reasons;
use super::sync_runs::{RunKind, SyncRun};
use super::waiting_removals::Try;
use super::{Action, Core, Link, Part, PlayerUuid, Settings};

// Each role and the nicknames of role sync are off without their setting.
impl Settings {
    pub(super) fn role_sync_on(&self) -> bool {
        self.verified_role().is_some()
            || !self.guild_member_roles().is_empty()
            || !self.rank_roles().is_empty()
            || self.sync_nicknames()
            || !self.join_roles().is_empty()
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
        Action::SyncRoles {
            server: None,
            member,
            add,
            remove,
            nickname,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason,
        }
    }
}

// The join roles that the bridge gave, by UUID, so that it never gives one twice, kept across a
// restart. They change once Discord answers a sync, and an unlink forgets them.
// Beside them, the Discord members whom Discord refused to rename, until a restart.
#[derive(Default)]
pub struct RoleSync {
    pub(super) given: Vec<(PlayerUuid, NonZeroU64)>,
    pub(super) refused: Vec<NonZeroU64>,
    // The roles that Discord refused to give to a member or to take from them, by member and
    // role, until a change that can end the refusal, or a restart.
    pub(super) refused_roles: Vec<(NonZeroU64, NonZeroU64)>,
    // The linked members whose rename waits for the bot's access.
    held_renames: Vec<NonZeroU64>,
    pub(super) run: Option<SyncRun>,
}

impl RoleSync {
    pub fn new(given: Vec<(PlayerUuid, NonZeroU64)>) -> Self {
        Self {
            given,
            ..Self::default()
        }
    }
}

impl Core {
    // The leaving roles, such as those of the members that a stopped sync run did not reach, go
    // with it, and those that failed go again.
    pub(super) fn sync_all_links(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped, Try::All);
        if !dropped.is_empty() {
            actions.push(self.keep_dropped_for_links(&dropped));
        }
        let links: Vec<Link> = self.links.all().to_vec();
        actions.extend(self.sync_links(&links, &dropped));
        actions
    }

    // The members whom a list did not show lose their roles once the bridge knows that they are
    // outside the guild.
    pub(super) fn sync_unlisted_links(&mut self) -> Vec<Action> {
        let links: Vec<Link> = (self.links.all().iter())
            .filter(|link| self.membership(link.uuid) == Membership::Outside)
            .cloned()
            .collect();
        self.sync_links(&links, &[])
    }

    pub(super) fn sync_link_of(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        let link = self.link_of_uuid(uuid).cloned();
        link.map(|link| self.sync_link(&link)).unwrap_or_default()
    }

    pub(super) fn sync_link(&mut self, link: &Link) -> Vec<Action> {
        self.sync_links(std::slice::from_ref(link), &[])
    }

    // The role syncs of the links, with roles that the bridge no longer manages taken too, and
    // one save of the given join roles if the bridge forgot one.
    pub(super) fn sync_links(&mut self, links: &[Link], dropped: &[NonZeroU64]) -> Vec<Action> {
        let before = self.role_sync.given.clone();
        let mut actions = Vec::new();
        if self.forget_ended_removals() {
            actions.push(self.save_waiting_removals());
        }
        for link in links {
            actions.extend(self.link_sync(link, dropped));
        }
        if self.role_sync.given != before {
            actions.push(self.save_given_join_roles());
        }
        actions
    }

    // The roles that a linked member should have, against the roles that the bridge manages.
    // A join role goes to a member in the guild only once, and leaves with them.
    fn link_sync(&mut self, link: &Link, dropped: &[NonZeroU64]) -> Vec<Action> {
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
        let membership = self.membership(link.uuid);
        let listed = membership == Membership::In;
        let known = membership != Membership::Unknown;
        let rank = self.listed_rank(link.uuid).cloned();
        let sync = &self.settings;
        let mut add: Vec<NonZeroU64> = sync.verified_role().into_iter().collect();
        let mut remove = Vec::new();
        let mut join_roles_left: &[NonZeroU64] = &[];
        if !roles {
            add.clear();
        } else if known {
            if listed {
                add.extend(sync.guild_member_roles());
            }
            add.extend(
                sync.rank_roles()
                    .iter()
                    .filter(|(name, _)| rank.as_ref() == Some(name))
                    .map(|(_, role)| *role),
            );
            // A join role stays while the member is in the guild, also when it is the role of
            // another rank.
            remove.extend(sync.managed_roles().filter(|role| {
                !add.contains(role) && !(listed && sync.join_roles().contains(role))
            }));
            if listed {
                add.extend(self.new_join_roles(link));
            } else {
                self.forget_ended_join_roles(link.uuid);
                if self.has_join_roles(link) {
                    join_roles_left = self.settings.join_roles();
                }
            }
        }
        // An admin can set a dropped role as a join role, which only the guild members keep. A
        // member whom the bridge can't place yet keeps it as a leaving role of their own.
        let dropped =
            (dropped.iter().copied()).filter(|&role| self.link_gives(link, role) == Some(false));
        let leaving = self.removals_with_sync(link.discord);
        for role in (join_roles_left.iter().copied())
            .chain(dropped)
            .chain(leaving)
        {
            if !add.contains(&role) && !remove.contains(&role) {
                remove.push(role);
            }
        }
        let nickname = self.link_rename(link);
        let reason = sync_reasons::membership(&self.link_name(link), membership, rank.as_ref());
        vec![Action::sync_roles(
            link.discord,
            add,
            remove,
            nickname,
            reason,
        )]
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
        match self.membership(link.uuid) {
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

    fn new_join_roles(&self, link: &Link) -> Vec<NonZeroU64> {
        (self.settings.join_roles().iter().copied())
            .filter(|&role| !self.has_join_role(link, role))
            .collect()
    }

    fn has_join_roles(&self, link: &Link) -> bool {
        (self.settings.join_roles().iter())
            .any(|&role| self.join_role_ends(link.uuid, role) && self.has_join_role(link, role))
    }

    // The verified role stays with a link outside the guild, so there it is no join role that
    // the member still has to lose.
    pub(super) fn join_role_ends(&self, uuid: PlayerUuid, role: NonZeroU64) -> bool {
        self.settings.verified_role() != Some(role) || self.membership(uuid) != Membership::Outside
    }

    // Whether the player has the join role from the bridge once Discord answered the syncs that
    // are on their way.
    fn has_join_role(&self, link: &Link, role: NonZeroU64) -> bool {
        match self.role_queue.pending(link.discord, role) {
            Some(pending) => pending == Pending::Give,
            None => self.role_sync.given.contains(&(link.uuid, role)),
        }
    }

    // No sync takes a role that is no join role anymore, that was deleted, or that is the verified
    // role too, so no answer would end its record.
    fn forget_ended_join_roles(&mut self, uuid: PlayerUuid) {
        let mut given = std::mem::take(&mut self.role_sync.given);
        let reach = self.bot_reach();
        given.retain(|(owner, role)| {
            *owner != uuid
                || (self.settings.join_roles().contains(role)
                    && self.join_role_ends(uuid, *role)
                    && !reach.deleted(*role))
        });
        self.role_sync.given = given;
    }

    // Whether the bridge had given the player join roles.
    fn forget_join_roles(&mut self, uuid: PlayerUuid) -> bool {
        let before = self.role_sync.given.len();
        self.role_sync.given.retain(|(owner, _)| *owner != uuid);
        self.role_sync.given.len() != before
    }

    // The given join roles, the waiting removals, and the refusals belong to the bridge's old
    // server.
    pub(super) fn forget_server_roles(&mut self) -> Vec<Action> {
        let given = !self.role_sync.given.is_empty();
        self.role_sync = RoleSync::default();
        let mut actions = Vec::new();
        if given {
            actions.push(self.save_given_join_roles());
        }
        actions.extend(self.waiting_removals.forget().map(Action::Save));
        actions
    }

    pub(super) fn save_given_join_roles(&self) -> Action {
        Action::Save(Part::GivenJoinRoles(self.role_sync.given.clone()))
    }

    // After a role sync setting changes, roles that the bridge no longer manages leave too.
    // Without Manage Roles, a run would change no roles, so only the nicknames sync.
    pub(super) fn resync_all(&mut self, dropped: &[NonZeroU64]) -> Vec<Action> {
        if !self.can_run(Feature::RoleSync) {
            let mut actions = Vec::new();
            if !dropped.is_empty() {
                self.waiting_removals.keep_dropped(dropped);
                actions.push(self.save_waiting_removals());
            }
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
        let mut actions = self.take_waiting_removals(&mut dropped, Try::All);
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

    // The member of `old` is now linked to another player, and the sync of that link takes the
    // other synced roles. A removal on its way can still fail, so its role leaves too.
    pub(super) fn join_roles_leave(&mut self, old: &Link, new: &Link) -> Vec<Action> {
        let leaving: Vec<NonZeroU64> = (self.settings.join_roles().iter().copied())
            .filter(|&role| {
                self.role_sync.given.contains(&(old.uuid, role)) || self.has_join_role(old, role)
            })
            .filter(|&role| self.link_gives(new, role) != Some(true))
            .collect();
        let mut actions = Vec::new();
        if (self.waiting_removals).keep_member_roles(old.discord, &leaving, Some(old.uuid)) {
            actions.push(self.save_waiting_removals());
        }
        if self.forget_join_roles(old.uuid) {
            actions.push(self.save_given_join_roles());
        }
        actions
    }

    // After /unlink, the member keeps no role that only a link gives. No later sync covers a
    // member without a link, so the roles are saved before the first request. The dropped roles
    // of a sync run go too, because the run skips the member now. The UUID's join roles go too,
    // so a replaced link is unsynced before the new link syncs, which then gets them.
    pub(super) fn unsync(&mut self, link: &Link) -> Vec<Action> {
        if !self.settings.role_sync_on() && self.waiting_removals.dropped().is_empty() {
            return Vec::new();
        }
        let had_join_roles = self.has_join_roles(link);
        let forgot = self.forget_join_roles(link.uuid);
        let mut remove: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if had_join_roles || forgot {
            remove.extend(self.settings.join_roles());
        }
        remove.extend(self.waiting_removals.dropped());
        let mut actions = Vec::new();
        if (self.waiting_removals).keep_member_roles(link.discord, &remove, Some(link.uuid)) {
            actions.push(self.save_waiting_removals());
        }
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
        if forgot {
            actions.push(self.save_given_join_roles());
        }
        actions
    }
}

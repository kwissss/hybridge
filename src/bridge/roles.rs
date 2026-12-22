use std::num::NonZeroU64;

use super::disabled::Feature;
use super::member_list::Membership;
use super::setting::{KEYS, Key};
use super::sync_reasons;
use super::sync_runs::{RunKind, SyncRun};
use super::{Action, Core, Link, MemberRoles, Part, PlayerUuid, Settings};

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
    // Core::handle addresses it to the guild channel, the bot reach fills the roles out of reach,
    // and a sync run marks its own.
    pub(super) fn sync_roles(
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
        reason: String,
    ) -> Action {
        Action::SyncRoles {
            channel: None,
            member,
            add,
            remove,
            nickname,
            roles_out_of_reach: Vec::new(),
            in_run: false,
            reason,
        }
    }
}

// The roles that wait for Manage Roles to leave: those of unlinked members, those that the
// bridge no longer manages, and those that a stopped sync run did not take from the members that
// it did not reach.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaitingRemovals {
    // The roles that the bridge no longer manages, which leave the linked members only.
    pub dropped: Vec<NonZeroU64>,
    // Each Discord member with the roles that leave them, and the player of the removed link, or
    // none for the roles that the bridge no longer manages.
    pub members: Vec<(NonZeroU64, Vec<NonZeroU64>, Option<PlayerUuid>)>,
}

// The join roles that the bridge gave, by UUID, so that it never gives one twice, and the role
// removals that wait for Manage Roles, both kept across a restart, and the Discord members whom
// Discord refused to rename, until a restart.
#[derive(Default)]
pub struct RoleSync {
    pub(super) given: Vec<(PlayerUuid, NonZeroU64)>,
    pub(super) refused: Vec<NonZeroU64>,
    // The linked members whose rename waits for the bot's access.
    held_renames: Vec<NonZeroU64>,
    pub(super) waiting: WaitingRemovals,
    pub(super) run: Option<SyncRun>,
}

impl RoleSync {
    pub fn new(given: Vec<(PlayerUuid, NonZeroU64)>, waiting: WaitingRemovals) -> Self {
        Self {
            given,
            waiting,
            ..Self::default()
        }
    }
}

impl Core {
    // The roles that wait to leave, such as those of the members that a stopped sync run did
    // not reach, leave with it.
    pub(super) fn sync_all_links(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped);
        let links: Vec<Link> = self.links.all().to_vec();
        actions.extend(self.sync_links(&links, &dropped));
        if !dropped.is_empty() && !self.role_sync.waiting.dropped.is_empty() {
            self.role_sync.waiting.dropped.clear();
            actions.push(self.save_waiting_removals());
        }
        actions
    }

    // After a restart, the bot's access counts as allowed until Discord sends it, and a removal
    // that Discord refuses is lost.
    fn removals_go(&self) -> bool {
        self.access().known() && self.can_run(Feature::RoleSync)
    }

    // Once the bot has Manage Roles, each member's waiting roles leave, and the roles that the
    // bridge no longer manages join `dropped`, which leaves the linked members. Those stay
    // waiting until the sync that removes them ends, so a restart before then keeps them. A
    // member's role above the bot's stays waiting until the bot's role moves above it, and a
    // deleted role leaves no one.
    fn take_waiting_removals(&mut self, dropped: &mut Vec<NonZeroU64>) -> Vec<Action> {
        if !self.removals_go() || self.role_sync.waiting == WaitingRemovals::default() {
            return Vec::new();
        }
        let carried = self.run_dropped().to_vec();
        let reach = self.bot_reach();
        let (mut members, mut stay) = (Vec::new(), Vec::new());
        for (member, roles, unlinked) in &self.role_sync.waiting.members {
            let (go, wait): (Vec<_>, Vec<_>) = (roles.iter())
                .filter(|&&role| !reach.deleted(role))
                .partition(|&&role| reach.can_change(role));
            if !go.is_empty() {
                members.push((*member, go, *unlinked));
            }
            if !wait.is_empty() {
                stay.push((*member, wait, *unlinked));
            }
        }
        let waiting = &mut self.role_sync.waiting;
        for role in &waiting.dropped {
            if !dropped.contains(role) && !carried.contains(role) {
                dropped.push(*role);
            }
        }
        if stay == waiting.members {
            return Vec::new();
        }
        waiting.members = stay;
        let mut actions: Vec<Action> = (members.into_iter())
            .map(|(member, remove, unlinked)| {
                let reason = match unlinked {
                    Some(uuid) => {
                        self.role_queue.unlinked.insert(member, uuid);
                        sync_reasons::unlinked(&self.shown_name(&uuid))
                    }
                    None => sync_reasons::NO_LONGER_MANAGED.into(),
                };
                Action::sync_roles(member, Vec::new(), remove, None, reason)
            })
            .collect();
        actions.push(self.save_waiting_removals());
        actions
    }

    // Discord's first access after a restart can show Manage Roles already, which changes no
    // access, so the removals kept from before the restart go here.
    pub(super) fn send_kept_removals(&mut self) -> Vec<Action> {
        let mut dropped = Vec::new();
        let mut actions = self.take_waiting_removals(&mut dropped);
        if !dropped.is_empty() {
            actions.extend(self.resync_all(&dropped));
        }
        actions
    }

    pub(super) fn keep_dropped(&mut self, dropped: &[NonZeroU64]) {
        let waiting = &mut self.role_sync.waiting.dropped;
        for role in dropped {
            if !waiting.contains(role) {
                waiting.push(*role);
            }
        }
    }

    pub(super) fn save_waiting_removals(&self) -> Action {
        Action::Save(Part::WaitingRoleRemovals(self.role_sync.waiting.clone()))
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
    // one save of the given join roles if they changed.
    pub(super) fn sync_links(&mut self, links: &[Link], dropped: &[NonZeroU64]) -> Vec<Action> {
        let before = self.role_sync.given.clone();
        let mut actions: Vec<Action> = links
            .iter()
            .flat_map(|link| self.link_sync(link, dropped))
            .collect();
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
            remove.extend(sync.managed_roles().filter(|role| !add.contains(role)));
            if listed {
                add.extend(self.give_join_roles(link.uuid));
            } else if self.forget_join_roles(link.uuid) {
                remove.extend(self.settings.join_roles());
            }
        }
        remove.extend(dropped.iter().filter(|role| !add.contains(role)));
        let (nickname, read_roles) = self.link_rename(link);
        let reason = sync_reasons::membership(&self.link_name(link), membership, rank.as_ref());
        let mut actions = vec![Action::sync_roles(
            link.discord,
            add,
            remove,
            nickname,
            reason,
        )];
        if read_roles {
            actions.push(Action::ReadMemberRoles {
                channel: None,
                member: link.discord,
            });
        }
        actions
    }

    // The nickname that a sync of the link sets, and whether the member's roles are read after
    // the sync, because an exempt role can come with it. Until the bot's access is known, the
    // rename waits for it.
    fn link_rename(&mut self, link: &Link) -> (Option<String>, bool) {
        if !self.settings.sync_nicknames() || !self.can_run(Feature::NicknameSync) {
            return (None, false);
        }
        let reach = self.bot_reach();
        if !reach.known() {
            if !self.role_sync.held_renames.contains(&link.discord) {
                self.role_sync.held_renames.push(link.discord);
            }
            return (None, false);
        }
        if !reach.can_rename(link.discord, None) {
            return (None, false);
        }
        if !self.settings.nickname_exempt_roles().is_empty() {
            return (None, true);
        }
        (Some(self.link_name(link).plain().to_string()), false)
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
            let (nickname, read_roles) = self.link_rename(&link);
            if let Some(nickname) = nickname {
                let reason = sync_reasons::linked(&self.link_name(&link));
                actions.push(Action::sync_roles(
                    member,
                    Vec::new(),
                    Vec::new(),
                    Some(nickname),
                    reason,
                ));
            }
            if read_roles {
                actions.push(Action::ReadMemberRoles {
                    channel: None,
                    member,
                });
            }
        }
        actions
    }

    // A linked member with a nickname sync exempt role keeps the nickname that they have.
    pub(super) fn member_roles_read(&self, member: NonZeroU64, roles: MemberRoles) -> Vec<Action> {
        let MemberRoles::Roles(roles) = roles else {
            return Vec::new();
        };
        let exempt = self.settings.nickname_exempt_roles();
        if !self.settings.sync_nicknames()
            || !self.can_run(Feature::NicknameSync)
            || roles.iter().any(|role| exempt.contains(role))
            || !self.bot_reach().can_rename(member, Some(&roles))
        {
            return Vec::new();
        }
        let Some(link) = self.links.of_discord(member) else {
            return Vec::new();
        };
        vec![self.sync_nickname(member, link)]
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

    // A join role above the bot's counts as given only once the bot can give it.
    fn give_join_roles(&mut self, uuid: PlayerUuid) -> Vec<NonZeroU64> {
        let reach = self.bot_reach();
        let given = &self.role_sync.given;
        let new: Vec<NonZeroU64> = self
            .settings
            .join_roles()
            .iter()
            .copied()
            .filter(|&role| {
                reach.can_change(role)
                    && !given
                        .iter()
                        .any(|(owner, had)| *owner == uuid && *had == role)
            })
            .collect();
        self.role_sync
            .given
            .extend(new.iter().map(|role| (uuid, *role)));
        new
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
        let waiting = self.role_sync.waiting != WaitingRemovals::default();
        self.role_sync = RoleSync::default();
        let mut actions = Vec::new();
        if given {
            actions.push(self.save_given_join_roles());
        }
        if waiting {
            actions.push(self.save_waiting_removals());
        }
        actions
    }

    pub(super) fn save_given_join_roles(&self) -> Action {
        Action::Save(Part::GivenJoinRoles(self.role_sync.given.clone()))
    }

    // After a role sync setting changes, roles that the bridge no longer manages leave too.
    // Without Manage Roles, a run would change no roles, so only the nicknames sync.
    fn resync_all(&mut self, dropped: &[NonZeroU64]) -> Vec<Action> {
        if !self.can_run(Feature::RoleSync) {
            let mut actions = Vec::new();
            if !dropped.is_empty() {
                self.keep_dropped(dropped);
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
        let mut actions = self.take_waiting_removals(&mut dropped);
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

    // After /unlink, the member keeps no role that only a link gives. The UUID's join roles
    // go too, so a replaced link is unsynced before the new link syncs, which then gets them.
    pub(super) fn unsync(&mut self, link: &Link) -> Vec<Action> {
        if !self.settings.role_sync_on() {
            return Vec::new();
        }
        let forgot = self.forget_join_roles(link.uuid);
        let mut remove: Vec<NonZeroU64> = self.settings.managed_roles().collect();
        if forgot {
            remove.extend(self.settings.join_roles());
        }
        let mut actions = Vec::new();
        if self.can_run(Feature::RoleSync) {
            self.role_queue.unlinked.insert(link.discord, link.uuid);
            let reason = sync_reasons::unlinked(&self.link_name(link));
            actions.push(Action::sync_roles(
                link.discord,
                Vec::new(),
                remove,
                None,
                reason,
            ));
        } else {
            self.role_sync
                .waiting
                .members
                .push((link.discord, remove, Some(link.uuid)));
            actions.push(self.save_waiting_removals());
        }
        if forgot {
            actions.push(self.save_given_join_roles());
        }
        actions
    }
}

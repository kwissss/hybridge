use std::collections::HashMap;
use std::num::NonZeroU64;

use super::disabled::Feature;
use super::member_list::Membership;
use super::nicknames_page::NicknamePreview;
use super::setting::{KEYS, Key};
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

// The join roles that the bridge gave, by UUID, so that it never gives one twice, and the
// Discord members whom Discord refused to rename, until a restart. Without Manage Roles, the
// roles of unlinked members and the roles that the bridge no longer manages wait, until a
// restart, to leave once the bot gets it, and so do the roles that a stopped sync run did not
// take from the members that it did not reach.
#[derive(Default)]
pub struct RoleSync {
    given: Vec<(PlayerUuid, NonZeroU64)>,
    refused: Vec<NonZeroU64>,
    pub(super) waiting_removals: Vec<(NonZeroU64, Vec<NonZeroU64>)>,
    dropped: Vec<NonZeroU64>,
    pub(super) run: Option<SyncRun>,
    // By panel.
    pub(super) previews: HashMap<NonZeroU64, NicknamePreview>,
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
    // The roles that wait to leave, such as those of the members that a stopped sync run did
    // not reach, leave with it.
    pub(super) fn sync_all_links(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.can_run(Feature::RoleSync) {
            actions.extend(self.send_waiting_removals());
        }
        let links: Vec<Link> = self.links.all().to_vec();
        actions.extend(self.sync_links(&links, &[]));
        actions
    }

    fn send_waiting_removals(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.role_sync.waiting_removals)
            .into_iter()
            .map(|(member, remove)| Action::SyncRoles {
                channel: None,
                member,
                add: Vec::new(),
                remove,
                nickname: None,
                in_run: false,
            })
            .collect()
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
            return (!dropped.is_empty())
                .then(|| Action::SyncRoles {
                    channel: None,
                    member: link.discord,
                    add: Vec::new(),
                    remove: dropped.to_vec(),
                    nickname: None,
                    in_run: false,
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
        let renamed = self.settings.sync_nicknames()
            && self.can_run(Feature::NicknameSync)
            && !self.role_sync.refused.contains(&link.discord);
        // An exempt role can come with this sync, so the roles are read after it.
        let read_roles = renamed && !self.settings.nickname_exempt_roles().is_empty();
        let nickname = (renamed && !read_roles).then(|| self.link_name(link).plain().to_string());
        let mut actions = vec![Action::SyncRoles {
            channel: None,
            member: link.discord,
            add,
            remove,
            nickname,
            in_run: false,
        }];
        if read_roles {
            actions.push(Action::ReadMemberRoles {
                channel: None,
                member: link.discord,
            });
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
            || self.role_sync.refused.contains(&member)
            || roles.iter().any(|role| exempt.contains(role))
        {
            return Vec::new();
        }
        let Some(link) = self.links.of_discord(member) else {
            return Vec::new();
        };
        vec![Action::SyncRoles {
            channel: None,
            member,
            add: Vec::new(),
            remove: Vec::new(),
            nickname: Some(self.link_name(link).plain().to_string()),
            in_run: false,
        }]
    }

    pub(super) fn nickname_refused(&mut self, member: NonZeroU64) {
        if !self.role_sync.refused.contains(&member) {
            self.role_sync.refused.push(member);
        }
    }

    pub(super) fn nickname_refused_before(&self, member: NonZeroU64) -> bool {
        self.role_sync.refused.contains(&member)
    }

    pub(super) fn forget_nickname_refusals(&mut self) {
        self.role_sync.refused.clear();
    }

    fn give_join_roles(&mut self, uuid: PlayerUuid) -> Vec<NonZeroU64> {
        let given = &self.role_sync.given;
        let new: Vec<NonZeroU64> = self
            .settings
            .join_roles()
            .iter()
            .copied()
            .filter(|role| {
                !given
                    .iter()
                    .any(|(owner, had)| *owner == uuid && had == role)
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

    // The given join roles and the refusals belong to the bridge's old server.
    pub(super) fn forget_server_roles(&mut self) -> Option<Action> {
        let given = !self.role_sync.given.is_empty();
        self.role_sync = RoleSync::default();
        given.then(|| self.save_given_join_roles())
    }

    fn save_given_join_roles(&self) -> Action {
        Action::Save(Part::GivenJoinRoles(self.role_sync.given.clone()))
    }

    // After a role sync setting changes, roles that the bridge no longer manages leave too.
    // Without Manage Roles, a run would change no roles, so only the nicknames sync.
    fn resync_all(&mut self, dropped: &[NonZeroU64]) -> Vec<Action> {
        if !self.can_run(Feature::RoleSync) {
            self.role_sync.dropped.extend(dropped);
            let links = self.links.all().to_vec();
            return self.sync_links(&links, &[]);
        }
        let members = self.links.all().iter().map(|link| link.discord).collect();
        self.start_sync_run(RunKind::Roles, members, dropped)
    }

    // Role sync starts again with the settings that it runs with now. With Manage Roles, the
    // roles that waited for it leave.
    pub(super) fn resync(&mut self, before: &Settings) -> Vec<Action> {
        let mut dropped: Vec<NonZeroU64> = before
            .managed_roles()
            .filter(|role| !self.settings.managed_roles().any(|now| now == *role))
            .collect();
        let mut actions = Vec::new();
        if self.can_run(Feature::RoleSync) {
            actions.extend(self.send_waiting_removals());
            dropped.append(&mut self.role_sync.dropped);
        }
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
            actions.push(Action::SyncRoles {
                channel: None,
                member: link.discord,
                add: Vec::new(),
                remove,
                nickname: None,
                in_run: false,
            });
        } else {
            self.role_sync.waiting_removals.push((link.discord, remove));
        }
        if forgot {
            actions.push(self.save_given_join_roles());
        }
        actions
    }
}

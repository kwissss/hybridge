use std::num::NonZeroU64;

use super::disabled::Feature;
use super::discord_access::BotAccess;
use super::guild_ranks::Rank;
use super::setting::Settings;
use super::{Action, Core};

// The setting that names a synced role.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SyncedRole<'a> {
    Verified,
    GuildMember,
    Rank(&'a Rank),
    Join,
}

// What Discord lets the bot change on the bridge's server. Discord refuses a role at or above
// the bot's highest role or a deleted role, and a rename of the server owner or of a member with
// a role at or above the bot's. Before the adapter tells the bot's access, every role counts as
// within reach, and no member counts as one that the bot can rename.
pub(super) struct BotReach<'a> {
    settings: &'a Settings,
    bot: Option<&'a BotAccess>,
    // The members whom Discord refused to rename since the start.
    refused: &'a [NonZeroU64],
    refused_roles: &'a [(NonZeroU64, NonZeroU64)],
}

impl BotReach<'_> {
    pub(super) fn known(&self) -> bool {
        self.bot.is_some()
    }

    pub(super) fn can_change(&self, role: NonZeroU64) -> bool {
        self.bot.is_none_or(|bot| {
            bot.role_positions
                .get(&role)
                .map_or(!self.deleted(role), |&position| position < bot.top_role)
        })
    }

    // Without the roles that Discord refused for this member before.
    pub(super) fn can_change_for(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        self.can_change(role) && !self.refused_roles.contains(&(member, role))
    }

    // Discord leaves a deleted role out of the server's roles. Every server has the @everyone
    // role, so an access without roles could not read them.
    pub(super) fn deleted(&self, role: NonZeroU64) -> bool {
        self.bot.is_some_and(|bot| {
            !bot.role_positions.is_empty() && !bot.role_positions.contains_key(&role)
        })
    }

    // The synced roles that are above the bot's, which it cannot give or take until its role
    // moves.
    pub(super) fn synced_roles_out_of_reach(&self) -> Vec<NonZeroU64> {
        self.synced_roles()
            .filter(|&role| !self.can_change(role) && !self.deleted(role))
            .collect()
    }

    // The settings of the synced roles that were deleted, each group of roles once and each
    // rank role on its own.
    pub(super) fn deleted_synced_roles(&self) -> Vec<SyncedRole<'_>> {
        let mut deleted: Vec<SyncedRole> = self
            .synced_roles_by_setting()
            .filter(|&(_, role)| self.deleted(role))
            .map(|(setting, _)| setting)
            .collect();
        deleted.dedup();
        deleted
    }

    fn synced_roles(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.synced_roles_by_setting().map(|(_, role)| role)
    }

    fn synced_roles_by_setting(&self) -> impl Iterator<Item = (SyncedRole<'_>, NonZeroU64)> + '_ {
        let settings = self.settings;
        let verified = settings.verified_role().into_iter();
        let guild_members = settings.guild_member_roles().iter();
        let ranks = settings.rank_roles().iter();
        let joins = settings.join_roles().iter();
        (verified.map(|role| (SyncedRole::Verified, role)))
            .chain(guild_members.map(|&role| (SyncedRole::GuildMember, role)))
            .chain(ranks.map(|(rank, role)| (SyncedRole::Rank(rank), *role)))
            .chain(joins.map(|&role| (SyncedRole::Join, role)))
    }

    // The roles of the server at or above the bot's highest role. Discord refuses to rename a
    // member with one of them, and the adapter reads the member's roles anyway before a rename.
    fn roles_out_of_reach(&self) -> Vec<NonZeroU64> {
        let Some(bot) = self.bot else {
            return Vec::new();
        };
        let mut roles: Vec<NonZeroU64> = (bot.role_positions.iter())
            .filter(|&(_, &position)| position >= bot.top_role)
            .map(|(&role, _)| role)
            .collect();
        roles.sort_unstable();
        roles
    }

    // `roles` are the member's roles from a read, if the caller has one. Without them, the
    // adapter checks them against `roles_keeping_name` before the rename.
    pub(super) fn can_rename(&self, member: NonZeroU64, roles: Option<&[NonZeroU64]>) -> bool {
        !self.refused.contains(&member)
            && self.bot.is_some_and(|bot| bot.owner != Some(member))
            && roles.is_none_or(|roles| roles.iter().all(|&role| self.can_change(role)))
    }
}

impl Core {
    pub(super) fn bot_reach(&self) -> BotReach<'_> {
        BotReach {
            settings: &self.settings,
            bot: self.access().bot(),
            refused: &self.role_sync.refused,
            refused_roles: &self.role_sync.refused_roles,
        }
    }

    // A refused role goes again only after a change that can end the refusal: of the bot's
    // permissions, of its highest role, or of the position of that role. The access also comes
    // before each slash command and press, without a change.
    pub(super) fn forget_ended_role_refusals(&mut self, before: Option<&BotAccess>) {
        let mut refused = std::mem::take(&mut self.role_sync.refused_roles);
        if let (Some(before), Some(now)) = (before, self.access().bot()) {
            let bot = |access: &BotAccess| {
                (
                    access.manage_roles,
                    access.manage_nicknames,
                    access.top_role,
                )
            };
            refused.retain(|(_, role)| {
                bot(before) == bot(now)
                    && before.role_positions.get(role) == now.role_positions.get(role)
            });
            self.role_sync.refused_roles = refused;
        }
    }

    // Every role job passes here before it leaves the core, so no feature sends a change that
    // Discord refuses. Discord bans a bot for a while after too many refused requests. A job
    // that this leaves with nothing to change does not go, but a job of a sync run always goes,
    // because the run waits for its answer. Its rename goes without Manage Nicknames too, or
    // the run would count the member as renamed. That is one request at most, because a run has
    // one member in flight and makes no more renames without the permission.
    pub(super) fn within_reach(&self, actions: Vec<Action>) -> Vec<Action> {
        let reach = self.bot_reach();
        let roles = self.can_run(Feature::RoleSync);
        let nicknames = self.can_run(Feature::NicknameSync);
        actions
            .into_iter()
            .filter_map(|mut action| {
                if let Action::SyncRoles {
                    member,
                    add,
                    remove,
                    nickname,
                    roles_keeping_name,
                    in_run,
                    ..
                } = &mut action
                {
                    let before = (add.len(), remove.len(), nickname.is_some());
                    add.retain(|&role| roles && reach.can_change_for(*member, role));
                    remove.retain(|&role| roles && reach.can_change_for(*member, role));
                    if !reach.can_rename(*member, None) || !(nicknames || *in_run) {
                        *nickname = None;
                    }
                    if nickname.is_some() {
                        *roles_keeping_name = reach.roles_out_of_reach();
                        if !(*in_run && self.renames_from_preview(*member)) {
                            roles_keeping_name.extend(self.settings.nickname_exempt_roles());
                            roles_keeping_name.sort_unstable();
                            roles_keeping_name.dedup();
                        }
                    }
                    let taken = before != (add.len(), remove.len(), nickname.is_some());
                    if taken
                        && !*in_run
                        && add.is_empty()
                        && remove.is_empty()
                        && nickname.is_none()
                    {
                        return None;
                    }
                }
                Some(action)
            })
            .collect()
    }
}

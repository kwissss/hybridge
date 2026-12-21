use std::num::NonZeroU64;

use super::discord_access::BotAccess;
use super::setting::Settings;
use super::{Action, Core};

// What Discord lets the bot change on the bridge's server. Discord refuses a role at or above
// the bot's highest role, and a rename of the server owner or of a member with such a role.
// Before the adapter tells the bot's access, everything counts as within reach.
pub(super) struct BotReach<'a> {
    settings: &'a Settings,
    bot: Option<&'a BotAccess>,
    // The members whom Discord refused to rename since the start.
    refused: &'a [NonZeroU64],
}

impl BotReach<'_> {
    pub(super) fn can_change(&self, role: NonZeroU64) -> bool {
        self.bot.is_none_or(|bot| {
            bot.role_positions
                .get(&role)
                .is_none_or(|&position| position < bot.top_role)
        })
    }

    // The synced roles that the bot cannot give or take.
    pub(super) fn synced_roles_out_of_reach(&self) -> Vec<NonZeroU64> {
        self.settings
            .managed_roles()
            .chain(self.settings.join_roles().iter().copied())
            .filter(|&role| !self.can_change(role))
            .collect()
    }

    // Whether a member can have a role that keeps the bot from renaming them. The bot's own
    // highest role is at its top position, and only the bot has it.
    pub(super) fn roles_above_bot(&self) -> bool {
        self.bot.is_some_and(|bot| {
            bot.role_positions
                .values()
                .any(|&position| position > bot.top_role)
        })
    }

    // `roles` are the member's roles from a read, if the caller has one. Without them, only a
    // read can tell that a role of the member is above the bot's.
    pub(super) fn can_rename(&self, member: NonZeroU64, roles: Option<&[NonZeroU64]>) -> bool {
        !self.refused.contains(&member)
            && self.bot.is_none_or(|bot| bot.owner != Some(member))
            && roles.is_none_or(|roles| roles.iter().all(|&role| self.can_change(role)))
    }
}

impl Core {
    pub(super) fn bot_reach(&self) -> BotReach<'_> {
        BotReach {
            settings: &self.settings,
            bot: self.access().bot(),
            refused: &self.role_sync.refused,
        }
    }

    // Every role job passes here before it leaves the core, so no feature sends a change that
    // Discord refuses. Discord bans a bot for a while after too many refused requests. A job
    // that this leaves with nothing to change does not go, but a job of a sync run always goes,
    // because the run waits for its answer.
    pub(super) fn within_reach(&self, actions: Vec<Action>) -> Vec<Action> {
        let reach = self.bot_reach();
        actions
            .into_iter()
            .filter_map(|mut action| {
                if let Action::SyncRoles {
                    member,
                    add,
                    remove,
                    nickname,
                    in_run,
                    ..
                } = &mut action
                {
                    let before = (add.len(), remove.len(), nickname.is_some());
                    add.retain(|&role| reach.can_change(role));
                    remove.retain(|&role| reach.can_change(role));
                    if !reach.can_rename(*member, None) {
                        *nickname = None;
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

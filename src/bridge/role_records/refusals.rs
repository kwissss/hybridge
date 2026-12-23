use std::num::NonZeroU64;

use super::RoleRecords;
use crate::bridge::discord_access::BotAccess;
use crate::bridge::role_answers::roles_with;
use crate::bridge::{Core, RoleResult, SyncOutcome};

impl RoleRecords {
    pub(in crate::bridge) fn refused_roles(&self) -> &[(NonZeroU64, NonZeroU64)] {
        &self.refused
    }
}

// The roles that Discord refused to give or to take, and when one of them goes again.
impl Core {
    // A refused role goes again only after a change that can end the refusal: of the bot's
    // permissions, of its highest role, or of the position of that role. The access also comes
    // before each slash command and press, without a change.
    pub(in crate::bridge) fn forget_ended_role_refusals(&mut self, before: Option<&BotAccess>) {
        let mut refused = std::mem::take(&mut self.role_records.refused);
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
            self.role_records.refused = refused;
        }
    }

    // The roles that Discord refused to take. One that the member should have again needs no hand,
    // so it is none of them, and a later removal asks Discord again. In a run, the summary decides
    // that at its end.
    pub(super) fn keep_role_refusals(
        &mut self,
        member: NonZeroU64,
        outcome: &SyncOutcome,
        in_summary: bool,
    ) -> Vec<NonZeroU64> {
        let SyncOutcome::Answered { given, taken, .. } = outcome else {
            return Vec::new();
        };
        let not_given = roles_with(RoleResult::Refused, given);
        let mut not_taken = roles_with(RoleResult::Refused, taken);
        not_taken.retain(|&role| in_summary || !self.should_have(member, role));
        for role in not_given.into_iter().chain(not_taken.iter().copied()) {
            if !self.role_records.refused.contains(&(member, role)) {
                self.role_records.refused.push((member, role));
            }
        }
        not_taken
    }

    fn should_have(&self, member: NonZeroU64, role: NonZeroU64) -> bool {
        (self.links.of_discord(member))
            .is_some_and(|link| self.link_gives(link, role) == Some(true))
    }

    // A run names no refused removal of a role that the member should have again. No notice names
    // it then, so its record goes too, and a later removal asks Discord again.
    pub(in crate::bridge) fn forget_undone_refusals(
        &mut self,
        member: NonZeroU64,
        not_taken: &mut Vec<NonZeroU64>,
    ) {
        let undone: Vec<NonZeroU64> = (not_taken.iter().copied())
            .filter(|&role| self.should_have(member, role))
            .collect();
        not_taken.retain(|role| !undone.contains(role));
        (self.role_records.refused).retain(|(of, role)| *of != member || !undone.contains(role));
    }
}

// The audit log reasons of role sync, which Discord's audit log shows beside each role and
// nickname change. Discord takes at most 512 characters, which a Minecraft name and a guild rank
// stay far below.

use super::guild_ranks::Rank;
use super::member_list::Membership;
use super::shown_name::ShownName;

pub(super) const NO_LONGER_MANAGED: &str = "Role sync no longer manages this role";
pub(super) const NO_LONGER_GIVEN: &str = "Role sync no longer gives this role";

pub(super) fn of_member(name: &ShownName, membership: Membership, rank: Option<&Rank>) -> String {
    let plain = name.plain();
    match (membership, rank) {
        (Membership::In, Some(rank)) => format!("{plain} is {} in the guild", rank.as_str()),
        (Membership::In, None) => format!("{plain} is in the guild"),
        (Membership::Outside, _) => format!("{plain} isn't in the guild"),
        (Membership::Unknown, _) => linked(name),
    }
}

pub(super) fn linked(name: &ShownName) -> String {
    format!("Linked to {} in Minecraft", name.plain())
}

pub(super) fn unlinked(name: &ShownName) -> String {
    format!("Unlinked from {}", name.plain())
}

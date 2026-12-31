// The audit log reasons of role sync, which Discord's audit log shows beside each role and
// nickname change. A single reason stays far below Discord's limit, but the reasons of a merged
// sync can reach it.

use super::guild_ranks::Rank;
use super::member_list::Membership;
use super::shown_name::ShownName;

pub(super) const NO_LONGER_MANAGED: &str = "Role sync no longer manages this role";

// Discord takes at most this many characters in an audit log reason.
const LIMIT: usize = 512;
const SEPARATOR: &str = "; ";

pub(super) fn membership(name: &ShownName, membership: Membership, rank: Option<&Rank>) -> String {
    let plain = name.plain();
    match (membership, rank) {
        (Membership::In, Some(rank)) => format!("{plain} is {} in the guild", rank.as_str()),
        (Membership::In, None) => format!("{plain} is in the guild"),
        (Membership::Outside, _) => format!("{plain} isn't in the guild"),
        (Membership::Unknown | Membership::MaybeRenamed, _) => linked(name),
    }
}

pub(super) fn linked(name: &ShownName) -> String {
    format!("Linked to {} in Minecraft", name.plain())
}

pub(super) fn unlinked(name: &ShownName) -> String {
    format!("Unlinked from {}", name.plain())
}

// A later sync that joins a waiting sync adds its reason after the earlier ones, so the reason
// covers each change of the merged sync. The earliest reasons give way when the text would pass
// Discord's limit.
pub(super) fn join(earlier: &mut String, later: String) {
    let mut parts: Vec<&str> = (earlier.split(SEPARATOR))
        .filter(|&part| part != later)
        .collect();
    parts.push(&later);
    let length = |parts: &[&str]| {
        parts.iter().map(|part| part.chars().count()).sum::<usize>()
            + SEPARATOR.len() * (parts.len() - 1)
    };
    while parts.len() > 1 && length(&parts) > LIMIT {
        parts.remove(0);
    }
    *earlier = parts.join(SEPARATOR);
}

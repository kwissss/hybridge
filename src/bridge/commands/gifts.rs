use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const GIFTS: Definition = lookup(
    "gifts",
    &[],
    "Gifts",
    "Show how many gifts a player gave and received",
    |core, invocation, now| core.start_lookup(Lookup::line(&GIFTS, gifts_answer), invocation, now),
);

fn gifts_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let gifts = &profile.member["player_stats"]["gifts"];
    let given = experience(&gifts["total_given"]);
    let received = experience(&gifts["total_received"]);
    if given == 0 && received == 0 {
        return Ok(format!(
            "{player} ({name}) has given and received no gifts."
        ));
    }
    Ok(format!(
        "{} ({name}) has given {} {} and received {}.",
        bold(player),
        bold(thousands(given)),
        noun(given, "gift", "gifts"),
        bold(thousands(received)),
    ))
}

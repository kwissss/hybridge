use std::cmp::Reverse;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{amount, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData};
use crate::bridge::{Settings, item_names};

pub const DEATHS: Definition = lookup(
    "deaths",
    &["death"],
    "Deaths",
    "Show how often a player died, and of what",
    |core, invocation, now| {
        let numbers = |data: ProfileData| [amount(&data.member["player_stats"]["deaths"]["total"])];
        let lookup =
            Lookup::with_profile_gains(&DEATHS, numbers, |profile, [total], settings, _| {
                let listed = listed_causes(profile, total, settings);
                Ok(deaths_line(profile, total, &listed))
            });
        core.start_lookup(lookup, invocation, now)
    },
);

const SHOWN_CAUSES: usize = 5;

fn deaths_line(profile: &MemberProfile, total: Count, listed: &str) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    if total.number == 0 {
        return format!("No deaths found for {player} ({name}).");
    }
    format!(
        "{} ({name}) died {} {}{listed}",
        bold(player),
        total.bold(),
        noun(total.number, "time", "times")
    )
}

// As many of the most frequent causes as the game shows after the total without its gain.
fn listed_causes(profile: &MemberProfile, total: Count, settings: &Settings) -> String {
    let deaths = &profile.member["player_stats"]["deaths"];
    let mut causes: Vec<(String, u64)> = (deaths.as_object().into_iter().flatten())
        .filter(|(id, _)| !["total", "unknown"].contains(&id.as_str()))
        .map(|(id, count)| (id, experience(count)))
        .filter(|(_, count)| *count > 0)
        .filter_map(|(id, count)| Some((item_names::from_id(id)?, count)))
        .collect();
    causes.sort_by_key(|(_, count)| Reverse(*count));
    causes.truncate(SHOWN_CAUSES);
    let total = Count::without_gain(total.number);
    let mut listed = String::new();
    // Hypixel sets no limit for the ID of a cause.
    for (cause, count) in causes {
        let longer = format!("{listed}, {cause} {}", thousands(count));
        if !profile.line_fits(&deaths_line(profile, total, &longer), settings) {
            break;
        }
        listed = longer;
    }
    listed
}

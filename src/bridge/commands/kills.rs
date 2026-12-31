use std::cmp::Reverse;

use super::Definition;
use super::mob_kills::kills_by_mob;
use super::profile_lookups::lookup;
use super::skyblock::amount;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile, ProfileData, line_with_gains};
use crate::bridge::{Settings, item_names};

pub const KILLS: Definition = lookup(
    "kills",
    &["kill"],
    "Kills",
    "Show how many mobs a player killed, and which ones most",
    |core, invocation, now| {
        let numbers =
            |data: ProfileData| vec![amount(&data.member["player_stats"]["kills"]["total"])];
        let lookup = Lookup::with_counts(&KILLS, numbers, |profile, counts, settings, _| {
            let listed = listed_kills(profile, counts[0], settings);
            line_with_gains(counts, profile.age, settings, |counts| {
                Ok(kills_line(profile, counts[0], &listed))
            })
        });
        core.start_lookup(lookup, invocation, now)
    },
);

const SHOWN_MOBS: usize = 5;

fn kills_line(profile: &MemberProfile, total: Count, listed: &str) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    if total.number == 0 {
        return format!("No kills found for {player} ({name}).");
    }
    format!(
        "{} ({name}) killed {} {}{listed}.",
        bold(player),
        total.bold(),
        noun(total.number, "mob", "mobs")
    )
}

// As many of the mobs with the most kills as the game shows after the total without its gain.
fn listed_kills(profile: &MemberProfile, total: Count, settings: &Settings) -> String {
    let mut mobs: Vec<(String, u64)> = (kills_by_mob(&profile.member).into_iter())
        .filter(|(_, count)| *count > 0)
        .filter_map(|(id, count)| Some((item_names::from_id(id)?, count)))
        .collect();
    mobs.sort_by_key(|(_, count)| Reverse(*count));
    mobs.truncate(SHOWN_MOBS);
    let total = Count::without_gain(total.number);
    let mut listed = String::new();
    let mut separator = noun(total.number, ", ", ", top kills ");
    // Hypixel sets no limit for the ID of a mob.
    for (mob, count) in mobs {
        let longer = format!("{listed}{separator}{mob} {}", thousands(count));
        if !profile.line_fits(&kills_line(profile, total, &longer), settings) {
            break;
        }
        listed = longer;
        separator = ", ";
    }
    listed
}

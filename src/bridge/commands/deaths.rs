use std::cmp::Reverse;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::in_game::GameLine;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{CommandAnswer, Settings, item_names};

pub const DEATHS: Definition = lookup(
    "deaths",
    &["death"],
    "Deaths",
    "Show how often a player died, and of what",
    |core, invocation, now| {
        let lookup = Lookup::new(&DEATHS, |profile, settings, _| {
            Ok(CommandAnswer::in_game(deaths_line(profile, settings)))
        });
        core.start_lookup(lookup, invocation, now)
    },
);

const SHOWN_CAUSES: usize = 5;

fn deaths_line(profile: &MemberProfile, settings: &Settings) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    let deaths = &profile.member["player_stats"]["deaths"];
    let total = experience(&deaths["total"]);
    if total == 0 {
        return format!("No deaths found for {player} ({name}).");
    }
    let mut causes: Vec<(String, u64)> = (deaths.as_object().into_iter().flatten())
        .filter(|(id, _)| !["total", "unknown"].contains(&id.as_str()))
        .map(|(id, count)| (id, experience(count)))
        .filter(|(_, count)| *count > 0)
        .filter_map(|(id, count)| Some((item_names::from_id(id)?, count)))
        .collect();
    causes.sort_by_key(|(_, count)| Reverse(*count));
    causes.truncate(SHOWN_CAUSES);
    let times = noun(total, "time", "times");
    let mut line = format!(
        "{} ({name}) died {} {times}",
        bold(player),
        bold(thousands(total))
    );
    // Hypixel sets no limit for the ID of a cause.
    for (cause, count) in causes {
        let longer = format!("{line}, {cause} {}", thousands(count));
        if !GameLine::fits_twice(&without_bold(&longer), settings.filtered_words()) {
            break;
        }
        line = longer;
    }
    line
}

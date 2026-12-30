use std::cmp::Reverse;

use super::Definition;
use super::mob_kills::kills_by_mob;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::in_game::GameLine;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{CommandAnswer, Settings, item_names};

pub const KILLS: Definition = lookup(
    "kills",
    &["kill"],
    "Kills",
    "Show how many mobs a player killed, and which ones most",
    |core, invocation, now| {
        let lookup = Lookup::new(&KILLS, |profile, settings, _| {
            Ok(CommandAnswer::in_game(kills_line(profile, settings)))
        });
        core.start_lookup(lookup, invocation, now)
    },
);

const SHOWN_MOBS: usize = 5;

fn kills_line(profile: &MemberProfile, settings: &Settings) -> String {
    let (player, name) = (&profile.player, &profile.profile);
    let total = experience(&profile.member["player_stats"]["kills"]["total"]);
    if total == 0 {
        return format!("No kills found for {player} ({name}).");
    }
    let mut mobs: Vec<(String, u64)> = (kills_by_mob(&profile.member).into_iter())
        .filter(|(_, count)| *count > 0)
        .filter_map(|(id, count)| Some((item_names::from_id(id)?, count)))
        .collect();
    mobs.sort_by_key(|(_, count)| Reverse(*count));
    mobs.truncate(SHOWN_MOBS);
    let mut line = format!(
        "{} ({name}) killed {} {}",
        bold(player),
        bold(thousands(total)),
        noun(total, "mob", "mobs")
    );
    let mut separator = noun(total, ", ", ", top kills ");
    // Hypixel sets no limit for the ID of a mob.
    for (mob, count) in mobs {
        let longer = format!("{line}{separator}{mob} {}", thousands(count));
        let whole = format!("{}.", without_bold(&longer));
        if !GameLine::fits_twice(&whole, settings.filtered_words()) {
            break;
        }
        line = longer;
        separator = ", ";
    }
    line + "."
}

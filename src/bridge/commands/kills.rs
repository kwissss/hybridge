use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::in_game::GameLine;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{CommandAnswer, Settings, item_names};

pub const KILLS: Definition = lookup(
    "kills",
    &[],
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
    let kills = &profile.member["player_stats"]["kills"];
    let total = experience(&kills["total"]);
    if total == 0 {
        return format!("No kills found for {player} ({name}).");
    }
    let mut by_mob: BTreeMap<&str, u64> = BTreeMap::new();
    for (id, count) in kills.as_object().into_iter().flatten() {
        if !["total", "unknown"].contains(&id.as_str()) {
            *by_mob.entry(without_level(id)).or_default() += experience(count);
        }
    }
    let mut mobs: Vec<(String, u64)> = (by_mob.into_iter())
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
    let mut separator = noun(total, ", ", ", most of them ");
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

// Hypixel counts a mob under its ID, and under its ID with a level, as in zealot_enderman_55.
fn without_level(id: &str) -> &str {
    match id.rsplit_once('_') {
        Some((mob, level)) if level.bytes().all(|byte| byte.is_ascii_digit()) => mob,
        _ => id,
    }
}

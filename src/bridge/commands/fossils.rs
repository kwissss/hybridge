use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{and_list, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const FOSSILS: Definition = lookup(
    "fossils",
    &["fossil"],
    "Fossils",
    "Show the fossils that a player donated",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&FOSSILS, fossils_answer), invocation, now)
    },
);

const FOSSIL_KINDS: [&str; 8] = [
    "Helix",
    "Claw",
    "Clubbed",
    "Footprint",
    "Spine",
    "Tusk",
    "Ugly",
    "Webbed",
];

fn fossils_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let data = &profile.member["glacite_player_data"];
    let is_donated = |kind: &str| {
        let mut donated = data["fossils_donated"].as_array().into_iter().flatten();
        donated.any(|id| *id == kind.to_uppercase())
    };
    let missing: Vec<&str> = (FOSSIL_KINDS.into_iter())
        .filter(|kind| !is_donated(kind))
        .collect();
    let dust = experience(&data["fossil_dust"]);
    if missing.len() == FOSSIL_KINDS.len() && dust == 0 {
        return Ok(format!("No fossils found for {player} ({name})."));
    }
    let donated = if missing.is_empty() {
        format!("{} fossils donated", bold("all 8"))
    } else {
        format!(
            "{} of 8 fossils donated, missing {}",
            bold(FOSSIL_KINDS.len() - missing.len()),
            and_list(&missing)
        )
    };
    let mut line = format!("{} ({name}) {donated}", bold(player));
    if dust > 0 {
        line.push_str(&format!(", {} dust", thousands(dust)));
    }
    Ok(line)
}

use std::time::SystemTime;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::CommandAnswer;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::cards::unix;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const ORES: Definition = lookup(
    "ores",
    &["ore"],
    "Ores",
    "Show how many ores a player mined",
    |core, invocation, now| {
        let lookup = Lookup::new(&ORES, |profile, _, wall| {
            ores_answer(profile, wall).map(CommandAnswer::in_game)
        });
        core.start_lookup(lookup, invocation, now)
    },
);

// A profile keeps the count of an older day.
fn today(profile: &MemberProfile, wall: SystemTime) -> u64 {
    let mining = &profile.member["mining_core"];
    // In days since 1970, in UTC.
    let day = mining["daily_ores_mined_day"].as_u64();
    if day == Some(unix(wall) / 86_400) {
        experience(&mining["daily_ores_mined"])
    } else {
        0
    }
}

fn ores_answer(profile: &MemberProfile, wall: SystemTime) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let total = experience(&profile.member["player_stats"]["pets"]["milestone"]["ores_mined"]);
    if total == 0 {
        return Ok(format!("No ores found for {player} ({name})."));
    }
    let ores = noun(total, "ore", "ores");
    let mut line = format!(
        "{} ({name}) {} {ores} mined",
        bold(player),
        bold(thousands(total))
    );
    let today = today(profile, wall);
    if today > 0 {
        line.push_str(&format!(", {} today", thousands(today)));
    }
    Ok(line)
}

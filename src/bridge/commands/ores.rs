use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::cards::unix;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const ORES: Definition = lookup(
    "ores",
    &[],
    "Ores",
    "Show how many ores a player mined",
    |core, invocation, now| core.start_lookup(Lookup::line(&ORES, ores_answer), invocation, now),
);

// The ores of the day on which Hypixel gave the data. A profile keeps the count of an older day.
fn today(profile: &MemberProfile) -> u64 {
    let mining = &profile.member["mining_core"];
    // In days since 1970, in UTC.
    let day = mining["daily_ores_mined_day"].as_u64();
    if day == Some(unix(profile.read_at) / 86_400) {
        experience(&mining["daily_ores_mined"])
    } else {
        0
    }
}

fn ores_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let total = experience(&profile.member["player_stats"]["pets"]["milestone"]["ores_mined"]);
    if total == 0 {
        return Ok(format!("No ores found for {player} ({name})."));
    }
    let noun = if total == 1 { "ore" } else { "ores" };
    let mut line = format!(
        "{} ({name}) {} {noun} mined",
        bold(player),
        bold(thousands(total))
    );
    let today = today(profile);
    if today > 0 {
        line.push_str(&format!(", {} today", thousands(today)));
    }
    Ok(line)
}

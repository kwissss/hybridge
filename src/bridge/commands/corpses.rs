use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount, kinds};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const CORPSES: Definition = Definition {
    other_names: &["mineshaft", "mineshafts"],
    ..lookup(
        "corpses",
        &["corpse"],
        "Corpses",
        "Show the Glacite corpses that a player looted",
        |core, invocation, now| {
            let lookup = Lookup::with_gains(&CORPSES, corpses_numbers, corpses_answer);
            core.start_lookup(lookup, invocation, now)
        },
    )
};

const CORPSE_KINDS: [&str; 4] = ["Lapis", "Umber", "Tungsten", "Vanguard"];

// The mineshafts come last.
fn corpses_numbers(member: &Value) -> [Option<u64>; 5] {
    let data = &member["glacite_player_data"];
    let looted = kinds(&data["corpses_looted"], CORPSE_KINDS.map(str::to_lowercase));
    let [lapis, umber, tungsten, vanguard] = looted;
    let mineshafts = amount(&data["mineshafts_entered"]);
    [lapis, umber, tungsten, vanguard, mineshafts]
}

fn corpses_answer(profile: &MemberProfile, counts: [Count; 5]) -> Answer {
    let [looted @ .., mineshafts] = counts;
    let (player, name) = (&profile.player, &profile.profile);
    let total: Count = looted.into_iter().sum();
    if total.number == 0 {
        return Ok(format!("No corpses found for {player} ({name})."));
    }
    let kinds: Vec<String> = (CORPSE_KINDS.iter().zip(looted))
        .map(|(kind, count)| format!("{kind} {count}"))
        .collect();
    let noun = if total.number == 1 {
        "corpse"
    } else {
        "corpses"
    };
    let mut line = format!(
        "{} ({name}) {} {noun}, {}",
        bold(player),
        total.bold(),
        kinds.join(", ")
    );
    if mineshafts.number > 0 {
        let noun = if mineshafts.number == 1 {
            "mineshaft"
        } else {
            "mineshafts"
        };
        line.push_str(&format!(", from {mineshafts} {noun}"));
    }
    Ok(line)
}

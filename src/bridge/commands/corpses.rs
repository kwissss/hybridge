use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const CORPSES: Definition = Definition {
    other_names: &["mineshaft", "mineshafts"],
    ..lookup(
        "corpses",
        &["corpse"],
        "Corpses",
        "Show the Glacite corpses that a player looted",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&CORPSES, corpses_answer), invocation, now)
        },
    )
};

const CORPSE_KINDS: [&str; 4] = ["Lapis", "Umber", "Tungsten", "Vanguard"];

fn corpses_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let data = &profile.member["glacite_player_data"];
    let looted = CORPSE_KINDS.map(|kind| experience(&data["corpses_looted"][kind.to_lowercase()]));
    let total: u64 = looted.iter().sum();
    if total == 0 {
        return Ok(format!("No corpses found for {player} ({name})."));
    }
    let kinds: Vec<String> = (CORPSE_KINDS.iter().zip(looted))
        .map(|(kind, count)| format!("{kind} {}", thousands(count)))
        .collect();
    let noun = if total == 1 { "corpse" } else { "corpses" };
    let mut line = format!(
        "{} ({name}) {} {noun}, {}",
        bold(player),
        bold(thousands(total)),
        kinds.join(", ")
    );
    let mineshafts = experience(&data["mineshafts_entered"]);
    if mineshafts > 0 {
        let noun = if mineshafts == 1 {
            "mineshaft"
        } else {
            "mineshafts"
        };
        line.push_str(&format!(", from {} {noun}", thousands(mineshafts)));
    }
    Ok(line)
}

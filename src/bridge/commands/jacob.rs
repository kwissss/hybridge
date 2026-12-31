use super::Definition;
use super::garden::CROPS;
use super::profile_lookups::lookup;
use super::skyblock::Answer;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const JACOB: Definition = Definition {
    other_names: &["jacobs", "jacobcontest", "contest"],
    ..lookup(
        "jacob",
        &[],
        "Jacob's Contests",
        "Show a player's medals of Jacob's Contests",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&JACOB, jacob_answer), invocation, now)
        },
    )
};

// Each medal from the best one on, and whether its number of crops shows.
const MEDALS: [(&str, bool); 5] = [
    ("Diamond", true),
    ("Platinum", true),
    ("Gold", true),
    ("Silver", false),
    ("Bronze", false),
];

fn jacob_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let jacob = &profile.member["jacobs_contest"];
    let contests = match jacob["contests"].as_object() {
        Some(contests) if !contests.is_empty() => contests,
        _ => return Ok(format!("{player} ({name}) has joined no Jacob's Contests.")),
    };
    let joined = contests.len() as u64;
    let mut line = format!(
        "{} ({name}) joined {} {}",
        bold(player),
        bold(thousands(joined)),
        noun(joined, "Jacob's Contest", "Jacob's Contests"),
    );
    let mut unit = " crops";
    for (medal, shows_crops) in MEDALS {
        let id = medal.to_lowercase();
        // Not `medals_inv`, which holds fewer medals than the player claimed.
        let medals = (contests.values()).filter(|contest| contest["claimed_medal"] == id.as_str());
        let count = medals.count() as u64;
        if count == 0 {
            continue;
        }
        line.push_str(&format!(", {} {medal}", thousands(count)));
        let listed = jacob["unique_brackets"][&id].as_array();
        let crops = listed.filter(|_| shows_crops).map_or(0, |listed| {
            let has = |id: &str| listed.iter().any(|crop| crop == id);
            CROPS.iter().filter(|crop| has(crop.id)).count()
        });
        if crops > 0 {
            line.push_str(&format!(" ({crops} of {}{unit})", CROPS.len()));
            unit = "";
        }
    }
    Ok(line)
}

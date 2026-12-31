use serde_json::Value;

use super::Definition;
use super::mob_kills::kills_of;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, amount};
use crate::bridge::answer_style::{and_list, noun};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DIANA: Definition = lookup(
    "diana",
    &["burrows"],
    "Mythological Ritual",
    "Show a player's burrows, chains, and rare kills with Diana",
    |core, invocation, now| {
        let lookup = Lookup::with_gains(&DIANA, diana_numbers, diana_answer);
        core.start_lookup(lookup, invocation, now)
    },
);

// The rare mobs of the ritual, which the game calls Elusive.
const ELUSIVE: [(&str, &str, &str); 4] = [
    ("minos_inquisitor", "Inquisitor", "Inquisitors"),
    ("king_minos", "King Minos", "King Minos"),
    ("manticore", "Manticore", "Manticores"),
    ("sphinx", "Sphinx", "Sphinxes"),
];

// The burrows, the chains, and then the kills.
fn diana_numbers(member: &Value) -> [Option<u64>; 6] {
    let mythos = &member["player_stats"]["mythos"];
    let burrows = amount(&mythos["burrows_dug_next"]["total"]);
    let chains = amount(&mythos["burrows_chains_complete"]["total"]);
    let [inquisitors, kings, manticores, sphinxes] = kills_of(member, ELUSIVE.map(|(id, ..)| id));
    [burrows, chains, inquisitors, kings, manticores, sphinxes]
}

fn diana_answer(profile: &MemberProfile, counts: [Count; 6]) -> Answer {
    let [burrows, chains, kills @ ..] = counts;
    let (player, name) = (&profile.player, &profile.profile);
    let killed: Vec<String> = (ELUSIVE.into_iter().zip(kills))
        .filter(|(_, count)| count.number > 0)
        .map(|((_, one, many), count)| {
            format!("{} {}", count.bold(), noun(count.number, one, many))
        })
        .collect();
    if burrows.number == 0 && killed.is_empty() {
        return Ok(format!("{player} ({name}) has dug no burrows."));
    }
    let mut done = vec![
        format!(
            "dug {} {}",
            burrows.bold(),
            noun(burrows.number, "burrow", "burrows")
        ),
        format!(
            "finished {} {}",
            chains.bold(),
            noun(chains.number, "chain", "chains")
        ),
    ];
    if !killed.is_empty() {
        done.push(format!("killed {}", and_list(&killed)));
    }
    Ok(format!("{} ({name}) {}.", bold(player), and_list(&done)))
}

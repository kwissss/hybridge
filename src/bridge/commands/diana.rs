use super::Definition;
use super::mob_kills::kills_by_mob;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{and_list, noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const DIANA: Definition = lookup(
    "diana",
    &["burrows"],
    "Mythological Ritual",
    "Show a player's burrows, chains, and rare kills with Diana",
    |core, invocation, now| core.start_lookup(Lookup::line(&DIANA, diana_answer), invocation, now),
);

// The rare mobs of the ritual, which the game calls Elusive.
const ELUSIVE: [(&str, &str, &str); 4] = [
    ("minos_inquisitor", "Inquisitor", "Inquisitors"),
    ("king_minos", "King Minos", "King Minos"),
    ("manticore", "Manticore", "Manticores"),
    ("sphinx", "Sphinx", "Sphinxes"),
];

fn diana_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let mythos = &profile.member["player_stats"]["mythos"];
    let burrows = experience(&mythos["burrows_dug_next"]["total"]);
    let chains = experience(&mythos["burrows_chains_complete"]["total"]);
    let kills = kills_by_mob(&profile.member);
    let killed: Vec<String> = (ELUSIVE.into_iter())
        .filter_map(|(id, one, many)| {
            let count = kills.get(id).copied().filter(|count| *count > 0)?;
            Some(format!(
                "{} {}",
                bold(thousands(count)),
                noun(count, one, many)
            ))
        })
        .collect();
    if burrows == 0 && killed.is_empty() {
        return Ok(format!("{player} ({name}) has dug no burrows."));
    }
    let mut done = vec![
        format!(
            "dug {} {}",
            bold(thousands(burrows)),
            noun(burrows, "burrow", "burrows")
        ),
        format!(
            "finished {} {}",
            bold(thousands(chains)),
            noun(chains, "chain", "chains")
        ),
    ];
    if !killed.is_empty() {
        done.push(format!("killed {}", and_list(&killed)));
    }
    Ok(format!("{} ({name}) {}.", bold(player), and_list(&done)))
}

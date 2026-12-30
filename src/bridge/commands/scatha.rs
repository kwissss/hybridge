use super::Definition;
use super::mob_kills::kills_by_mob;
use super::profile_lookups::lookup;
use super::skyblock::Answer;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const SCATHA: Definition = lookup(
    "scatha",
    &["scathas"],
    "Scathas",
    "Show how many Stoneworms and Scathas a player killed",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&SCATHA, scatha_answer), invocation, now)
    },
);

fn scatha_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let kills = kills_by_mob(&profile.member);
    let kills_of = |mob: &str| kills.get(mob).copied().unwrap_or(0);
    // The game calls the worm a Stoneworm, and its ID kept the old name.
    let (worms, scathas) = (kills_of("worm"), kills_of("scatha"));
    let all = worms + scathas;
    if all == 0 {
        return Ok(format!(
            "{player} ({name}) has killed no Stoneworms and no Scathas."
        ));
    }
    let share = (scathas as f64 * 100.0 / all as f64).round();
    Ok(format!(
        "{} ({name}) killed {} {} and {} {}, {} of them Scathas.",
        bold(player),
        bold(thousands(worms)),
        noun(worms, "Stoneworm", "Stoneworms"),
        bold(thousands(scathas)),
        noun(scathas, "Scatha", "Scathas"),
        bold(format!("{share}%")),
    ))
}

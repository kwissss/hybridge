use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const CHOCOLATE: Definition = Definition {
    other_names: &["chocolatefactory", "factory"],
    ..lookup(
        "chocolate",
        &["choc", "cf"],
        "Chocolate Factory",
        "Show a player's Chocolate Factory and rabbits",
        |core, invocation, now| {
            core.start_lookup(Lookup::line(&CHOCOLATE, chocolate_answer), invocation, now)
        },
    )
};

fn chocolate_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let easter = &profile.member["events"]["easter"];
    let level = experience(&easter["chocolate_level"]);
    if level == 0 {
        return Ok(format!("{player} ({name}) has no Chocolate Factory."));
    }
    // Beside the count of each rabbit, the object holds the eggs and the places, which are no numbers.
    let rabbits = (easter["rabbits"].as_object().into_iter().flatten())
        .filter(|(_, count)| count.is_number())
        .count() as u64;
    let chocolate = experience(&easter["total_chocolate"]);
    Ok(format!(
        "{} ({name}) Chocolate Factory prestige {}, {} all-time chocolate, {} unique {}",
        bold(player),
        bold(level),
        bold(shortened(chocolate)),
        bold(thousands(rabbits)),
        noun(rabbits, "rabbit", "rabbits")
    ))
}

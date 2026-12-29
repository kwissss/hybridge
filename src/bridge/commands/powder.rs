use std::time::Instant;

use serde_json::Value;

use super::profile_lookups::{listed, lookup};
use super::skyblock::{Answer, choice, experience, pick};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::shortened;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core, mining_tree};

pub const POWDER: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        choice("type", "One type, such as mithril", &POWDERS),
    ],
    ..lookup(
        "powder",
        &[],
        "Powder",
        "Show a player's total powder",
        powder,
    )
};

const POWDERS: [&str; 3] = ["Mithril", "Gemstone", "Glacite"];

fn powder(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let powder = pick(&invocation, &POWDERS, |name| name).copied();
    let lookup = Lookup::line(&POWDER, move |profile| powder_answer(profile, powder));
    core.start_lookup(lookup, invocation, now)
}

// The available powder, and what a reset of the tree gives back. The powder spent on Core of the
// Mountain is not in it. Hypixel's own powder_mithril_total is wrong, and can be negative.
fn total(member: &Value, powder: &str) -> u64 {
    let core = &member["mining_core"];
    let name = powder.to_lowercase();
    let held = experience(&core[format!("powder_{name}")]);
    if mining_tree::is_old(member) {
        // There, the field has only the available powder.
        held + experience(&core[format!("powder_spent_{name}")])
    } else {
        held
    }
}

fn powder_answer(profile: &MemberProfile, powder: Option<&str>) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let totals: Vec<(&str, u64)> = (POWDERS.into_iter())
        .filter(|one| powder.is_none_or(|powder| powder == *one))
        .map(|one| (one, total(&profile.member, one)))
        .collect();
    if totals.iter().all(|(_, total)| *total == 0) {
        let powder = powder.map_or("powder".into(), |one| format!("{one} powder"));
        return Ok(format!("No {powder} found for {player} ({name})."));
    }
    let totals: Vec<(String, String)> = (totals.into_iter())
        .map(|(name, total)| (name.into(), shortened(total)))
        .collect();
    Ok(format!(
        "{} ({name}) total powder, {}",
        bold(player),
        listed(&totals)
    ))
}

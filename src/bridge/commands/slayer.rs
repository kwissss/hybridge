use std::time::Instant;

use super::profile_lookups::lookup;
use super::skyblock::{Answer, Levels, choice, experience, level_of, names, pick};
use super::{Definition, Invocation, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

pub const SLAYER: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        choice("slayer", "One slayer, such as zombie", &SLAYER_NAMES),
    ],
    ..lookup(
        "slayer",
        &["slayers"],
        "Slayers",
        "Show a player's slayer levels, or one slayer",
        slayer,
    )
};

const SLAYER_NAMES: [&str; SLAYERS.len()] = names!(SLAYERS);

struct Slayer {
    name: &'static str,
    levels: &'static [u64],
}

// The slayer experience for each level, from the SkyBlock wiki. Pridge colors a slayer
// answer by these names.
const SLAYERS: [Slayer; 6] = [
    Slayer {
        name: "Zombie",
        levels: &[5, 15, 200, 1000, 5000, 20000, 100000, 400000, 1000000],
    },
    Slayer {
        name: "Spider",
        levels: &[10, 25, 200, 1000, 5000, 20000, 100000, 400000, 1000000],
    },
    Slayer {
        name: "Wolf",
        levels: &[10, 30, 250, 1500, 5000, 20000, 100000, 400000, 1000000],
    },
    Slayer {
        name: "Enderman",
        levels: &[10, 30, 250, 1500, 5000, 20000, 100000, 400000, 1000000],
    },
    Slayer {
        name: "Blaze",
        levels: &[10, 30, 250, 1500, 5000, 20000, 100000, 400000, 1000000],
    },
    Slayer {
        name: "Vampire",
        levels: &[20, 75, 240, 840, 2400],
    },
];

fn slayer(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let slayer = pick(&invocation, &SLAYERS, |s| s.name);
    let lookup = Lookup::with_gains(
        &SLAYER,
        move |member| [slayer.and_then(|slayer| slayer_xp(member, slayer))],
        move |profile, [xp]| slayer_answer(profile, slayer, xp),
    );
    core.start_lookup(lookup, invocation, now)
}

fn slayer_xp(member: &serde_json::Value, slayer: &Slayer) -> Option<u64> {
    let bosses = &member["slayer"]["slayer_bosses"];
    let xp = || experience(&bosses[slayer.name.to_lowercase()]["xp"]);
    bosses.is_object().then(xp)
}

pub(super) fn slayer_levels(member: &serde_json::Value) -> Levels {
    SLAYERS
        .iter()
        .map(|slayer| {
            let level = level_of(slayer_xp(member, slayer).unwrap_or(0), slayer.levels);
            (slayer.name, level)
        })
        .collect()
}

fn slayer_answer(profile: &MemberProfile, slayer: Option<&Slayer>, xp: Count) -> Answer {
    let Some(slayer) = slayer else {
        let listed: Vec<String> = SLAYERS
            .iter()
            .zip(slayer_levels(&profile.member))
            .map(|(slayer, (name, level))| {
                let xp = slayer_xp(&profile.member, slayer).unwrap_or(0);
                format!("{name} {} ({} XP)", bold(level), shortened(xp))
            })
            .collect();
        return Ok(format!(
            "{} ({}) slayers, {}",
            bold(&profile.player),
            profile.profile,
            listed.join(", "),
        ));
    };
    let boss = &profile.member["slayer"]["slayer_bosses"][slayer.name.to_lowercase()];
    let kills: Vec<String> = (0..5)
        .map(|tier| thousands(experience(&boss[format!("boss_kills_tier_{tier}")])))
        .collect();
    // Pridge redraws a line in the exact shape of its slayer rule as a block.
    Ok(format!(
        "{} slayer data for {} ({}): Total XP: {} | Tier kills: ({})",
        slayer.name,
        bold(&profile.player),
        profile.profile,
        xp.bold(),
        kills.join(" | ")
    ))
}

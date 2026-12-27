use std::time::{Duration, Instant};

use serde_json::Value;

use super::skyblock::{Answer, and_list, api_off, experience, profile_card};
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, OPTIONAL_PLAYER,
    Run,
};
use crate::bridge::answer_style::{duration, shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::setting_fields::capitalized;
use crate::bridge::{Action, Core};

pub const BESTIARY: Definition = lookup(
    "bestiary",
    &["be"],
    "Bestiary",
    "Show a player's bestiary milestone",
    |core, invocation, now| core.start_lookup(Lookup::Bestiary, invocation, now),
);

const FLOORS: [&str; 14] = [
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "M1", "M2", "M3", "M4", "M5", "M6", "M7",
];

pub const FLOOR: Definition = Definition {
    arguments: &[
        Argument {
            name: "floor",
            description: "A floor, or a Master Mode floor",
            max_length: 2,
            required: true,
            kind: Kind::Choice(&FLOORS),
        },
        OPTIONAL_PLAYER,
    ],
    prefix_names: &[FLOORS.split_at(7).0, FLOORS.split_at(7).1],
    second_words: &[],
    ..lookup(
        "floor",
        &[],
        "Dungeon Floor",
        "Show a player's runs of a dungeon floor",
        floor,
    )
};

fn floor(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    // A lookup takes its player from the first argument, so the floor in front comes out.
    let mut arguments = invocation.arguments.into_iter();
    let floor = arguments.next().unwrap_or_default();
    invocation.arguments = arguments.collect();
    core.start_lookup(Lookup::Floor(floor), invocation, now)
}

pub const KUUDRA: Definition = lookup(
    "kuudra",
    &[],
    "Kuudra",
    "Show a player's Kuudra runs",
    |core, invocation, now| core.start_lookup(Lookup::Kuudra, invocation, now),
);

pub const TROPHY_FISH: Definition = lookup(
    "trophyfish",
    &["tf"],
    "Trophy Fish",
    "Show a player's trophy fish",
    |core, invocation, now| core.start_lookup(Lookup::TrophyFish, invocation, now),
);

pub const ESSENCE: Definition = lookup(
    "essence",
    &[],
    "Essence",
    "Show a player's essence",
    |core, invocation, now| core.start_lookup(Lookup::Essence, invocation, now),
);

pub const PURSE: Definition = lookup(
    "purse",
    &["bank"],
    "Purse and Bank",
    "Show the coins in a player's purse and bank",
    |core, invocation, now| core.start_lookup(Lookup::Purse, invocation, now),
);

pub(super) const COMMANDS: &[Definition] = &[BESTIARY, FLOOR, KUUDRA, TROPHY_FISH, ESSENCE, PURSE];

const fn lookup(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        name,
        aliases,
        title,
        description,
        category: Some(Category::SkyBlock),
        game_help: None,
        level: Level::Everyone,
        cooldown: CORRECTION_COOLDOWN,
        arguments: &[OPTIONAL_PLAYER],
        run: Run::Answer(run),
        limit: None,
        approval: None,
        link_hint: false,
        always_in_game: false,
        grantable: false,
        prefix_names: &[],
        second_words: &[],
        switch: None,
    }
}

pub fn bestiary_answer(profile: &MemberProfile) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let milestone = &profile.member["bestiary"]["milestone"]["last_claimed_milestone"];
    // The profile has no field for the milestone itself, which can be higher until the player
    // claims its reward.
    let (line, fact) = match experience(milestone) {
        0 => (
            format!("{player} ({name}) has claimed no bestiary milestone."),
            "None claimed".into(),
        ),
        claimed => {
            let fact = format!("{}, counting claimed rewards", thousands(claimed));
            let line = format!(
                "Bestiary milestone for {} ({name}) is {}, counting claimed rewards.",
                bold(player),
                bold(thousands(claimed))
            );
            (line, fact)
        }
    };
    let facts = vec![("Bestiary Milestone".into(), fact)];
    Ok((line, profile_card(profile, facts)))
}

pub fn floor_answer(profile: &MemberProfile, floor: &str) -> Answer {
    let (kind, number) = match floor.strip_prefix('M') {
        Some(number) => ("master_catacombs", number),
        None => ("catacombs", floor.trim_start_matches('F')),
    };
    let runs = &profile.member["dungeons"]["dungeon_types"][kind];
    let (player, name) = (&profile.player, &profile.profile);
    let completions = experience(&runs["tier_completions"][number]);
    let mut facts = vec![(format!("{floor} Completions"), thousands(completions))];
    if completions == 0 {
        let line = format!("{player} ({name}) has no {floor} completions.");
        return Ok((line, profile_card(profile, facts)));
    }
    let [fastest, s, s_plus] =
        ["fastest_time", "fastest_time_s", "fastest_time_s_plus"].map(|key| {
            let milliseconds = &runs[key][number];
            if milliseconds.is_number() {
                duration(Duration::from_millis(experience(milliseconds)))
            } else {
                "none".into()
            }
        });
    let time = |time: &String| match time.as_str() {
        "none" => time.clone(),
        time => bold(time),
    };
    // Pridge redraws a line in the exact shape of its floor rule as a block.
    let line = format!(
        "{floor} data for {} ({name}): Completions: {} | Fastest time: {} | \
         Fastest time (S): {} | Fastest time (S+): {}",
        bold(player),
        bold(thousands(completions)),
        time(&fastest),
        time(&s),
        time(&s_plus)
    );
    facts.extend([
        ("Fastest Time".into(), fastest),
        ("Fastest Time (S)".into(), s),
        ("Fastest Time (S+)".into(), s_plus),
    ]);
    Ok((line, profile_card(profile, facts)))
}

// Each tier by its name in the profile and in the game.
const KUUDRA_TIERS: [(&str, &str); 5] = [
    ("none", "Basic"),
    ("hot", "Hot"),
    ("burning", "Burning"),
    ("fiery", "Fiery"),
    ("infernal", "Infernal"),
];

pub fn kuudra_answer(profile: &MemberProfile) -> Answer {
    let runs = &profile.member["nether_island_player_data"]["kuudra_completed_tiers"];
    let counts = KUUDRA_TIERS
        .map(|(key, name)| (name.to_string(), thousands(experience(&runs[key]))))
        .to_vec();
    let line = format!(
        "Kuudra runs for {} ({}) are {}.",
        bold(&profile.player),
        profile.profile,
        listed(&counts)
    );
    Ok((line, profile_card(profile, counts)))
}

fn listed(counts: &[(String, String)]) -> String {
    let items: Vec<String> = (counts.iter())
        .map(|(name, count)| format!("{name} {}", bold(count)))
        .collect();
    and_list(&items)
}

const TROPHY_FISH_KINDS: usize = 18;

pub fn trophy_fish_answer(profile: &MemberProfile) -> Answer {
    let fish = profile.member["trophy_fish"].as_object();
    // The fish caught in a tier, one count for each kind.
    let caught = |tier: &str| -> Vec<u64> {
        (fish.into_iter().flatten())
            .filter(|(key, _)| key.ends_with(&format!("_{tier}")))
            .map(|(_, count)| experience(count))
            .filter(|&count| count > 0)
            .collect()
    };
    let tiers =
        ["Bronze", "Silver", "Gold", "Diamond"].map(|tier| (tier, caught(&tier.to_lowercase())));
    let total: u64 = tiers.iter().flat_map(|(_, counts)| counts).sum();
    // Pridge redraws a line in the exact shape of its trophy fish rule as a block, and that rule
    // takes no comma in the total.
    let mut line = format!(
        "Trophy fish for {} ({}): Total: {}",
        bold(&profile.player),
        profile.profile,
        bold(total)
    );
    let mut facts = vec![("Total".into(), thousands(total))];
    for (tier, counts) in tiers {
        let kinds = counts.len();
        line.push_str(&format!(" | {tier}: {kinds}/{TROPHY_FISH_KINDS}"));
        facts.push((tier.into(), format!("{kinds} of {TROPHY_FISH_KINDS}")));
    }
    Ok((line, profile_card(profile, facts)))
}

pub fn essence_answer(profile: &MemberProfile) -> Answer {
    let essence = &profile.member["currencies"]["essence"];
    // The Inventory API covers the essence too, so a profile without both has it turned off.
    if essence.is_null() && profile.member["inventory"]["inv_contents"].is_null() {
        return Err(api_off("Inventory", profile));
    }
    let mut types: Vec<(String, u64)> = (essence.as_object().into_iter().flatten())
        .map(|(key, kind)| {
            let name = capitalized(&key.to_lowercase().replace('_', " "));
            (name, experience(&kind["current"]))
        })
        .filter(|(_, count)| *count > 0)
        .collect();
    types.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let (player, name) = (&profile.player, &profile.profile);
    if types.is_empty() {
        let facts = vec![("Essence".into(), "None".into())];
        let line = format!("{player} ({name}) has no essence.");
        return Ok((line, profile_card(profile, facts)));
    }
    let counts: Vec<(String, String)> = (types.into_iter())
        .map(|(name, count)| (name, thousands(count)))
        .collect();
    // Pridge shows a line with ": " as a Discord message.
    let line = format!(
        "Essence for {} ({name}) is {}.",
        bold(player),
        listed(&counts)
    )
    .replace(": ", " - ");
    let facts = (counts.into_iter())
        .map(|(name, count)| (OutsideText::from(name).to_string(), count))
        .collect();
    Ok((line, profile_card(profile, facts)))
}

pub fn purse_answer(profile: &MemberProfile) -> Answer {
    let coins = |value: &Value| value.is_number().then(|| experience(value));
    let purse = coins(&profile.member["currencies"]["coin_purse"]);
    let personal = coins(&profile.member["profile"]["bank_account"]).filter(|&coins| coins > 0);
    let (player, name) = (&profile.player, &profile.profile);
    let known: Vec<(u64, &str)> = [
        (purse, "purse"),
        (profile.bank, "bank"),
        (personal, "personal bank"),
    ]
    .into_iter()
    .filter_map(|(coins, place)| coins.map(|coins| (coins, place)))
    .collect();
    let Some(&(first, _)) = known.first() else {
        return Err(format!(
            "The Hypixel API shows no coins for {player} ({name}). The Banking API may be \
             off."
        ));
    };
    let noun = if first == 1 { " coin" } else { " coins" };
    let places: Vec<String> = (known.iter().enumerate())
        .map(|(i, &(coins, place))| {
            let noun = if i == 0 { noun } else { "" };
            format!("{}{noun} in the {place}", bold(shortened(coins)))
        })
        .collect();
    let mut line = format!("{} ({name}) has {}", bold(player), and_list(&places));
    if purse.is_none() {
        line.push_str(", and the purse is unknown");
    }
    if profile.bank.is_none() {
        line.push_str(", and the bank is hidden");
    }
    line.push('.');
    let mut facts = vec![
        ("Purse".into(), purse.map_or("Unknown".into(), thousands)),
        (
            "Bank".into(),
            profile.bank.map_or("Hidden".into(), thousands),
        ),
    ];
    facts.extend(personal.map(|coins| ("Personal Bank".into(), thousands(coins))));
    Ok((line, profile_card(profile, facts)))
}

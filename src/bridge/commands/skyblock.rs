use std::time::Instant;

use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, OPTIONAL_PLAYER,
    Run,
};
use crate::bridge::Card;
use crate::bridge::answer_style::{shortened, thousands};
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::Lookup;
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::{Action, Core};

pub const SKILLS: Definition = Definition {
    name: "skills",
    aliases: &["skill", "sa"],
    title: "Skills",
    description: "Show a player's skill average, or one skill",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[
        OPTIONAL_PLAYER,
        choice("skill", "One skill, such as farming", &SKILL_NAMES),
    ],
    run: Run::Answer(skills),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub const CATACOMBS: Definition = Definition {
    name: "catacombs",
    aliases: &["cata", "dungeons"],
    title: "Catacombs",
    description: "Show a player's Catacombs level, or one class level",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[
        OPTIONAL_PLAYER,
        choice("class", "One class, such as mage", &CLASSES),
    ],
    run: Run::Answer(catacombs),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub const SLAYER: Definition = Definition {
    name: "slayer",
    aliases: &["slayers"],
    title: "Slayers",
    description: "Show a player's slayer levels, or one slayer",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[
        OPTIONAL_PLAYER,
        choice("slayer", "One slayer, such as zombie", &SLAYER_NAMES),
    ],
    run: Run::Answer(slayer),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[SKILLS, CATACOMBS, SLAYER];

const fn choice(
    name: &'static str,
    description: &'static str,
    known: &'static [&'static str],
) -> Argument {
    Argument {
        name,
        description,
        max_length: 16,
        required: false,
        kind: Kind::Word(known),
    }
}

macro_rules! names {
    ($entries:ident) => {{
        let mut names = [""; $entries.len()];
        let mut at = 0;
        while at < names.len() {
            names[at] = $entries[at].name;
            at += 1;
        }
        names
    }};
}

const SKILL_NAMES: [&str; SKILL_LIST.len()] = names!(SKILL_LIST);
const SLAYER_NAMES: [&str; SLAYERS.len()] = names!(SLAYERS);

pub struct Skill {
    name: &'static str,
    max_level: usize,
    // The levels above max_level that the member unlocked.
    unlocked: fn(&serde_json::Value) -> usize,
}

// The skills of the skill average, in the order of Hypixel's skills resource. The
// cosmetic skills, Runecrafting and Social, do not count.
const SKILL_LIST: [Skill; 10] = [
    // Farming above 50 needs the Jacob's contest perk, one level for each upgrade.
    capped("Farming", 50, |member| {
        level_count(&member["jacobs_contest"]["perks"]["farming_level_cap"])
    }),
    skill("Mining", 60),
    skill("Combat", 60),
    // Foraging counts up to its highest cap, 57, for every player, because the
    // profile does not show every unlock above 50 reliably.
    skill("Foraging", 57),
    skill("Fishing", 50),
    skill("Enchanting", 60),
    skill("Alchemy", 50),
    skill("Carpentry", 50),
    // Taming above 50 needs one pet type sacrificed for each level.
    capped("Taming", 50, |member| {
        member["pets_data"]["pet_care"]["pet_types_sacrificed"]
            .as_array()
            .map_or(0, Vec::len)
    }),
    skill("Hunting", 50),
];

fn level_count(value: &serde_json::Value) -> usize {
    value.as_u64().unwrap_or(0) as usize
}

const fn skill(name: &'static str, max_level: usize) -> Skill {
    capped(name, max_level, |_| 0)
}

const fn capped(
    name: &'static str,
    max_level: usize,
    unlocked: fn(&serde_json::Value) -> usize,
) -> Skill {
    Skill {
        name,
        max_level,
        unlocked,
    }
}

// The total experience for each level, from Hypixel's /v2/resources/skyblock/skills.
// Every skill above shares this table up to its highest level.
const SKILL_XP: [u64; 60] = [
    50, 175, 375, 675, 1175, 1925, 2925, 4425, 6425, 9925, 14925, 22425, 32425, 47425, 67425,
    97425, 147425, 222425, 322425, 522425, 822425, 1222425, 1722425, 2322425, 3022425, 3822425,
    4722425, 5722425, 6822425, 8022425, 9322425, 10722425, 12222425, 13822425, 15522425, 17322425,
    19222425, 21222425, 23322425, 25522425, 27822425, 30222425, 32722425, 35322425, 38072425,
    40972425, 44072425, 47472425, 51172425, 55172425, 59472425, 64072425, 68972425, 74172425,
    79672425, 85472425, 91572425, 97972425, 104672425, 111672425,
];

// The total experience for each Catacombs and class level. Hypixel's API has no such
// table, so it comes from the SkyBlock wiki. Levels past 50 are cosmetic, so the
// experience after 50 shows as overflow.
const DUNGEON_XP: [u64; 50] = [
    50, 125, 235, 395, 625, 955, 1425, 2095, 3045, 4385, 6275, 8940, 12700, 17960, 25340, 35640,
    50040, 70040, 97640, 135640, 188140, 259640, 356640, 488640, 668640, 911640, 1239640, 1684640,
    2284640, 3084640, 4149640, 5559640, 7459640, 9959640, 13259640, 17559640, 23159640, 30359640,
    39559640, 51559640, 66559640, 85559640, 109559640, 139559640, 177559640, 225559640, 285559640,
    360559640, 453559640, 569809640,
];

const CLASSES: [&str; 5] = ["Healer", "Mage", "Berserk", "Archer", "Tank"];

pub struct Slayer {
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

// The second argument names one entry, and an unknown name gets an answer that lists the names.
fn pick<'a, T>(
    invocation: &Invocation,
    entries: &'a [T],
    name: fn(&T) -> &'static str,
) -> Result<Option<&'a T>, String> {
    let Some(wanted) = invocation.arguments.get(1).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let entry = (entries.iter()).find(|entry| name(entry).eq_ignore_ascii_case(wanted));
    if entry.is_some() {
        return Ok(entry);
    }
    let names: Vec<String> = entries.iter().map(|e| name(e).to_string()).collect();
    Err(format!(
        "That is not a {}. Name one of {}.",
        invocation.definition.arguments[1].name,
        and_list(&names)
    ))
}

fn skills(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    match pick(&invocation, &SKILL_LIST, |s| s.name) {
        Ok(skill) => core.start_lookup(Lookup::Skills(skill), invocation, now),
        Err(text) => core.lookup_failure(&SKILLS, invocation.requester, text),
    }
}

fn catacombs(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    match pick(&invocation, &CLASSES, |c| *c) {
        Ok(class) => core.start_lookup(Lookup::Catacombs(class.copied()), invocation, now),
        Err(text) => core.lookup_failure(&CATACOMBS, invocation.requester, text),
    }
}

fn slayer(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    match pick(&invocation, &SLAYERS, |s| s.name) {
        Ok(slayer) => core.start_lookup(Lookup::Slayer(slayer), invocation, now),
        Err(text) => core.lookup_failure(&SLAYER, invocation.requester, text),
    }
}

pub(in crate::bridge) fn and_list(items: &[String]) -> String {
    listed(items, "and")
}

pub(super) fn or_list(items: &[String]) -> String {
    listed(items, "or")
}

fn listed(items: &[String], conjunction: &str) -> String {
    match items.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, others)) => format!("{} {conjunction} {last}", others.join(", ")),
        None => String::new(),
    }
}

fn level_of(experience: u64, totals: &[u64]) -> usize {
    totals.iter().filter(|&&total| total <= experience).count()
}

fn level_list(levels: &[(&str, usize)]) -> (String, Vec<(String, String)>) {
    let listed: Vec<String> = levels
        .iter()
        .map(|(name, level)| format!("{name} {level}"))
        .collect();
    let fields = levels
        .iter()
        .map(|(name, level)| (name.to_string(), level.to_string()))
        .collect();
    (and_list(&listed), fields)
}

pub(super) fn profile_card(profile: &MemberProfile, mut facts: Vec<(String, String)>) -> Card {
    facts.push(("Profile".into(), profile.profile.clone()));
    let title = format!("**{}**", OutsideText::from(&profile.player));
    Card::in_depth(GREEN, Some(profile.uuid), vec![title], Vec::new()).with_facts(facts)
}

fn level_answer(name: &str, profile: &MemberProfile, experience: u64, totals: &[u64]) -> Answer {
    let level = level_of(experience, totals);
    let (label, rest) = match totals.get(level) {
        Some(next) => (format!("XP for level {}", level + 1), next - experience),
        None => ("Overflow XP".into(), experience - totals[totals.len() - 1]),
    };
    pridge_level(name, profile, level as u64, experience, label, rest)
}

// Pridge redraws a line in the exact shape of one of its two level rules as a block.
pub(super) fn pridge_level(
    name: &str,
    profile: &MemberProfile,
    level: u64,
    experience: u64,
    label: String,
    rest: u64,
) -> Answer {
    let line = format!(
        "{name} level for {} ({}): {} | Total XP: {} | {label}: {}",
        bold(&profile.player),
        profile.profile,
        bold(thousands(level)),
        thousands(experience),
        thousands(rest)
    );
    let fields = vec![
        (format!("{name} Level"), level.to_string()),
        ("Total XP".into(), thousands(experience)),
        (label, thousands(rest)),
    ];
    Ok((line, profile_card(profile, fields)))
}

// The game line and the card of a lookup, or the text of a failure.
pub type Answer = Result<(String, Card), String>;

pub(super) fn experience(value: &serde_json::Value) -> u64 {
    value.as_f64().unwrap_or(0.0) as u64
}

// None while the player turned the Skills API off: the profile then has no skill experience at all.
fn skill_experience(member: &serde_json::Value) -> Option<&serde_json::Value> {
    Some(&member["player_data"]["experience"]).filter(|all| all.is_object())
}

fn skill_xp(all: &serde_json::Value, skill: &Skill) -> u64 {
    experience(&all[format!("SKILL_{}", skill.name.to_uppercase())])
}

fn skill_totals(member: &serde_json::Value, skill: &Skill) -> &'static [u64] {
    let cap = skill.max_level + (skill.unlocked)(member);
    &SKILL_XP[..cap.min(SKILL_XP.len())]
}

type Levels = Vec<(&'static str, usize)>;

fn skill_levels(member: &serde_json::Value, all: &serde_json::Value) -> Levels {
    SKILL_LIST
        .iter()
        .map(|skill| {
            let level = level_of(skill_xp(all, skill), skill_totals(member, skill));
            (skill.name, level)
        })
        .collect()
}

fn average_level(levels: &Levels) -> f64 {
    levels.iter().map(|(_, level)| level).sum::<usize>() as f64 / levels.len() as f64
}

fn catacombs_level(member: &serde_json::Value) -> usize {
    let catacombs = &member["dungeons"]["dungeon_types"]["catacombs"];
    level_of(experience(&catacombs["experience"]), &DUNGEON_XP)
}

fn slayer_xp(member: &serde_json::Value, slayer: &Slayer) -> u64 {
    experience(&member["slayer"]["slayer_bosses"][slayer.name.to_lowercase()]["xp"])
}

fn slayer_levels(member: &serde_json::Value) -> Levels {
    SLAYERS
        .iter()
        .map(|slayer| {
            let level = level_of(slayer_xp(member, slayer), slayer.levels);
            (slayer.name, level)
        })
        .collect()
}

// The levels of the three lookups in one line, for the card of a join request.
pub fn levels_line(member: &serde_json::Value) -> String {
    let average = skill_experience(member).map(|all| {
        let average = average_level(&skill_levels(member, all));
        format!("Skill average {average:.1}")
    });
    let slayers: Vec<String> = (slayer_levels(member).iter())
        .map(|(_, level)| level.to_string())
        .collect();
    let mut parts: Vec<String> = average.into_iter().collect();
    parts.push(format!("Catacombs {}", catacombs_level(member)));
    parts.push(format!("Slayers {}", slayers.join("/")));
    parts.join(" · ")
}

pub(super) fn api_off(api: &str, profile: &MemberProfile) -> String {
    format!(
        "{} turned off the {api} API on {}.",
        profile.player, profile.profile
    )
}

pub fn skills_answer(profile: &MemberProfile, skill: Option<&Skill>) -> Answer {
    let member = &profile.member;
    let Some(all) = skill_experience(member) else {
        return Err(api_off("Skills", profile));
    };
    if let Some(skill) = skill {
        let totals = skill_totals(member, skill);
        return level_answer(skill.name, profile, skill_xp(all, skill), totals);
    }
    let levels = skill_levels(member, all);
    let average = average_level(&levels);
    let (listed, mut fields) = level_list(&levels);
    let line = format!(
        "Skill average for {} ({}) is {}, with {listed}.",
        bold(&profile.player),
        profile.profile,
        bold(format!("{average:.1}")),
    );
    fields.insert(0, ("Skill Average".into(), format!("{average:.1}")));
    Ok((line, profile_card(profile, fields)))
}

pub fn catacombs_answer(profile: &MemberProfile, class: Option<&str>) -> Answer {
    let dungeons = &profile.member["dungeons"];
    let class_xp =
        |class: &str| experience(&dungeons["player_classes"][class.to_lowercase()]["experience"]);
    if let Some(class) = class {
        return level_answer(class, profile, class_xp(class), &DUNGEON_XP);
    }
    let catacombs = catacombs_level(&profile.member);
    let levels: Levels = CLASSES
        .iter()
        .map(|class| (*class, level_of(class_xp(class), &DUNGEON_XP)))
        .collect();
    let average = average_level(&levels);
    let (listed, class_fields) = level_list(&levels);
    let mut found = String::new();
    let mut fields = vec![("Catacombs Level".into(), catacombs.to_string())];
    if dungeons["secrets"].is_number() {
        let secrets = experience(&dungeons["secrets"]);
        let noun = if secrets == 1 { "secret" } else { "secrets" };
        found = format!("{} {noun}, ", thousands(secrets));
        fields.push(("Secrets".into(), thousands(secrets)));
    }
    fields.push(("Class Average".into(), format!("{average:.1}")));
    fields.extend(class_fields);
    let line = format!(
        "Catacombs level for {} ({}) is {}, with {found}class average {average:.1}, {listed}.",
        bold(&profile.player),
        profile.profile,
        bold(catacombs),
    );
    Ok((line, profile_card(profile, fields)))
}

pub fn slayer_answer(profile: &MemberProfile, slayer: Option<&Slayer>) -> Answer {
    let Some(slayer) = slayer else {
        let mut listed = Vec::new();
        let mut fields = Vec::new();
        for (slayer, (name, level)) in SLAYERS.iter().zip(slayer_levels(&profile.member)) {
            let xp = slayer_xp(&profile.member, slayer);
            listed.push(format!("{name} {} ({} XP)", bold(level), shortened(xp)));
            fields.push((name.to_string(), format!("{level} ({} XP)", thousands(xp))));
        }
        let line = format!(
            "Slayer levels for {} ({}) are {}.",
            bold(&profile.player),
            profile.profile,
            and_list(&listed),
        );
        return Ok((line, profile_card(profile, fields)));
    };
    let xp = slayer_xp(&profile.member, slayer);
    let boss = &profile.member["slayer"]["slayer_bosses"][slayer.name.to_lowercase()];
    let kills: Vec<String> = (0..5)
        .map(|tier| thousands(experience(&boss[format!("boss_kills_tier_{tier}")])))
        .collect();
    // Pridge redraws a line in the exact shape of its slayer rule as a block.
    let line = format!(
        "{} slayer data for {} ({}): Total XP: {} | Tier kills: ({})",
        slayer.name,
        bold(&profile.player),
        profile.profile,
        bold(thousands(xp)),
        kills.join(" | ")
    );
    let fields = std::iter::once((format!("{} Slayer XP", slayer.name), thousands(xp)))
        .chain(
            kills
                .into_iter()
                .enumerate()
                .map(|(tier, count)| (format!("Tier {} kills", tier + 1), count)),
        )
        .collect();
    Ok((line, profile_card(profile, fields)))
}

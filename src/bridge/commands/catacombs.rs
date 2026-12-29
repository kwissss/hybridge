use std::time::Instant;

use super::skyblock::{
    Answer, Levels, average_level, choice, experience, level_answer, level_list, level_of, pick,
};
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{Action, Core};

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
    run: Run::Chat(catacombs),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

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

fn catacombs(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let class = pick(&invocation, &CLASSES, |c| *c);
    let lookup = Lookup::line(&CATACOMBS, move |profile| {
        catacombs_answer(profile, class.copied())
    });
    core.start_lookup(lookup, invocation, now)
}

pub(super) fn catacombs_level(member: &serde_json::Value) -> usize {
    let catacombs = &member["dungeons"]["dungeon_types"]["catacombs"];
    level_of(experience(&catacombs["experience"]), &DUNGEON_XP)
}

fn catacombs_answer(profile: &MemberProfile, class: Option<&str>) -> Answer {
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
    let mut found = String::new();
    if dungeons["secrets"].is_number() {
        let secrets = experience(&dungeons["secrets"]);
        let noun = if secrets == 1 { "secret" } else { "secrets" };
        found = format!("{} {noun}, ", thousands(secrets));
    }
    Ok(format!(
        "{} ({}) Catacombs {}, {found}class average {average:.1}, {}",
        bold(&profile.player),
        profile.profile,
        bold(catacombs),
        level_list(&levels),
    ))
}

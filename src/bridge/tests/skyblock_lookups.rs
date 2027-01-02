use super::bestiary::families;
use super::fun::steve_types;
use super::live_answers::told;
use super::*;

// Recorded from Hypixel's /v2/skyblock/profiles on 2026-12-18, with only the fields that
// the lookups read. The member profiles keep PolarBlunk's three profiles, and the empty
// profile keeps only Cucumber, which has no dungeon or slayer data. The
// expected levels come from the tables of Hypixel's /v2/resources/skyblock/skills
// (version 0.28.0.12) and of the SkyBlock wiki for Catacombs and slayers. The secrets of
// the Apple profile were recorded on 2026-12-25. Its floors, bestiary, Kuudra runs, trophy
// fish, essence, and coins come from the profile of another player, recorded on that day.
pub(super) const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
pub(super) const HYPIXEL_MEMBER_PROFILES: &str =
    include_str!("fixtures/hypixel_member_profiles.json");
pub(super) const HYPIXEL_EMPTY_PROFILE: &str = include_str!("fixtures/hypixel_empty_profile.json");
// Written by hand: no recorded profile had the Skills API turned off.
const HYPIXEL_SKILLS_OFF: &str = include_str!("fixtures/hypixel_skills_off.json");

// The patterns from formats_default.json of shrimple-guild/pridge at commit 480d447.
pub(super) const PRIDGE_LEVEL: &str =
    r"^(.+) level for (.+) \((.+)\): (.+) \| Total XP: (.+) \| XP for level (.+): (.+)$";
pub(super) const PRIDGE_MAX_LEVEL: &str =
    r"^(.+) level for (.+) \((.+)\): (.+) \| Total XP: (.+) \| Overflow XP: (.+)$";
pub(super) const PRIDGE_SLAYER: &str = r"^(.+) slayer data for (.+) \((.+)\): Total XP: (.+) \| Tier kills: \((.+) \| (.+) \| (.+) \| (.+) \| (.+)\)$";

pub(super) fn matches(pattern: &str, answer: &str) -> bool {
    regex::Regex::new(pattern).unwrap().is_match(answer)
}

// The answer in the game to a command from Steve in guild chat, with the profiles in
// this body.
pub(super) fn game_answer(command: &str, profiles: &str) -> String {
    game_answer_about("polarblunk", MOJANG_POLARBLUNK, command, profiles)
}

// The same for a player whom Mojang knows by this name.
pub(super) fn game_answer_about(name: &str, mojang: &str, command: &str, profiles: &str) -> String {
    let (mut core, now) = ready_core_with(knows_steve());
    let mut actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: {command}")),
        now,
    );
    if actions.contains(&Action::Fetch(Fetch::BestiaryFamilies)) {
        actions.extend(core.handle(families(), now));
    }
    let fetch = Fetch::UuidOfName(name.into());
    if actions.contains(&Action::Fetch(fetch.clone())) {
        actions.extend(core.handle(fetched(fetch, mojang), now));
        actions.extend(player_data(&mut core, &actions, now));
        let fetch = Fetch::Profiles(POLARBLUNK);
        actions.extend(core.handle(fetched(fetch, profiles), now));
    }
    let answers = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(answer)] = answers.as_slice() else {
        panic!("{command}: {answers:?}");
    };
    answer.strip_prefix("gc ").unwrap().to_string()
}

// The actions after the answer about a player without achievements, for a command that asks for it.
fn player_data(core: &mut Core, actions: &[Action], now: Instant) -> Vec<Action> {
    let player = Fetch::Player(POLARBLUNK);
    if !actions.contains(&Action::Fetch(player.clone())) {
        return vec![];
    }
    core.handle(fetched(player, r#"{"success":true,"player":null}"#), now)
}

// The line in the game and the text in the bridge channel, for a lookup of PolarBlunk with the
// profiles in this body.
pub(super) fn told_lookup(
    core: &mut Core,
    asks: Event,
    profiles: &str,
    now: Instant,
) -> (String, String) {
    let mut actions = core.handle(asks, now);
    let name = Fetch::UuidOfName("polarblunk".into());
    if actions.contains(&Action::Fetch(name.clone())) {
        actions.extend(core.handle(fetched(name, MOJANG_POLARBLUNK), now));
    }
    actions.extend(player_data(core, &actions, now));
    actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), profiles), now));
    told(shown_over_time(core, actions, now))
}

#[test]
fn skills_show_the_skill_average_and_each_skill_level() {
    let answer = game_answer("!skills PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    assert_eq!(
        answer,
        "PolarBlunk (Apple) skill average 55.7, Farming 60, Mining 60, Combat 60, Foraging 57, \
         Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, Hunting 50"
    );
    assert!(!answer.contains(": "), "{answer}");
}

#[test]
fn catacombs_show_the_secrets_the_class_average_and_each_class_level() {
    let answer = game_answer("!catacombs PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    assert_eq!(
        answer,
        "PolarBlunk (Apple) Catacombs 40.3, 8,322 secrets (1.3 per run), class average 34.2, Healer 32, Mage 33, \
         Berserk 35, Archer 34, Tank 37"
    );
    assert!(!answer.contains(": "), "{answer}");
}

#[test]
fn level_answers_take_the_shape_of_pridge_level_rules() {
    let cases = [
        (
            "!skills PolarBlunk farming",
            HYPIXEL_MEMBER_PROFILES,
            "Farming level for PolarBlunk (Apple): 87 | Total XP: 637,484,361 | Overflow XP: 525,811,936",
        ),
        (
            "!skills PolarBlunk FORAGING",
            HYPIXEL_MEMBER_PROFILES,
            "Foraging level for PolarBlunk (Apple): 63.7 | Total XP: 143,473,324 | Overflow XP: 51,900,899",
        ),
        (
            "!skills PolarBlunk taming",
            HYPIXEL_MEMBER_PROFILES,
            "Taming level for PolarBlunk (Apple): 100.2 | Total XP: 1,500,997,547 | Overflow XP: 1,389,325,122",
        ),
        (
            "!skills PolarBlunk alchemy",
            HYPIXEL_MEMBER_PROFILES,
            "Alchemy level for PolarBlunk (Apple): 50.3 | Total XP: 56,889,493 | Overflow XP: 1,717,068",
        ),
        (
            "!catacombs PolarBlunk mage",
            HYPIXEL_MEMBER_PROFILES,
            "Mage level for PolarBlunk (Apple): 33 | Total XP: 9,057,937 | XP for level 34: 901,703",
        ),
        (
            "!catacombs PolarBlunk healer",
            HYPIXEL_MEMBER_PROFILES,
            "Healer level for PolarBlunk (Apple): 32 | Total XP: 6,843,240 | XP for level 33: 616,400",
        ),
        (
            "!catacombs PolarBlunk tank",
            HYPIXEL_MEMBER_PROFILES,
            "Tank level for PolarBlunk (Apple): 37 | Total XP: 25,225,747 | XP for level 38: 5,133,893",
        ),
        (
            "!catacombs PolarBlunk archer",
            HYPIXEL_EMPTY_PROFILE,
            "Archer level for PolarBlunk (Cucumber): 0 | Total XP: 0 | XP for level 1: 50",
        ),
    ];
    for (command, profiles, expected) in cases {
        let answer = game_answer(command, profiles);
        assert_eq!(answer, expected, "{command}");
        let pattern = if answer.contains("Overflow XP") {
            PRIDGE_MAX_LEVEL
        } else {
            PRIDGE_LEVEL
        };
        assert!(matches(pattern, &answer), "{command}: {answer}");
    }
}

#[test]
fn slayer_answers_show_each_level_or_one_slayer_in_pridge_shape() {
    let answer = game_answer("!slayer PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    assert_eq!(
        answer,
        "PolarBlunk (Apple) slayers, Zombie 9 (1.4M XP), Spider 9 (3.5M XP), Wolf 8 (817.8K XP), \
         Enderman 8 (678.8K XP), Blaze 6 (33.6K XP), Vampire 5 (13K XP)"
    );
    assert!(!answer.contains(": "), "{answer}");
    let cases = [
        (
            "!slayer PolarBlunk zombie",
            HYPIXEL_MEMBER_PROFILES,
            "Zombie slayer data for PolarBlunk (Apple): Total XP: 1,398,415 | Tier kills: (28 | 1 | 21 | 165 | 736)",
        ),
        (
            "!slayer PolarBlunk spider",
            HYPIXEL_MEMBER_PROFILES,
            "Spider slayer data for PolarBlunk (Apple): Total XP: 3,486,044 | Tier kills: (1 | 1 | 15 | 376 | 1,954)",
        ),
        (
            "!slayer PolarBlunk Enderman",
            HYPIXEL_MEMBER_PROFILES,
            "Enderman slayer data for PolarBlunk (Apple): Total XP: 678,799 | Tier kills: (217 | 230 | 197 | 1,038 | 0)",
        ),
        (
            "!slayer PolarBlunk vampire",
            HYPIXEL_EMPTY_PROFILE,
            "Vampire slayer data for PolarBlunk (Cucumber): Total XP: 0 | Tier kills: (0 | 0 | 0 | 0 | 0)",
        ),
    ];
    for (command, profiles, expected) in cases {
        let answer = game_answer(command, profiles);
        assert_eq!(answer, expected, "{command}");
        assert!(matches(PRIDGE_SLAYER, &answer), "{command}: {answer}");
    }
}

#[test]
fn a_slayer_nickname_shows_the_slayer_by_its_full_name() {
    for (nicknames, start) in [
        (
            &["rev", "Revenant"][..],
            "Zombie slayer data for PolarBlunk (Apple): Total XP: 1,398,415 |",
        ),
        (
            &["tara", "TARANTULA"],
            "Spider slayer data for PolarBlunk (Apple): Total XP: 3,486,044 |",
        ),
        (
            &["sven"],
            "Wolf slayer data for PolarBlunk (Apple): Total XP: 817,",
        ),
        (
            &["eman", "EMAN....", "voidgloom"],
            "Enderman slayer data for PolarBlunk (Apple): Total XP: 678,799 |",
        ),
        (
            &["inferno"],
            "Blaze slayer data for PolarBlunk (Apple): Total XP: 33,",
        ),
        (
            &["vamp", "riftstalker"],
            "Vampire slayer data for PolarBlunk (Apple): Total XP: 13,",
        ),
    ] {
        for nickname in nicknames {
            let command = format!("!slayer PolarBlunk {nickname}");
            let answer = game_answer(&command, HYPIXEL_MEMBER_PROFILES);
            assert!(answer.starts_with(start), "{command}: {answer}");
        }
    }
}

#[test]
fn the_first_word_after_catacombs_and_slayer_is_the_player() {
    for (command, name) in [("!catacombs m7", "m7"), ("!slayer eman", "eman")] {
        let (mut core, now) = ready_core_with(knows_steve());
        let actions = core.handle(steve_types(command), now);
        let fetch = Action::Fetch(Fetch::UuidOfName(name.into()));
        assert!(actions.contains(&fetch), "{command}: {actions:?}");
    }
}

// PolarBlunk's recorded Apple profile with this change.
pub(super) fn apple_with(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut body: serde_json::Value = serde_json::from_str(HYPIXEL_MEMBER_PROFILES).unwrap();
    change(&mut body["profiles"][1]["members"][POLARBLUNK.as_str()]);
    body.to_string()
}

#[test]
fn skills_above_50_need_the_players_cap_unlocks() {
    let without = apple_with(|member| {
        let member = member.as_object_mut().unwrap();
        member.remove("jacobs_contest");
        member.remove("pets_data");
    });
    assert_eq!(
        game_answer("!skills PolarBlunk", &without),
        "PolarBlunk (Apple) skill average 53.7, Farming 50, Mining 60, Combat 60, Foraging 57, \
         Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 50, Hunting 50"
    );
    let fewer = apple_with(|member| {
        member["jacobs_contest"]["perks"]["farming_level_cap"] = 5.into();
        member["pets_data"]["pet_care"]["pet_types_sacrificed"] =
            serde_json::json!(["ENDERMAN", "BLACK_CAT", "BABY_YETI", "FROST_WISP"]);
    });
    let cases = [
        (
            "!skills PolarBlunk farming",
            &without,
            "Farming level for PolarBlunk (Apple): 50 | Total XP: 637,484,361 | Overflow XP: 582,311,936",
        ),
        (
            "!skills PolarBlunk taming",
            &without,
            "Taming level for PolarBlunk (Apple): 50 | Total XP: 1,500,997,547 | Overflow XP: 1,445,825,122",
        ),
        (
            "!skills PolarBlunk foraging",
            &without,
            "Foraging level for PolarBlunk (Apple): 63.7 | Total XP: 143,473,324 | Overflow XP: 51,900,899",
        ),
        (
            "!skills PolarBlunk farming",
            &fewer,
            "Farming level for PolarBlunk (Apple): 55 | Total XP: 637,484,361 | Overflow XP: 557,811,936",
        ),
        (
            "!skills PolarBlunk taming",
            &fewer,
            "Taming level for PolarBlunk (Apple): 54 | Total XP: 1,500,997,547 | Overflow XP: 1,426,825,122",
        ),
    ];
    for (command, profiles, expected) in cases {
        let answer = game_answer(command, profiles);
        assert_eq!(answer, expected, "{command}");
        assert!(matches(PRIDGE_MAX_LEVEL, &answer), "{command}: {answer}");
    }
}

#[test]
fn an_unknown_skill_class_or_slayer_gets_the_whole_answer() {
    let cases = [
        (
            "!skills PolarBlunk farmingg",
            "PolarBlunk (Apple) skill average 55.7, Farming 60, Mining 60, Combat 60, Foraging 57, \
             Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, Hunting 50",
        ),
        (
            "!catacombs PolarBlunk wizard",
            "PolarBlunk (Apple) Catacombs 40.3, 8,322 secrets (1.3 per run), class average 34.2, Healer 32, Mage \
             33, Berserk 35, Archer 34, Tank 37",
        ),
        (
            "!slayer PolarBlunk dragon",
            "PolarBlunk (Apple) slayers, Zombie 9 (1.4M XP), Spider 9 (3.5M XP), Wolf 8 (817.8K \
             XP), Enderman 8 (678.8K XP), Blaze 6 (33.6K XP), Vampire 5 (13K XP)",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{command}");
    }
}

#[test]
fn hidden_skills_get_a_reply_that_says_so() {
    let answer = game_answer("!skills PolarBlunk", HYPIXEL_SKILLS_OFF);
    assert_eq!(answer, "PolarBlunk turned off the Skills API on Apple.");
}

#[test]
fn short_names_run_their_lookups_in_the_game() {
    let cases = [
        ("!lvl PolarBlunk", "SkyBlock level for PolarBlunk (Apple)"),
        ("!skill PolarBlunk", "PolarBlunk (Apple) skill average 55.7"),
        ("!SA PolarBlunk", "PolarBlunk (Apple) skill average 55.7"),
        ("!cata PolarBlunk", "PolarBlunk (Apple) Catacombs 40.3"),
        ("!dungeons PolarBlunk", "PolarBlunk (Apple) Catacombs 40.3"),
        ("!slayers PolarBlunk", "PolarBlunk (Apple) slayers,"),
    ];
    for (command, start) in cases {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert!(answer.starts_with(start), "{command}: {answer}");
    }
}

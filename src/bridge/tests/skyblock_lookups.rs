use super::*;

// Written by hand in the shape of a Hypixel /v2/skyblock/profiles response, with only the
// fields that the lookups read. The expected levels come from the tables of Hypixel's
// /v2/resources/skyblock/skills (version 0.28.0.12) and of the SkyBlock wiki for
// Catacombs and slayers.
const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
const HYPIXEL_MEMBER_PROFILES: &str = include_str!("fixtures/hypixel_member_profiles.json");
const HYPIXEL_SKILLS_OFF: &str = include_str!("fixtures/hypixel_skills_off.json");

const POLARBLUNK: &str = "02dc5178f7ec425484011a57a7442a2f";

// The patterns from formats_default.json of shrimple-guild/pridge at commit 480d447.
const PRIDGE_LEVEL: &str =
    r"^(.+) level for (.+) \((.+)\): (.+) \| Total XP: (.+) \| XP for level (.+): (.+)$";
const PRIDGE_MAX_LEVEL: &str =
    r"^(.+) level for (.+) \((.+)\): (.+) \| Total XP: (.+) \| Overflow XP: (.+)$";
const PRIDGE_SLAYER: &str = r"^(.+) slayer data for (.+) \((.+)\): Total XP: (.+) \| Tier kills: \((.+) \| (.+) \| (.+) \| (.+) \| (.+)\)$";

fn matches(pattern: &str, answer: &str) -> bool {
    regex::Regex::new(pattern).unwrap().is_match(answer)
}

// The answer in the game to a command from Steve in guild chat, with the profiles in
// this body.
fn game_answer(command: &str, profiles: &str) -> String {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: {command}")),
        now,
    );
    if actions.contains(&Action::Fetch(Fetch::UuidOfName("polarblunk".into()))) {
        let fetch = Fetch::UuidOfName("polarblunk".into());
        actions.extend(core.handle(fetched(fetch, MOJANG_POLARBLUNK), now));
        let fetch = Fetch::Profiles(POLARBLUNK.into());
        actions.extend(core.handle(fetched(fetch, profiles), now));
    }
    let answers = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(answer)] = answers.as_slice() else {
        panic!("{command}: {answers:?}");
    };
    answer.strip_prefix("gc ").unwrap().to_string()
}

#[test]
fn skills_show_the_skill_average_and_each_skill_level() {
    let answer = game_answer("!skills PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    assert_eq!(
        answer,
        "Skill average for PolarBlunk (Apple) is 31.8, with Farming 60, Mining 51, Combat 39, \
         Foraging 0, Fishing 29, Enchanting 60, Alchemy 50, Carpentry 4, Taming 25 and Hunting 0."
    );
    assert!(!answer.contains(": "), "{answer}");
}

#[test]
fn catacombs_show_the_catacombs_level_and_each_class_level() {
    let answer = game_answer("!catacombs PolarBlunk", HYPIXEL_MEMBER_PROFILES);
    assert_eq!(
        answer,
        "Catacombs level for PolarBlunk (Apple) is 50, with Healer 26, Mage 39, Berserk 9, \
         Archer 0 and Tank 1."
    );
    assert!(!answer.contains(": "), "{answer}");
}

#[test]
fn level_answers_take_the_shape_of_pridge_level_rules() {
    let cases = [
        (
            "!skills PolarBlunk farming",
            "Farming level for PolarBlunk (Apple): 60 | Total XP: 120,000,000 | Overflow XP: 8,327,575",
        ),
        (
            "!skills PolarBlunk MINING",
            "Mining level for PolarBlunk (Apple): 51 | Total XP: 60,000,000 | XP for level 52: 4,072,425",
        ),
        (
            "!skills PolarBlunk alchemy",
            "Alchemy level for PolarBlunk (Apple): 50 | Total XP: 55,172,425 | Overflow XP: 0",
        ),
        (
            "!skills PolarBlunk foraging",
            "Foraging level for PolarBlunk (Apple): 0 | Total XP: 0 | XP for level 1: 50",
        ),
        (
            "!skills PolarBlunk hunting",
            "Hunting level for PolarBlunk (Apple): 0 | Total XP: 49 | XP for level 1: 1",
        ),
        (
            "!catacombs PolarBlunk mage",
            "Mage level for PolarBlunk (Apple): 39 | Total XP: 50,000,000 | XP for level 40: 1,559,640",
        ),
        (
            "!catacombs PolarBlunk healer",
            "Healer level for PolarBlunk (Apple): 26 | Total XP: 1,000,000 | XP for level 27: 239,640",
        ),
        (
            "!catacombs PolarBlunk berserk",
            "Berserk level for PolarBlunk (Apple): 9 | Total XP: 3,045 | XP for level 10: 1,340",
        ),
        (
            "!catacombs PolarBlunk archer",
            "Archer level for PolarBlunk (Apple): 0 | Total XP: 0 | XP for level 1: 50",
        ),
        (
            "!catacombs PolarBlunk tank",
            "Tank level for PolarBlunk (Apple): 1 | Total XP: 116 | XP for level 2: 9",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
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
        "Slayer levels for PolarBlunk (Apple) are Zombie 9, Spider 8, Wolf 4, Enderman 0, \
         Blaze 2 and Vampire 5."
    );
    assert!(!answer.contains(": "), "{answer}");
    let cases = [
        (
            "!slayer PolarBlunk zombie",
            "Zombie slayer data for PolarBlunk (Apple): Total XP: 1,500,000 | Tier kills: (10 | 20 | 30 | 400 | 1,500)",
        ),
        (
            "!slayer PolarBlunk Enderman",
            "Enderman slayer data for PolarBlunk (Apple): Total XP: 0 | Tier kills: (0 | 0 | 0 | 0 | 0)",
        ),
        (
            "!slayer PolarBlunk vampire",
            "Vampire slayer data for PolarBlunk (Apple): Total XP: 2,400 | Tier kills: (5 | 0 | 0 | 0 | 1)",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{command}");
        assert!(matches(PRIDGE_SLAYER, &answer), "{command}: {answer}");
    }
}

#[test]
fn an_unknown_skill_class_or_slayer_gets_the_list_of_names() {
    let cases = [
        (
            "!skills PolarBlunk farmingg",
            "That is not a skill. Name one of Farming, Mining, Combat, Foraging, Fishing, \
             Enchanting, Alchemy, Carpentry, Taming and Hunting.",
        ),
        (
            "!catacombs PolarBlunk wizard",
            "That is not a class. Name one of Healer, Mage, Berserk, Archer and Tank.",
        ),
        (
            "!slayer PolarBlunk revenant",
            "That is not a slayer. Name one of Zombie, Spider, Wolf, Enderman, Blaze and Vampire.",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{command}");
    }
}

#[test]
fn hidden_skills_get_a_reply_that_says_how_to_show_them() {
    let answer = game_answer("!skills PolarBlunk", HYPIXEL_SKILLS_OFF);
    assert_eq!(
        answer,
        "PolarBlunk turned off the Skills API on Apple. Turn it on in the SkyBlock Menu under \
         Settings, API Settings, then try again."
    );
}

// The embed shows the facts of the game line.
#[test]
fn slash_skills_answers_with_an_embed() {
    let (mut core, now) = ready_core();
    let event = Event::SlashCommand(SlashCommand {
        interaction: interaction("t1"),
        name: "skills".into(),
        arguments: vec!["PolarBlunk".into(), "mining".into()],
        channel: OTHER_CHANNEL,
        user: NonZeroU64::new(7).unwrap(),
        author: user("Alice"),
        roles: Vec::new(),
    });
    core.handle(event, now);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let actions = core.handle(
        fetched(Fetch::Profiles(POLARBLUNK.into()), HYPIXEL_MEMBER_PROFILES),
        now,
    );
    let field = |name: &str, value: &str| (name.to_string(), value.to_string());
    assert_eq!(
        actions,
        [Action::EditResponse {
            token: "t1".into(),
            embed: Embed {
                author: Some("PolarBlunk".into()),
                icon_url: Some("https://mc-heads.net/avatar/PolarBlunk".into()),
                color: GREEN,
                description: String::new(),
                fields: vec![
                    field("Mining Level", "51"),
                    field("Total XP", "60,000,000"),
                    field("XP for level 52", "4,072,425"),
                    field("Profile", "Apple"),
                ],
            },
        }]
    );
}

// A slash command from the guild channel shows in the game with all its arguments.
#[test]
fn slash_skills_in_the_guild_channel_shows_both_arguments_in_the_game() {
    let (mut core, now) = ready_core();
    let event = Event::SlashCommand(SlashCommand {
        interaction: interaction("t1"),
        name: "skills".into(),
        arguments: vec!["PolarBlunk".into(), "mining".into()],
        channel: GUILD_CHANNEL,
        user: NonZeroU64::new(7).unwrap(),
        author: user("Alice"),
        roles: Vec::new(),
    });
    let actions = core.handle(event, now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: /skills PolarBlunk mining")]
    );
}

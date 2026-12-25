use super::skyblock_lookups::{
    HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK, apple_with, game_answer,
    game_answer_about,
};
use super::*;

// The facts on the card of a slash command about PolarBlunk, on Discord.
pub(super) fn card_facts(command: &str, profiles: &str) -> String {
    let (mut core, now) = ready_core();
    core.handle(slash_in(OTHER_CHANNEL, command, Some("PolarBlunk")), now);
    let name = Fetch::UuidOfName("polarblunk".into());
    core.handle(fetched(name, MOJANG_POLARBLUNK), now);
    let actions = core.handle(fetched(Fetch::Profiles(POLARBLUNK), profiles), now);
    let [Action::EditResponse { card, .. }] = actions.as_slice() else {
        panic!("{command}: {actions:?}");
    };
    let [title, facts] = card.sections.as_slice() else {
        panic!("{command}: {card:?}");
    };
    assert_eq!(title, "**PolarBlunk**");
    facts.clone()
}

#[test]
fn the_catacombs_card_shows_the_facts_of_the_game_line() {
    assert_eq!(
        card_facts("catacombs", HYPIXEL_MEMBER_PROFILES),
        facts_section(&[
            ("Catacombs Level", "40"),
            ("Secrets", "8,322"),
            ("Class Average", "34.2"),
            ("Healer", "32"),
            ("Mage", "33"),
            ("Berserk", "35"),
            ("Archer", "34"),
            ("Tank", "37"),
            ("Profile", "Apple"),
        ])
    );
}

#[test]
fn catacombs_leave_out_the_secrets_of_a_profile_without_them() {
    let without = apple_with(|member| {
        member["dungeons"]
            .as_object_mut()
            .unwrap()
            .remove("secrets");
    });
    assert_eq!(
        game_answer("!catacombs PolarBlunk", &without),
        "Catacombs level for PolarBlunk (Apple) is 40, with class average 34.2, Healer 32, \
         Mage 33, Berserk 35, Archer 34 and Tank 37."
    );
    assert_eq!(
        card_facts("catacombs", &without),
        facts_section(&[
            ("Catacombs Level", "40"),
            ("Class Average", "34.2"),
            ("Healer", "32"),
            ("Mage", "33"),
            ("Berserk", "35"),
            ("Archer", "34"),
            ("Tank", "37"),
            ("Profile", "Apple"),
        ])
    );
}

#[test]
fn catacombs_count_one_secret() {
    let one = apple_with(|member| member["dungeons"]["secrets"] = 1.into());
    let answer = game_answer("!catacombs PolarBlunk", &one);
    assert!(answer.contains("with 1 secret, class"), "{answer}");
}

#[test]
fn a_player_who_never_played_dungeons_gets_zeros() {
    assert_eq!(
        game_answer("!catacombs PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "Catacombs level for PolarBlunk (Cucumber) is 0, with class average 0.0, Healer 0, \
         Mage 0, Berserk 0, Archer 0 and Tank 0."
    );
    assert_eq!(
        card_facts("catacombs", HYPIXEL_EMPTY_PROFILE),
        facts_section(&[
            ("Catacombs Level", "0"),
            ("Class Average", "0.0"),
            ("Healer", "0"),
            ("Mage", "0"),
            ("Berserk", "0"),
            ("Archer", "0"),
            ("Tank", "0"),
            ("Profile", "Cucumber"),
        ])
    );
}

#[test]
fn the_slayer_card_shows_the_full_experience() {
    assert_eq!(
        card_facts("slayer", HYPIXEL_MEMBER_PROFILES),
        facts_section(&[
            ("Zombie", "9 (1,398,415 XP)"),
            ("Spider", "9 (3,486,044 XP)"),
            ("Wolf", "8 (817,762 XP)"),
            ("Enderman", "8 (678,799 XP)"),
            ("Blaze", "6 (33,593 XP)"),
            ("Vampire", "5 (13,030 XP)"),
            ("Profile", "Apple"),
        ])
    );
}

#[test]
fn a_player_who_never_fought_a_slayer_gets_zeros() {
    assert_eq!(
        game_answer("!slayer PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "Slayer levels for PolarBlunk (Cucumber) are Zombie 0 (0 XP), Spider 0 (0 XP), \
         Wolf 0 (0 XP), Enderman 0 (0 XP), Blaze 0 (0 XP) and Vampire 0 (0 XP)."
    );
    assert_eq!(
        card_facts("slayer", HYPIXEL_EMPTY_PROFILE),
        facts_section(&[
            ("Zombie", "0 (0 XP)"),
            ("Spider", "0 (0 XP)"),
            ("Wolf", "0 (0 XP)"),
            ("Enderman", "0 (0 XP)"),
            ("Blaze", "0 (0 XP)"),
            ("Vampire", "0 (0 XP)"),
            ("Profile", "Cucumber"),
        ])
    );
}

#[test]
fn the_game_line_shortens_the_slayer_experience() {
    let cases = [
        (999, "999 XP"),
        (1_000, "1K XP"),
        (2_400, "2.4K XP"),
        (90_000, "90K XP"),
        (999_949, "999.9K XP"),
        (999_950, "1M XP"),
        (1_050_000, "1.1M XP"),
    ];
    for (xp, expected) in cases {
        let profiles = apple_with(|member| {
            member["slayer"]["slayer_bosses"]["wolf"]["xp"] = xp.into();
        });
        let answer = game_answer("!slayer PolarBlunk", &profiles);
        assert!(
            answer.contains(&format!("({expected}), Enderman")),
            "{xp}: {answer}"
        );
    }
}

#[test]
fn the_game_line_shortens_a_billion_to_1b() {
    let cases = [
        (999_949_999, "999.9M XP"),
        (999_950_000, "1B XP"),
        (1_249_999_999, "1.2B XP"),
        (12_000_000_000_u64, "12B XP"),
    ];
    for (xp, expected) in cases {
        let profiles = apple_with(|member| {
            member["slayer"]["slayer_bosses"]["wolf"]["xp"] = xp.into();
        });
        let answer = game_answer("!slayer PolarBlunk", &profiles);
        assert!(
            answer.contains(&format!("({expected}), Enderman")),
            "{xp}: {answer}"
        );
    }
}

// One message in the game holds 256 characters, with "gc " in front. The answer helper
// fails when an answer takes more than one.
#[test]
fn both_overviews_fit_one_message_with_the_longest_name_and_high_numbers() {
    let profiles = apple_with(|member| {
        let dungeons = &mut member["dungeons"];
        dungeons["secrets"] = 1_234_567.into();
        dungeons["dungeon_types"]["catacombs"]["experience"] = 999_999_999.into();
        for class in ["healer", "mage", "berserk", "archer", "tank"] {
            dungeons["player_classes"][class]["experience"] = 999_999_999.into();
        }
        for slayer in ["zombie", "spider", "wolf", "enderman", "blaze", "vampire"] {
            member["slayer"]["slayer_bosses"][slayer]["xp"] = 123_456_789.into();
        }
    })
    .replace("Apple", "Pomegranate");
    let mojang = MOJANG_POLARBLUNK.replace("PolarBlunk", "WWWWWWWWWWWWWWWW");
    let cases = [
        (
            "!catacombs WWWWWWWWWWWWWWWW",
            "Catacombs level for WWWWWWWWWWWWWWWW (Pomegranate) is 50, with 1,234,567 secrets, \
             class average 50.0, Healer 50, Mage 50, Berserk 50, Archer 50 and Tank 50.",
        ),
        (
            "!slayer WWWWWWWWWWWWWWWW",
            "Slayer levels for WWWWWWWWWWWWWWWW (Pomegranate) are Zombie 9 (123.5M XP), \
             Spider 9 (123.5M XP), Wolf 9 (123.5M XP), Enderman 9 (123.5M XP), \
             Blaze 9 (123.5M XP) and Vampire 5 (123.5M XP).",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer_about("wwwwwwwwwwwwwwww", &mojang, command, &profiles);
        assert_eq!(answer, expected);
        assert!(!answer.contains(": "), "{answer}");
        assert!("gc ".len() + answer.len() <= 256, "{answer}");
    }
}

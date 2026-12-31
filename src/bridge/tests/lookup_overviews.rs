use super::skyblock_lookups::{
    HYPIXEL_EMPTY_PROFILE, MOJANG_POLARBLUNK, apple_with, game_answer, game_answer_about,
};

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
        "PolarBlunk (Apple) Catacombs 40.3, class average 34.2, Healer 32, Mage 33, Berserk 35, \
         Archer 34, Tank 37"
    );
}

#[test]
fn catacombs_count_one_secret() {
    let one = apple_with(|member| member["dungeons"]["secrets"] = 1.into());
    let answer = game_answer("!catacombs PolarBlunk", &one);
    assert!(
        answer.contains(" 40.3, 1 secret (0.0 per run), class"),
        "{answer}"
    );
}

// Level 50 takes 569,809,640 XP, and each one above it 200,000,000.
#[test]
fn catacombs_count_on_above_level_50_and_say_so() {
    let answer = |command: &str, catacombs: u64, tank: u64| {
        let profiles = apple_with(|member| {
            let dungeons = &mut member["dungeons"];
            dungeons.as_object_mut().unwrap().remove("secrets");
            dungeons["dungeon_types"]["catacombs"]["experience"] = catacombs.into();
            for class in ["healer", "mage", "berserk", "archer"] {
                dungeons["player_classes"][class]["experience"] = 569_809_640.into();
            }
            dungeons["player_classes"]["tank"]["experience"] = tank.into();
        });
        game_answer(command, &profiles)
    };
    let four = "Healer 50, Mage 50, Berserk 50, Archer 50";
    for (catacombs, tank, expected) in [
        (
            769_809_639,
            769_809_639,
            format!("Catacombs 50.9, class average 50.0, {four}, Tank 50"),
        ),
        (
            769_809_640,
            569_809_640,
            format!("Catacombs 51.0, class average 50.0, {four}, Tank 50 (counting overflow)"),
        ),
        (
            569_809_640,
            1_569_809_640,
            format!("Catacombs 50.0, class average 51.0, {four}, Tank 55 (counting overflow)"),
        ),
    ] {
        let line = answer("!catacombs PolarBlunk", catacombs, tank);
        assert_eq!(line, format!("PolarBlunk (Apple) {expected}"));
    }
    assert_eq!(
        answer("!catacombs PolarBlunk tank", 0, 1_569_809_640),
        "Tank level for PolarBlunk (Apple): 55 | Total XP: 1,569,809,640 | Overflow XP: 1,000,000,000"
    );
}

// The wiki page Dungeoneering has the XP of each level, such as 85,559,640 for level 42 and 24,000,000
// more for level 43.
#[test]
fn the_catacombs_level_has_one_decimal_that_is_rounded_down() {
    for (xp, level) in [
        (0, "0.0"),
        (49, "0.9"),
        (50, "1.0"),
        (102_359_639, "42.6"),
        (102_359_640, "42.7"),
        (569_809_639, "49.9"),
        (569_809_640, "50.0"),
        (1_099_809_640, "52.6"),
    ] {
        let profiles = apple_with(|member| {
            member["dungeons"]["dungeon_types"]["catacombs"]["experience"] = xp.into();
        });
        let line = game_answer("!catacombs PolarBlunk", &profiles);
        let start = format!("PolarBlunk (Apple) Catacombs {level}, 8,322 secrets");
        assert!(line.starts_with(&start), "{xp}: {line}");
    }
}

#[test]
fn a_player_who_never_played_dungeons_gets_zeros() {
    assert_eq!(
        game_answer("!catacombs PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "PolarBlunk (Cucumber) Catacombs 0.0, class average 0.0, Healer 0, Mage 0, Berserk 0, Archer \
         0, Tank 0"
    );
}

#[test]
fn a_player_who_never_fought_a_slayer_gets_zeros() {
    assert_eq!(
        game_answer("!slayer PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "PolarBlunk (Cucumber) slayers, Zombie 0 (0 XP), Spider 0 (0 XP), Wolf 0 (0 XP), Enderman \
         0 (0 XP), Blaze 0 (0 XP), Vampire 0 (0 XP)"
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
            "WWWWWWWWWWWWWWWW (Pomegranate) Catacombs 52.1, 1,234,567 secrets (189.4 per run), class average 52.0, \
             Healer 52, Mage 52, Berserk 52, Archer 52, Tank 52 (counting overflow)",
        ),
        (
            "!slayer WWWWWWWWWWWWWWWW",
            "WWWWWWWWWWWWWWWW (Pomegranate) slayers, Zombie 9 (123.5M XP), Spider 9 (123.5M XP), \
             Wolf 9 (123.5M XP), Enderman 9 (123.5M XP), Blaze 9 (123.5M XP), Vampire 5 (123.5M \
             XP)",
        ),
    ];
    for (command, expected) in cases {
        let answer = game_answer_about("wwwwwwwwwwwwwwww", &mojang, command, &profiles);
        assert_eq!(answer, expected);
        assert!(!answer.contains(": "), "{answer}");
        assert!("gc ".len() + answer.len() <= 256, "{answer}");
    }
}

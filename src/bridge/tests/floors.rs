use super::fun::steve_types;
use super::interaction_answers::slash_with;
use super::next_ranks::answer_card;
use super::skyblock_lookups::{
    HYPIXEL_EMPTY_PROFILE, HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK, game_answer,
    game_answer_about, matches,
};
use super::*;

// The pattern from formats_default.json of shrimple-guild/pridge at commit 480d447.
const PRIDGE_FLOOR: &str = r"^(.+) data for (.+) \((.+)\): Completions: (.+) \| Fastest time: (.+) \| Fastest time \(S\): (.+) \| Fastest time \(S\+\): (.+)$";

// The completions, the fastest time, and the fastest times with an S and an S+ of each floor in
// the recorded Apple profile.
const FLOORS: [(&str, [&str; 4]); 14] = [
    ("F1", ["116", "1m 33s", "5m 27s", "4m 38s"]),
    ("F2", ["18", "3m 49s", "6m 7s", "3m 54s"]),
    ("F3", ["225", "2m 18s", "4m 24s", "none"]),
    ("F4", ["19", "6m 2s", "7m 20s", "none"]),
    ("F5", ["34", "2m 58s", "3m 19s", "2m 58s"]),
    ("F6", ["157", "3m 10s", "6m 45s", "6m 20s"]),
    ("F7", ["1,543", "3m 43s", "3m 51s", "3m 43s"]),
    ("M1", ["3", "2m 45s", "2m 45s", "none"]),
    ("M2", ["4", "3m 19s", "3m 19s", "4m 55s"]),
    ("M3", ["26", "2m 50s", "3m 12s", "none"]),
    ("M4", ["72", "2m 54s", "2m 57s", "2m 54s"]),
    ("M5", ["1,459", "2m 10s", "2m 10s", "2m 12s"]),
    ("M6", ["2,481", "3m 3s", "3m 3s", "3m 4s"]),
    ("M7", ["362", "8m 13s", "8m 14s", "8m 13s"]),
];

fn floor_card(floor: &str, profiles: &str) -> Card {
    let (mut core, now) = ready_core();
    let event = slash_with(OTHER_CHANNEL, "floor", &[floor, "PolarBlunk"]);
    core.handle(event, now);
    let name = Fetch::UuidOfName("polarblunk".into());
    core.handle(fetched(name, MOJANG_POLARBLUNK), now);
    answer_card(core.handle(fetched(Fetch::Profiles(POLARBLUNK), profiles), now))
}

#[test]
fn each_floor_shows_its_completions_and_fastest_times() {
    for (floor, [completions, fastest, s, s_plus]) in FLOORS {
        let command = format!("!{} PolarBlunk", floor.to_lowercase());
        let answer = game_answer(&command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(
            answer,
            format!(
                "{floor} data for PolarBlunk (Apple): Completions: {completions} | Fastest time: \
                 {fastest} | Fastest time (S): {s} | Fastest time (S+): {s_plus}"
            )
        );
        assert!(matches(PRIDGE_FLOOR, &answer), "{answer}");
        let card = floor_card(floor, HYPIXEL_MEMBER_PROFILES);
        let facts = facts_section(&[
            (&format!("{floor} Completions"), completions),
            ("Fastest Time", fastest),
            ("Fastest Time (S)", s),
            ("Fastest Time (S+)", s_plus),
            ("Profile", "Apple"),
        ]);
        assert_eq!(card.sections, ["**PolarBlunk**".to_string(), facts]);
    }
}

#[test]
fn a_floor_without_a_completion_gets_a_sentence() {
    assert_eq!(
        game_answer("!m7 PolarBlunk", HYPIXEL_EMPTY_PROFILE),
        "PolarBlunk (Cucumber) has no M7 completions."
    );
    assert_eq!(
        floor_card("M7", HYPIXEL_EMPTY_PROFILE).sections,
        [
            "**PolarBlunk**".to_string(),
            facts_section(&[("M7 Completions", "0"), ("Profile", "Cucumber")])
        ]
    );
}

#[test]
fn a_floor_without_a_player_is_about_the_player_who_asks() {
    for command in ["!f7", "!F7", "!m1.", "!M1 ...."] {
        let (mut core, now) = ready_core_with(knows_steve());
        let actions = core.handle(steve_types(command), now);
        let fetch = Action::Fetch(Fetch::Profiles(STEVE));
        assert!(actions.contains(&fetch), "{command}: {actions:?}");
    }
}

#[test]
fn a_floor_from_a_member_without_a_link_shows_how_to_name_a_player() {
    let (mut core, now) = ready_core();
    let card = answer_card(core.handle(slash_with(OTHER_CHANNEL, "floor", &["F7", ""]), now));
    let text = "Name a player, for example /floor F1 PolarBlunk, or link your Minecraft account \
                with /link.";
    assert_eq!(card, Card::titled("Dungeon Floor", text, RED));
}

#[test]
fn only_the_names_of_the_floors_are_commands_in_chat() {
    for text in [
        "!floor",
        "!floor F7",
        "!f0",
        "!f8",
        "!m8",
        "!f77 PolarBlunk",
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let actions = core.handle(steve_types(text), now);
        let asked = (actions.iter()).any(|action| matches!(action, Action::Fetch(_)));
        assert!(!asked, "{text}: {actions:?}");
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{text}");
    }
}

#[test]
fn all_floors_share_one_cooldown() {
    let (mut core, now) = ready_core_with(knows_steve());
    core.handle(steve_types("!f7"), now);
    let profiles = HYPIXEL_MEMBER_PROFILES.replace(POLARBLUNK.as_str(), STEVE.as_str());
    let first = core.handle(fetched(Fetch::Profiles(STEVE), &profiles), now);
    assert_eq!(sends_over_time(&mut core, first, now).len(), 1);
    let soon = now + Duration::from_millis(2_900);
    let second = core.handle(steve_types("!m7"), soon);
    assert_eq!(sends_over_time(&mut core, second, soon), []);
    let later = now + Duration::from_secs(10);
    let third = core.handle(steve_types("!m7"), later);
    assert_eq!(sends_over_time(&mut core, third, later).len(), 1);
}

#[test]
fn slash_floor_in_the_guild_channel_shows_the_floor_and_the_player_in_the_game() {
    let (mut core, now) = ready_core();
    let event = slash_with(GUILD_CHANNEL, "floor", &["F7", "PolarBlunk"]);
    let actions = core.handle(event, now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Alice: /floor F7 PolarBlunk")]
    );
}

#[test]
fn a_floor_fits_in_the_game_with_the_longest_name_and_high_numbers() {
    let mut body: serde_json::Value = serde_json::from_str(HYPIXEL_MEMBER_PROFILES).unwrap();
    let apple = &mut body["profiles"][1];
    apple["cute_name"] = "Pomegranate".into();
    let floors = &mut apple["members"][POLARBLUNK.as_str()]["dungeons"]["dungeon_types"];
    let time = 86_399_000.0;
    floors["master_catacombs"] = serde_json::json!({
        "tier_completions": {"7": 1_234_567.0},
        "fastest_time": {"7": time},
        "fastest_time_s": {"7": time},
        "fastest_time_s_plus": {"7": time},
    });
    let mojang = MOJANG_POLARBLUNK.replace("PolarBlunk", "WWWWWWWWWWWWWWWW");
    let command = "!m7 WWWWWWWWWWWWWWWW";
    let answer = game_answer_about("wwwwwwwwwwwwwwww", &mojang, command, &body.to_string());
    assert_eq!(
        answer,
        "M7 data for WWWWWWWWWWWWWWWW (Pomegranate): Completions: 1,234,567 | Fastest time: \
         23h 59m | Fastest time (S): 23h 59m | Fastest time (S+): 23h 59m"
    );
    assert!("gc ".len() + answer.len() <= 256, "{answer}");
}

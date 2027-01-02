use super::competition_world::{Shows, World, november};
use super::*;

const NONE: &str = "There is no competition yet. An admin can plan one with /config.";

// Winter Rush runs from the 16th to the 18th, and the members signed up on the 15th.
pub(super) fn signed_up(name: &str, players: &[&str]) -> World {
    let mut world = World::new(name);
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-18"), None);
    for player in players {
        world.in_game(player, "!comp join");
    }
    world.go_to(november(15, 12, 0));
    world.forget();
    world
}

fn results(world: &World) -> Vec<String> {
    let cards = world.posts.iter().map(|card| card.sections.join("\n"));
    cards
        .filter(|text| !text.contains("**Started** · "))
        .collect()
}

#[test]
fn a_competition_goes_from_the_sign_ups_to_the_result() {
    let mut world = signed_up("standings-whole", &["Alex", "Bob"]);
    // The daily read of the 15th at 22:13 shows a gain from before the start.
    world.weigh(&[(ALEX, 150.0)]);
    world.go_to(november(16, 0, 10));
    let line = world.in_game("Bob", "!comp");
    assert_eq!(
        line,
        "Nobody who signed up for Winter Rush has gained Coleweight yet. It ends in 2d 23h."
    );
    world.weigh(&[(ALEX, 152.0), (BOB, 105.5), (CARL, 1_300.0)]);
    world.go_to(november(17, 0, 10));
    // Carl is not signed up.
    let line = world.in_game("Bob", "!comp");
    assert_eq!(line, "Winter Rush, #1 Bob +5.5, #2 Alex +2, ends in 1d 23h");
    // A late sign-up has the gain from the start.
    world.in_game("Carl", "!comp join");
    let line = world.in_game("Bob", "!comp");
    assert_eq!(
        line,
        "Winter Rush, #1 Carl +1,200, #2 Bob +5.5, #3 Alex +2, ends in 1d 23h"
    );
    let shown = world.on_discord("");
    assert_eq!(
        shown,
        "## 🏆 Winter Rush\n**Ends** · <t:1700352000:F>, <t:1700352000:R>\n\
         🥇 **Carl** · 1,200\n🥈 **Bob** · 5.5\n🥉 **Alex** · 2\n\
         -# The last daily read was <t:1700179200:R>."
    );
    world.go_to(november(18, 23, 59));
    world.weigh(&[(ALEX, 170.25)]);
    world.forget();
    world.go_to(november(19, 0, 5));
    // The members are read at the end, and the result comes with the last of them.
    world.read.sort();
    assert_eq!(world.read, [STEVE, ALEX, BOB, CARL]);
    assert_eq!(
        results(&world),
        ["## 🏆 Winter Rush\n**Carl** won with 1,200 Coleweight.\n\
          🥇 **Carl** · 1,200\n🥈 **Alex** · 20.25\n🥉 **Bob** · 5.5\n\
          -# 2023-11-16 to 2023-11-18 UTC. 3 members took part and gained 1,225.75 together."]
    );
    assert_eq!(
        world.lines,
        ["Winter Rush is over, #1 Carl +1,200, #2 Alex +20.25, #3 Bob +5.5"]
    );
    let [(_, closed, false)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(
        closed.sections,
        ["## 🏆 Winter Rush\nThis competition is over."]
    );
    // Later gains change nothing, and the last result stays for !comp.
    world.weigh(&[(BOB, 9_000.0)]);
    world.go_to(november(20, 12, 0));
    world.forget();
    assert_eq!(
        world.in_game("Bob", "!comp"),
        "Winter Rush is over, #1 Carl +1,200, #2 Alex +20.25, #3 Bob +5.5"
    );
    assert_eq!(world.posts, []);
}

#[test]
fn a_restart_between_the_start_and_the_end_changes_no_result() {
    let mut world = signed_up("standings-restart", &["Alex", "Bob"]);
    world.go_to(november(15, 23, 59));
    world.forget();
    world.go_to(november(16, 0, 0));
    // The round of the start is on.
    assert!(world.read.len() < 4);
    world.start_again();
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(17, 12, 0));
    world.start_again();
    world.weigh(&[(ALEX, 111.0), (BOB, 101.0)]);
    world.go_to(november(19, 0, 0));
    // And so is the one of the end.
    world.start_again();
    world.go_to(november(19, 0, 5));
    assert!(
        world
            .lines
            .iter()
            .any(|i| i == "Winter Rush is over, #1 Alex +11, #2 Bob +1")
    );
}

#[test]
fn a_start_today_counts_from_the_last_midnight() {
    let mut world = World::new("standings-today");
    // The daily read of the 15th at 22:13 stands for the start of the 16th, because the bridge
    // was away then.
    world.go_to(november(15, 23, 0));
    world.down_until(november(16, 13, 0));
    world.weigh(&[(ALEX, 130.0)]);
    world.go_to(november(16, 23, 0));
    world.weigh(&[(ALEX, 131.0)]);
    assert_eq!(world.plan("Winter Rush", "2023-11-16", "2023-11-17"), None);
    let joined = world.in_game("Alex", "!comp join");
    assert_eq!(joined, "Alex signed up for Winter Rush. It ends in 1d.");
    assert_eq!(
        world.in_game("Alex", "!comp"),
        "Winter Rush, #1 Alex +30, ends in 1d"
    );
    world.go_to(november(18, 0, 5));
    assert!(
        world
            .lines
            .iter()
            .any(|i| i == "Winter Rush is over, #1 Alex +31"),
        "{:?}",
        world.lines
    );
}

#[test]
fn a_member_who_leaves_is_off_the_standings_and_returns_with_the_gains_and_the_sign_up() {
    let mut world = signed_up("standings-leave", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0), (BOB, 101.0)]);
    world.go_to(november(17, 0, 5));
    world.handle(line("[MVP+] Alex left the guild!"));
    world.members.retain(|name| *name != "Alex");
    let without = "Winter Rush, #1 Bob +1, ends in 1d 23h";
    assert_eq!(world.in_game("Bob", "!comp"), without);
    world.weigh(&[(ALEX, 500.0)]);
    world.go_to(november(17, 12, 0));
    world.handle(line("[MVP+] Alex joined the guild!"));
    world.members.push("Alex");
    world.wait(5);
    let back = "Winter Rush, #1 Alex +10, #2 Bob +1, ends in 1d 11h";
    assert_eq!(world.in_game("Bob", "!comp"), back);
    // What Alex gained outside the guild does not count.
    world.go_to(november(18, 0, 5));
    world.weigh(&[(ALEX, 503.0)]);
    world.handle(line("[MVP+] Bob left the guild!"));
    world.members.retain(|name| *name != "Bob");
    world.go_to(november(19, 0, 5));
    let result = "Winter Rush is over, #1 Alex +13";
    assert!(world.lines.iter().any(|i| i == result));
}

#[test]
fn the_gains_of_a_member_who_left_stay_until_the_result() {
    let mut world = World::new("standings-60-days");
    world.plan("Winter Rush", "2023-11-14", "2024-01-20");
    world.in_game("Alex", "!comp join");
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(15, 23, 0));
    world.handle(line("[MVP+] Alex left the guild!"));
    world.members.retain(|name| *name != "Alex");
    world.go_to(november(15 + 50, 0, 0));
    world.handle(line("[MVP+] Alex joined the guild!"));
    world.members.push("Alex");
    world.wait(5);
    let line = world.in_game("Alex", "!comp");
    assert_eq!(line, "Winter Rush, #1 Alex +10, ends in 16d 23h");
}

#[test]
fn a_new_cost_table_keeps_the_gains_and_sets_new_starting_values() {
    let mut world = signed_up("standings-costs", &["Alex"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0)]);
    world.go_to(november(17, 0, 5));
    world.costs = &super::coleweight_costs::OTHER_COSTS;
    world.weigh(&[(ALEX, 700.0)]);
    world.go_to(november(18, 0, 5));
    let line = world.in_game("Alex", "!comp");
    assert!(line.contains("#1 Alex +10, ends in"), "{line}");
    world.weigh(&[(ALEX, 702.5)]);
    world.go_to(november(19, 0, 5));
    let result = "Winter Rush is over, #1 Alex +12.5";
    assert!(world.lines.iter().any(|i| i == result));
}

#[test]
fn without_a_gain_or_a_sign_up_the_result_says_so() {
    for (name, players, text) in [
        ("standings-empty", &[][..], "Nobody signed up."),
        (
            "standings-no-gain",
            &["Alex"][..],
            "Nobody who signed up gained Coleweight.",
        ),
    ] {
        let mut world = signed_up(name, players);
        world.go_to(november(19, 0, 5));
        let result = results(&world);
        assert_eq!(result.len(), 1);
        assert!(result[0].contains(text), "{result:?}");
        assert!(
            world
                .lines
                .contains(&format!("Winter Rush is over. {text}")),
            "{:?}",
            world.lines
        );
    }
}

#[test]
fn comp_shows_the_next_competition_and_without_any_that_there_is_none() {
    let mut world = World::new("standings-next");
    assert_eq!(world.in_game("Bob", "!comp"), NONE);
    assert_eq!(world.on_discord(""), format!("**Competition**\n{NONE}"));
    world.plan("Winter Rush", "2023-11-16", "2023-11-18");
    world.go_to(november(14, 23, 0));
    assert_eq!(
        world.in_game("Bob", "!comp"),
        "Winter Rush starts in 1d. Nobody has signed up yet. Sign up with !comp join."
    );
    let shown = world.on_discord("");
    assert_eq!(
        shown,
        "## 🏆 Winter Rush\nWho gains the most Coleweight?\n\
         **Starts** · <t:1700092800:F>, <t:1700092800:R>\n**Ends** · <t:1700352000:F>\n\
         Nobody has signed up yet.\n-# You need a linked Minecraft account. Run /link first, \
         or type `!comp join` in guild chat."
    );
}

#[test]
fn a_hidden_api_shows_no_gain() {
    let mut world = signed_up("standings-hidden", &["Alex", "Bob"]);
    world.shows.insert(BOB, Shows::Hidden);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 101.0)]);
    world.go_to(november(17, 0, 5));
    assert!(
        world
            .on_discord("")
            .contains("🥇 **Alex** · 1\n#2 **Bob** · 0\n")
    );
}

// The card in the guild channel follows the race, with one edit after each daily read.
#[test]
fn the_card_of_a_running_competition_shows_the_first_three() {
    let mut world = signed_up("standings-live-card", &["Steve", "Alex", "Bob", "Carl"]);
    world.go_to(november(16, 0, 10));
    let started = world.posts.last().unwrap();
    assert_eq!(started.sections.len(), 4);
    world.forget();
    world.weigh(&[(ALEX, 102.0), (BOB, 105.5), (CARL, 101.0), (STEVE, 100.5)]);
    world.go_to(november(17, 0, 10));
    let [(_, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(card.sections[3], "**4** members have signed up.");
    assert_eq!(
        card.sections[1],
        "🥇 **Bob** · 5.5\n🥈 **Alex** · 2\n🥉 **Carl** · 1\n\
         -# The last daily read was <t:1700179200:R>."
    );
    let labels: Vec<&str> = card.buttons.iter().map(|button| button.label).collect();
    assert_eq!(labels, ["Join", "Leave", "Full standings"]);
    world.forget();
    world.in_game("Steve", "!comp leave");
    // Three members are all on the card.
    let [(_, card, true)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(card.buttons.len(), 2);
    world.go_to(november(18, 23, 59));
    world.forget();
    // The last reads show with the result, and not on this card.
    world.shows.insert(BOB, Shows::Nothing);
    world.weigh(&[(ALEX, 190.0)]);
    world.go_to(november(19, 0, 59));
    assert_eq!(world.edits, []);
    world.go_to(november(19, 1, 0));
    let [(_, closed, false)] = &world.edits[..] else {
        panic!("{:?}", world.edits);
    };
    assert_eq!(closed.buttons.len(), 2);
}

#[test]
fn the_card_with_fewer_than_three_gains_has_the_full_standings() {
    let mut world = signed_up("standings-live-few", &["Alex", "Bob", "Carl"]);
    world.go_to(november(16, 0, 10));
    world.weigh(&[(ALEX, 102.0)]);
    world.go_to(november(17, 0, 10));
    let (_, card, _) = world.edits.last().unwrap();
    assert!(card.sections[1].starts_with("🥇 **Alex** · 2\n-# "));
    let labels: Vec<&str> = card.buttons.iter().map(|button| button.label).collect();
    assert_eq!(labels, ["Join", "Leave", "Full standings"]);
}

#[test]
fn the_card_after_a_restart_does_not_show_a_player_who_left_the_guild() {
    let mut world = signed_up("standings-live-left", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 10));
    world.weigh(&[(ALEX, 102.0), (BOB, 101.0)]);
    world.go_to(november(17, 0, 10));
    // Until Mojang answers, the new name on the list could be one of Alex.
    world.members = vec!["Steve", "Bob", "Carl", "Dave"];
    world.mojang_works = false;
    world.start_again();
    world.forget();
    world.wait(3);
    assert_eq!(world.edits, []);
    world.mojang_answers();
    world.wait(3);
    assert!(!world.edits.is_empty());
    for (_, card, _) in &world.edits {
        assert!(
            card.sections[1].starts_with("🥇 **Bob** · 1\n-# "),
            "{card:?}"
        );
    }
}

// Alex left while the bridge was offline, and the list has a name that Mojang gives no player.
fn ended_with_an_old_name_listed(name: &str) -> World {
    let mut world = signed_up(name, &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0), (BOB, 101.0)]);
    world.go_to(november(18, 12, 0));
    world.members = vec!["Steve", "Bob", "Oldcarl"];
    world.mojang_works = false;
    world.forget();
    // The bridge reads the guild for an old name only while it syncs roles.
    world.settings = super::name_changes::synced_roles(world.settings.clone());
    world.down_until(november(19, 1, 1));
    world.wait(3);
    world.handle(no_player("oldcarl"));
    world.wait(600);
    world
}

fn guild_answer(world: &mut World, answer: Event) {
    world.handle(answer);
    world.wait(3);
}

#[test]
fn a_result_waits_for_the_guild_data_while_the_list_has_an_old_name() {
    let mut world = ended_with_an_old_name_listed("standings-old-name");
    assert_eq!(world.lines, Vec::<String>::new());
    let members = [super::members_page::BRIDGE_ACCOUNT, STEVE, BOB, CARL];
    guild_answer(&mut world, super::old_name_bridge::guild_of(&members));
    assert_eq!(world.lines, ["Winter Rush is over, #1 Bob +1"]);
}

// Without the guild data, nothing shows that Alex left.
#[test]
fn a_result_does_not_wait_after_a_failed_read_of_the_guild_data() {
    let mut world = ended_with_an_old_name_listed("standings-old-name-failed");
    assert_eq!(world.lines, Vec::<String>::new());
    guild_answer(&mut world, super::old_name_bridge::refused_key());
    let [line] = &world.lines[..] else {
        panic!("{:?}", world.lines);
    };
    let result = "Winter Rush is over, #1 Alex +10, #2 Bob +1.";
    assert!(line.starts_with(result), "{line}");
}

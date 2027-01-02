// The word `me` in place of a player's name, for the member who asks.
use serde_json::json;

use super::coleweight::{GOOD, coleweight};
use super::collections::collections;
use super::fun::{alex_types, steve_types};
use super::interaction_answers::slash_with;
use super::invites::{named, prefix_invite};
use super::lookups::{answers, prefix_from, uuid};
use super::networth::{World, museums};
use super::next_ranks;
use super::player_links::link;
use super::sacks::items;
use super::skyblock_lookups::apple_with;
use super::*;

// Member 7 is linked to Steve, and member 8 has no link.
fn linked() -> Kept {
    Kept {
        links: vec![link(7, "Steve")],
        ..knows_steve()
    }
}

fn steves_profiles() -> String {
    let profiles = apple_with(|member| {
        member["collection"] = json!({"MITHRIL_ORE": 6_075_164});
        member["inventory"]["sacks_counts"] = json!({"MITHRIL_ORE": 1_204_331});
    });
    profiles.replace(POLARBLUNK.as_str(), STEVE.as_str())
}

// The game line of the answer, where each request about Steve and for a list works. Any other
// request fails the test, such as one to Mojang.
pub(super) fn game_line(kept: Kept, event: Event) -> String {
    let (mut core, now) = settled_core_with((settings().with_coleweight(true), kept));
    let profiles = steves_profiles();
    let mut actions = core.handle(event, now);
    let mut at = 0;
    while at < actions.len() {
        if let Action::Fetch(fetch) = &actions[at] {
            let answer = match fetch {
                Fetch::Profiles(STEVE) => fetched(Fetch::Profiles(STEVE), &profiles),
                Fetch::Coleweight(STEVE) => fetched(coleweight(STEVE), GOOD),
                Fetch::Collections => collections(),
                Fetch::ItemNames => items(),
                fetch => panic!("{fetch:?}"),
            };
            actions.extend(core.handle(answer, now));
        }
        at += 1;
    }
    only_line(answers(&mut core, actions, now))
}

fn only_line(answers: Vec<Action>) -> String {
    let [Action::SendInGame(line)] = answers.as_slice() else {
        panic!("{answers:?}");
    };
    line.strip_prefix("gc ").unwrap().into()
}

#[test]
fn me_gives_the_answer_of_the_own_name() {
    for (command, rest, expected) in [
        (
            "collection",
            " Mithril",
            "Steve (Apple) has 6,075,164 Mithril.",
        ),
        (
            "sack",
            " Mithril",
            "Steve (Apple) has 1,204,331 Mithril in sacks.",
        ),
        (
            "skills",
            " farming",
            "Farming level for Steve (Apple): 87 | Total XP: 637,484,361 | Overflow XP: 525,811,936",
        ),
        (
            "f7",
            "",
            "F7 data for Steve (Apple): Completions: 1,543 | Fastest time: 3m 43s | Fastest time \
             (S): 3m 51s | Fastest time (S+): 3m 43s",
        ),
        (
            "coleweight",
            "",
            "Steve (Banana) has 728 Coleweight (#17,745, top 13.33%).",
        ),
    ] {
        for player in ["Steve", "me", "ME", "me!", "Me..."] {
            let command = format!("!{command} {player}{rest}");
            for event in [steve_types(&command), prefix_from(7, &command)] {
                assert_eq!(game_line(linked(), event), expected, "{command}");
            }
        }
    }
}

#[test]
fn networth_takes_me() {
    for command in ["!networth Steve", "!networth me"] {
        for event in [steve_types(command), prefix_from(7, command)] {
            let mut world = World::new();
            (world.core, world.start) = settled_core_with(linked());
            let members = json!({STEVE.as_str(): {"value": 1, "items": {}, "special": []}});
            world.museum = (200, museums(members));
            let now = world.start;
            let (actions, requests) = world.run(event, now);
            assert_eq!(requests.first(), Some(&Fetch::Profiles(STEVE)));
            assert_eq!(
                only_line(answers(&mut world.core, actions, now)),
                "Steve (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M",
                "{command}"
            );
        }
    }
}

#[test]
fn nextrank_takes_me_also_as_a_slash_command() {
    let start = || {
        let rules = vec![
            next_ranks::member_start(),
            auto_ranks::rule("Elite", None, Some(300), None),
        ];
        let (settings, kept) = next_ranks::start(rules);
        let links = vec![link(7, "Alex")];
        next_ranks::with_guild_data((settings, Kept { links, ..kept }))
    };
    let text = "Alex's next rank is Elite, with 231 of 300 days in the guild.";
    for command in ["!nextrank Alex", "!nextrank me"] {
        for event in [alex_types(command), prefix_from(7, command)] {
            let (mut core, now) = start();
            let actions = core.handle(event, now);
            assert_eq!(members_page::fetches(&actions), [] as [&Fetch; 0]);
            assert_eq!(only_line(answers(&mut core, actions, now)), text);
        }
    }
    let (mut core, now) = start();
    let actions = core.handle(slash_with(OTHER_CHANNEL, "nextrank", &["me"]), now);
    let card = next_ranks::answer_card(actions);
    assert!(whole_text(&card).starts_with("**Alex**'s next rank is **Elite**."));
}

#[test]
fn me_without_a_link_says_to_name_a_player_with_an_item_where_the_command_needs_one() {
    for (command, example) in [
        ("!skills me", "!skills PolarBlunk"),
        ("!skills me mining", "!skills PolarBlunk"),
        ("!collection me Mithril", "!collection PolarBlunk Mithril"),
        ("!sack me Mithril", "!sack PolarBlunk Mithril"),
    ] {
        assert_eq!(
            game_line(linked(), prefix_from(8, command)),
            format!(
                "Name a player, for example {example}, or link your Minecraft account with /link."
            )
        );
    }
}

#[test]
fn seen_and_invite_take_me_as_a_name() {
    let unknown = || fetched_with_limit(uuid("me"), 404, "", None);
    for event in [steve_types("!seen me"), prefix_from(7, "!seen me")] {
        let (mut core, now) = settled_core_with(linked());
        let actions = core.handle(event, now);
        assert!(actions.contains(&Action::Fetch(uuid("me"))));
        let mut actions = without_saves(actions);
        actions.extend(core.handle(unknown(), now));
        let line = only_line(answers(&mut core, actions, now));
        assert_eq!(line, "No player is named me.");
    }
    let (mut core, now) = ready_core_with(named());
    let actions = core.handle(prefix_invite("me", &[OFFICER_ROLE]), now);
    assert_eq!(actions, [Action::Fetch(uuid("me"))]);
}

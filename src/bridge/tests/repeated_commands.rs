use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD};
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::soopy::{asked, soopy_core, steve_types};
use super::*;

#[test]
fn what_makes_a_repeated_command_new_is_no_argument() {
    let expected = "Skill average for PolarBlunk (Apple) is 55.7, with Farming 60, Mining 60, Combat 60, \
         Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60 and Hunting 50.";
    for command in [
        "!skills PolarBlunk .........",
        "!skills PolarBlunk ! ...",
        "!skills PolarBlunk.........",
        "!skills PolarBlunk!?.",
        "!skills PolarBlunk! x7f",
        "!skills PolarBlunk x7f",
        "!skills PolarBlunk aS4d! 9",
    ] {
        let answer = game_answer(command, HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{command}");
    }
}

#[test]
fn what_makes_a_repeated_command_new_does_not_go_to_soopy() {
    for (text, expected) in [
        ("-nw Refraction .........", "Steve: nw Refraction"),
        ("-nw Refraction . !!! ...", "Steve: nw Refraction"),
        ("-nw Refraction.........", "Steve: nw Refraction"),
        ("-nw Refraction!?.", "Steve: nw Refraction"),
        ("-nw .........", "Steve: nw"),
        ("-nw.........", "Steve: nw"),
        ("-nw ___", "Steve: nw ___"),
        ("-nw Refraction x7f !a 9", "Steve: nw Refraction"),
        ("-nw Refraction current x7f", "Steve: nw Refraction current"),
        (
            "-floorstats Refraction current f7 x7f",
            "Steve: floorstats Refraction current f7",
        ),
        ("-mayor x7f", "Steve: mayor"),
        // The name of an item or a guild can have any number of words.
        ("-guild Skyblock Gods II", "Steve: guild Skyblock Gods II"),
    ] {
        let (mut core, now) = soopy_core();
        let actions = core.handle(steve_types(text), now);
        assert_eq!(asked(&actions), [expected], "{text}");
    }
}

#[test]
fn a_word_that_is_no_rank_does_not_filter_the_online_list() {
    for (command, expected) in [
        ("!online x7f", "2 of 2 online. List sent to Discord."),
        (
            "!online Officer x7f",
            "1 with the rank Officer online. List sent to Discord.",
        ),
    ] {
        let (mut core, now) = starting_cores::ranked_core_with(settings());
        // Only the guild data names the ranks that nobody holds.
        core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), now);
        let actions = core.handle(discord("Alice", command), now);
        let mut actions = echoed(&mut core, actions, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        actions.extend(online::feed(&mut core, now + Duration::from_secs(1)));
        let sent = sends_over_time(&mut core, actions, now + Duration::from_secs(1));
        assert!(sent.contains(&gc(expected)), "{command}: {sent:?}");
    }
}

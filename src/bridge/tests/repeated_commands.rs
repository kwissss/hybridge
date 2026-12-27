use super::interaction_answers::slash_with;
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD};
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::soopy::{asked, soopy_core, steve_types};
use super::*;

#[test]
fn what_makes_a_repeated_command_new_is_no_argument() {
    let expected = "PolarBlunk (Apple) skill average 55.7, Farming 60, Mining 60, Combat 60, \
                    Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, \
                    Hunting 50";
    for command in [
        "!skills PolarBlunk .........",
        "!skills PolarBlunk ! ...",
        "!skills PolarBlunk.........",
        "!skills PolarBlunk!?.",
        "!skills PolarBlunk! x7f",
        "!skills PolarBlunk x7f",
        "!skills PolarBlunk aS4d! 9",
        "!skills! PolarBlunk",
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
        ("-nw _Foo_", "Steve: nw _Foo_"),
        ("-nw Refraction x7f !a 9", "Steve: nw Refraction"),
        ("-nw Refraction current x7f", "Steve: nw Refraction current"),
        (
            "-floorstats Refraction current f7 x7f",
            "Steve: floorstats Refraction current f7",
        ),
        ("-mayor x7f", "Steve: mayor"),
        ("-mayor! 9", "Steve: mayor"),
        ("-nw! Refraction", "Steve: nw Refraction"),
        ("-nw Refraction! x7f", "Steve: nw Refraction"),
        (
            "-nw Refraction... current! 9",
            "Steve: nw Refraction current",
        ),
        (
            "-kills Refraction! zombie",
            "Steve: kills Refraction zombie",
        ),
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
        (
            "!online guild master! x7f",
            "1 with the rank Guild Master online. List sent to Discord.",
        ),
        ("!online!?", "2 of 2 online. List sent to Discord."),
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

// A slash command has a field for each argument, so nothing follows them.
#[test]
fn a_slash_command_says_that_its_word_is_unknown() {
    for (name, word, expected) in [
        (
            "skills",
            "farmingg",
            "That is not a skill. Name one of Farming, Mining, Combat, Foraging, Fishing, \
             Enchanting, Alchemy, Carpentry, Taming and Hunting.",
        ),
        (
            "catacombs",
            "wizard",
            "That is not a class. Name one of Healer, Mage, Berserk, Archer and Tank.",
        ),
        (
            "slayer",
            "revenant",
            "That is not a slayer. Name one of Zombie, Spider, Wolf, Enderman, Blaze and Vampire.",
        ),
    ] {
        let (mut core, now) = ready_core();
        let event = slash_with(GUILD_CHANNEL, name, &["PolarBlunk", word]);
        let actions = core.handle(event, now);
        let sent = sends_over_time(&mut core, actions, now);
        assert!(sent.contains(&gc(expected)), "{name}: {sent:?}");
    }
    let (mut core, now) = starting_cores::ranked_core_with(settings());
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), now);
    let actions = core.handle(slash_with(GUILD_CHANNEL, "online", &["Oficer", ""]), now);
    let mut actions = echoed(&mut core, actions, now);
    let later = now + Duration::from_secs(1);
    actions.extend(online::feed(&mut core, later));
    let sent = sends_over_time(&mut core, actions, later);
    let expected = gc("Nobody with the rank Oficer is online.");
    assert!(sent.contains(&expected), "{sent:?}");
}

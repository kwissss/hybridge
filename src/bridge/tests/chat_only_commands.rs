// The lookups of public data work with the prefix only, so the players in the game and the
// members on Discord both see each answer.
use super::account_leaves::KICKED;
use super::bestiary::families;
use super::fun::steve_types;
use super::game_lines::ACCOUNT_JOINED;
use super::lookups::{answered, answers, prefix_from};
use super::market_prices::{answered_by, recorded};
use super::skyblock_events::ELECTION;
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, MOJANG_POLARBLUNK};
use super::*;
use crate::bridge::slash_commands;

const CHAT_ONLY: [&str; 63] = [
    "level",
    "sb",
    "profiles",
    "skills",
    "catacombs",
    "slayer",
    "floor",
    "pb",
    "bestiary",
    "kuudra",
    "lastrun",
    "trophyfish",
    "essence",
    "purse",
    "networth",
    "museum",
    "collection",
    "sack",
    "deaths",
    "kills",
    "damage",
    "ap",
    "diana",
    "dragons",
    "gifts",
    "chocolate",
    "pet",
    "dojo",
    "faction",
    "rift",
    "fishing",
    "minions",
    "garden",
    "jacob",
    "safari",
    "shards",
    "traps",
    "powder",
    "hotm",
    "nucleus",
    "scatha",
    "corpses",
    "commissions",
    "ores",
    "fossils",
    "hotf",
    "trees",
    "forge",
    "fetchur",
    "fairysouls",
    "bz",
    "ah",
    "mayor",
    "seen",
    "guildof",
    "guild",
    "gexp",
    "nextmayor",
    "events",
    "bingo",
    "firesale",
    "weather",
    "calc",
];

#[test]
fn the_lookups_of_public_data_are_no_slash_commands() {
    let names: Vec<&str> = slash_commands(false)
        .map(|definition| definition.name)
        .collect();
    for name in CHAT_ONLY {
        assert!(!names.contains(&name), "{name}");
    }
    assert_eq!(
        names,
        [
            "coleweight",
            "coleweighttop",
            "competition",
            "online",
            "list",
            "nextrank",
            "requirements",
            "boop",
            "boo",
            "8ball",
            "coinflip",
            "dice",
            "pick",
            "dicestats",
            "dicetop",
            "balance",
            "daily",
            "baltop",
            "pay",
            "bet",
            "slots",
            "status",
            "help",
            "reconnect",
            "logout",
            "mute",
            "unmute",
            "invite",
            "kick",
            "promote",
            "demote",
            "setrank",
            "accept",
            "leave",
            "join",
            "slow",
            "guildinfo",
            "quest",
            "top",
            "member",
            "history",
            "log",
            "link",
            "unlink",
            "forcelink",
            "inactivity",
            "back",
            "ban",
            "unban"
        ]
    );
}

const ANSWERS: [(&str, &str); 13] = [
    (
        "!level PolarBlunk",
        "SkyBlock level for PolarBlunk (Apple): 552 | Total XP: 55,299 | XP for level 553: 1",
    ),
    (
        "!skills PolarBlunk",
        "PolarBlunk (Apple) skill average 55.7, Farming 60, Mining 60, Combat 60, Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, Hunting 50",
    ),
    (
        "!catacombs PolarBlunk",
        "PolarBlunk (Apple) Catacombs 40.3, 8,322 secrets (1.3 per run), class average 34.2, Healer 32, Mage 33, Berserk 35, Archer 34, Tank 37",
    ),
    (
        "!slayer PolarBlunk",
        "PolarBlunk (Apple) slayers, Zombie 9 (1.4M XP), Spider 9 (3.5M XP), Wolf 8 (817.8K XP), Enderman 8 (678.8K XP), Blaze 6 (33.6K XP), Vampire 5 (13K XP)",
    ),
    (
        "!f7 PolarBlunk",
        "F7 data for PolarBlunk (Apple): Completions: 1,543 | Fastest time: 3m 43s | Fastest time (S): 3m 51s | Fastest time (S+): 3m 43s",
    ),
    (
        "!bestiary PolarBlunk",
        "PolarBlunk (Apple) bestiary milestone 371, counting claimed rewards",
    ),
    (
        "!kuudra PolarBlunk",
        "PolarBlunk (Apple) 639 Kuudra runs, Basic 34, Hot 133, Burning 2, Fiery 50, Infernal 420",
    ),
    (
        "!trophyfish PolarBlunk",
        "Trophy fish for PolarBlunk (Apple): Total: 23515 | Bronze: 18/18 | Silver: 18/18 | Gold: 18/18 | Diamond: 17/18",
    ),
    (
        "!essence PolarBlunk",
        "PolarBlunk (Apple) essence, Undead 106,525, Crimson 75,214, Wither 31,749, Safari 20,391, Ice 9,891, Diamond 8,396, Gold 6,036, Spider 110, Dragon 10",
    ),
    (
        "!purse PolarBlunk",
        "PolarBlunk (Apple) purse 3.9B coins, bank 1B, personal bank 1.1B",
    ),
    (
        "!bz booster cookie",
        "Bazaar data for Booster Cookie: insta-buy: 13.3M, insta-sell: 13M",
    ),
    ("!ah hyperion", "Lowest BIN for Hyperion is 499M"),
    (
        "!mayor",
        "Mayor Paul with Marauder, EZP_Z, and Benediction, minister Diana with Mythological Ritual.",
    ),
];

// The actions after a command, with an answer to each request that it needs.
fn run(core: &mut Core, event: Event, now: Instant) -> Vec<Action> {
    let (mut actions, _) = answered_by(core, event, now, recorded);
    if actions.contains(&Action::Fetch(Fetch::BestiaryFamilies)) {
        actions.extend(core.handle(families(), now));
    }
    let name = Fetch::UuidOfName("polarblunk".into());
    for (fetch, body) in [
        (name, MOJANG_POLARBLUNK),
        (Fetch::Profiles(POLARBLUNK), HYPIXEL_MEMBER_PROFILES),
        (Fetch::Election, ELECTION),
    ] {
        if actions.contains(&Action::Fetch(fetch.clone())) {
            actions.extend(core.handle(answered(fetch, 200, body), now));
        }
    }
    actions
}

#[test]
fn each_lookup_answers_in_the_game_and_in_a_bridge_channel_with_the_same_line() {
    for (command, expected) in ANSWERS {
        for event in [steve_types(command), prefix_from(7, command)] {
            let (mut core, now) = settled_core_with(knows_steve());
            let actions = run(&mut core, event, now);
            assert_eq!(
                answers(&mut core, actions, now),
                [gc(expected)],
                "{command}"
            );
        }
    }
}

#[test]
fn a_hint_names_the_form_of_the_command_that_works() {
    let link = "or link your Minecraft account with /link.";
    for (prefix, command, example) in [
        ("!", "!level", "!level"),
        ("!", "!m3", "!f1"),
        ("?", "?level", "?level"),
        ("?", "?f7", "?f1"),
        ("!", "!coleweight", "/coleweight"),
    ] {
        let settings = settings()
            .with_coleweight(true)
            .with_command_prefix(prefix.into());
        let (mut core, now) = settled_core_with(settings);
        let actions = core.handle(prefix_from(7, command), now);
        let hint = format!("Name a player, for example {example} PolarBlunk, {link}");
        assert_eq!(answers(&mut core, actions, now), [gc(&hint)], "{command}");
    }
}

// The cards that the bridge posts in the guild channel as itself.
fn posted(actions: &[Action]) -> Vec<&Card> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::PostChat(ChatPost {
                channel: GUILD_CHANNEL,
                lines: RelayedLines::Card(card),
                ..
            }) => Some(card),
            _ => None,
        })
        .collect()
}

fn chat_lines(actions: &[Action]) -> Vec<&str> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) if line.starts_with("gc ") => Some(line.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn while_the_account_cannot_speak_a_command_from_discord_answers_only_there() {
    let bold = "SkyBlock level for **PolarBlunk** (Apple): **552** \\| Total XP: 55,299 \\| XP for level 553: 1";
    let hint = "Name a player, for example !boop PolarBlunk.";
    let online = "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Bridge is online.";
    for (label, silence, ends) in [
        ("muted", "Your mute will expire in 6d 23h 59m", online),
        ("outside the guild", KICKED, ACCOUNT_JOINED),
    ] {
        for (command, expected) in [("!level PolarBlunk", bold), ("!boop", hint)] {
            let (mut core, now) = settled_core();
            let at = |second| now + Duration::from_secs(second);
            core.handle(line(silence), now);
            let mut actions = run(&mut core, prefix_from(7, command), now);
            for second in 1..=600 {
                actions.extend(core.handle(Event::Tick, at(second)));
            }
            let card = said_card("TIDEWATERRRRRRRR", GRAY, &[expected]);
            assert_eq!(posted(&actions), [&card], "{label}: {command}");
            core.handle(line(ends), at(601));
            feed_online_list(&mut core, at(601));
            for second in 602..=630 {
                actions.extend(core.handle(Event::Tick, at(second)));
            }
            // The member's own message always tries, and the other line checks the mute.
            let mut sent = chat_lines(&actions);
            sent.retain(|line| *line != "gc Bridge is online.");
            assert_eq!(sent, [format!("gc Alice: {command}")], "{label}");
            let speaks = core.handle(prefix_from(8, "!boop"), at(631));
            let sent = answers(&mut core, speaks, at(631));
            assert_eq!(sent, [gc(hint)], "{label}");
        }
    }
}

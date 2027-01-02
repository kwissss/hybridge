use super::*;

// What Steve gets in the game for a command, as one line.
pub(super) fn answer_in_game(settings: Settings, typed: &str) -> String {
    let (mut core, now) = settled_core_with((settings, knows_steve()));
    let actions = core.handle(line(&format!("Guild > [VIP] Steve [Member]: {typed}")), now);
    let sent = echoed_parts(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{typed}: {sent:?}");
    };
    line.strip_prefix("gc ").expect(line).into()
}

// What a member with the prefix in the guild channel gets in the game, and nothing on Discord.
fn answer_in_channel(settings: Settings, typed: &str) -> String {
    let (mut core, now) = settled_core_with(settings);
    let mut actions = core.handle(discord("Alice", typed), now);
    for second in 1..=5 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            Action::PostCard { .. } | Action::Post { .. } | Action::Respond { .. }
        )),
        "{typed}: {actions:?}"
    );
    let sent = sends(actions);
    let [relayed, Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{typed}: {sent:?}");
    };
    assert_eq!(*relayed, gc(&format!("Alice: {typed}")));
    line.strip_prefix("gc ").expect(line).into()
}

const SKYBLOCK: &str = "SkyBlock commands are !level, !sb, !profiles, !skills, !catacombs, !slayer, !bestiary, !f1 to !f7, !m1 to !m7, !pb, !kuudra, !lastrun, !trophyfish, !essence, and !purse. For more, use !help skyblock 2.";
const SKYBLOCK_2: &str = "SkyBlock commands are !networth, !museum, !collection, !sack, !deaths, !kills, !damage, !ap, !diana, !dragons, !gifts, !chocolate, !pet, !dojo, !faction, !rift, and !fishing. For more, use !help skyblock 3.";
const SKYBLOCK_3: &str = "SkyBlock commands are !minions, !garden, !jacob, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, !corpses, !commissions, !ores, !fossils, !hotf, !trees, and !forge. For more, use !help skyblock 4.";
const SKYBLOCK_4: &str = "SkyBlock commands are !fetchur, !fairysouls, !mayor, !nextmayor, !events, !bingo, !firesale, !weather, !bz, and !ah.";
const GUILD: &str = "Guild commands are !online, !seen, !guildof, !guild, !gexp, !nextrank, !boop, !boo, !status, !link, !unlink, !inactivity, and !back.";
const FUN: &str =
    "Fun commands are !8ball, !coinflip, !dice, !pick, !dicestats, !dicetop, and !calc.";
const CATACOMBS: &str = "!catacombs [player] [class or floor] [profile]. Show a player's Catacombs level, one class level, or the runs of one floor. Short names are !cata, !dungeons, !dungeon, !catacomb, !ca, !classaverage, and !secrets.";
const LEVEL: &str = "!level [player] [profile]. Show a player's SkyBlock level. Short names are !lvl, !sblvl, !sblevel, and !skyblocklevel.";
const FLOOR: &str =
    "!f1 to !f7, !m1 to !m7 [player] [profile]. Show a player's runs of a dungeon floor.";
const DICE: &str = "!dice [kind]. Roll SkyBlock's Archfiend Dice. The short name is !roll.";
const DICE_STATS: &str = "!dicestats [player]. Show the dice stats of a player.";
const NETWORTH: &str = "!networth [player] [profile]. Show what a player's items, pets, and coins are worth. The short name is !nw.";
const TROPHY_FISH: &str = "!trophyfish [player] [profile]. Show a player's trophy fish. Short names are !tf and !trophyfishes.";
const BAZAAR: &str =
    "!bz <item>. Show what an item costs on the bazaar. Short names are !bazaar and !bazzar.";
const CONFIG: &str = "/config on Discord, for officers and admins. Open the settings panel.";
const UNKNOWN: &str = "No command or category is named that. Try !help.";

#[test]
fn help_answers_a_word_in_one_line_in_the_game_and_in_a_bridge_channel() {
    for (given, typed, expected) in [
        (settings(), "!help", super::help::HELP),
        (settings(), "!help skyblock", SKYBLOCK),
        (settings(), "!help skyblock 2", SKYBLOCK_2),
        (settings(), "!help skyblock 3", SKYBLOCK_3),
        (settings(), "!help skyblock 4", SKYBLOCK_4),
        (settings(), "!help guild", GUILD),
        (settings(), "!help fun", FUN),
        (settings(), "!help catacombs", CATACOMBS),
        (settings(), "!help level", LEVEL),
        (settings(), "!help xyz", UNKNOWN),
        (settings(), "!help nw", NETWORTH),
        (settings(), "!help trophy", TROPHY_FISH),
    ] {
        assert_eq!(answer_in_game(given.clone(), typed), expected, "{typed}");
        assert_eq!(answer_in_channel(given, typed), expected, "{typed}");
    }
}

#[test]
fn help_finds_a_word_however_it_is_typed() {
    for (typed, expected) in [
        ("!help FUN", FUN),
        ("!help Level", LEVEL),
        ("!help fun...", FUN),
        ("!help level?!", LEVEL),
        ("!help level x7f", LEVEL),
        ("!help fun x7f ....", FUN),
        ("!help ....", super::help::HELP),
        ("!help ?! fun", super::help::HELP),
        ("!help cata", CATACOMBS),
        ("!help f7", FLOOR),
        ("!help floor", FLOOR),
        ("!help dice", DICE),
        ("!help dice stats", DICE_STATS),
        ("!help dice Stats!!", DICE_STATS),
        ("!help dice x7f", DICE),
        ("!help !bz", BAZAAR),
        ("!help /bz", BAZAAR),
        ("!help !fun", FUN),
        (
            "!help online",
            "!online [rank]. List the guild members who are online.",
        ),
        (
            "!help inactivity",
            "!inactivity <duration> [reason]. Tell the officers you're away.",
        ),
        (
            "!help link",
            "!link <code>. Get the code with /link on Discord.",
        ),
        ("!help unlink", "!unlink. Remove your link."),
        ("!help back", "!back. End your inactivity notice."),
        (
            "!help help",
            "!help [command]. List the commands, or explain one.",
        ),
    ] {
        assert_eq!(answer_in_game(settings(), typed), expected, "{typed}");
    }
}

#[test]
fn help_in_the_game_says_which_commands_are_on_discord() {
    for (typed, expected) in [
        (
            "!help list",
            "/list on Discord. List every guild member by rank.",
        ),
        (
            "!help kick",
            "/kick on Discord, for officers. Kick a member from the guild.",
        ),
        (
            "!help logout",
            "/logout on Discord, for admins. Log the bridge account out and get a new login link.",
        ),
        ("!help config", CONFIG),
        ("!help /CONFIG", CONFIG),
    ] {
        assert_eq!(answer_in_game(settings(), typed), expected, "{typed}");
    }
}

pub(super) const FUN_OFF: &str = "Fun commands are off. An admin can turn them on.";
const PRICES_OFF: &str = "Auction prices are off. An admin can turn them on.";
const NETWORTH_OFF: &str = "Networth is off. An admin can turn it on.";
const COLEWEIGHT_OFF: &str = "Coleweight is off. An admin can turn it on.";

#[test]
fn help_in_the_game_says_what_is_off() {
    let off = settings()
        .with_fun_commands(false)
        .with_auction_prices(false)
        .with_networth(false);
    for (typed, expected) in [
        (
            "!help",
            "Try !level, !skills, !catacombs, !online, or !link. For more, use !help skyblock, !help guild, or !help fun.",
        ),
        ("!help dice", FUN_OFF),
        ("!help dice stats", FUN_OFF),
        ("!help ah", PRICES_OFF),
        ("!help coleweight", COLEWEIGHT_OFF),
        ("!help cw", COLEWEIGHT_OFF),
        ("!help nw", NETWORTH_OFF),
        (
            "!help skyblock",
            "SkyBlock commands are !level, !sb, !profiles, !skills, !catacombs, !slayer, !bestiary, !f1 to !f7, !m1 to !m7, !pb, !kuudra, !lastrun, !trophyfish, !essence, !purse, and !museum. For more, use !help skyblock 2.",
        ),
        (
            "!help skyblock 2",
            "SkyBlock commands are !collection, !sack, !deaths, !kills, !damage, !ap, !diana, !dragons, !gifts, !chocolate, !pet, !dojo, !faction, !rift, !fishing, !minions, and !garden. For more, use !help skyblock 3.",
        ),
        (
            "!help skyblock 3",
            "SkyBlock commands are !jacob, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, !corpses, !commissions, !ores, !fossils, !hotf, !trees, !forge, and !fetchur. For more, use !help skyblock 4.",
        ),
        (
            "!help skyblock 4",
            "SkyBlock commands are !fairysouls, !mayor, !nextmayor, !events, !bingo, !firesale, !weather, and !bz.",
        ),
    ] {
        assert_eq!(answer_in_game(off.clone(), typed), expected, "{typed}");
    }
}

#[test]
fn help_lists_the_chips_commands_once_they_are_on() {
    let on = settings().with_chips(true);
    let chips = "Chips commands are !balance, !daily, !baltop, !pay, !bet, and !slots.";
    assert_eq!(answer_in_game(on.clone(), "!help chips"), chips);
    assert_eq!(
        answer_in_game(on.clone(), "!help"),
        "Try !level, !skills, !catacombs, !online, or !link. For more, use !help skyblock, !help guild, !help fun, or !help chips."
    );
    let no_daily = on.with_daily_chips(None);
    let chips = "Chips commands are !balance, !baltop, !pay, !bet, and !slots.";
    assert_eq!(answer_in_game(no_daily, "!help chips"), chips);
    let off = "Chips are off. An admin can turn them on.";
    assert_eq!(answer_in_game(settings(), "!help chips"), off);
}

#[test]
fn a_second_help_is_answered_after_three_seconds() {
    let (mut core, now) = settled_core_with(knows_steve());
    let typed = |text: &str| line(&format!("Guild > [VIP] Steve [Member]: {text}"));
    let first = core.handle(typed("!help"), now);
    assert_eq!(echoed_parts(&mut core, first, now), [gc(super::help::HELP)]);
    let at = |ms| now + Duration::from_millis(ms);
    assert_eq!(sends(core.handle(typed("!help fun"), at(2_900))), []);
    assert_eq!(sends(core.handle(typed("!help fun"), at(3_000))), [gc(FUN)]);
}

// The command list drives no seam. Each category is in the lists of help, so a command for
// everyone without one would show on no list of the game.
#[test]
fn each_command_for_everyone_except_help_is_in_a_category() {
    for definition in all_commands() {
        let expected = definition.level == Level::Everyone && definition.name != "help";
        assert_eq!(
            definition.category.is_some(),
            expected,
            "{}",
            definition.name
        );
    }
}

// Help looks for a category first, so such a command is explained only with a sign in front.
#[test]
fn only_guild_has_the_name_of_a_category() {
    let mut shared = Vec::new();
    for definition in all_commands() {
        let names = (definition.aliases.iter())
            .chain(definition.other_names)
            .chain(definition.prefix_names.iter().copied().flatten())
            .chain([&definition.name]);
        for name in names {
            for category in ["skyblock", "guild", "fun", "chips"] {
                if name.eq_ignore_ascii_case(category) {
                    shared.push(*name);
                }
            }
        }
    }
    assert_eq!(shared, ["guild"]);
}

#[test]
fn the_prefix_picks_the_command_that_has_the_name_of_a_category() {
    let explained = "!guild <name>. Show the members and the Guild Master of a guild.";
    for (typed, expected) in [
        ("!help guild", GUILD),
        ("!help !guild", explained),
        ("!help !Guild", explained),
        ("!help /guild", explained),
        ("!help !fun", FUN),
    ] {
        assert_eq!(answer_in_game(settings(), typed), expected, "{typed}");
    }
}

// The command list drives no seam. A name that two commands share would run only one of them.
#[test]
fn no_two_commands_share_a_name_or_an_alias() {
    let mut seen = std::collections::HashMap::new();
    for definition in all_commands() {
        let names = (definition.aliases.iter())
            .chain(definition.other_names)
            .chain(definition.prefix_names.iter().copied().flatten())
            .chain([&definition.name]);
        for name in names {
            if let Some(first) = seen.insert(name.to_lowercase(), definition.name) {
                panic!("{name} is a name of {first} and of {}", definition.name);
            }
        }
    }
}

// Each command with the names that work with the prefix, but that no help text shows.
const OTHER_NAMES: [(&str, &[&str]); 22] = [
    ("skills", &["oskill", "osk"]),
    ("lastrun", &["currentdungeon", "currentkuudra"]),
    ("trophyfish", &["trophy", "trophyfishing", "tfish"]),
    ("collection", &["collections", "col"]),
    (
        "ap",
        &[
            "acc",
            "accessories",
            "talisman",
            "talismans",
            "magicpower",
            "power",
        ],
    ),
    ("chocolate", &["chocolatefactory", "factory"]),
    ("faction", &["factions", "reputation"]),
    ("rift", &["motes", "timecharms"]),
    ("jacob", &["jacobs", "jacobcontest", "contest"]),
    ("safari", &["critter", "critters"]),
    ("hotm", &["mining"]),
    ("corpses", &["mineshaft", "mineshafts"]),
    ("fairysouls", &["fairysoul"]),
    ("guildof", &["gof"]),
    ("guild", &["g"]),
    ("nextrank", &["rank", "rankcheck"]),
    ("nextmayor", &["specialmayor", "specmayor", "election"]),
    ("events", &["da", "darkauction"]),
    ("8ball", &["eightball"]),
    ("coinflip", &["flip"]),
    ("calc", &["calculate", "math"]),
    ("help", &["commands", "cmds"]),
];

#[test]
fn help_explains_a_command_by_each_name_that_it_leaves_out() {
    let listed: Vec<(&str, &[&str])> = all_commands()
        .filter(|definition| !definition.other_names.is_empty())
        .map(|definition| (definition.name, definition.other_names))
        .collect();
    assert_eq!(listed, OTHER_NAMES);
    for (command, names) in OTHER_NAMES {
        for name in names {
            let line = answer_in_game(settings(), &format!("!help {name}"));
            let rest = line.strip_prefix(&format!("!{command}"));
            assert!(
                rest.is_some_and(|rest| rest.starts_with([' ', '.'])),
                "{name}: {line}"
            );
        }
    }
}

#[test]
fn no_help_text_shows_a_name_that_help_leaves_out() {
    let all_on = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true);
    let pages = ["skyblock", "guild", "fun"]
        .into_iter()
        .flat_map(|category| (1..=4).map(move |page| format!("{category} {page}")));
    let commands = all_commands().map(|definition| format!("!{}", definition.name));
    for word in pages.chain(commands).chain([String::new()]) {
        let line = answer_in_game(all_on.clone(), &format!("!help {word}"));
        let card = card_text(&super::help_cards::card_for(all_on.clone(), &word));
        for text in [line, card] {
            let shown: Vec<&str> = (text
                .split(|sign: char| !sign.is_alphanumeric() && sign != '!'))
            .filter_map(|word| word.strip_prefix('!'))
            .collect();
            for (command, names) in OTHER_NAMES {
                for name in names {
                    assert!(!shown.contains(name), "{name} of {command}: {text}");
                }
            }
        }
    }
}

#[test]
fn the_longest_list_of_help_fits_in_the_game() {
    let all_on = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true);
    let third = "SkyBlock commands are !minions, !garden, !jacob, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, !corpses, !commissions, !ores, !fossils, !hotf, !trees, and !forge. For more, use !help skyblock 4.";
    let last = "SkyBlock commands are !fetchur, !fairysouls, !coleweight, !coleweighttop, !mayor, !nextmayor, !events, !bingo, !firesale, !weather, !bz, and !ah.";
    for (typed, expected) in [
        ("!help skyblock", SKYBLOCK),
        ("!help skyblock 2", SKYBLOCK_2),
        ("!help skyblock 3", third),
        ("!help skyblock 4", last),
    ] {
        // The game gets "gc " in front of the line.
        assert!(expected.len() <= 252);
        assert_eq!(answer_in_game(all_on.clone(), typed), expected);
    }
}

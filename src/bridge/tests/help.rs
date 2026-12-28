use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::help_words::answer_in_game;
use super::*;

// The answer to !help with the default settings.
pub(super) const HELP: &str = "Try !level, !skills, !catacombs, !online or !link. For more, use !help skyblock, !help guild or !help fun.";

// Each command that works in the game, with the first and the last floor of each kind.
const IN_THE_GAME: &str = "level skills catacombs slayer bestiary f1 f7 m1 m7 kuudra trophyfish \
    essence purse collection coleweight coleweighttop competition online seen nextrank mayor nextmayor events boop 8ball coinflip dice pick dicestats dicetop status \
    link unlink inactivity back bz ah";

const CATEGORIES: [&str; 3] = ["skyblock", "guild", "fun"];

fn prefix() -> impl Strategy<Value = String> {
    "[!?.+$%&=*_~>-]"
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn each_line_of_help_fits_in_the_game_with_any_prefix(
        prefix in prefix(),
        soopy in prefix(),
        soopy_commands: bool,
    ) {
        prop_assume!(prefix != soopy);
        let settings = settings()
            .with_coleweight(true)
            .with_coleweight_leaderboards(true)
            .with_command_prefix(prefix.clone())
            .with_soopy_commands(soopy_commands)
            .with_soopy_prefix(soopy);
        let answer = |word: &str| {
            answer_in_game(settings.clone(), &format!("{prefix}help {word}"))
        };
        let lists = CATEGORIES.map(answer);
        let commands = all_commands().map(|definition| definition.name);
        let others = commands.chain(["", "config", "soopy", "nw", "xyz"]).map(answer);
        for line in others.chain(lists.clone()) {
            // The game gets "gc " in front of the line.
            prop_assert!(line.len() <= 252, "{line}");
            // The game gets a line that is too long cut, with this sign at its end.
            prop_assert!(!line.ends_with('…'), "{line}");
        }
        let lists = lists.join(" ");
        for name in IN_THE_GAME.split_whitespace() {
            let named = lists
                .split(' ')
                .map(|word| word.strip_suffix([',', '.']).unwrap_or(word))
                .filter(|word| word.strip_prefix(&prefix) == Some(name))
                .count();
            prop_assert_eq!(named, 1, "{}: {}", name, lists);
        }
        let named = lists.split(' ').filter(|word| word.starts_with(&prefix)).count();
        prop_assert_eq!(named, IN_THE_GAME.split_whitespace().count(), "{}", lists);
    }
}

#[test]
fn help_leaves_out_the_fun_commands_while_they_are_off() {
    let off = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
        .with_fun_commands(false);
    let lists = ["", "skyblock", "guild"]
        .map(|word| answer_in_game(off.clone(), &format!("!help {word}")))
        .concat();
    let fun = ["8ball", "coinflip", "dice", "pick"];
    for name in IN_THE_GAME.split_whitespace() {
        let is_fun = fun.iter().any(|fun| name.starts_with(fun));
        assert_eq!(
            lists.contains(&format!("!{name}")),
            !is_fun,
            "{name}: {lists}"
        );
    }
    assert!(!lists.contains("!help fun"), "{lists}");
    let (mut core, now) = ready_core_with((off, knows_steve()));
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let text = card_text(card);
    assert!(text.contains("`/boop <player>`"), "{text}");
    assert!(!text.contains("**Fun**"), "{text}");
    for name in fun {
        assert!(!text.contains(name), "{name}: {text}");
    }
}

#[test]
fn help_on_discord_lists_every_command_by_level_privately() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let text = &card_text(card);
    assert!(
        text.starts_with(
            "`/help [command]` · List the commands, or explain one\n\
             -# Commands with `!` work in the bridge channels.\n\
             **SkyBlock**\n\
             `!level [player]` (`!lvl`) · Show a player's SkyBlock level\n\
             `!skills [player] [skill]` (`!skill`, `!sa`) · Show a player's skill average, or one skill\n\
             `!catacombs [player] [class]` (`!cata`, `!dungeons`) · Show a player's Catacombs level, or one class level\n\
             `!slayer [player] [slayer]` (`!slayers`) · Show a player's slayer levels, or one slayer\n\
             `!bestiary [player] [family]` (`!be`) · Show a player's bestiary milestone, or one family or area\n\
             `!f1 to !f7, !m1 to !m7 [player]` · Show a player's runs of a dungeon floor\n\
             `!kuudra [player]` · Show a player's Kuudra runs\n\
             `!trophyfish [player]` (`!tf`) · Show a player's trophy fish\n\
             `!essence [player]` · Show a player's essence\n\
             `!purse [player]` (`!bank`) · Show the coins in a player's purse and bank\n\
             `!collection <player> <item>` (`!coll`) · Show how much of an item a player collected\n\
             `!mayor` · Show SkyBlock's mayor and minister with their perks\n\
             `!nextmayor` · Show who may be SkyBlock's next mayor\n\
             `!events` · Show the next SkyBlock events\n\
             `!bz <item>` (`!bazaar`) · Show what an item costs on the bazaar\n\
             `!ah <item>` (`!lbin`) · Show the lowest BIN of an item on the auction house\n\
             **Guild**\n\
             `/online [rank] [count]` · List the guild members who are online\n\
             `!seen <player>` · Show if a player is online or when they were\n\
             `/list` · List every guild member by rank\n\
             `/nextrank [player]` · Show what a guild member needs for the next rank\n\
             `/boop <player>` (`!bp`) · Make the bridge account boop a player\n\
             `/status` · Show if the bridge is connected to Hypixel and Discord\n\
             `/guildinfo` · Show the guild's level, experience, and members\n\
             `/quest` · Show the progress of this week's guild quest\n\
             `/top [period]` · List the members with the most guild experience, today or in the last 7 days\n\
             `/member <player>` · Show a guild member's rank, join date, and guild experience\n\
             `/link [player]` · Link your Discord and Minecraft accounts\n\
             `/unlink [player]` · Remove your link, or as an admin a player's link\n\
             `/inactivity <duration> [reason]` · Tell the officers you're away\n\
             `/back [player]` · End your inactivity notice, or as an officer a player's\n\
             **Fun**\n\
             `/8ball <question>` (`!8b`) · Ask the magic 8ball a question\n\
             `/coinflip` (`!cf`, `!coin`) · Flip a coin\n\
             `/dice [kind]` (`!roll`) · Roll SkyBlock's Archfiend Dice\n\
             `/pick <options>` (`!choose`) · Let the bridge pick one of your options\n\
             `/dicestats [player]` · Show the dice stats of a player\n\
             `/dicetop` · Show who won the most with the dice\n\
             **For officers**\n"
        ),
        "{text}"
    );
    let officers = text.find("**For officers**").expect(text);
    let admins = text.find("**For admins**").expect(text);
    assert!(officers < admins, "{text}");
    assert!(
        text[officers..admins].contains(
            "`/invite <player> [rank]` or `!invite <player> [rank]` · Invite a player to the guild"
        ),
        "{text}"
    );
    assert!(
        text[admins..].contains("`/logout` · Log the bridge account out and get a new login link"),
        "{text}"
    ); // Discord allows 4000 characters of text in a card.
    assert!(card.sections.concat().chars().count() <= 4000, "{text}");
}

// Help lists every command with its aliases, one command per line, so a name or an alias on
// two lines would run only one of the two commands.
#[test]
fn no_two_commands_share_a_name_or_an_alias() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let mut seen = std::collections::HashMap::new();
    let text = card_text(card);
    // The note under /help itself names only the prefix.
    let rows = text.lines().filter(|line| !line.starts_with("-# "));
    for (line, text) in rows.enumerate() {
        let names: std::collections::HashSet<String> = text
            .split('`')
            .skip(1)
            .step_by(2)
            .filter_map(|written| written.split(' ').next())
            .map(|name| name.trim_start_matches(['/', '!']).to_lowercase())
            .collect();
        for name in names {
            if let Some(first) = seen.insert(name.clone(), line) {
                panic!("{name} is on line {first} and line {line} of help");
            }
        }
    }
    // A change to the layout of help must not leave names unread.
    let mut names: Vec<&str> = seen.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "8b",
            "8ball",
            "accept",
            "ah",
            "back",
            "ban",
            "bank",
            "bazaar",
            "be",
            "bestiary",
            "boop",
            "bp",
            "bz",
            "cata",
            "catacombs",
            "cf",
            "choose",
            "coin",
            "coinflip",
            "coll",
            "collection",
            "demote",
            "dice",
            "dicestats",
            "dicetop",
            "dungeons",
            "essence",
            "events",
            "f1",
            "forcelink",
            "guildinfo",
            "help",
            "history",
            "inactivity",
            "invite",
            "join",
            "kick",
            "kuudra",
            "lbin",
            "leave",
            "level",
            "link",
            "list",
            "log",
            "logout",
            "lvl",
            "mayor",
            "member",
            "mute",
            "nextmayor",
            "nextrank",
            "online",
            "pick",
            "promote",
            "purse",
            "quest",
            "reconnect",
            "roll",
            "sa",
            "seen",
            "setrank",
            "skill",
            "skills",
            "slayer",
            "slayers",
            "slow",
            "status",
            "tf",
            "top",
            "trophyfish",
            "unban",
            "unlink",
            "unmute",
        ]
    );
}

// Soopy's commands give up their short names, and the last ones their place, so that every command
// of the bridge keeps its arguments.
#[test]
fn the_help_card_keeps_the_arguments_with_every_switch_on() {
    let all_on = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
        .with_soopy_commands(true);
    let (mut core, now) = ready_core_with(all_on);
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    // Discord allows 4000 characters of text in a card.
    let length = card.sections.concat().chars().count();
    assert!(length <= 4000, "{length}");
    let text = card_text(card);
    for shown in [
        "`/kick <player> <reason>` · ",
        "`!ah <item>` (",
        "`/dicestats [player]` · ",
        "`!f1 to !f7, !m1 to !m7 [player]` · ",
        "`/coleweighttop [period]` · ",
        "`/competition [action]` (",
        "\nnw",
        " more, which `/help soopy` lists.",
    ] {
        assert!(text.contains(shown), "{shown}: {text}");
    }
}

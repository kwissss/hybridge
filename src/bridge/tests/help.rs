use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::*;

// The answer to !help with the default settings.
pub(super) const HELP: [&str; 2] = [
    "The commands are !level, !skills, !catacombs, !slayer, !bestiary, !f1 to !f7, !m1 to !m7, !kuudra, !trophyfish, !essence, !purse, !online, !nextrank, !mayor, !boop, !8ball, !coinflip, !dice, !pick, !dicestats, !dicetop, !status, !help and !link.",
    "More commands are !unlink, !inactivity, !back, !bz and !ah.",
];

#[test]
fn help_in_the_game_lists_the_game_commands_in_two_lines() {
    assert_eq!(
        help_lines(settings()),
        HELP.map(|line| format!("gc {line}"))
    );
}

// The lines that Steve gets for help in the game, one after the other.
fn help_lines(settings: Settings) -> Vec<String> {
    let typed = format!(
        "Guild > [VIP] Steve [Member]: {}help",
        settings.command_prefix()
    );
    let (mut core, now) = settled_core_with((settings, knows_steve()));
    let actions = core.handle(line(&typed), now);
    echoed_parts(&mut core, actions, now)
        .into_iter()
        .map(|action| match action {
            Action::SendInGame(line) => line,
            other => panic!("{other:?}"),
        })
        .collect()
}

// The full list is in HELP only, so a new command changes one expected answer.
#[test]
fn a_long_prefix_and_the_soopy_commands_leave_help_on_two_lines() {
    let on = || settings().with_coleweight(true);
    let hb = on().with_command_prefix("hb!".into());
    let help = on().with_command_prefix("help!".into());
    for (settings, prefix, end) in [
        (hb.clone(), "hb!", "."),
        (
            hb.with_soopy_commands(true),
            "hb!",
            " Soopy commands start with -, such as -nw.",
        ),
        (help, "help!", "."),
    ] {
        let lines = help_lines(settings);
        let [first, second] = &lines[..] else {
            panic!("{lines:?}");
        };
        let start = format!("gc The commands are {prefix}level, {prefix}skills, ");
        assert!(first.starts_with(&start), "{first}");
        assert!(!first.contains("Soopy"), "{first}");
        let start = format!("gc More commands are {prefix}");
        assert!(second.starts_with(&start), "{second}");
        assert!(second.ends_with(end), "{second}");
    }
}

// Each command that works in the game, with the first and the last floor of each kind.
const IN_THE_GAME: &str = "level skills catacombs slayer bestiary f1 f7 m1 m7 kuudra trophyfish \
    essence purse coleweight online nextrank mayor boop 8ball coinflip dice pick dicestats dicetop status \
    help link unlink inactivity back bz ah";

fn prefix() -> impl Strategy<Value = String> {
    "\\PC{1,5}".prop_filter_map("an allowed prefix", |text| {
        match Key::Prefix.kind().parse(&text) {
            Ok(SettingValue::Prefix(prefix)) => Some(prefix),
            _ => None,
        }
    })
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
        let lines = help_lines(
            settings()
                .with_coleweight(true)
                .with_command_prefix(prefix)
                .with_soopy_commands(soopy_commands)
                .with_soopy_prefix(soopy),
        );
        for line in &lines {
            prop_assert!(line.len() <= 255, "{line}");
            // The game gets a line that is too long cut, with this sign at its end.
            prop_assert!(!line.ends_with('…'), "{line}");
        }
        let text = lines.join(" ");
        // A Soopy prefix can be the name of a command, such as m1.
        let text = text.split(" Soopy commands start with ").next().unwrap();
        let (_, list) = text.split_once("The commands are ").unwrap();
        // The game line drops some signs of the prefix.
        let shown = list.split(' ').next().and_then(|word| word.strip_suffix("level,")).unwrap();
        for name in IN_THE_GAME.split_whitespace() {
            // A prefix can hold a comma or a period, and un makes unlink from link.
            let named = list
                .split(' ')
                .map(|word| word.strip_suffix([',', '.']).unwrap_or(word))
                .filter(|word| word.strip_prefix(shown) == Some(name))
                .count();
            prop_assert_eq!(named, 1, "{}: {}", name, text);
        }
    }
}

#[test]
fn help_leaves_out_the_fun_commands_while_they_are_off() {
    let off = settings().with_coleweight(true).with_fun_commands(false);
    let lines = help_lines(off.clone());
    let [game] = &lines[..] else {
        panic!("{lines:?}");
    };
    let fun = ["8ball", "coinflip", "dice", "pick"];
    for name in IN_THE_GAME.split_whitespace() {
        let is_fun = fun.iter().any(|fun| name.starts_with(fun));
        assert_eq!(
            game.contains(&format!("!{name}")),
            !is_fun,
            "{name}: {game}"
        );
    }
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
            "**For members**\n\
             `/level [player]` (`!lvl`) · Show a player's SkyBlock level\n\
             `/skills [player] [skill]` (`!skill`, `!sa`) · Show a player's skill average, or one skill\n\
             `/catacombs [player] [class]` (`!cata`, `!dungeons`) · Show a player's Catacombs level, or one class level\n\
             `/slayer [player] [slayer]` (`!slayers`) · Show a player's slayer levels, or one slayer\n\
             `/bestiary [player]` (`!be`) · Show a player's bestiary milestone\n\
             `/floor <floor> [player]` (`!f1 to !f7, !m1 to !m7`) · Show a player's runs of a dungeon floor\n\
             `/kuudra [player]` · Show a player's Kuudra runs\n\
             `/trophyfish [player]` (`!tf`) · Show a player's trophy fish\n\
             `/essence [player]` · Show a player's essence\n\
             `/purse [player]` (`!bank`) · Show the coins in a player's purse and bank\n\
             `/online [rank] [count]` · List the guild members who are online\n\
             `/list` · List every guild member by rank\n\
             `/nextrank [player]` · Show what a guild member needs for the next rank\n\
             `/mayor` · Show SkyBlock's mayor and minister with their perks\n\
             `/boop <player>` (`!bp`) · Boop a player on Hypixel\n\
             `/8ball <question>` (`!8b`) · Ask the magic 8ball a question\n\
             `/coinflip` (`!cf`, `!coin`) · Flip a coin\n\
             `/dice [kind]` (`!roll`) · Roll SkyBlock's Archfiend Dice\n\
             `/pick <options>` (`!choose`) · Let the bridge pick one of your options\n\
             `/dicestats [player]` · Show the dice stats of a player\n\
             `/dicetop` · Show who won the most with the dice\n\
             `/status` · Show if the bridge is connected to Hypixel and Discord\n\
             `/help` · List the commands\n"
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
    for (line, text) in card_text(card).lines().enumerate() {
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
            "demote",
            "dice",
            "dicestats",
            "dicetop",
            "dungeons",
            "essence",
            "f1",
            "floor",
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
            "nextrank",
            "online",
            "pick",
            "promote",
            "purse",
            "quest",
            "reconnect",
            "roll",
            "sa",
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

// Soopy's last commands give up their short names before a command loses its arguments.
#[test]
fn the_help_card_keeps_the_arguments_with_every_switch_on() {
    let all_on = || (settings().with_coleweight(true)).with_soopy_commands(true);
    for (prefix, settings) in [
        ("!", all_on()),
        ("hb!", all_on().with_command_prefix("hb!".into())),
    ] {
        let (mut core, now) = ready_core_with(settings);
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
        assert!(length <= 4000, "{prefix}: {length}");
        let text = card_text(card);
        for shown in [
            "`/kick <player> <reason>` · ",
            "`/ah <item>` (",
            "`/dicestats [player]` · ",
            "`/floor <floor> [player]` (",
            "\nnw",
            "irlworth",
        ] {
            assert!(text.contains(shown), "{prefix}: {shown}: {text}");
        }
    }
}

// Discord shows the arguments of a slash command, so they go when the short names of
// Soopy's commands do not make enough room.
#[test]
fn the_help_card_leaves_out_the_arguments_when_they_do_not_fit() {
    let card = |settings: Settings| {
        let (mut core, now) = ready_core_with(settings);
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
        card_text(card).to_string()
    };
    let long = settings().with_command_prefix("help!".into());
    let text = card(long.clone());
    assert!(text.contains("`/kick <player> <reason>` · "), "{text}");
    let all_on = long
        .with_coleweight(true)
        .with_soopy_commands(true)
        .with_soopy_prefix("$$$$$".into());
    let text = card(all_on);
    let floor = "`/floor` (`help!f1 to help!f7, help!m1 to help!m7`) · Show a player's runs";
    assert!(text.contains(floor), "{text}");
    assert!(text.contains("`/kick` · Kick a member"), "{text}");
    assert!(text.contains("irlworth"), "{text}");
}

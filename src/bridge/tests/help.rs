use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::help_pages::listed;
use super::help_words::answer_in_game;
use super::*;

// The answer to !help with the default settings.
pub(super) const HELP: &str = "Try !level, !skills, !catacombs, !online, or !link. For more, use !help skyblock, !help guild, or !help fun.";

// Each command that works in the game, with the first and the last floor of each kind.
pub(super) const IN_THE_GAME: &str = "level sb profiles skills catacombs slayer bestiary f1 f7 m1 m7 pb kuudra lastrun trophyfish \
    essence purse networth museum collection sack deaths kills damage ap diana dragons gifts chocolate pet dojo faction rift fishing minions garden jacob safari shards traps powder hotm nucleus scatha corpses commissions ores fossils hotf trees forge fetchur fairysouls coleweight coleweighttop competition online seen guildof guild gexp nextrank mayor nextmayor events bingo firesale weather boop boo 8ball coinflip dice pick dicestats dicetop calc status \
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
    ) {
        let settings = settings()
            .with_coleweight(true)
            .with_coleweight_leaderboards(true)
            .with_command_prefix(prefix.clone());
        let answer = |word: &str| {
            answer_in_game(settings.clone(), &format!("{prefix}help {word}"))
        };
        let lists = CATEGORIES.map(|category| listed(&settings, &prefix, category));
        let commands = all_commands().map(|definition| definition.name);
        let others = commands.chain(["", "config", "nw", "xyz"]).map(answer);
        for line in others {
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
    let lists = CATEGORIES
        .map(|category| listed(&off, "!", category))
        .concat();
    let lists = lists + &answer_in_game(off.clone(), "!help");
    let fun = ["8ball", "coinflip", "dice", "pick"];
    for name in IN_THE_GAME.split_whitespace() {
        let is_fun = fun.iter().any(|fun| name.starts_with(fun));
        assert_eq!(
            lists.contains(&format!("!{name}")),
            !is_fun,
            "{name}: {lists}"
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
    let text = card.sections.join("\n");
    assert!(text.contains("`/boop`"), "{text}");
    assert!(text.contains("**Fun**\n`!calc`\n"), "{text}");
    for name in fun {
        assert!(!text.contains(name), "{name}: {text}");
    }
}

// The private card of /help.
fn help_card(settings: Settings) -> String {
    super::help_cards::card_for(settings, "")
        .sections
        .join("\n---\n")
}

#[test]
fn help_on_discord_names_every_command_by_level_and_says_how_to_explain_one() {
    assert_eq!(
        help_card(settings()),
        "### Help\n`/help level` explains one command, and `/help guild` all commands of a category.\n\
         -# Commands with `!` work in the bridge channels, and `!help level` does too.\n---\n\
         **SkyBlock**\n\
         `!level` · `!sb` · `!profiles` · `!skills` · `!catacombs` · `!slayer` · `!bestiary` · `!f1 to !f7, !m1 to !m7` · \
         `!pb` · `!kuudra` · `!lastrun` · `!trophyfish` · `!essence` · `!purse` · `!networth` · `!museum` · `!collection` · `!sack` · `!deaths` · `!kills` · `!damage` · `!ap` · `!diana` · `!dragons` · `!gifts` · `!chocolate` · `!pet` · `!dojo` · `!faction` · `!rift` · `!fishing` · `!minions` · `!garden` · `!jacob` · `!safari` · `!shards` · `!traps` · `!powder` · `!hotm` · `!nucleus` · `!scatha` · `!corpses` · `!commissions` · `!ores` · `!fossils` · `!hotf` · `!trees` · `!forge` · `!fetchur` · `!fairysouls` · `!mayor` · `!nextmayor` · \
         `!events` · `!bingo` · `!firesale` · `!weather` · `!bz` · `!ah`\n\n\
         **Guild**\n\
         `/online` · `!seen` · `!guildof` · `!guild` · `/list` · `!gexp` · `/nextrank` · `/requirements` · `/boop` · `/boo` · `/status` · `/guildinfo` · `/quest` · \
         `/top` · `/member` · `/link` · `/unlink` · `/inactivity` · `/back`\n\n\
         **Fun**\n\
         `/8ball` · `/coinflip` · `/dice` · `/pick` · `/dicestats` · `/dicetop` · `!calc`\n\n\
         **For officers**\n\
         `/mute` · `/unmute` · `/invite` · `/kick` · `/promote` · `/demote` · `/setrank` · `/accept` · \
         `/slow` · `/history` · `/log` · `/ban` · `/unban`\n\n\
         **For admins**\n\
         `/reconnect` · `/logout` · `/leave` · `/join` · `/forcelink`\n---\n\
         -# Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it."
    );
}

#[test]
fn the_help_card_names_every_command_with_every_switch_on() {
    let all_on = settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
        .with_chips(true);
    let text = help_card(all_on);
    for definition in all_commands().filter(|definition| definition.name != "help") {
        let name = match definition.name {
            "floor" => "f1 to !f7, !m1 to !m7",
            name => name,
        };
        let named = [format!("`/{name}`"), format!("`!{name}`")];
        assert!(
            named.iter().any(|name| text.contains(name)),
            "{name}: {text}"
        );
    }
    // Discord allows 4000 characters of text in a card.
    assert!(text.chars().count() <= 4000, "{text}");
}

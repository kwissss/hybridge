// The short names of the commands.
use serde_json::json;

use super::answer_ages::polarblunk_profiles;
use super::fun::{fun_core, steve_types};
use super::lookups::{answers, prefix_from};
use super::seen::{HIDDEN, directory, in_skyblock, run};
use super::skyblock_events::ELECTION;
use super::skyblock_lookups::{HYPIXEL_MEMBER_PROFILES, game_answer};
use super::*;

#[test]
fn a_short_name_runs_its_lookup() {
    let profiles = polarblunk_profiles(json!({"currencies": {"essence": {}}}));
    for (short, expected) in [
        (
            "nuc",
            "No Crystal Nucleus runs found for PolarBlunk (Apple).",
        ),
        ("profile", "PolarBlunk has Apple 0 (selected)"),
        ("lr", "No recent run found for PolarBlunk (Apple)."),
        ("fish", "No catches found for PolarBlunk (Apple)."),
        ("death", "No deaths found for PolarBlunk (Apple)."),
        ("minion", "No minions found for PolarBlunk (Apple)."),
        ("corpse", "No corpses found for PolarBlunk (Apple)."),
        ("fossil", "No fossils found for PolarBlunk (Apple)."),
        ("ore", "No ores found for PolarBlunk (Apple)."),
        ("ess", "PolarBlunk (Apple) has no essence."),
    ] {
        let answer = game_answer(&format!("!{short} PolarBlunk"), &profiles);
        assert_eq!(answer, expected, "{short}");
    }
}

// The answers of these need no request to Hypixel.
#[test]
fn a_short_name_runs_its_command() {
    for (command, expected) in [
        ("nr", "Officers give the ranks in this guild."),
        (
            "event",
            "Jacob's Contest in 1m 38s, Dark Auction in 41m 38s, Cult of the Fallen Star in 1h 41m",
        ),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let asks = line(&format!("Guild > [VIP] Steve [Member]: !{command}"));
        let mut actions = core.handle(asks, now);
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
        let mut sent = sends(actions);
        sent.retain(|action| matches!(action, Action::SendInGame(_)));
        assert_eq!(sent, [gc(expected)], "{command}");
    }
}

const CATACOMBS: &str = "PolarBlunk (Apple) Catacombs 40.3, 8,322 secrets (1.3 per run), class average 34.2, \
                         Healer 32, Mage 33, Berserk 35, Archer 34, Tank 37";
const LAST_RUN: &str = "No recent run found for PolarBlunk (Apple).";
const LEVEL: &str =
    "SkyBlock level for PolarBlunk (Apple): 552 | Total XP: 55,299 | XP for level 553: 1";
const SKILLS: &str = "PolarBlunk (Apple) skill average 55.7, Farming 60, Mining 60, Combat 60, \
                      Foraging 57, Fishing 50, Enchanting 60, Alchemy 50, Carpentry 50, Taming 60, \
                      Hunting 50";
const TROPHY_FISH: &str = "Trophy fish for PolarBlunk (Apple): Total: 23515 | Bronze: 18/18 | \
                           Silver: 18/18 | Gold: 18/18 | Diamond: 17/18";
const PURSE: &str = "PolarBlunk (Apple) purse 3.9B coins, bank 1B, personal bank 1.1B";

#[test]
fn another_short_name_runs_the_lookup_that_answers_it() {
    for (name, expected) in [
        ("dungeon", CATACOMBS),
        ("catacomb", CATACOMBS),
        ("ca", CATACOMBS),
        ("classaverage", CATACOMBS),
        ("secrets", CATACOMBS),
        ("currdungeon", LAST_RUN),
        ("dungeonteam", LAST_RUN),
        ("dungeonsteam", LAST_RUN),
        ("sblvl", LEVEL),
        ("sblevel", LEVEL),
        ("skyblocklevel", LEVEL),
        ("skillaverage", SKILLS),
        ("oskills", SKILLS),
        ("overflowskills", SKILLS),
        ("trophyfishes", TROPHY_FISH),
        ("coins", PURSE),
    ] {
        let answer = game_answer(&format!("!{name} PolarBlunk"), HYPIXEL_MEMBER_PROFILES);
        assert_eq!(answer, expected, "{name}");
    }
}

#[test]
fn a_short_name_shows_the_price_of_an_item() {
    for (command, expected) in [
        (
            "!bazzar booster cookie",
            "Bazaar data for Booster Cookie: insta-buy: 13.3M, insta-sell: 13M",
        ),
        ("!bin hyperion", "Lowest BIN for Hyperion is 499M"),
        ("!lowestbin hyperion", "Lowest BIN for Hyperion is 499M"),
    ] {
        assert_eq!(market_prices::game_answer(command), expected, "{command}");
    }
}

#[test]
fn a_short_name_shows_where_a_player_is() {
    for name in ["stalk", "whatdoing"] {
        let (mut core, now) = settled_core_with(directory());
        let asks = line(&format!("Guild > [VIP] Alex [Member]: !{name} Steve"));
        let actions = run(&mut core, asks, &in_skyblock("dynamic"), HIDDEN, now);
        assert_eq!(
            answers(&mut core, actions, now),
            [gc("Steve is currently online in SkyBlock (Private Island)")],
            "{name}"
        );
    }
}

#[test]
fn help_explains_the_command_of_a_short_name() {
    for (short, usage) in [
        ("pets", "!pet [player] [pet] [profile]."),
        ("kill", "!kills [player] [profile]."),
        ("dmg", "!damage [player] [profile]."),
        ("commission", "!commissions [player]."),
        ("comm", "!commissions [player]."),
        ("firesales", "!firesale."),
        ("fs", "!firesale."),
        ("choc", "!chocolate [player] [profile]."),
        ("cf", "!chocolate [player] [profile]."),
        ("dragon", "!dragons [player] [profile]."),
        ("shard", "!shards [player] [profile]."),
        ("attributes", "!shards [player] [profile]."),
        ("trap", "!traps [player] [profile]."),
        ("huntraps", "!traps [player] [profile]."),
        ("scathas", "!scatha [player] [profile]."),
        ("tree", "!trees [player] [profile]."),
        ("treegifts", "!trees [player] [profile]."),
        ("rep", "!faction [player] [profile]."),
        ("burrows", "!diana [player] [profile]."),
        ("visitors", "!garden [player] [crop] [profile]."),
    ] {
        let (mut core, now) = ready_core_with(knows_steve());
        let asks = line(&format!("Guild > [VIP] Steve [Member]: !help {short}"));
        let actions = core.handle(asks, now);
        let shown = answers(&mut core, actions, now);
        let [Action::SendInGame(line)] = shown.as_slice() else {
            panic!("{short}: {shown:?}");
        };
        assert!(line.starts_with(&format!("gc {usage}")), "{short}: {line}");
    }
}

#[test]
fn a_name_that_help_leaves_out_runs_its_lookup() {
    let profiles = polarblunk_profiles(json!({}));
    for (name, expected) in [
        (
            "trophy",
            "Trophy fish for PolarBlunk (Apple): Total: 0 | Bronze: 0/18 | Silver: 0/18 | Gold: 0/18 | Diamond: 0/18",
        ),
        ("acc", "PolarBlunk (Apple) has no Accessory Power."),
        ("factions", "PolarBlunk (Apple) has joined no faction."),
        (
            "jacobs",
            "PolarBlunk (Apple) has joined no Jacob's Contests.",
        ),
        ("mining", "No HotM experience found for PolarBlunk (Apple)."),
        ("factory", "PolarBlunk (Apple) has no Chocolate Factory."),
        ("osk", "PolarBlunk turned off the Skills API on Apple."),
        (
            "currentkuudra",
            "No recent run found for PolarBlunk (Apple).",
        ),
        ("mineshaft", "No corpses found for PolarBlunk (Apple)."),
        (
            "col",
            "Name a player and a collection, for example !collection me Mithril.",
        ),
        ("motes", "No Rift progress found for PolarBlunk (Apple)."),
        ("critter", "No critters found for PolarBlunk (Apple)."),
    ] {
        let answer = game_answer(&format!("!{name} PolarBlunk"), &profiles);
        assert_eq!(answer, expected, "{name}");
    }
}

#[test]
fn a_name_that_help_leaves_out_runs_its_command() {
    for (typed, script, expected) in [
        ("math 2 + 3", &[][..], "2 + 3 = 5"),
        ("g", &[], "Name a guild, for example !guild Stone Masons."),
        (
            "gof",
            &[],
            "Name a player, for example !guildof PolarBlunk.",
        ),
        ("commands", &[], super::help::HELP),
        ("flip", &[(2, 0)], "Steve flipped heads."),
        (
            "eightball Will it drop?",
            &[(12, 4)],
            "Steve, signs point to yes.",
        ),
        ("rank", &[], "Officers give the ranks in this guild."),
        (
            "darkauction",
            &[],
            "Jacob's Contest in 1m 37s, Dark Auction in 41m 37s, Cult of the Fallen Star in 1h 41m",
        ),
    ] {
        let (mut core, now) = fun_core(settings(), script);
        let actions = core.handle(steve_types(&format!("!{typed}")), now);
        assert_eq!(answers(&mut core, actions, now), [gc(expected)], "{typed}");
    }
    // 2 hours and 10 minutes before voting for the mayor of SkyBlock year 534 opens.
    let time = 1_798_424_100 - 7_800;
    let asks = prefix_from(7, "!election");
    let (line, _) = next_mayor::asked(settings(), time, ELECTION, asks);
    assert!(
        line.starts_with("Voting for the next mayor opens in 2h 10m."),
        "{line}"
    );
}

// The pages of a category in the game, whose commands do not all fit in one line.
use super::help::IN_THE_GAME;
use super::help_cards::card_for;
use super::help_words::answer_in_game;
use super::repeat_endings::tries_of;
use super::*;

fn all_on() -> Settings {
    settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
}

// With these filtered words, the list of the SkyBlock commands is too long for one line, and still
// shows each name.
fn long_lists() -> Settings {
    let words = ["are", "and", "to"].map(String::from).to_vec();
    all_on().with_filtered_words(words)
}

// The first page and its ending against a repeat fit after "gc ", and another name makes both too long.
const FIRST: &str = "SkyBlock commands [censored] !level, !profiles, !skills, !catacombs, !slayer, !bestiary, !f1 [censored] !f7, !m1 [censored] !m7, !kuudra, !lastrun, [censored] !trophyfish. For more, use !help skyblock 2.";
const SECOND: &str = "SkyBlock commands [censored] !essence, !purse, !networth, !museum, !collection, !sack, !deaths, !kills, !damage, !ap, !diana, !dragons, !gifts, !chocolate, !pet, [censored] !dojo. For more, use !help skyblock 3.";
const THIRD: &str = "SkyBlock commands [censored] !faction, !rift, !fishing, !minions, !garden, !jacob, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, !corpses, [censored] !commissions. For more, use !help skyblock 4.";
const LAST: &str = "SkyBlock commands [censored] !ores, !fossils, !hotf, !trees, !forge, !fetchur, !coleweight, !coleweighttop, !mayor, !nextmayor, !events, !bingo, !firesale, !weather, !bz, [censored] !ah.";

#[test]
fn a_long_list_of_help_goes_on_at_the_next_page() {
    for (typed, expected) in [
        ("skyblock", FIRST),
        ("skyblock 1", FIRST),
        ("skyblock 0", FIRST),
        ("skyblock x7f", FIRST),
        ("skyblock ....", FIRST),
        ("skyblock 2", SECOND),
        ("SkyBlock 2 x7f ....", SECOND),
        ("!skyblock 2!!", SECOND),
        ("skyblock 3", THIRD),
        ("skyblock 4", LAST),
        ("skyblock 5", LAST),
        ("skyblock 99999999999999999999999", LAST),
    ] {
        let line = answer_in_game(long_lists(), &format!("!help {typed}"));
        assert_eq!(line, expected, "{typed}");
    }
}

#[test]
fn a_list_of_help_that_fits_has_one_page() {
    let first = answer_in_game(settings(), "!help fun");
    assert!(first.ends_with(", and !calc."), "{first}");
    for page in ["1", "2", "9"] {
        let line = answer_in_game(settings(), &format!("!help fun {page}"));
        assert_eq!(line, first, "{page}");
    }
}

// The pages of a category as one text, without the hints for the next page. Each page must fit in the
// game.
pub(super) fn listed(settings: &Settings, prefix: &str, category: &str) -> String {
    let mut pages = Vec::new();
    for page in 1.. {
        let line = answer_in_game(settings.clone(), &format!("{prefix}help {category} {page}"));
        // The game gets "gc " in front of the line, and a cut one ends with this sign.
        assert!(line.len() <= 252 && !line.ends_with('…'), "{line}");
        let next = format!(" For more, use {prefix}help {category} {}.", page + 1);
        let Some(list) = line.strip_suffix(&next) else {
            pages.push(line);
            break;
        };
        pages.push(list.into());
    }
    pages.join(" ")
}

#[test]
fn the_pages_of_help_name_each_command_once_and_fit_in_the_game() {
    for settings in [all_on(), long_lists()] {
        let lists = ["skyblock", "guild", "fun"].map(|category| listed(&settings, "!", category));
        let lists = lists.join(" ");
        let mut named: Vec<&str> = (lists.split([' ', ',', '.']))
            .filter_map(|word| word.strip_prefix('!'))
            .collect();
        named.sort_unstable();
        let mut expected: Vec<&str> = IN_THE_GAME.split_whitespace().collect();
        expected.sort_unstable();
        assert_eq!(named, expected);
    }
}

#[test]
fn the_card_of_help_shows_the_whole_category_also_for_a_page() {
    let whole = card_for(long_lists(), "skyblock");
    assert!(card_text(&whole).contains("`!ah <item>`"), "{whole:?}");
    assert_eq!(card_for(long_lists(), "skyblock 2"), whole);
}

// Hypixel refuses the first try as a repeat, and the second one has an ending.
#[test]
fn a_repeated_page_of_help_keeps_its_end() {
    for settings in [settings(), all_on(), long_lists()] {
        for typed in ["skyblock", "skyblock 2", "guild", "guild 2", "fun"] {
            let command = line(&format!("Guild > [VIP] Steve [Member]: !help {typed}"));
            let (mut core, now) = settled_core_with((settings.clone(), knows_steve()));
            let tries = tries_of(&mut core, command, now);
            let [first, second] = tries.as_slice() else {
                panic!("{typed}: {tries:?}");
            };
            let ending = second.strip_prefix(first.as_str());
            let whole = ending.is_some_and(|ending| ending.starts_with(" ."));
            assert!(whole, "{typed}: {tries:?}");
        }
    }
}

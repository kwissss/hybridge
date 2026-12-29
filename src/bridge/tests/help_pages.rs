// The pages of a category in the game, whose commands do not all fit in one line.
use super::help::IN_THE_GAME;
use super::help_cards::card_for;
use super::help_words::answer_in_game;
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

// The first page has 237 of the 252 characters that fit after "gc ", and another name makes 253.
const FIRST: &str = "SkyBlock commands [censored] !level, !skills, !catacombs, !slayer, !bestiary, !f1 [censored] !f7, !m1 [censored] !m7, !kuudra, !trophyfish, !essence, !purse, !networth, !collection, [censored] !coleweight. For more, use !help skyblock 2.";
const LAST: &str = "SkyBlock commands [censored] !coleweighttop, !mayor, !nextmayor, !events, !bz, [censored] !ah.";

#[test]
fn a_long_list_of_help_goes_on_at_the_next_page() {
    for (typed, expected) in [
        ("skyblock", FIRST),
        ("skyblock 1", FIRST),
        ("skyblock 0", FIRST),
        ("skyblock x7f", FIRST),
        ("skyblock ....", FIRST),
        ("skyblock 2", LAST),
        ("SkyBlock 2 x7f ....", LAST),
        ("!skyblock 2!!", LAST),
        ("skyblock 3", LAST),
        ("skyblock 99999999999999999999999", LAST),
    ] {
        let line = answer_in_game(long_lists(), &format!("!help {typed}"));
        assert_eq!(line, expected, "{typed}");
    }
}

#[test]
fn a_list_of_help_that_fits_has_one_page() {
    let first = answer_in_game(settings(), "!help fun");
    assert!(first.ends_with(", and !dicetop."), "{first}");
    for page in ["1", "2", "9"] {
        let line = answer_in_game(settings(), &format!("!help fun {page}"));
        assert_eq!(line, first, "{page}");
    }
}

#[test]
fn the_pages_of_help_name_each_command_once_and_fit_in_the_game() {
    for settings in [all_on(), long_lists()] {
        let mut named = Vec::new();
        for category in ["skyblock", "guild", "fun"] {
            for page in 1.. {
                let line = answer_in_game(settings.clone(), &format!("!help {category} {page}"));
                // The game gets "gc " in front of the line, and a cut one ends with this sign.
                assert!(line.len() <= 252 && !line.ends_with('…'), "{line}");
                let next = format!(" For more, use !help {category} {}.", page + 1);
                let list = line.strip_suffix(&next).unwrap_or(&line);
                named.extend(
                    (list.split([' ', ',', '.']))
                        .filter_map(|word| word.strip_prefix('!'))
                        .map(String::from),
                );
                if list == line {
                    break;
                }
            }
        }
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

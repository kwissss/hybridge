// The pages of a category, whose commands do not all fit in one line of the game or in one card.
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
const THIRD: &str = "SkyBlock commands [censored] !faction, !rift, !fishing, !minions, !garden, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, !corpses, !commissions, [censored] !ores. For more, use !help skyblock 4.";
const LAST: &str = "SkyBlock commands [censored] !fossils, !hotf, !trees, !forge, !fetchur, !coleweight, !coleweighttop, !mayor, !nextmayor, !events, !firesale, !weather, !bz, [censored] !ah.";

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
    assert!(first.ends_with(", and !dicetop."), "{first}");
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

// The pages of a category on Discord, without the lines for the next page. Discord must accept each.
fn cards(settings: &Settings, category: &str) -> Vec<String> {
    let mut pages = Vec::new();
    for page in 1.. {
        let card = card_for(settings.clone(), &format!("{category} {page}"));
        let [text] = card.sections.as_slice() else {
            panic!("{category} {page}: {card:?}");
        };
        let size = text.chars().count();
        assert!(size <= 4000, "{category} {page} has {size}: {text}");
        let next = format!("\nFor more, use `/help {category} {}`.", page + 1);
        let Some(list) = text.strip_suffix(&next) else {
            pages.push(text.clone());
            break;
        };
        pages.push(list.into());
    }
    pages
}

#[test]
fn the_cards_of_help_show_each_command_once_and_fit_on_discord() {
    let pages = ["skyblock", "guild", "fun"].map(|category| cards(&all_on(), category));
    let text = pages.concat().join("\n");
    let rows: Vec<&str> = (text.lines())
        .filter(|line| !line.starts_with("**") && !line.starts_with("-# "))
        .collect();
    let mut expected = 0;
    for definition in all_commands().filter(|definition| definition.category.is_some()) {
        let name = match definition.name {
            "floor" => "f1 to !f7, !m1 to !m7",
            name => name,
        };
        let end = format!(" · {}", definition.description);
        let shown = (rows.iter())
            .filter(|row| row.ends_with(&end))
            .filter_map(|row| row.strip_prefix("`/").or_else(|| row.strip_prefix("`!")))
            .filter_map(|row| row.strip_prefix(name))
            .filter(|rest| rest.starts_with([' ', '`']))
            .count();
        assert_eq!(shown, 1, "{name}: {text}");
        expected += 1;
    }
    assert_eq!(rows.len(), expected, "{text}");
}

#[test]
fn the_card_of_a_long_category_goes_on_at_the_next_page() {
    let note = "\n-# Commands with `!` work in the bridge channels.";
    let card = |word: &str| card_for(all_on(), word);
    let first = card("skyblock");
    let next = format!("{note}\nFor more, use `/help skyblock 2`.");
    assert!(card_text(&first).ends_with(&next), "{first:?}");
    for word in ["skyblock 1", "skyblock 0", "skyblock x7f"] {
        assert_eq!(card(word), first, "{word}");
    }
    let pages = cards(&all_on(), "skyblock").len();
    let last = card(&format!("skyblock {pages}"));
    assert_ne!(last, first);
    assert!(card_text(&last).ends_with(note), "{last:?}");
    for page in [
        (pages + 1).to_string(),
        "99999999999999999999999".to_string(),
    ] {
        assert_eq!(card(&format!("skyblock {page}")), last, "{page}");
    }
}

#[test]
fn the_card_of_a_category_that_fits_has_one_page() {
    let first = card_for(settings(), "fun");
    let text = card_text(&first);
    assert!(
        text.ends_with("\n`/dicetop` · Show who won the most with the dice"),
        "{text}"
    );
    for page in ["1", "2", "9"] {
        assert_eq!(
            card_for(settings(), &format!("fun {page}")),
            first,
            "{page}"
        );
    }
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

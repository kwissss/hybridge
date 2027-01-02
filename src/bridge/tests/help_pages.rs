// The pages of a category, whose commands do not all fit in one line of the game or in one card.
use super::help::IN_THE_GAME;
use super::help_cards::card_for;
use super::help_words::answer_in_game;
use super::player_links::press;
use super::repeat_endings::tries_of;
use super::*;

const CATEGORIES: [&str; 4] = ["skyblock", "guild", "fun", "chips"];

fn all_on() -> Settings {
    settings()
        .with_coleweight(true)
        .with_coleweight_leaderboards(true)
        .with_chips(true)
}

// With these filtered words, the list of the SkyBlock commands is too long for one line, and still
// shows each name.
fn long_lists() -> Settings {
    let words = ["are", "and", "to"].map(String::from).to_vec();
    all_on().with_filtered_words(words)
}

// The first page and its ending against a repeat fit after "gc ", and another name makes both too long.
const FIRST: &str = "SkyBlock commands [censored] !level, !sb, !profiles, !skills, !catacombs, !slayer, !bestiary, !f1 [censored] !f7, !m1 [censored] !m7, !pb, !kuudra, [censored] !lastrun. For more, use !help skyblock 2.";
const SECOND: &str = "SkyBlock commands [censored] !trophyfish, !essence, !purse, !networth, !museum, !collection, !sack, !deaths, !kills, !damage, !ap, !diana, !dragons, !gifts, [censored] !chocolate. For more, use !help skyblock 3.";
const THIRD: &str = "SkyBlock commands [censored] !pet, !dojo, !faction, !rift, !fishing, !minions, !garden, !jacob, !safari, !shards, !traps, !powder, !hotm, !nucleus, !scatha, [censored] !corpses. For more, use !help skyblock 4.";
const FOURTH: &str = "SkyBlock commands [censored] !commissions, !ores, !fossils, !hotf, !trees, !forge, !fetchur, !fairysouls, !coleweight, !coleweighttop, !mayor, !nextmayor, [censored] !events. For more, use !help skyblock 5.";
const LAST: &str = "SkyBlock commands [censored] !bingo, !firesale, !weather, !bz, [censored] !ah.";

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
        ("skyblock 4", FOURTH),
        ("skyblock 5", LAST),
        ("skyblock 6", LAST),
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
        let lists = CATEGORIES.map(|category| listed(&settings, "!", category));
        let lists = lists.join(" ");
        let mut named: Vec<&str> = (lists.split([' ', ',', '.']))
            .filter_map(|word| word.strip_prefix('!'))
            .collect();
        named.sort_unstable();
        let mut expected: Vec<&str> = IN_THE_GAME.split_whitespace().collect();
        expected.extend(["balance", "daily", "baltop", "pay", "bet", "slots"]);
        expected.sort_unstable();
        assert_eq!(named, expected);
    }
}

// The card of /help with these words, which the interaction with this ID opened.
fn opened(core: &mut Core, words: &str, interaction: u64, now: Instant) -> Card {
    let mut event = slash_in(OTHER_CHANNEL, "help", Some(words));
    if let Event::SlashCommand(slash) = &mut event {
        slash.interaction.id = NonZeroU64::new(interaction).unwrap();
    }
    match core.handle(event, now).remove(0) {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } => card,
        other => panic!("{words}: {other:?}"),
    }
}

// The card that replaces the one with this button.
fn turned(core: &mut Core, card: &Card, label: &str, now: Instant) -> Card {
    let button = card.buttons.iter().find(|button| button.label == label);
    let event = press(&button.expect(label).id, 7);
    match core.handle(event, now).remove(0) {
        Action::Respond {
            response: Response::UpdateCard(card),
            ..
        } => card,
        other => panic!("{label}: {other:?}"),
    }
}

// The page line of the card, and which of its buttons are greyed out.
fn place(card: &Card) -> (String, Vec<(&'static str, bool)>) {
    let text = card_text(card);
    let line = text.lines().find(|line| line.starts_with("-# Page "));
    let buttons = card.buttons.iter();
    let greyed = buttons.map(|button| (button.label, button.disabled));
    (line.unwrap_or_default().into(), greyed.collect())
}

const START: [(&str, bool); 2] = [("Previous", true), ("Next", false)];
const MIDDLE: [(&str, bool); 2] = [("Previous", false), ("Next", false)];
const END: [(&str, bool); 2] = [("Previous", false), ("Next", true)];

// The rows of all pages of a category on Discord, which Next leads through. Discord must accept
// each page.
fn rows_on_discord(category: &str) -> Vec<String> {
    let (mut core, now) = ready_core_with(all_on());
    let mut card = opened(&mut core, category, 1, now);
    let mut rows = Vec::new();
    for _ in 0..10 {
        let text = card_text(&card);
        let size = text.chars().count();
        assert!(size <= 4000, "{category} has {size}: {text}");
        let commands = text.lines().filter(|line| line.starts_with('`'));
        rows.extend(commands.map(String::from));
        if !card
            .buttons
            .iter()
            .any(|button| button.label == "Next" && !button.disabled)
        {
            return rows;
        }
        card = turned(&mut core, &card, "Next", now);
    }
    panic!("{category} has no last page: {card:?}");
}

#[test]
fn the_cards_of_help_show_each_command_once_and_fit_on_discord() {
    let rows = CATEGORIES.map(rows_on_discord).concat();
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
        assert_eq!(shown, 1, "{name}: {rows:?}");
        expected += 1;
    }
    assert_eq!(rows.len(), expected, "{rows:?}");
}

#[test]
fn previous_and_next_turn_the_card_of_a_long_category_and_stop_at_the_ends() {
    let (mut core, now) = ready_core_with(all_on());
    let first = opened(&mut core, "skyblock", 1, now);
    assert_eq!(place(&first), ("-# Page 1 of 3".into(), START.to_vec()));
    assert!(card_text(&first).starts_with("`!level "), "{first:?}");
    let note = "\n-# Commands with `!` work in the bridge channels.";
    assert!(card_text(&first).ends_with(note), "{first:?}");
    let second = turned(&mut core, &first, "Next", now);
    assert_eq!(place(&second), ("-# Page 2 of 3".into(), MIDDLE.to_vec()));
    // The second of two quick presses comes from the card before it.
    for _ in 0..2 {
        let last = turned(&mut core, &second, "Next", now);
        assert_eq!(place(&last), ("-# Page 3 of 3".into(), END.to_vec()));
    }
    assert_eq!(turned(&mut core, &second, "Previous", now), second);
    for _ in 0..2 {
        assert_eq!(turned(&mut core, &second, "Previous", now), first);
    }
}

#[test]
fn a_number_opens_the_card_of_help_at_its_page() {
    for (words, line) in [
        ("skyblock 0", "-# Page 1 of 3"),
        ("skyblock x7f", "-# Page 1 of 3"),
        ("skyblock 1", "-# Page 1 of 3"),
        ("skyblock 2", "-# Page 2 of 3"),
        ("skyblock 4", "-# Page 3 of 3"),
        ("skyblock 99999999999999999999999", "-# Page 3 of 3"),
    ] {
        let (mut core, now) = ready_core_with(all_on());
        let card = opened(&mut core, words, 1, now);
        assert_eq!(place(&card).0, line, "{words}");
    }
    let (mut core, now) = ready_core_with(all_on());
    let last = opened(&mut core, "skyblock 9", 1, now);
    let second = turned(&mut core, &last, "Previous", now);
    assert_eq!(place(&second).0, "-# Page 2 of 3");
}

#[test]
fn each_card_of_help_keeps_its_own_page() {
    let (mut core, now) = ready_core_with(all_on());
    let one = opened(&mut core, "skyblock", 1, now);
    // After the cooldown of /help.
    let now = now + Duration::from_secs(10);
    let other = opened(&mut core, "skyblock 3", 2, now);
    assert_eq!(
        place(&turned(&mut core, &one, "Next", now)).0,
        "-# Page 2 of 3"
    );
    let other = turned(&mut core, &other, "Previous", now);
    assert_eq!(place(&other).0, "-# Page 2 of 3");
    assert_eq!(
        place(&turned(&mut core, &one, "Next", now)).0,
        "-# Page 3 of 3"
    );
}

#[test]
fn a_card_of_help_from_before_a_restart_turns_from_its_first_page() {
    let (mut core, now) = ready_core_with(all_on());
    let card = opened(&mut core, "skyblock 3", 1, now);
    let (mut core, now) = ready_core_with(all_on());
    let card = turned(&mut core, &card, "Previous", now);
    assert_eq!(place(&card).0, "-# Page 1 of 3");
    let card = turned(&mut core, &card, "Next", now);
    assert_eq!(place(&card).0, "-# Page 2 of 3");
}

#[test]
fn the_card_of_a_category_that_fits_has_one_page_without_buttons() {
    let first = card_for(settings(), "fun");
    assert_eq!(place(&first), (String::new(), vec![]));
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

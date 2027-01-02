use super::dice_rolls::{answers, count, dice_core, dice_kept, side};
use super::fun::steve_types;
use super::interaction_answers::slash_with;
use super::next_ranks::answer_card;
use super::player_links::{link, mojang};
use super::*;

const MEMBERS: [&str; 3] = ["Steve", "Alex", "Bob"];

// Steve won 6,666,808 coins, Alex lost 26,666,640, and Dave is outside the guild.
fn rows() -> Vec<DiceCount> {
    vec![
        DiceCount {
            dry: 12,
            longest_dry: 60,
            longest_win_streak: 2,
            ..count("Steve", Dice::Normal, 200, 8)
        },
        DiceCount {
            sevens: 1,
            dry: 3,
            longest_dry: 5,
            longest_win_streak: 1,
            ..count("Steve", Dice::High, 12, 1)
        },
        count("Alex", Dice::Normal, 40, 0),
        count("Bob", Dice::Normal, 7, 0),
        count("Dave", Dice::Normal, 100, 5),
    ]
}

fn start(links: Vec<Link>) -> (Core, Instant) {
    let kept = Kept {
        links,
        ..dice_kept(&MEMBERS, rows())
    };
    dice_core(&MEMBERS, kept, &[])
}

const STEVE_LINE: &str = "Steve up 6.7M coins, 212 rolls, 9 sixes, 1 dye, place 2 of 3";

#[test]
fn dice_stats_answers_in_the_game_and_with_the_prefix_on_discord() {
    let on_discord = |text: &str| discord("Alice", text);
    for (name, event, line) in [
        ("own", steve_types("!dice stats"), STEVE_LINE),
        ("in one word", steve_types("!dicestats"), STEVE_LINE),
        ("in any case", steve_types("!Dice STATS"), STEVE_LINE),
        (
            "with the short name",
            steve_types("!roll stats"),
            STEVE_LINE,
        ),
        (
            "with signs",
            steve_types("!dice stats! alex ..."),
            "Alex down 26.7M coins, 40 rolls, no sixes, no dyes, place 3 of 3",
        ),
        (
            "three rolls too few",
            steve_types("!dice stats Bob"),
            "Bob down 4.7M coins, 7 rolls, no sixes, no dyes, 3 more rolls for a place",
        ),
        (
            "outside the guild",
            steve_types("!dice stats Dave"),
            "Dave up 8.3M coins, 100 rolls, 5 sixes, no dyes, place 1 of 3",
        ),
        ("own with me", steve_types("!dice stats me"), STEVE_LINE),
        ("own on Discord", on_discord("!dice stats"), STEVE_LINE),
        (
            "own with me on Discord",
            on_discord("!dice stats ME"),
            STEVE_LINE,
        ),
        (
            "another player on Discord",
            on_discord("!dice stats Dave"),
            "Dave up 8.3M coins, 100 rolls, 5 sixes, no dyes, place 1 of 3",
        ),
    ] {
        let (mut core, now) = start(vec![link(9, "Steve")]);
        assert_eq!(answers(&mut core, event, now), line, "{name}");
    }
}

#[test]
fn a_member_without_a_link_a_player_without_a_roll_and_a_name_of_nobody_get_a_text() {
    let no_link = "Link your Minecraft account with /link first. Then your rolls count.";
    for command in ["!dice stats", "!dice stats me"] {
        let (mut core, now) = start(vec![]);
        assert_eq!(
            answers(&mut core, discord("Alice", command), now),
            no_link,
            "{command}"
        );
    }
    let (mut core, now) = start(vec![]);
    let actions = core.handle(slash_with(OTHER_CHANNEL, "dicestats", &[""]), now);
    assert_eq!(actions, [reply("t1", refused_card(no_link), false)]);

    let no_roll = "PolarBlunk has no dice rolls yet.";
    let found: [fn() -> Event; 2] = [|| mojang("PolarBlunk"), || no_player("nobody")];
    let cases = [
        (
            "PolarBlunk",
            found[0],
            no_roll,
            answer("Dice stats", no_roll, GREEN),
        ),
        (
            "Nobody",
            found[1],
            "No player is named Nobody.",
            refused_card("No player is named Nobody."),
        ),
    ];
    for (name, found, text, expected) in cases {
        let (mut core, now) = start(vec![]);
        core.handle(steve_types(&format!("!dice stats {name}")), now);
        assert_eq!(answers(&mut core, found(), now), text);
        let (mut core, now) = start(vec![]);
        core.handle(slash_with(OTHER_CHANNEL, "dicestats", &[name]), now);
        let card = answer_card(core.handle(found(), now));
        assert_eq!(card, expected);
    }
    let (mut core, now) = start(vec![]);
    let text = "That is not a valid player name.";
    assert_eq!(
        answers(&mut core, steve_types("!dice stats a-b"), now),
        text
    );
}

// The predictions are 200 × 6665/6666 ÷ 24 and 12 × 665/666 ÷ 16.
#[test]
fn the_card_of_dicestats_shows_both_dice() {
    let facts = |player: &str| {
        let (mut core, now) = start(vec![link(7, "Steve")]);
        let card = answer_card(core.handle(slash_with(OTHER_CHANNEL, "dicestats", &[player]), now));
        let name = if player.is_empty() { "Steve" } else { player };
        assert_eq!(card.sections[0], format!("**{name}**"));
        assert!(matches!(card.head, Some(CardHead::Thumbnail(_))));
        card.sections[1].clone()
    };
    assert_eq!(
        facts(""),
        facts_section(&[
            ("Dice profit", "up 6.7M coins"),
            ("Place on the dice board", "2 of 3"),
            (
                "Archfiend Dice",
                "200 rolls, down 13.3M coins\n8 sixes, 8.3 expected\nDry streak: 12 rolls, longest 60\nLongest win streak: 2"
            ),
            (
                "High Class Archfiend Dice",
                "12 rolls, up 20M coins\n1 six, 0.7 expected\nDry streak: 3 rolls, longest 5\nLongest win streak: 1"
            ),
            ("Archfiend Dyes", "1"),
        ])
    );
    let bob = [
        ("Dice profit", "down 4.7M coins"),
        ("Place on the dice board", "3 more rolls for a place"),
        (
            "Archfiend Dice",
            "7 rolls, down 4.7M coins\nno sixes, 0.3 expected\nDry streak: 0 rolls, longest 0\nLongest win streak: 0",
        ),
        ("High Class Archfiend Dice", "no rolls yet"),
        ("Archfiend Dyes", "0"),
    ];
    assert_eq!(facts("Bob"), facts_section(&bob));
    assert!(facts("Dave").contains("**Place on the dice board** · 1 of 3"));
}

#[test]
fn a_slash_command_in_the_guild_channel_shows_the_line_in_the_game() {
    let (mut core, now) = start(vec![link(7, "Steve")]);
    let actions = core.handle(slash_with(GUILD_CHANNEL, "dicestats", &[""]), now);
    let sent = sends_over_time(&mut core, actions, now);
    assert_eq!(sent, [gc("Alice: /dicestats"), gc(STEVE_LINE)]);
}

// A 7 pays no coins, and each roll costs.
#[test]
fn each_kind_of_result_has_its_profit_on_both_dice() {
    use Dice::{High, Normal};
    for (dice, rolled, line) in [
        (Normal, 1, "down 666.7K coins, 1 roll, no sixes, no dyes"),
        (Normal, 5, "down 666.7K coins, 1 roll, no sixes, no dyes"),
        (Normal, 6, "up 14.3M coins, 1 roll, 1 six, no dyes"),
        (Normal, 7, "down 666.7K coins, 1 roll, no sixes, 1 dye"),
        (High, 1, "down 6.7M coins, 1 roll, no sixes, no dyes"),
        (High, 5, "down 6.7M coins, 1 roll, no sixes, no dyes"),
        (High, 6, "up 93.3M coins, 1 roll, 1 six, no dyes"),
        (High, 7, "down 6.7M coins, 1 roll, no sixes, 1 dye"),
    ] {
        let kept = dice_kept(&MEMBERS, vec![]);
        let (mut core, now) = dice_core(&MEMBERS, kept, &side(dice, rolled));
        let command = if dice == High { "!dice high" } else { "!dice" };
        answers(&mut core, steve_types(command), now);
        let later = now + Duration::from_secs(6);
        assert_eq!(
            answers(&mut core, steve_types("!dice stats"), later),
            format!("Steve {line}, 9 more rolls for a place"),
            "{dice:?} {rolled}"
        );
    }
}

#[test]
fn dice_stats_dice_top_and_dice_have_a_cooldown_of_their_own() {
    let kept = dice_kept(&MEMBERS, rows());
    let script = [side(Dice::Normal, 1), side(Dice::Normal, 1)].concat();
    let (mut core, now) = dice_core(&MEMBERS, kept, &script);
    let answered = |core: &mut Core, text: &str, seconds: u64| {
        let at = now + Duration::from_secs(seconds);
        let actions = core.handle(steve_types(text), at);
        echoed_parts(core, actions, at).len()
    };
    // Each command runs two seconds after the one before it, so its line goes out.
    for (seconds, expected) in [(0, 1), (9, 0), (15, 1)] {
        for (command, after) in [("!dice", 0), ("!dice stats", 2), ("!dice top", 4)] {
            let at = seconds + after;
            assert_eq!(
                answered(&mut core, command, at),
                expected,
                "{command} at {at} s"
            );
        }
    }
}

#[test]
fn dice_stats_and_dice_top_are_off_with_the_fun_commands() {
    for (words, name) in [("dice stats", "dicestats"), ("dice top", "dicetop")] {
        let off = settings().with_fun_commands(false);
        let (mut core, now) = settled_core_with((off, dice_kept(&MEMBERS, rows())));
        let actions = core.handle(steve_types(&format!("!{words}")), now);
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{words}");
        let later = now + Duration::from_secs(6);
        let text = "Fun commands are off. An admin can turn them on in /config.";
        assert_eq!(
            core.handle(slash_with(OTHER_CHANNEL, name, &[""]), later),
            [reply("t1", refused_card(text), true)]
        );
    }
}

#[test]
fn dicestats_without_a_name_answers_a_linked_member_at_once() {
    let (mut core, now) = start(vec![link(7, "Steve")]);
    let actions = core.handle(slash_with(OTHER_CHANNEL, "dicestats", &[""]), now);
    let [
        Action::Respond {
            response: Response::Card(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(card.sections[0], "**Steve**");
}

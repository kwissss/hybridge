use std::collections::VecDeque;

use super::interaction_answers::slash_with;
use super::*;

// Gives these numbers in order. Each comes with the limit that the core must ask for, which is
// what sets the chance.
pub(super) fn numbers(script: &[(u32, u32)]) -> Random {
    let mut script: VecDeque<(u32, u32)> = script.iter().copied().collect();
    Box::new(move |below| {
        let (limit, number) = script.pop_front().expect("a number in the script");
        assert_eq!(below, limit);
        number
    })
}

pub(super) fn fun_core(settings: Settings, script: &[(u32, u32)]) -> (Core, Instant) {
    settled_core_with((settings, knows_steve(), numbers(script)))
}

pub(super) fn steve_types(text: &str) -> Event {
    line(&format!("Guild > [VIP] Steve [Member]: {text}"))
}

pub(super) fn alex_types(text: &str) -> Event {
    line(&format!("Guild > [VIP] Alex [Member]: {text}"))
}

// What Steve gets in the game, and Alice with the prefix and with the slash command. The answer
// starts with their name.
fn answers_everywhere(script: &[(u32, u32)], command: &str, rest: &str, color: u32) {
    // A hint on the card of a slash command names the slash command.
    let shown = rest.replace(" !", " /");
    answers_in_two_forms(script, command, [rest, &shown], color);
}

// The answer in the game and the one on the card.
fn answers_in_two_forms(
    script: &[(u32, u32)],
    command: &str,
    [rest, shown]: [&str; 2],
    color: u32,
) {
    answers_in_the_game(script, command, rest);
    answers_on_discord(script, command, [rest, shown], color);
}

fn answers_in_the_game(script: &[(u32, u32)], command: &str, rest: &str) {
    let (mut core, now) = fun_core(settings(), script);
    let actions = core.handle(steve_types(&format!("!{command}")), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc(&format!("Steve{rest}"))],
        "in the game: {command}"
    );
}

// The text and the color of the card, without the bold, which game_looks.rs checks.
pub(super) fn plain_card(actions: &[Action]) -> (String, u32) {
    let [
        Action::Respond {
            response: Response::Card(card),
            ..
        },
        ..,
    ] = actions
    else {
        panic!("{actions:?}");
    };
    assert_eq!(card.sections.len(), 1, "{card:?}");
    (card.sections[0].replace("**", ""), card.color.unwrap())
}

// Alice has no link.
fn answers_on_discord(script: &[(u32, u32)], command: &str, [rest, shown]: [&str; 2], color: u32) {
    let (mut core, now) = fun_core(settings(), script);
    let actions = core.handle(discord("Alice", &format!("!{command}")), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc(&format!("Alice: !{command}")),
            gc(&format!("Alice{rest}"))
        ],
        "with the prefix: {command}"
    );

    let (mut core, now) = fun_core(settings(), script);
    let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
    let actions = core.handle(slash_with(GUILD_CHANNEL, name, &[argument]), now);
    let expected = (format!("Alice{shown}"), color);
    assert_eq!(plain_card(&actions), expected, "/{command}");
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc(&format!("Alice: /{command}")),
            gc(&format!("Alice{rest}"))
        ],
        "/{command}"
    );
}

#[test]
fn a_coinflip_gives_each_side_and_names_who_asked() {
    for (number, side) in [(0, "heads"), (1, "tails")] {
        let flipped = format!(" flipped {side}.");
        answers_everywhere(&[(2, number)], "coinflip", &flipped, GREEN);
    }
}

// The numbers of the wiki's tables for both dice, read on 2026-12-23. Each script asks for the 7
// first, then for the 6, and then for one of the other five. Only the rolls of Steve count, so only
// his wins say how they came.
#[test]
fn each_roll_of_both_dice_has_its_chance_and_its_line() {
    let win = |script: &[(u32, u32)], command: &str, [counted, uncounted]: [&str; 2]| {
        answers_in_the_game(script, command, &format!(" rolled a {counted}"));
        let rest = format!(" rolled a {uncounted}");
        answers_on_discord(script, command, [&rest, &rest], GREEN);
    };
    win(
        &[(6_666, 0)],
        "dice",
        [
            "7 on the Archfiend Dice and won their first Archfiend Dye on their first roll ever!",
            "7 on the Archfiend Dice and won an Archfiend Dye!",
        ],
    );
    win(
        &[(6_666, 6_665), (24, 0)],
        "dice",
        [
            "6 on the Archfiend Dice and won 15M coins, on their first roll ever!",
            "6 on the Archfiend Dice and won 15M coins!",
        ],
    );
    let archfiend = |script: &[(u32, u32)], rest: &str| {
        answers_everywhere(script, "dice", &format!(" rolled a {rest}"), GREEN);
    };
    for (number, rest) in [
        (0, "1 on the Archfiend Dice, -120 health."),
        (1, "2 on the Archfiend Dice, -80 health."),
        (2, "3 on the Archfiend Dice, -40 health."),
        (3, "4 on the Archfiend Dice, +40 health."),
        (4, "5 on the Archfiend Dice, +80 health."),
    ] {
        archfiend(&[(6_666, 1), (24, 23), (5, number)], rest);
    }
    let rest = " rolled a 1 on the Archfiend Dice, -120 health.";
    let script = [(6_666, 1), (24, 23), (5, 0)];
    answers_everywhere(&script, "dice normal", rest, GREEN);

    win(
        &[(666, 0)],
        "dice high",
        [
            "7 on the High Class Archfiend Dice and won their first Archfiend Dye on their first \
             roll ever!",
            "7 on the High Class Archfiend Dice and won an Archfiend Dye!",
        ],
    );
    win(
        &[(666, 665), (16, 0)],
        "dice high",
        [
            "6 on the High Class Archfiend Dice and won 100M coins, on their first roll ever!",
            "6 on the High Class Archfiend Dice and won 100M coins!",
        ],
    );
    let high_class = |script: &[(u32, u32)], rest: &str| {
        let rest = format!(" rolled a {rest}");
        answers_everywhere(script, "dice high", &rest, GREEN);
    };
    for (number, rest) in [
        (0, "1 on the High Class Archfiend Dice, -300 health."),
        (1, "2 on the High Class Archfiend Dice, -200 health."),
        (2, "3 on the High Class Archfiend Dice, -100 health."),
        (3, "4 on the High Class Archfiend Dice, +100 health."),
        (4, "5 on the High Class Archfiend Dice, +200 health."),
    ] {
        high_class(&[(666, 1), (16, 15), (5, number)], rest);
    }
}

#[test]
fn an_unknown_kind_of_dice_gets_the_two_forms() {
    for command in ["dice low", "dice 20"] {
        let hints = [
            ", roll with !dice or !dice high, or see !dice stats and !dice top.",
            ", roll with /dice or /dice high, or see /dicestats and /dicetop.",
        ];
        answers_in_two_forms(&[], command, hints, RED);
    }
}

#[test]
fn the_8ball_gives_each_of_its_answers() {
    let answers = [
        "RNGesus says yes",
        "yep, easy",
        "I'd bet my purse on it",
        "it's basically guaranteed",
        "signs point to yes",
        "RNGesus says no",
        "not with your luck",
        "you'll drop a Handle first",
        "not a chance",
        "RNGesus left you on read",
        "ask me after one more run",
        "I was AFK, ask again",
    ];
    for (number, text) in (0..).zip(answers) {
        let script = [(12, number)];
        let rest = format!(", {text}.");
        answers_everywhere(&script, "8ball Will it drop?", &rest, GREEN);
    }
}

#[test]
fn the_8ball_asks_for_a_question() {
    let hint = ", ask me something first, like !8ball Will I drop a Handle today?";
    answers_everywhere(&[], "8ball", hint, RED);
    let (mut core, now) = fun_core(settings(), &[]);
    let actions = core.handle(slash_with(OTHER_CHANNEL, "8ball", &["  "]), now);
    let hint = hint.replace(" !", " /");
    assert_eq!(plain_card(&actions), (format!("Alice{hint}"), RED));
}

#[test]
fn pick_takes_options_between_commas_or_else_between_spaces() {
    for (command, script, picked) in [
        ("pick Dungeons, Slayer run, Fishing", (3, 1), "Slayer run."),
        ("pick Dungeons Slayer Fishing", (3, 2), "Fishing."),
        ("pick , Dungeons,, ,Slayer run,", (2, 1), "Slayer run."),
        ("pick  Dungeons   Slayer", (2, 0), "Dungeons."),
        // One option can hold spaces.
        ("pick Kuudra tonight,no", (2, 0), "Kuudra tonight."),
        ("pick Dungeons, Fishing time!", (2, 1), "Fishing time!"),
        ("pick 3.5, 4", (2, 0), "3.5."),
    ] {
        let rest = format!(", I pick {picked}");
        let (mut core, now) = fun_core(settings(), &[script]);
        let actions = core.handle(steve_types(&format!("!{command}")), now);
        let game = [gc(&format!("Steve{rest}"))];
        assert_eq!(sends_over_time(&mut core, actions, now), game, "{command}");

        let (mut core, now) = fun_core(settings(), &[script]);
        let argument = command.strip_prefix("pick ").unwrap();
        let actions = core.handle(slash_with(OTHER_CHANNEL, "pick", &[argument]), now);
        let expected = (format!("Alice{rest}"), GREEN);
        assert_eq!(plain_card(&actions), expected, "/{command}");
    }
    answers_everywhere(
        &[(2, 1)],
        "pick Dungeons, Slayer",
        ", I pick Slayer.",
        GREEN,
    );
}

#[test]
fn pick_with_fewer_than_two_options_says_how_to_write_them() {
    let hint = ", give me at least two things to pick from, like !pick Dungeons, Slayer.";
    for command in ["pick", "pick Dungeons", "pick Slayer run,", "pick ,,"] {
        let (mut core, now) = fun_core(settings(), &[]);
        let actions = core.handle(steve_types(&format!("!{command}")), now);
        let game = [gc(&format!("Steve{hint}"))];
        assert_eq!(sends_over_time(&mut core, actions, now), game, "{command}");
    }
    answers_everywhere(&[], "pick Dungeons", hint, RED);
}

#[test]
fn an_answer_uses_the_name_that_guild_chat_shows() {
    let filtered = || settings().with_filtered_words(vec!["secret".into()]);
    for (display_name, shown) in [
        ("[TAG] Ali:ce", "TAG Alice"),
        ("»»", "alice"),
        ("secret fan", "censored fan"),
        ("_Al*ice_", "_Al*ice_"),
    ] {
        let (mut core, now) = fun_core(filtered(), &[(2, 0)]);
        let actions = core.handle(discord(display_name, "!coinflip"), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [
                gc(&format!("{shown}: !coinflip")),
                gc(&format!("{shown} flipped heads."))
            ],
            "{display_name}"
        );
    }
    let (mut core, now) = fun_core(settings(), &[(2, 0)]);
    let mut asked = slash("coinflip", 7, "t1");
    if let Event::SlashCommand(slash) = &mut asked {
        slash.author = user("[TAG] _Alice_");
    }
    let expected = ("TAG \\_Alice\\_ flipped heads.".into(), GREEN);
    assert_eq!(plain_card(&core.handle(asked, now)), expected);
}

#[test]
fn short_names_run_the_fun_commands() {
    for (command, script, answer) in [
        ("8b Will it drop?", &[(12, 4)][..], ", signs point to yes."),
        ("coin", &[(2, 0)], " flipped heads."),
        (
            "roll",
            &[(6_666, 1), (24, 1), (5, 1)],
            " rolled a 2 on the Archfiend Dice, -80 health.",
        ),
        ("choose Dungeons, Slayer", &[(2, 0)], ", I pick Dungeons."),
    ] {
        let (mut core, now) = fun_core(settings(), script);
        let actions = core.handle(steve_types(&format!("!{command}")), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(&format!("Steve{answer}"))],
            "{command}"
        );
    }
}

const FUN_COMMANDS: [&str; 4] = ["8ball Will it drop?", "coinflip", "dice", "pick a, b"];

#[test]
fn a_member_waits_ten_seconds_before_the_same_fun_command() {
    for command in FUN_COMMANDS {
        let (mut core, now) = settled_core_with(knows_steve());
        let typed = format!("!{command}");
        let at = |seconds| now + Duration::from_secs(seconds);
        for (seconds, answers) in [(0, 1), (9, 0), (10, 1)] {
            let actions = core.handle(steve_types(&typed), at(seconds));
            assert_eq!(sends(actions).len(), answers, "{command} at {seconds} s");
        }

        // With the prefix on Discord, the message itself goes into the game each time.
        for (seconds, lines) in [(9, 1), (10, 2)] {
            let (mut core, now) = settled_core_with(knows_steve());
            let actions = core.handle(discord("Alice", &typed), now);
            assert_eq!(sends_over_time(&mut core, actions, now).len(), 2);
            let again = now + Duration::from_secs(seconds);
            let actions = core.handle(discord("Alice", &typed), again);
            assert_eq!(
                sends_over_time(&mut core, actions, again).len(),
                lines,
                "{command} on Discord at {seconds} s"
            );
        }

        let (mut core, now) = settled_core_with(knows_steve());
        let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
        let ask = || slash_with(OTHER_CHANNEL, name, &[argument]);
        core.handle(ask(), now);
        let title = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let text = format!("Wait a few seconds before you use /{name} again.");
        assert_eq!(
            core.handle(ask(), now + Duration::from_secs(9)),
            [reply("t1", answer(&title, &text, RED), true)]
        );
    }
}

#[test]
fn while_the_switch_is_off_a_fun_command_with_the_prefix_is_only_chat() {
    for command in FUN_COMMANDS {
        let off = || settings().with_fun_commands(false);
        let (mut core, now) = fun_core(off(), &[]);
        let actions = core.handle(steve_types(&format!("!{command}")), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [],
            "in the game: {command}"
        );
        let (mut core, now) = fun_core(off(), &[]);
        let actions = core.handle(discord("Alice", &format!("!{command}")), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(&format!("Alice: !{command}"))],
            "on Discord: {command}"
        );
    }
}

#[test]
fn while_the_switch_is_off_a_fun_slash_command_says_so() {
    for command in FUN_COMMANDS {
        let (mut core, now) = fun_core(settings().with_fun_commands(false), &[]);
        let (name, argument) = command.split_once(' ').unwrap_or((command, ""));
        let actions = core.handle(slash_with(GUILD_CHANNEL, name, &[argument]), now);
        let title = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
        let text = "Fun commands are off. An admin can turn them on in /config.";
        assert_eq!(
            actions,
            [reply("t1", answer(&title, text, RED), true)],
            "{command}"
        );
        assert_eq!(sends_over_time(&mut core, vec![], now), [], "{command}");
    }
}

// Nobody can turn them on in /config then.
#[test]
fn while_a_variable_turns_the_fun_commands_off_a_slash_command_names_it() {
    let source = Source::Env {
        var: "HYBRIDGE__COMMANDS__FUN".into(),
    };
    let locked =
        (settings().with_fun_commands(false)).with_sources(vec![(Key::FunCommands, source)]);
    let (mut core, now) = fun_core(locked, &[]);
    let text = "Fun commands are off. Set by `HYBRIDGE__COMMANDS__FUN` on the host.";
    assert_eq!(
        core.handle(slash_with(GUILD_CHANNEL, "coinflip", &[]), now),
        [reply("t1", answer("Coinflip", text, RED), true)]
    );
}

#[test]
fn an_admin_turns_the_fun_commands_off_on_the_commands_page() {
    let (mut core, now) = fun_core(settings(), &[]);
    super::panel::open(&mut core, now);
    let page = core.handle(super::panel::panel_press("area:commands", &[], "b1"), now);
    let text = super::panel::text(super::panel::panel_of(&page));
    assert!(
        text.contains("**Fun commands**\nThe commands 8ball, coinflip, dice, and pick."),
        "{text}"
    );
    let off = core.handle(
        super::panel::panel_press("toggle:commands.fun", &[], "b2"),
        now,
    );
    assert_eq!(
        super::setting_entries::audits(&off),
        ["Fun commands · Chat › Commands\n**Before:** on\n**After:** off"]
    );
    let actions = core.handle(steve_types("!coinflip"), now);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

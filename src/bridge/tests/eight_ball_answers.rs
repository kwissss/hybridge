// The answers that an admin adds to the 12 of !8ball on the Commands page of /config.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::fun::{fun_core, steve_types};
use super::fun_text::assert_safe;
use super::interaction_answers::slash_with;
use super::panel::{open, panel_of, panel_press, text};
use super::setting_entries::audits;
use super::*;

const SETTING: &str = "commands.8ball_answers";
const VARIABLE: &str = "HYBRIDGE__COMMANDS__8BALL_ANSWERS";

fn with_answers(answers: &[&str]) -> Settings {
    settings().with_eight_ball_answers(answers.iter().map(|text| text.to_string()).collect())
}

fn asked_with_slash(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(slash_with(GUILD_CHANNEL, "8ball", &["Will it drop?"]), now)
}

fn shown_card(actions: &[Action]) -> String {
    match &actions[0] {
        Action::Respond {
            response: Response::Card(card),
            ..
        } => card_text(card),
        other => panic!("{other:?}"),
    }
}

// The same answer in the game, with the prefix on Discord, and with the slash command. The text of
// the card comes last.
fn assert_answer(settings: &Settings, script: (u32, u32), rest: &str, card: &str) {
    let (mut core, now) = fun_core(settings.clone(), &[script]);
    let actions = core.handle(steve_types("!8ball Will it drop?"), now);
    let sent = sends_over_time(&mut core, actions, now);
    assert_eq!(sent, [gc(&format!("Steve, {rest}"))], "in the game");

    let (mut core, now) = fun_core(settings.clone(), &[script]);
    let actions = core.handle(discord("Alice", "!8ball Will it drop?"), now);
    let sent = sends_over_time(&mut core, actions, now);
    let line = || gc(&format!("Alice, {rest}"));
    let relayed = gc("Alice: !8ball Will it drop?");
    assert_eq!(sent, [relayed, line()], "with the prefix");

    let (mut core, now) = fun_core(settings.clone(), &[script]);
    let actions = asked_with_slash(&mut core, now);
    assert_eq!(shown_card(&actions), format!("Alice, {card}"));
    let sent = sends_over_time(&mut core, actions, now);
    let relayed = gc("Alice: /8ball Will it drop?");
    assert_eq!(sent, [relayed, line()], "with the slash command");
}

#[test]
fn the_answers_of_a_guild_join_the_standard_ones() {
    let settings = with_answers(&["ask Bob, he knows", "yes!", "maybe."]);
    let answers = [
        "RNGesus says yes.",
        "yep, easy.",
        "I'd bet my purse on it.",
        "it's basically guaranteed.",
        "signs point to yes.",
        "RNGesus says no.",
        "not with your luck.",
        "you'll drop a Handle first.",
        "not a chance.",
        "RNGesus left you on read.",
        "ask me after one more run.",
        "I was AFK, ask again.",
        "ask Bob, he knows.",
        "yes!",
        "maybe.",
    ];
    for (number, answer) in (0..).zip(answers) {
        assert_answer(&settings, (15, number), answer, answer);
    }
}

#[test]
fn a_word_that_is_filtered_later_shows_censored() {
    let filtered = with_answers(&["ask the secret boss"])
        .with_filtered_words(vec!["secret".into(), "handle".into()]);
    for (number, answer) in [
        (12, "ask the [censored] boss."),
        (7, "you'll drop a [censored] first."),
    ] {
        assert_answer(&filtered, (13, number), answer, answer);
    }
}

#[test]
fn an_answer_shows_an_emoji_by_its_name_only_in_the_game() {
    let settings = with_answers(&["🍕 first", "**hint**: no"]);
    assert_answer(&settings, (14, 12), ":pizza:first.", "🍕 first.");
    assert_answer(&settings, (14, 13), "**hint**:no.", "\\*\\*hint\\*\\*: no.");
}

// The question is a message of a member, whose link the game does not get.
#[test]
fn an_invite_link_in_an_answer_stays() {
    let settings = with_answers(&["join discord.gg/abc"]);
    assert_answer(
        &settings,
        (13, 12),
        "join discord.gg/abc.",
        "join discord.gg/abc.",
    );

    let settings = settings.with_link_encoder(LinkEncoder::Placeholder);
    let (mut core, now) = fun_core(settings, &[(13, 12)]);
    let actions = core.handle(discord("Alice", "!8ball Is discord.gg/abc good?"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !8ball Is good? [link]"),
            gc("Alice, join discord.gg/abc.")
        ]
    );
}

// The question names the same member, and the answer still does not take the name from it.
#[test]
fn a_mention_in_an_answer_names_and_pings_nobody() {
    let settings = with_answers(&["<@5> knows", "@everyone yes"]);
    assert_answer(&settings, (14, 12), "@unknown knows.", "\\@unknown knows.");
    assert_answer(&settings, (14, 13), "@everyone yes.", "\\@everyone yes.");

    let (mut core, now) = fun_core(settings, &[(14, 12)]);
    let mut question = message("!8ball Will <@5> win?");
    question.names.users = [(5, "Bob".into())].into();
    let actions = core.handle(Event::DiscordMessage(Box::new(question)), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !8ball Will @Bob win?"),
            gc("Alice, @unknown knows.")
        ]
    );
}

// What an admin's text in the form does: the saved text, or what the refusal says.
fn submitted(core: &mut Core, now: Instant, typed: &str) -> Result<Vec<Action>, String> {
    open(core, now);
    let actions = core.handle(panel_press(&format!("text:{SETTING}"), &[typed], "b1"), now);
    match actions.as_slice() {
        [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] => Err(card_text(card)),
        _ => Ok(actions),
    }
}

// The saved text of each change, or None for no answers.
fn saved(actions: &[Action]) -> Vec<Option<&str>> {
    let saves = actions.iter().filter_map(|action| match action {
        Action::SaveSetting(change) => {
            assert_eq!(change.setting, SETTING);
            Some(change.new.as_deref())
        }
        _ => None,
    });
    saves.collect()
}

#[test]
fn an_admin_adds_changes_and_removes_answers_on_the_commands_page() {
    let (mut core, now) = fun_core(settings(), &[(14, 13), (14, 12), (12, 0)]);
    let typed = " ask Bob, he knows \n\nyes!\nyes!\n";
    let actions = submitted(&mut core, now, typed).unwrap();
    assert_eq!(saved(&actions), [Some("ask Bob, he knows|yes!")]);
    assert_eq!(
        audits(&actions),
        ["8ball answers · Chat › Commands\n**Added** · 2\n**Removed** · 0"]
    );
    let asked = |core: &mut Core, seconds| {
        shown_card(&asked_with_slash(core, now + Duration::from_secs(seconds)))
    };
    assert_eq!(asked(&mut core, 0), "Alice, yes!");

    let form = core.handle(panel_press(&format!("form:{SETTING}"), &[], "b2"), now);
    let [
        Action::PanelRespond {
            response: PanelResponse::Form { title, fields, .. },
            ..
        },
    ] = form.as_slice()
    else {
        panic!("{form:?}");
    };
    assert_eq!(title, "8ball answers");
    assert_eq!(
        fields,
        &[FormField {
            label: "One answer per line, such as: not today".into(),
            value: "ask Bob, he knows\nyes!".into(),
            long: true,
            max_length: 4000,
            required: false,
        }]
    );

    // A sign that the store has between the answers ends one in the form too.
    let actions = submitted(&mut core, now, "yes!|Yes!").unwrap();
    assert_eq!(saved(&actions), [Some("yes!|Yes!")]);
    assert_eq!(
        audits(&actions),
        ["8ball answers · Chat › Commands\n**Added** · 1\n**Removed** · 1"]
    );
    assert_eq!(asked(&mut core, 20), "Alice, yes!");

    let actions = submitted(&mut core, now, " \n ").unwrap();
    assert_eq!(saved(&actions), [None]);
    assert_eq!(
        audits(&actions),
        ["8ball answers · Chat › Commands\n**Added** · 0\n**Removed** · 2"]
    );
    assert_eq!(asked(&mut core, 40), "Alice, RNGesus says yes.");
}

#[test]
fn the_page_counts_the_answers_under_the_fun_commands_and_no_text_shows() {
    let (mut core, now) = fun_core(settings(), &[]);
    let section = |actions: &[Action]| {
        let blocks = &panel_of(actions).blocks;
        let at = (blocks.iter()).position(|block| {
            matches!(block, Block::Section { text, .. } if text.starts_with("**Fun commands**"))
        });
        match &blocks[at.unwrap() + 1] {
            Block::Section { text, button } => (text.clone(), button.label.clone()),
            other => panic!("{other:?}"),
        }
    };
    let line = "**↳ 8ball answers**\nFor fun commands: they join the 12 standard ones.";
    open(&mut core, now);
    let page = core.handle(panel_press("area:commands", &[], "b1"), now);
    assert_eq!(section(&page), (line.into(), "None".into()));
    for (typed, count) in [("hush", "1 answer"), ("hush\nyes!", "2 answers")] {
        submitted(&mut core, now, typed).unwrap();
        let page = core.handle(panel_press("area:commands", &[], "b2"), now);
        assert_eq!(section(&page), (line.into(), count.into()));
    }
    let history = core.handle(panel_press("area:bridge_topic", &[], "b3"), now);
    let history = text(panel_of(&history));
    assert!(
        history.contains("-# <@7> changed the 8ball answers · <t:"),
        "{history}"
    );
    assert!(!history.contains("hush"), "{history}");

    core.handle(panel_press("area:commands", &[], "b4"), now);
    let off = core.handle(panel_press("toggle:commands.fun", &[], "b5"), now);
    let off = text(panel_of(&off));
    assert!(off.contains("Fun commands"), "{off}");
    assert!(!off.contains("8ball answers"), "{off}");
}

#[test]
fn answers_from_a_variable_show_their_count_and_cannot_change() {
    let source = Source::Env {
        var: VARIABLE.into(),
    };
    let settings =
        with_answers(&["hush", "yes!"]).with_sources(vec![(Key::EightBallAnswers, source)]);
    let (mut core, now) = fun_core(settings, &[]);
    let actions = submitted(&mut core, now, "no").unwrap();
    assert_eq!(saved(&actions), []);
    let page = core.handle(panel_press("area:commands", &[], "b2"), now);
    let page = text(panel_of(&page));
    let shown = "**↳ 8ball answers: 2 answers** 🔒\n\
                 For fun commands: they join the 12 standard ones.\n\
                 -# Set by `HYBRIDGE__COMMANDS__8BALL_ANSWERS` on the host.";
    assert!(page.contains(shown), "{page}");
}

#[test]
fn the_form_refuses_an_answer_that_the_game_cannot_take() {
    let long = |quote: &str, length: u32| {
        format!(
            "\"{quote}\" has {length} letters in the game, but only 90 fit. Shorten it: letters such as é, and \
             emojis, count as more than one letter."
        )
    };
    let link = |quote: &str| {
        format!("\"{quote}\" has a link, and Hypixel blocks links. Take the link out.")
    };
    let filtered = |quote: &str| format!("\"{quote}\" has a filtered word. Take the word out.");
    let empty =
        |quote: &str| format!("\"{quote}\" shows nothing in the game. Write at least one word.");
    let cases = [
        (
            "a".repeat(91),
            long(&"a".repeat(90), 91).replacen("a\"", "a…\"", 1),
        ),
        // 30 of these have 90 bytes.
        ("好".repeat(31), long(&"好".repeat(31), 93)),
        // The game gets `_ez` for each.
        (["ez"; 23].join(" "), long(&["ez"; 23].join(" "), 91)),
        // The refusal of a long answer still fits in a message.
        (
            "_".repeat(3_990),
            long(&"\\_".repeat(90), 3_990).replacen("_\"", "_…\"", 1),
        ),
        (
            "see https://example.com".into(),
            link("see https://example.com"),
        ),
        ("a secret boss".into(), filtered("a secret boss")),
        ("se§cret".into(), filtered("se§cret")),
        // An emoji whose name in the game has the word.
        ("🍕 time".into(), filtered("🍕 time")),
        ("§".into(), empty("§")),
        ("\u{7}".into(), empty("\u{7}")),
        (
            (1..=26).map(|n| format!("no {n}\n")).collect(),
            "That's 26 answers, but only 25 fit. Take some out.".into(),
        ),
    ];
    for (typed, refusal) in cases {
        let words = vec!["secret".into(), "pizza".into()];
        let settings = with_answers(&["yes!"]).with_filtered_words(words);
        let (mut core, now) = fun_core(settings, &[(13, 12)]);
        // One bad answer refuses the whole change.
        let typed = format!("good\n{typed}");
        let expected = match typed.lines().count() {
            27 => refusal.replace("26", "27"),
            _ => refusal,
        };
        assert_eq!(submitted(&mut core, now, &typed), Err(expected), "{typed}");
        assert_eq!(shown_card(&asked_with_slash(&mut core, now)), "Alice, yes!");
    }
}

#[test]
fn the_form_takes_what_just_fits() {
    let answers: Vec<String> = (1..=25).map(|n| format!("no {n}")).collect();
    let discord_link = "join discord.gg/abc";
    let cases = [
        ("a".repeat(90), "a".repeat(90)),
        ("好".repeat(30), "好".repeat(30)),
        (["ez"; 22].join(" "), ["ez"; 22].join(" ")),
        (discord_link.into(), discord_link.into()),
        // The empty line and the copy do not count.
        (
            format!("{}\n\n no 1 ", answers.join("\n")),
            answers.join("|"),
        ),
    ];
    for (typed, stored) in cases {
        let (mut core, now) = fun_core(settings(), &[]);
        let actions = submitted(&mut core, now, &typed).unwrap();
        assert_eq!(saved(&actions), [Some(stored.as_str())], "{typed}");
    }
}

fn typed_answer() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => prop::sample::select(vec![
            ": ", " ", "<@5>", "🍕", "**bold**", "/gc", "§", ":", "ez", "ez ", "ezpz", "1.2.3.4",
            "123456789012345", "discord.gg/abc", "·", "https:", "//", "se", "cret", ".", "好",
        ])
        .prop_map(String::from),
        2 => "[a-z ]{1,30}",
        1 => "\\PC{1,8}",
        1 => any::<String>(),
    ];
    prop_oneof![
        3 => prop::collection::vec(piece, 1..8).prop_map(|pieces| pieces.concat()),
        1 => "[a-zé]{80,90}",
    ]
}

// A Discord name has up to 32 characters.
fn discord_name() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("Alice".to_string()),
        Just("🍕".repeat(32)),
        Just("W".repeat(32)),
        "(ez ){1,10}",
        "\\PC{1,32}",
    ]
    // No check of an answer reads the name, which can have these signs in any answer.
    .prop_map(|name| name.replace(['|', '·'], ""))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    // The second try has the whole first one before its ending.
    #[test]
    fn any_answer_that_the_form_takes_gives_one_safe_line_that_can_go_twice(
        typed in typed_answer(),
        name in discord_name(),
    ) {
        let filtered = settings().with_filtered_words(vec!["secret".into()]);
        let (mut core, now) =
            settled_core_with((filtered, knows_steve(), Box::new(|below: u32| below - 1) as Random));
        let Ok(actions) = submitted(&mut core, now, &typed) else {
            return Err(TestCaseError::reject("the form refused it"));
        };
        prop_assume!(matches!(saved(&actions)[..], [Some(_)]));

        let mut question = slash_with(GUILD_CHANNEL, "8ball", &["Will it drop?"]);
        if let Event::SlashCommand(slash) = &mut question {
            slash.author = user(&name);
        }
        let mut events = vec![(0, question)];
        events.extend((1..=8).map(|second| (second, Event::Tick)));
        let mut lines: Vec<String> = Vec::new();
        while !events.is_empty() {
            let (second, event) = events.remove(0);
            for action in sends(core.handle(event, now + Duration::from_secs(second))) {
                let Action::SendInGame(text) = action else {
                    unreachable!();
                };
                // Hypixel shows the relayed command, and calls the answer a repeat once.
                let shown = match lines.len() {
                    1 => line(REPEAT),
                    _ => echo(text.strip_prefix("gc ").expect("a line of guild chat")),
                };
                events.insert(0, (second + 1, shown));
                lines.push(text);
            }
        }
        let [_, first, second] = lines.as_slice() else {
            panic!("{lines:?}");
        };
        assert_safe(first);
        prop_assert!(!first.ends_with('…'), "{}", first);
        prop_assert!(second.len() <= 255, "{}", second);
        let ending = second.strip_prefix(first.as_str());
        prop_assert!(ending.is_some_and(|ending| ending.starts_with(" .")), "{}", second);
    }
}

// The options of !pick are a member's own text, which the bridge account repeats in the game and
// the bot repeats on Discord.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::fun::{fun_core, steve_types};
use super::interaction_answers::slash_with;
use super::links::PRIDGE_VECTORS;
use super::*;

// The answer after the relayed command.
fn answer_line(sent: &[Action]) -> String {
    let [_, Action::SendInGame(line)] = sent else {
        panic!("{sent:?}");
    };
    line.strip_prefix("gc ").expect(line).into()
}

fn typed(options: &str) -> Event {
    let mut asked = message(&format!("!pick {options}"));
    asked.names = MentionNames {
        users: [(5, "Bob: Jr".into())].into(),
        roles: [(6, "Raid, Team".into())].into(),
        channels: [(7, "general".into())].into(),
    };
    Event::DiscordMessage(Box::new(asked))
}

// The line that Alice's options after `!pick` bring into the game, and the bot's post of it, when
// the bridge picks the first of two.
fn picked_with_prefix(settings: Settings, options: &str) -> (String, String) {
    let (mut core, now) = fun_core(settings, &[(2, 0)]);
    let actions = core.handle(typed(options), now);
    let actions = shown_over_time(&mut core, actions, now);
    let post = actions.iter().find_map(|action| match action {
        Action::PostChat(ChatPost {
            lines: RelayedLines::Card(card),
            ..
        }) => Some(card.sections[1].clone()),
        _ => None,
    });
    let sent = sends(actions);
    (answer_line(&sent), post.expect("the bot's post"))
}

// The line and the text of the card for the slash command, when the bridge picks the first of two.
fn picked_with_slash(settings: Settings, options: &str) -> (String, String) {
    let (mut core, now) = fun_core(settings, &[(2, 0)]);
    let actions = core.handle(slash_with(GUILD_CHANNEL, "pick", &[options]), now);
    let Action::Respond {
        response: Response::Card(card),
        ..
    } = &actions[0]
    else {
        panic!("{actions:?}");
    };
    let text = card.sections[0].replace("**", "");
    let sent = sends_over_time(&mut core, actions, now);
    (answer_line(&sent), text)
}

#[test]
fn a_filtered_word_in_an_option_shows_nowhere() {
    let filtered = || settings().with_filtered_words(vec!["secret".into()]);
    let line = "Alice, I pick the [censored] boss.".to_string();
    assert_eq!(
        picked_with_prefix(filtered(), "the secret boss, Slayer"),
        (
            line.clone(),
            "**Alice**, I pick **the [censored] boss**.".into()
        )
    );
    assert_eq!(
        picked_with_slash(filtered(), "the secret boss, Slayer"),
        (line.clone(), line)
    );
    let filtered = settings().with_filtered_words(vec!["bags".into()]);
    assert_eq!(
        picked_with_prefix(filtered, "🫩, 🫩").0,
        "Alice, I pick :face_with_[censored]_under_eyes:."
    );
}

// Pridge reads a line with a colon and a space as a Discord message.
#[test]
fn an_option_loses_the_space_after_a_colon_in_the_game() {
    for (option, line, card) in [
        ("Boss: Necron", "Boss:Necron", "Boss: Necron"),
        ("Boss:  Necron", "Boss:Necron", "Boss: Necron"),
        ("Boss:\u{7} Necron", "Boss:Necron", "Boss: Necron"),
        ("Boss:§ Necron", "Boss:Necron", "Boss: Necron"),
        // The line shows an emoji by its name.
        ("🍕 party", ":pizza:party", "🍕 party"),
    ] {
        let options = format!("{option}, Slayer");
        assert_eq!(
            picked_with_slash(settings(), &options),
            (
                format!("Alice, I pick {line}."),
                format!("Alice, I pick {card}.")
            ),
            "{option}"
        );
        let (sent, _) = picked_with_prefix(settings(), &options);
        assert_eq!(sent, format!("Alice, I pick {line}."), "{option}");
    }
}

// No answer in the game has these signs, but the card shows the option as typed.
#[test]
fn an_option_loses_the_separator_signs_in_the_game() {
    let filtered = || settings().with_filtered_words(vec!["secret".into()]);
    for (option, line, card) in [
        ("Necron | Storm", "Necron Storm.", "Necron | Storm."),
        ("Necron·Storm", "Necron Storm.", "Necron·Storm."),
        ("|Necron|", "Necron.", "|Necron|."),
        ("Boss:|Necron", "Boss:Necron.", "Boss:|Necron."),
        ("Boss|: Necron", "Boss :Necron.", "Boss|: Necron."),
        // Without the sign, each would become a filtered word or a link.
        ("se|cret", "se cret.", "se|cret."),
        (
            "https:/·/evil.example",
            "https:/ /evil.example.",
            "https:/·/evil.example.",
        ),
        ("https:|//evil.example", "[link]", "https:|//evil.example."),
        // The sign is a part of the address.
        (
            "https://example.com/a·b",
            "[link]",
            "https://example.com/a·b",
        ),
    ] {
        let settings = filtered().with_link_encoder(LinkEncoder::Placeholder);
        let (sent, shown) = picked_with_slash(settings, &format!("{option}, Slayer"));
        assert_eq!(sent, format!("Alice, I pick {line}"), "{option}");
        let card = card.replace('|', "\\|");
        assert_eq!(shown, format!("Alice, I pick {card}"), "{option}");
    }
}

#[test]
fn an_option_of_only_separator_signs_is_no_option() {
    for options in [
        "|, Slayer, Dungeons",
        "Slayer | Dungeons",
        "·|·, Slayer, |, Dungeons",
    ] {
        let expected = "Alice, I pick Slayer.".to_string();
        assert_eq!(
            picked_with_slash(settings(), options),
            (expected.clone(), expected),
            "{options}"
        );
    }
}

#[test]
fn an_option_with_a_mention_names_it_and_pings_nobody() {
    for (option, name) in [
        ("<@5>", "@Bob:Jr"),
        ("<@&6>", "@Raid, Team"),
        ("<#7>", "#general"),
        ("<:pog:123>", ":pog:"),
        ("@everyone", "@everyone"),
    ] {
        let (sent, post) = picked_with_prefix(settings(), &format!("{option} Slayer"));
        assert_eq!(sent, format!("Alice, I pick {name}."), "{option}");
        let escaped = name.replace('@', "\\@");
        assert_eq!(
            post,
            format!("**Alice**, I pick **{escaped}**."),
            "{option}"
        );
    }
    // Discord gives no names with the text of a slash command, as its relayed line shows too.
    assert_eq!(
        picked_with_slash(settings(), "<@5> Slayer"),
        (
            "Alice, I pick @unknown.".into(),
            "Alice, I pick \\@unknown.".into()
        )
    );
}

#[test]
fn an_option_with_markdown_or_a_slash_is_only_text() {
    for (option, shown) in [
        ("**bold**", "\\*\\*bold\\*\\*"),
        ("/gc hi", "/gc hi"),
        ("`code`", "\\`code\\`"),
    ] {
        let options = format!("{option}, Slayer");
        let line = format!("Alice, I pick {option}.");
        let card = format!("Alice, I pick {shown}.");
        let post = format!("**Alice**, I pick **{shown}**.");
        assert_eq!(
            picked_with_slash(settings(), &options),
            (line.clone(), card)
        );
        assert_eq!(picked_with_prefix(settings(), &options), (line, post));
    }
}

// The bridge marks the bold parts of a line with this character.
#[test]
fn the_mark_of_a_bold_part_in_typed_text_changes_nothing() {
    for (options, picked) in [
        ("Alex:\u{FDD0} hi, Slayer", "Alex:hi"),
        ("a\u{FDD0}b, Slayer", "ab"),
        ("\u{FDD0}, Slayer, Dungeons", "Slayer"),
    ] {
        assert_eq!(
            picked_with_prefix(settings(), options),
            (
                format!("Alice, I pick {picked}."),
                format!("**Alice**, I pick **{picked}**.")
            )
        );
    }
    let (mut core, now) = fun_core(settings(), &[(2, 0)]);
    let actions = core.handle(discord("Ali\u{FDD0}ce", "!coinflip"), now);
    let actions = shown_over_time(&mut core, actions, now);
    let post = line_card_to(
        GUILD_CHANNEL,
        said_card("TIDEWATERRRRRRRR", GRAY, &["**Alice** flipped **heads**."]),
    );
    assert!(actions.contains(&post), "{actions:?}");
}

// Hypixel takes a link in chat for advertising. Where the encoded link does not fit into the line,
// its placeholder goes.
#[test]
fn a_link_in_an_option_goes_into_the_game_encoded() {
    let (url, encoded) = PRIDGE_VECTORS[0];
    let long = "https://example.com/5feceb66ffc86f38d952786c6d696c79c2dbc239dd4e91b46729d73a27fb57e96b86b273ff34fce1\
        9d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4bd4735e3a265e16eee03f59718b9b5d03\
        019c07d8b6c51f90"
        .to_string();
    for (option, line, card) in [
        (
            url.to_string(),
            format!("Alice, I pick [LINK]({encoded})"),
            format!("Alice, I pick {url}"),
        ),
        (
            format!("video: {url}"),
            format!("Alice, I pick video. [LINK]({encoded})"),
            format!("Alice, I pick video: {url}"),
        ),
        (
            format!("[docs]({url}) today"),
            format!("Alice, I pick [docs] today. [LINK]({encoded})"),
            format!("Alice, I pick [docs]({url}) today."),
        ),
        (
            long.clone(),
            "Alice, I pick [link]".into(),
            format!("Alice, I pick {long}"),
        ),
    ] {
        let options = format!("{option}, Slayer");
        let card = card.replace("[docs]", "\\[docs]");
        assert_eq!(
            picked_with_slash(settings(), &options),
            (line.clone(), card),
            "{option}"
        );
        let (sent, _) = picked_with_prefix(settings(), &options);
        assert_eq!(sent, line, "{option}");
    }
}

// What is left after a link leaves the option must not make a new one.
#[test]
fn no_link_comes_together_from_the_parts_of_an_option() {
    let encoder = settings().with_link_encoder(LinkEncoder::Placeholder);
    let options = "https: (https://example.com) //evil.example, Slayer";
    let (line, _) = picked_with_slash(encoder, options);
    assert_eq!(line, "Alice, I pick [link] [link]");
}

fn options() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just(", ".to_string()),
        Just(": ".to_string()),
        Just(" ".to_string()),
        prop::sample::select(vec![
            "https://example.com/a",
            "http://example.com",
            "<@5>",
            "🍕",
            "**bold**",
            "/gc",
            "\n",
            "§",
            ":",
            "ez",
            "1.2.3.4",
            "secret",
            "[LINK](x)",
            "|",
            "·",
            "https:",
            "//",
            "se",
            "cret",
        ])
        .prop_map(String::from),
        "[a-z ]{1,60}",
        any::<String>(),
    ];
    prop::collection::vec(piece, 0..12).prop_map(|pieces| pieces.concat())
}

pub(super) fn assert_safe(line: &str) {
    assert!(line.starts_with("gc "), "{line}");
    assert!(line.len() <= 255, "{line}");
    let bad = [": ", "http://", "https://", "§"];
    assert!(bad.iter().all(|bad| !line.contains(bad)), "{line}");
    let mut words = line.split(|c: char| !c.is_alphanumeric());
    assert!(words.all(|word| word != "secret"), "{line}");
    assert!(!line.contains(char::is_control), "{line:?}");
    // The code of a link can hold a sign that no other part of an answer has.
    let mut parts = line.split("[LINK](");
    let first = parts.next().into_iter();
    let texts = first.chain(parts.map(|part| part.split_once(')').map_or("", |(_, text)| text)));
    let signs = ['|', '·'];
    assert!(
        !texts.into_iter().any(|text| text.contains(signs)),
        "{line}"
    );
    assert!(!line.ends_with("I pick"), "{line}");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_options_give_at_most_one_safe_line(options in options()) {
        // The relayed command, which needs up to four lines, goes before the answer.
        let answers = |event: Event, relayed: bool| {
            let filtered = settings().with_filtered_words(vec!["secret".into()]);
            let (mut core, now) = settled_core_with((filtered, knows_steve()));
            let actions = core.handle(event, now);
            let sent = echoed_parts(&mut core, actions, now);
            let is_relayed = |action: &Action| {
                matches!(action, Action::SendInGame(line) if line.starts_with("gc Alice: ")
                    || line.starts_with("gc ➩"))
            };
            let answers: Vec<Action> = sent
                .into_iter()
                .filter(|action| !(relayed && is_relayed(action)))
                .collect();
            assert!(answers.len() <= 1, "{answers:?}");
            for answer in &answers {
                let Action::SendInGame(line) = answer else {
                    panic!("{answer:?}");
                };
                assert_safe(line);
            }
            answers.len()
        };
        answers(steve_types(&format!("!pick {options}")), false);
        prop_assert_eq!(answers(typed(&options), true), 1);
        prop_assert_eq!(answers(slash_with(GUILD_CHANNEL, "pick", &[&options]), true), 1);
    }
}

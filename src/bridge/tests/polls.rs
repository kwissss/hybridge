use super::*;

#[test]
fn a_poll_shows_its_question() {
    let cases = [
        ("alone", "", "Which day?", "Alice: [poll: Which day?]"),
        (
            "after the text",
            "vote please",
            "Which day?",
            "Alice: vote please [poll: Which day?]",
        ),
        (
            "an emoji",
            "",
            "Raid 🔥 today?",
            "Alice: [poll: Raid :fire: today?]",
        ),
        (
            "a link at the end",
            "",
            "Do we do https://example.com/a",
            "Alice: [poll: Do we do] [link]",
        ),
        (
            "a link after one in the text",
            "https://example.com/cat.png",
            "Is <https://example.com/a> good?",
            "Alice: [poll: Is good?] [image] [link]",
        ),
        (
            "only a link",
            "",
            "https://example.com",
            "Alice: [poll] [link]",
        ),
        ("without a question", "", "", "Alice: [poll]"),
        ("with only spaces", "hi", " \n", "Alice: hi [poll]"),
    ];
    for (name, content, question, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            poll: Some(question.into()),
            ..message(content)
        }));
        assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
    }
}

#[test]
fn filtered_words_are_censored_in_the_question_of_a_poll() {
    let (mut core, now) = connected_core_with(settings().with_filtered_words(vec!["bad".into()]));
    let event = Event::DiscordMessage(Box::new(DiscordMessage {
        poll: Some("Is this a Bad idea?".into()),
        ..message("")
    }));
    assert_eq!(
        core.handle(event, now),
        [
            censored(1000, "🤐"),
            gc("Alice: [poll: Is this a [censored] idea?]")
        ]
    );
}

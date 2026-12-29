use super::*;

const NAME: &str = "commands.8ball_answers";
const VARIABLE: &str = "HYBRIDGE__COMMANDS__8BALL_ANSWERS";

fn resolved(variable: Option<&str>, stored: Option<&str>) -> Result<Config, Vec<ConfigError>> {
    let env = [Some(TOKEN), variable.map(|text| (VARIABLE, text))];
    let stored: Vec<(String, String)> = (stored.iter())
        .map(|text| (NAME.to_string(), text.to_string()))
        .collect();
    resolve(
        (env.into_iter().flatten())
            .map(|(name, text)| (OsString::from(name), OsString::from(text))),
        &stored,
        |_| unreachable!(),
    )
}

#[test]
fn the_answers_have_a_sign_between_them_that_no_answer_holds() {
    for (variable, stored, expected) in [
        (None, None, ("none", Source::Default)),
        (
            None,
            Some("ask Bob, he knows|yes!"),
            ("ask Bob, he knows|yes!", Source::Discord),
        ),
        // An empty answer and a copy go.
        (
            Some("yes, sure| no |maybe.||no|No"),
            Some("yes!"),
            ("yes, sure|no|maybe.|No", env_source(VARIABLE)),
        ),
        (Some("one\ntwo"), None, ("one|two", env_source(VARIABLE))),
        (Some(""), Some("yes!"), ("none", env_source(VARIABLE))),
    ] {
        let config = resolved(variable, stored).unwrap();
        let (value, source) = config.setting(Key::EightBallAnswers);
        assert_eq!((value.show().as_str(), source.clone()), expected);
        assert_eq!(config.unreadable, []);
    }
}

#[test]
fn an_answer_that_the_game_cannot_take_stops_the_start_only_from_the_variable() {
    let many = (1..=26).map(|n| format!("no {n}")).collect::<Vec<_>>();
    for text in [
        "yes|see https://example.com".to_string(),
        "a".repeat(91),
        many.join("|"),
        "yes|§".into(),
        // 46 letters of 2 bytes.
        "é".repeat(46),
    ] {
        assert_eq!(
            resolved(Some(&text), None).unwrap_err(),
            [ConfigError::Invalid {
                source: env_source(VARIABLE),
                expected: "at most 25 answers with | between them, each without a link, with \
                           something that shows in the game, and with at most 90 letters, where \
                           letters such as é, and emojis, count as more than one",
            }],
            "{text}"
        );
        let config = resolved(None, Some(&text)).unwrap();
        let (value, source) = config.setting(Key::EightBallAnswers);
        assert_eq!((value.show().as_str(), source), ("none", &Source::Default));
        assert_eq!(config.unreadable, [(NAME.to_string(), text)]);
    }
    let fits = many[..25].join("|");
    let config = resolved(Some(&fits), None).unwrap();
    assert_eq!(config.setting(Key::EightBallAnswers).0.show(), fits);
}

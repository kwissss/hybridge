use std::fmt;

// Text that the bridge did not write: a name, a guild's name, a guild rank, a reply from Hypixel,
// what a member typed, or a line for the game that Discord shows too. Discord text, such as a
// card, a page, or an audit entry, takes it through `Display`, which escapes what Discord would
// format. Plain text takes `plain`: a webhook's username, a menu label, a form, a nickname, a line
// in the game, a sort, a match, and a code span, where Discord shows an escape as typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OutsideText(String);

impl OutsideText {
    pub(super) fn plain(&self) -> &str {
        &self.0
    }
}

impl From<&str> for OutsideText {
    fn from(text: &str) -> Self {
        Self(text.into())
    }
}

impl From<&String> for OutsideText {
    fn from(text: &String) -> Self {
        Self(text.clone())
    }
}

impl From<String> for OutsideText {
    fn from(text: String) -> Self {
        Self(text)
    }
}

// Markdown, a mention, and a masked link show as typed. Outside text goes in the middle of a
// line, so the Markdown that only starts a line needs no escape. Only a `[` whose bracket closes
// right before a `(` can open a masked link, so a rank in brackets, as Hypixel writes
// "[VIP] Steve", stays as it is.
impl fmt::Display for OutsideText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = String::with_capacity(self.0.len());
        for (at, character) in self.0.char_indices() {
            let link = character == '['
                && (self.0[at..].find(']'))
                    .is_some_and(|close| self.0[at + close..].starts_with("]("));
            if link || matches!(character, '\\' | '*' | '_' | '~' | '`' | '|' | '<' | '@') {
                shown.push('\\');
            }
            shown.push(character);
        }
        formatter.write_str(&shown)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::test_runner::FileFailurePersistence;

    use super::OutsideText;

    const MARKUP: &str = "\\*_~`|<@";

    // Discord shows a backslash before ASCII punctuation as nothing, and the punctuation as typed.
    // Each shown character comes with whether a backslash escaped it.
    fn shown(text: &str) -> Vec<(char, bool)> {
        let mut shown = Vec::new();
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            match characters.peek() {
                Some(&next) if character == '\\' && next.is_ascii_punctuation() => {
                    shown.push((next, true));
                    characters.next();
                }
                _ => shown.push((character, false)),
            }
        }
        shown
    }

    // Text in the shape of names, ranks, and replies, with the characters that Discord formats.
    fn outside_text() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            Just("[VIP] ".to_string()),
            Just("](".to_string()),
            Just("[".to_string()),
            Just("](https://example.com)".to_string()),
            Just("\\".to_string()),
            "[\\\\*_~`|<@#>\\-\\[\\]() a-z]{1,4}",
            any::<String>(),
        ];
        prop::collection::vec(piece, 0..8).prop_map(|pieces| pieces.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            cases: 256,
            ..ProptestConfig::with_failure_persistence(
                FileFailurePersistence::WithSource("proptest-regressions"),
            )
        })]

        #[test]
        fn escaped_text_shows_as_typed(text in outside_text()) {
            let escaped = OutsideText::from(&text).to_string();
            let typed: String = shown(&escaped).into_iter().map(|(character, _)| character).collect();
            prop_assert_eq!(typed, text);
        }

        #[test]
        fn escaped_text_has_no_markup_and_no_masked_link(text in outside_text()) {
            let shown = shown(&OutsideText::from(&text).to_string());
            for (at, &(character, escaped)) in shown.iter().enumerate() {
                if escaped {
                    continue;
                }
                prop_assert!(!MARKUP.contains(character), "{character} in {text:?}");
                if character == '[' {
                    let close = shown[at..].iter().position(|&(shown, _)| shown == ']');
                    let link = close.is_some_and(|close| {
                        shown.get(at + close + 1).is_some_and(|&(next, _)| next == '(')
                    });
                    prop_assert!(!link, "a masked link in {text:?}");
                }
            }
        }
    }
}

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

// Markdown, a mention, and a masked link show as typed. A heading, subtext, a quote, or a list
// starts a line, also after spaces, as a nested list does, and only when a space follows its
// marker. So at the start of the text and after each newline, the first character of such a marker
// is escaped, or the dot after a number, and a version such as 0.28.0.12 or a word such as -test
// stays as it is. Only a `[` with a `](` anywhere after it can open a masked link, whose text can
// hold more brackets. So a rank in brackets, as Hypixel writes "[VIP] Steve", stays as it is.
impl fmt::Display for OutsideText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = String::with_capacity(self.0.len());
        let mut line_start = true;
        let mut marker_at = None;
        for (at, character) in self.0.char_indices() {
            if line_start && !character.is_whitespace() {
                marker_at = line_marker(&self.0[at..]).map(|offset| at + offset);
            }
            let link = character == '[' && self.0[at..].contains("](");
            if link
                || marker_at == Some(at)
                || matches!(character, '\\' | '*' | '_' | '~' | '`' | '|' | '<' | '@')
            {
                shown.push('\\');
            }
            shown.push(character);
            line_start = character.is_whitespace() && (line_start || character == '\n');
        }
        formatter.write_str(&shown)
    }
}

const LINE_MARKERS: [&str; 9] = ["# ", "## ", "### ", "-# ", "> ", ">>> ", "- ", "* ", "+ "];

// Where the character to escape sits in a line that starts with a marker: the marker's first
// character, or the dot after a number.
fn line_marker(line: &str) -> Option<usize> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        return line[digits..].starts_with(". ").then_some(digits);
    }
    LINE_MARKERS
        .iter()
        .any(|marker| line.starts_with(marker))
        .then_some(0)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use proptest::test_runner::FileFailurePersistence;

    use super::OutsideText;

    const MARKUP: &str = "\\*_~`|<@";
    // A heading, subtext, a quote, or a list, which Discord formats only at the start of a line and
    // only with a space after it.
    const LINE_MARKUP: [&str; 9] = ["# ", "## ", "### ", "-# ", "> ", ">>> ", "- ", "* ", "+ "];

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
            1 => Just("[VIP] ".to_string()),
            1 => Just("](".to_string()),
            1 => Just("[".to_string()),
            1 => Just("](https://example.com)".to_string()),
            1 => Just("\\".to_string()),
            1 => Just("\n".to_string()),
            4 => prop::sample::select(&LINE_MARKUP[..]).prop_map(String::from),
            1 => "(####|>>|[0-9]{1,3}\\.) ".prop_map(String::from),
            1 => "[\\\\*_~`|<@#>+.\\-\\[\\]() a-z0-9\n]{1,4}",
            1 => any::<String>(),
        ];
        prop::collection::vec(piece, 0..8).prop_map(|pieces| pieces.concat())
    }

    // Markdown that only starts a line shows as typed at the start of the text and of each line,
    // also after spaces, which start a nested list.
    #[test]
    fn markup_that_starts_a_line_shows_as_typed() {
        let rows = [
            ("# Heading", "\\# Heading"),
            ("### Heading", "\\### Heading"),
            ("-# Subtext", "\\-# Subtext"),
            ("> Quote", "\\> Quote"),
            (">>> Quote", "\\>>> Quote"),
            ("- Item", "\\- Item"),
            ("+ Item", "\\+ Item"),
            ("* Item", "\\* Item"),
            ("1. Item", "1\\. Item"),
            ("12. Item", "12\\. Item"),
            ("## Heading", "\\## Heading"),
            ("#### Four", "#### Four"),
            ("0.28.0.12", "0.28.0.12"),
            ("-test", "-test"),
            ("#tag", "#tag"),
            (">quote", ">quote"),
            ("1.Item", "1.Item"),
            ("-\n# Two", "-\n\\# Two"),
            ("  - Item", "  \\- Item"),
            ("One\n# Two", "One\n\\# Two"),
            ("One\n> Two\n3. Three", "One\n\\> Two\n3\\. Three"),
            ("Top # Dog - > + 1. Pack", "Top # Dog - > + 1. Pack"),
        ];
        for (text, escaped) in rows {
            assert_eq!(OutsideText::from(text).to_string(), escaped, "{text:?}");
        }
    }

    #[test]
    fn a_masked_link_shows_as_typed_and_a_rank_stays_as_it_is() {
        let rows = [
            ("[a](https://example.com)", "\\[a](https://example.com)"),
            (
                "[[a]](https://example.com)",
                "\\[\\[a]](https://example.com)",
            ),
            (
                "[a [b] c](https://example.com)",
                "\\[a \\[b] c](https://example.com)",
            ),
            ("[VIP] Steve (away)", "[VIP] Steve (away)"),
        ];
        for (text, escaped) in rows {
            assert_eq!(OutsideText::from(text).to_string(), escaped, "{text:?}");
        }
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
                    let link = (shown[at..].windows(2))
                        .any(|pair| matches!(pair, [(']', _), ('(', _)]));
                    prop_assert!(!link, "a masked link in {text:?}");
                }
            }
            for line in shown.split(|&(character, escaped)| character == '\n' && !escaped) {
                let indent = line.iter().take_while(|(character, _)| character.is_whitespace());
                let line = &line[indent.count()..];
                let typed: String = line.iter().map(|&(character, _)| character).collect();
                let marker = match typed.chars().take_while(char::is_ascii_digit).count() {
                    0 => LINE_MARKUP.iter().any(|marker| typed.starts_with(marker)).then_some(0),
                    digits => typed[digits..].starts_with(". ").then_some(digits),
                };
                prop_assert!(
                    marker.is_none_or(|at| line[at].1),
                    "a line starts with markup in {text:?}"
                );
            }
        }
    }
}

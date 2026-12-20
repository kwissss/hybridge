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

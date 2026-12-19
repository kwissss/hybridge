use std::fmt;

use super::cards::escaped;

// Discord text, such as a card or an audit entry, shows the name through `Display`, which escapes
// the Markdown in it. Plain text, such as a webhook's username, a menu label, a form, a nickname,
// a line in the game, a sort, or a match, takes `plain`.
#[derive(Clone, Debug)]
pub(super) struct ShownName(String);

impl ShownName {
    pub(super) fn new(name: &str) -> Self {
        Self(name.to_string())
    }

    pub(super) fn plain(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ShownName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&escaped(&self.0))
    }
}

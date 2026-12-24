use std::fmt;

use super::discord_text::OutsideText;

// A name from the player directory is outside text, which shows escaped through `Display`.
#[derive(Clone, Debug)]
pub(super) struct ShownName(OutsideText);

impl ShownName {
    pub(super) fn new(name: &str) -> Self {
        Self(name.into())
    }

    pub(super) fn plain(&self) -> &str {
        self.0.plain()
    }

    pub(super) fn sort_key(&self) -> String {
        self.plain().to_ascii_lowercase()
    }
}

impl fmt::Display for ShownName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

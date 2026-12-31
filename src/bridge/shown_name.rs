use std::fmt;

use super::bold::bold;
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

    // In bold, for a line in the game that has a number right after the name. With a name of
    // digits, the numbers side by side would look like an IP address.
    pub(super) fn before_number(&self) -> String {
        let digits = self.plain().bytes().all(|byte| byte.is_ascii_digit());
        let at = if digits { " at" } else { "" };
        format!("{}{at}", bold(self.plain()))
    }
}

impl fmt::Display for ShownName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

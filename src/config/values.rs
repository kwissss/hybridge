use std::num::NonZeroU64;

use reqwest::Url;

pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[hidden]")
    }
}

// How long the player history keeps what it holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerHistoryKeep {
    Days(u32),
    Forever,
}

// A value as an admin writes it in the config, with secrets hidden.
pub(super) trait Show {
    fn show(&self) -> String;
}

impl Show for Secret {
    fn show(&self) -> String {
        "[hidden]".into()
    }
}

impl Show for bool {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for u16 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for u32 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for PlayerHistoryKeep {
    fn show(&self) -> String {
        match self {
            PlayerHistoryKeep::Days(days) => format!("{days}d"),
            PlayerHistoryKeep::Forever => "forever".into(),
        }
    }
}

impl Show for NonZeroU64 {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl Show for Vec<NonZeroU64> {
    fn show(&self) -> String {
        if self.is_empty() {
            return "none".into();
        }
        let ids: Vec<String> = self.iter().map(ToString::to_string).collect();
        ids.join(", ")
    }
}

impl Show for Url {
    fn show(&self) -> String {
        self.to_string()
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        self.as_ref().map_or_else(|| "none".into(), Show::show)
    }
}

pub(crate) trait Value: Sized {
    const EXPECTED: &'static str;
    // A secret's text stays out of the log.
    const SECRET: bool = false;
    fn parse(text: &str) -> Option<Self>;
}

impl Value for Secret {
    const EXPECTED: &'static str =
        "a string that is not empty and has no line break or other control character";
    const SECRET: bool = true;
    // A Kubernetes Secret made from a text file often ends with a line break, and an HTTP header
    // can't hold one.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty() && !text.contains(char::is_control)).then(|| Secret(text.into()))
    }
}

impl Value for bool {
    const EXPECTED: &'static str = "true or false";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Value for u16 {
    const EXPECTED: &'static str = "a port number from 1 to 65535";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok().filter(|&port| port != 0)
    }
}

impl Value for u32 {
    const EXPECTED: &'static str = "a whole number, 0 or more";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Value for PlayerHistoryKeep {
    const EXPECTED: &'static str = "a number of days, 7 or more, such as 30d, or forever";
    fn parse(text: &str) -> Option<Self> {
        if text == "forever" {
            return Some(PlayerHistoryKeep::Forever);
        }
        let days = text.strip_suffix('d')?;
        // The parse of a number also takes a plus sign.
        (days.bytes().all(|digit| digit.is_ascii_digit()))
            .then(|| days.parse().ok())
            .flatten()
            .filter(|&days| days >= 7)
            .map(PlayerHistoryKeep::Days)
    }
}

impl Value for Url {
    const EXPECTED: &'static str = "an http or https URL";
    fn parse(text: &str) -> Option<Self> {
        Url::parse(text)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
    }
}

impl Value for NonZeroU64 {
    const EXPECTED: &'static str = "a Discord ID";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Value for Vec<NonZeroU64> {
    const EXPECTED: &'static str = "a list of Discord user IDs";
    fn parse(text: &str) -> Option<Self> {
        text.split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| id.parse().ok())
            .collect()
    }
}

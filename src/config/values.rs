use std::num::NonZeroU64;

use crate::bridge::LinkEncoder;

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

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        self.as_ref().map_or_else(|| "none".into(), Show::show)
    }
}

pub(crate) trait Value: Sized {
    const EXPECTED: &'static str;
    fn parse(text: &str) -> Option<Self>;
}

impl Value for Vec<NonZeroU64> {
    const EXPECTED: &'static str = "a list of Discord role IDs";
    fn parse(text: &str) -> Option<Self> {
        text.split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(|id| id.parse().ok())
            .collect()
    }
}

impl Value for String {
    const EXPECTED: &'static str = "a string that is not empty";
    fn parse(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| text.to_string())
    }
}

impl Value for Secret {
    const EXPECTED: &'static str = String::EXPECTED;
    fn parse(text: &str) -> Option<Self> {
        String::parse(text).map(Secret)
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

impl Value for NonZeroU64 {
    const EXPECTED: &'static str = "a Discord channel ID";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Value for LinkEncoder {
    const EXPECTED: &'static str = "pridge or none";
    fn parse(text: &str) -> Option<Self> {
        match text {
            "pridge" => Some(LinkEncoder::Pridge),
            "none" => Some(LinkEncoder::Placeholder),
            _ => None,
        }
    }
}

impl Value for Vec<String> {
    const EXPECTED: &'static str = "a list of words";
    fn parse(text: &str) -> Option<Self> {
        Some(
            text.split(',')
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .map(String::from)
                .collect(),
        )
    }
}

// A Discord role for each guild rank. In a variable: Officer=123,Member=456.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RankRoles(pub Vec<(String, NonZeroU64)>);

impl Value for RankRoles {
    const EXPECTED: &'static str = "rank names with role IDs, such as Officer=123,Member=456";
    fn parse(text: &str) -> Option<Self> {
        text.split(',')
            .map(str::trim)
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (rank, role) = pair.split_once('=')?;
                Some((rank.trim().to_string(), role.trim().parse().ok()?))
            })
            .collect::<Option<Vec<_>>>()
            .map(RankRoles)
    }
}

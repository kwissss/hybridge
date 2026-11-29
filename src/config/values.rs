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

// A value as an operator writes it in the configuration, with secrets hidden.
pub(super) trait Show {
    fn show(&self) -> String;
}

impl Show for Secret {
    fn show(&self) -> String {
        "[hidden]".into()
    }
}

impl Show for LinkEncoder {
    fn show(&self) -> String {
        match self {
            LinkEncoder::Pridge => "pridge",
            LinkEncoder::Placeholder => "none",
        }
        .into()
    }
}

impl Show for NonZeroU64 {
    fn show(&self) -> String {
        self.to_string()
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

impl Show for String {
    fn show(&self) -> String {
        self.clone()
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> String {
        self.as_ref().map_or_else(|| "none".into(), Show::show)
    }
}

impl<T: Show> Show for Vec<T> {
    fn show(&self) -> String {
        if self.is_empty() {
            return "none".into();
        }
        self.iter().map(Show::show).collect::<Vec<_>>().join(", ")
    }
}

pub(super) trait Value: Sized {
    const EXPECTED: &'static str;
    fn parse(text: &str) -> Option<Self>;
    fn from_toml(value: &toml::Value) -> Option<Self>;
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
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value
            .as_array()?
            .iter()
            .map(NonZeroU64::from_toml)
            .collect()
    }
}

impl Value for String {
    const EXPECTED: &'static str = "a string that is not empty";
    fn parse(text: &str) -> Option<Self> {
        (!text.is_empty()).then(|| text.to_string())
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
    }
}

impl Value for Secret {
    const EXPECTED: &'static str = String::EXPECTED;
    fn parse(text: &str) -> Option<Self> {
        String::parse(text).map(Secret)
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
    }
}

impl Value for bool {
    const EXPECTED: &'static str = "true or false";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value.as_bool()
    }
}

impl Value for u16 {
    const EXPECTED: &'static str = "a port number from 1 to 65535";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok().filter(|&port| port != 0)
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        u16::try_from(value.as_integer()?)
            .ok()
            .filter(|&port| port != 0)
    }
}

impl Value for NonZeroU64 {
    const EXPECTED: &'static str = "a Discord channel ID";
    fn parse(text: &str) -> Option<Self> {
        text.parse().ok()
    }
    fn from_toml(value: &toml::Value) -> Option<Self> {
        NonZeroU64::new(u64::try_from(value.as_integer()?).ok()?)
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
    fn from_toml(value: &toml::Value) -> Option<Self> {
        Self::parse(value.as_str()?)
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
    fn from_toml(value: &toml::Value) -> Option<Self> {
        value
            .as_array()?
            .iter()
            .map(|word| word.as_str().map(String::from))
            .collect()
    }
}

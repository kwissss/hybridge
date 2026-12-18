use std::num::NonZeroU64;
use std::time::Duration;

use super::answer_style::{duration, thousands};
use super::{ChatStyle, LinkEncoder, LoginNotices, durations, joining};

// A setting's value by its kind. Each kind reads and writes its text in one way, for the
// variables, the store, and the forms alike.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Channel(Option<NonZeroU64>),
    // Without a channel of its own, the guild chat channel.
    ChannelOrGuild(Option<NonZeroU64>),
    Role(Option<NonZeroU64>),
    Roles(Vec<NonZeroU64>),
    Ranks(Vec<(String, NonZeroU64)>),
    Flag(bool),
    Prefix(String),
    Links(LinkEncoder),
    Logins(LoginNotices),
    Style(ChatStyle),
    // Shown only as a count.
    Words(Vec<String>),
    RankList(Vec<String>),
    Level(u16),
    // A line for the game, with a placeholder such as {player}.
    Template(String),
    Duration(Duration),
    // None is off.
    Limit(Option<u16>),
    // A stay condition's number of days. None is off.
    Condition(Option<u32>),
    // The stay condition's guild experience. None is off.
    Experience(Option<u32>),
}

// The kind of a setting's value, which says how its text reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingKind {
    Channel,
    ChannelOrGuild,
    Role,
    Roles,
    Ranks,
    Flag,
    Prefix,
    Links,
    Logins,
    Style,
    Words,
    RankList,
    Level,
    Template,
    Duration,
    Limit,
    Condition,
    Experience,
}

const PREFIX: &str = "Write the prefix as 1 to 5 characters without spaces.";
const LEVEL: &str = "Write the level as a whole number, such as 100.";
const LIMIT: &str = "Write the limit as a whole number, such as 10, or off.";
const CONDITION: &str = "Write a whole number above 0, such as 30, or off.";

// Each chat style with its text in the store and its name on the panel.
const STYLES: [(ChatStyle, &str, &str); 4] = [
    (ChatStyle::Embed, "embed", "embed"),
    (ChatStyle::Card, "card", "card"),
    (ChatStyle::PlayerCard, "player_card", "card as the player"),
    (ChatStyle::Player, "player", "text as the player"),
];

fn style_text(style: ChatStyle) -> (ChatStyle, &'static str, &'static str) {
    STYLES
        .into_iter()
        .find(|(each, _, _)| *each == style)
        .expect("each style has a row")
}

fn id(text: &str) -> Option<NonZeroU64> {
    text.parse().ok()
}

fn list(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

fn off_or<T>(text: &str, number: impl Fn(&str) -> Option<T>) -> Option<Option<T>> {
    if text.eq_ignore_ascii_case("off") {
        Some(None)
    } else {
        number(text).map(Some)
    }
}

fn above_zero(text: &str) -> Option<u32> {
    text.parse().ok().filter(|number| *number > 0)
}

impl SettingKind {
    // A value of this kind from the text of a variable, the store, or a form, or what the form
    // says about text that it cannot read.
    pub fn parse(self, text: &str) -> Result<SettingValue, String> {
        let text = text.trim();
        let value = match self {
            SettingKind::Channel => id(text).map(|id| SettingValue::Channel(Some(id))),
            SettingKind::ChannelOrGuild => {
                id(text).map(|id| SettingValue::ChannelOrGuild(Some(id)))
            }
            SettingKind::Role => id(text).map(|id| SettingValue::Role(Some(id))),
            SettingKind::Roles => text
                .split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(id)
                .collect::<Option<_>>()
                .map(SettingValue::Roles),
            SettingKind::Ranks => list(text)
                .into_iter()
                .map(|pair| {
                    let (rank, role) = pair.split_once('=')?;
                    Some((rank.trim().to_string(), id(role.trim())?))
                })
                .collect::<Option<_>>()
                .map(SettingValue::Ranks),
            SettingKind::Flag => text.parse().ok().map(SettingValue::Flag),
            SettingKind::Prefix => {
                if text.is_empty() || text.len() > 5 || text.contains(char::is_whitespace) {
                    return Err(PREFIX.into());
                }
                Some(SettingValue::Prefix(text.into()))
            }
            SettingKind::Links => match text {
                "pridge" => Some(SettingValue::Links(LinkEncoder::Pridge)),
                "none" => Some(SettingValue::Links(LinkEncoder::Placeholder)),
                _ => None,
            },
            SettingKind::Logins => match text {
                "on" => Some(SettingValue::Logins(LoginNotices::On)),
                "off" => Some(SettingValue::Logins(LoginNotices::Off)),
                "latest" => Some(SettingValue::Logins(LoginNotices::Latest)),
                _ => None,
            },
            SettingKind::Style => STYLES
                .iter()
                .find(|(_, name, _)| *name == text)
                .map(|&(style, _, _)| SettingValue::Style(style)),
            SettingKind::Words => Some(SettingValue::Words(list(text))),
            SettingKind::RankList => Some(SettingValue::RankList(list(text))),
            SettingKind::Level => {
                return text
                    .parse()
                    .map(SettingValue::Level)
                    .map_err(|_| LEVEL.into());
            }
            SettingKind::Template => {
                return joining::welcome_template(text, &[]).map(SettingValue::Template);
            }
            SettingKind::Duration => {
                return durations::parse(text)
                    .map(SettingValue::Duration)
                    .ok_or_else(|| durations::UNREADABLE.into());
            }
            SettingKind::Limit => {
                return off_or(text, |number| number.parse().ok())
                    .map(SettingValue::Limit)
                    .ok_or_else(|| LIMIT.into());
            }
            SettingKind::Condition => {
                return off_or(text, above_zero)
                    .map(SettingValue::Condition)
                    .ok_or_else(|| CONDITION.into());
            }
            SettingKind::Experience => {
                return off_or(text, above_zero)
                    .map(SettingValue::Experience)
                    .ok_or_else(|| CONDITION.into());
            }
        };
        value.ok_or_else(|| self.expected().into())
    }

    // What a variable of this kind must hold, for the error at start.
    pub fn expected(self) -> &'static str {
        match self {
            SettingKind::Channel | SettingKind::ChannelOrGuild => "a Discord channel ID",
            SettingKind::Role => "a Discord role ID",
            SettingKind::Roles => "a list of Discord role IDs",
            SettingKind::Ranks => "rank names with role IDs, such as Officer=123,Member=456",
            SettingKind::Flag => "true or false",
            SettingKind::Prefix => "1 to 5 characters without spaces, such as !",
            SettingKind::Links => "pridge or none",
            SettingKind::Logins => "on, off, or latest",
            SettingKind::Style => "embed, card, player_card, or player",
            SettingKind::Words | SettingKind::RankList => "a list of words",
            SettingKind::Level => "a SkyBlock level, such as 100, or 0 for none",
            SettingKind::Template => "a welcome message that fits one line of guild chat",
            SettingKind::Duration => "a duration, such as 30d or 2 weeks",
            SettingKind::Limit => "a number a day, such as 10, or off",
            SettingKind::Condition | SettingKind::Experience => {
                "a whole number above 0, such as 30, or off"
            }
        }
    }
}

impl SettingValue {
    // The text in the store, which parse reads back.
    pub(super) fn encode(&self) -> String {
        let join = |parts: Vec<String>| parts.join(",");
        match self {
            SettingValue::Channel(id)
            | SettingValue::ChannelOrGuild(id)
            | SettingValue::Role(id) => id.map(|id| id.to_string()).unwrap_or_default(),
            SettingValue::Roles(ids) => join(ids.iter().map(ToString::to_string).collect()),
            SettingValue::Ranks(ranks) => join(
                ranks
                    .iter()
                    .map(|(rank, role)| format!("{rank}={role}"))
                    .collect(),
            ),
            SettingValue::Flag(on) => on.to_string(),
            SettingValue::Prefix(text) | SettingValue::Template(text) => text.clone(),
            SettingValue::Links(LinkEncoder::Pridge) => "pridge".into(),
            SettingValue::Links(LinkEncoder::Placeholder) => "none".into(),
            SettingValue::Logins(LoginNotices::On) => "on".into(),
            SettingValue::Logins(LoginNotices::Off) => "off".into(),
            SettingValue::Logins(LoginNotices::Latest) => "latest".into(),
            SettingValue::Style(style) => style_text(*style).1.into(),
            SettingValue::Words(words) | SettingValue::RankList(words) => words.join(","),
            SettingValue::Level(level) => level.to_string(),
            SettingValue::Duration(length) => durations::hypixel(*length),
            SettingValue::Limit(Some(most)) => most.to_string(),
            SettingValue::Limit(None)
            | SettingValue::Condition(None)
            | SettingValue::Experience(None) => "off".into(),
            SettingValue::Condition(Some(number)) | SettingValue::Experience(Some(number)) => {
                number.to_string()
            }
        }
    }

    // The text in a form, which parse reads back.
    pub(super) fn form_text(&self) -> String {
        match self {
            SettingValue::Words(words) | SettingValue::RankList(words) => words.join("\n"),
            _ => self.encode(),
        }
    }

    // As the start log shows the value, the way an admin writes it in a variable.
    pub fn show(&self) -> String {
        let text = match self {
            SettingValue::Roles(ids) => ids
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            SettingValue::Words(words) | SettingValue::RankList(words) => words.join(", "),
            _ => self.encode(),
        };
        if text.is_empty() { "none".into() } else { text }
    }

    // The value as the panel, the audit entry, and the change history show it.
    pub fn describe(&self) -> String {
        let list = |parts: Vec<String>| {
            if parts.is_empty() {
                "none".into()
            } else {
                parts.join(", ")
            }
        };
        match self {
            SettingValue::ChannelOrGuild(None) => "the guild chat channel".into(),
            SettingValue::Channel(None) | SettingValue::Role(None) => "none".into(),
            SettingValue::Channel(Some(id)) | SettingValue::ChannelOrGuild(Some(id)) => {
                format!("<#{id}>")
            }
            SettingValue::Role(Some(id)) => format!("<@&{id}>"),
            SettingValue::Roles(ids) => list(ids.iter().map(|id| format!("<@&{id}>")).collect()),
            SettingValue::Ranks(ranks) => list(
                ranks
                    .iter()
                    .map(|(rank, role)| format!("{rank} <@&{role}>"))
                    .collect(),
            ),
            SettingValue::Flag(on) => if *on { "on" } else { "off" }.into(),
            SettingValue::Prefix(text) | SettingValue::Template(text) => format!("`{text}`"),
            SettingValue::Links(LinkEncoder::Pridge) => "Pridge".into(),
            SettingValue::Links(LinkEncoder::Placeholder) => "[link] and [image]".into(),
            SettingValue::Logins(LoginNotices::On) => "all".into(),
            SettingValue::Logins(LoginNotices::Off) => "off".into(),
            SettingValue::Logins(LoginNotices::Latest) => "latest only".into(),
            SettingValue::Style(style) => style_text(*style).2.into(),
            SettingValue::Words(words) => format!("{} words", words.len()),
            SettingValue::RankList(ranks) => list(ranks.clone()),
            SettingValue::Level(0) => "none".into(),
            SettingValue::Level(level) => level.to_string(),
            SettingValue::Duration(length) => duration(*length),
            SettingValue::Limit(Some(most)) => format!("{most} a day"),
            SettingValue::Limit(None)
            | SettingValue::Condition(None)
            | SettingValue::Experience(None) => "off".into(),
            SettingValue::Experience(Some(amount)) => thousands(u64::from(*amount)),
            SettingValue::Condition(Some(1)) => "1 day".into(),
            SettingValue::Condition(Some(days)) => format!("{days} days"),
        }
    }
}

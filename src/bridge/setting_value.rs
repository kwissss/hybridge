use std::num::NonZeroU64;
use std::sync::LazyLock;
use std::time::Duration;

use super::answer_style::{duration, plural, thousands};
use super::{ChatStyle, LinkEncoder, LoginNotices, Rank, durations, joining};

// A setting's value by its kind. Each kind reads and writes its text in one way, for the
// variables, the store, and the forms alike.
#[derive(Debug, Clone, PartialEq)]
pub enum SettingValue {
    Channel(Option<NonZeroU64>),
    // Without a channel of its own, the guild channel.
    ChannelOrGuild(Option<NonZeroU64>),
    Role(Option<NonZeroU64>),
    Roles(Vec<NonZeroU64>),
    Ranks(Vec<(Rank, NonZeroU64)>),
    Flag(bool),
    Prefix(String),
    Links(LinkEncoder),
    Logins(LoginNotices),
    Style(ChatStyle),
    // Shown only as a count.
    Words(Vec<String>),
    RankList(Vec<Rank>),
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

// A choice of a pick-one setting: its word in a variable, the store, and the menu, its name in
// the panel's title, the audit entry, and the change history, and its label in the menu.
struct Choice {
    value: SettingValue,
    word: &'static str,
    name: &'static str,
    label: &'static str,
}

const fn choice(
    value: SettingValue,
    word: &'static str,
    name: &'static str,
    label: &'static str,
) -> Choice {
    Choice {
        value,
        word,
        name,
        label,
    }
}

// The menu lists the choices in the order of their table.
static STYLES: [Choice; 4] = [
    choice(
        SettingValue::Style(ChatStyle::Embed),
        "embed",
        "embed",
        "Embed with head and name",
    ),
    choice(
        SettingValue::Style(ChatStyle::Card),
        "card",
        "card",
        "Card with name",
    ),
    choice(
        SettingValue::Style(ChatStyle::PlayerCard),
        "player_card",
        "card as the player",
        "Card as the player",
    ),
    choice(
        SettingValue::Style(ChatStyle::Player),
        "player",
        "text as the player",
        "Text as the player",
    ),
];

static LINKS: [Choice; 2] = [
    choice(
        SettingValue::Links(LinkEncoder::Pridge),
        "pridge",
        "Pridge",
        "Pridge links",
    ),
    choice(
        SettingValue::Links(LinkEncoder::Placeholder),
        "none",
        "[link] and [image]",
        "[link] and [image]",
    ),
];

static LOGINS: [Choice; 3] = [
    choice(
        SettingValue::Logins(LoginNotices::On),
        "on",
        "all",
        "All logins and logouts",
    ),
    choice(
        SettingValue::Logins(LoginNotices::Latest),
        "latest",
        "latest only",
        "Only each player's latest",
    ),
    choice(SettingValue::Logins(LoginNotices::Off), "off", "off", "Off"),
];

// Built once, because the start error holds a &'static str.
static STYLE_WORDS: LazyLock<String> = LazyLock::new(|| SettingKind::Style.words());
static LINK_WORDS: LazyLock<String> = LazyLock::new(|| SettingKind::Links.words());
static LOGIN_WORDS: LazyLock<String> = LazyLock::new(|| SettingKind::Logins.words());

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
                    Some((Rank::from(rank.trim()), id(role.trim())?))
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
            SettingKind::Links | SettingKind::Logins | SettingKind::Style => self
                .choices()
                .iter()
                .find(|choice| choice.word == text)
                .map(|choice| choice.value.clone()),
            SettingKind::Words => Some(SettingValue::Words(list(text))),
            SettingKind::RankList => Some(SettingValue::RankList(
                list(text).into_iter().map(Rank::from).collect(),
            )),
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
            SettingKind::Links => &LINK_WORDS,
            SettingKind::Logins => &LOGIN_WORDS,
            SettingKind::Style => &STYLE_WORDS,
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

    fn choices(self) -> &'static [Choice] {
        match self {
            SettingKind::Links => &LINKS,
            SettingKind::Logins => &LOGINS,
            SettingKind::Style => &STYLES,
            _ => &[],
        }
    }

    // The words of a pick-one setting, such as "on, latest, or off".
    fn words(self) -> String {
        let words: Vec<&str> = self.choices().iter().map(|choice| choice.word).collect();
        let (last, rest) = words.split_last().expect("a pick-one setting has choices");
        match rest {
            [only] => format!("{only} or {last}"),
            _ => format!("{}, or {last}", rest.join(", ")),
        }
    }

    // The label and the word of each choice of a pick-one setting, for its menu.
    pub(super) fn menu(self) -> Vec<(String, String)> {
        self.choices()
            .iter()
            .map(|choice| (choice.label.into(), choice.word.into()))
            .collect()
    }
}

impl SettingValue {
    fn choice(&self) -> &'static Choice {
        LINKS
            .iter()
            .chain(&LOGINS)
            .chain(&STYLES)
            .find(|choice| choice.value == *self)
            .expect("each choice has a row")
    }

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
            SettingValue::Links(_) | SettingValue::Logins(_) | SettingValue::Style(_) => {
                self.choice().word.into()
            }
            SettingValue::Words(words) => words.join(","),
            SettingValue::RankList(ranks) => joined(ranks, ","),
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
            SettingValue::Words(words) => words.join("\n"),
            SettingValue::RankList(ranks) => joined(ranks, "\n"),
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
            SettingValue::Words(words) => words.join(", "),
            SettingValue::RankList(ranks) => joined(ranks, ", "),
            _ => self.encode(),
        };
        if text.is_empty() { "none".into() } else { text }
    }

    // The value on its setting's button, for a value that is plain and short enough for one.
    pub(super) fn on_button(&self) -> Option<String> {
        match self {
            SettingValue::Prefix(text) => Some(text.clone()),
            SettingValue::Words(words) if words.is_empty() => Some("none".into()),
            SettingValue::Words(words) => Some(plural(words.len() as u64, "word")),
            SettingValue::Flag(_)
            | SettingValue::Level(_)
            | SettingValue::Duration(_)
            | SettingValue::Limit(_)
            | SettingValue::Condition(_)
            | SettingValue::Experience(_) => Some(self.describe()),
            _ => None,
        }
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
            SettingValue::ChannelOrGuild(None) => "the guild channel".into(),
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
            SettingValue::Links(_) | SettingValue::Logins(_) | SettingValue::Style(_) => {
                self.choice().name.into()
            }
            SettingValue::Words(words) => plural(words.len() as u64, "word"),
            SettingValue::RankList(ranks) => list(ranks.iter().map(ToString::to_string).collect()),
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

fn joined(ranks: &[Rank], separator: &str) -> String {
    let names: Vec<&str> = ranks.iter().map(Rank::as_str).collect();
    names.join(separator)
}

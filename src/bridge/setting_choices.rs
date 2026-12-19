use std::sync::LazyLock;

use super::setting_value::{SettingKind, SettingValue};
use super::{ChatColor, ChatLook, HeadSize, LinkEncoder, LoginNotices, PlayerPost};

// A choice of a pick-one setting: its word in a variable, the store, and the menu, its name in
// the panel's title, the audit entry, and the change history, and its label in the menu.
pub(super) struct Choice {
    pub(super) value: SettingValue,
    pub(super) word: &'static str,
    pub(super) name: &'static str,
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
static LOOKS: [Choice; 3] = [
    choice(SettingValue::Look(ChatLook::Card), "card", "card", "Card"),
    choice(
        SettingValue::Look(ChatLook::Embed),
        "embed",
        "embed",
        "Embed",
    ),
    choice(
        SettingValue::Look(ChatLook::AsPlayer),
        "player",
        "as the player",
        "As the player",
    ),
];

static HEADS: [Choice; 3] = [
    choice(SettingValue::Head(HeadSize::Off), "off", "off", "No head"),
    choice(
        SettingValue::Head(HeadSize::Small),
        "small",
        "small",
        "Small, before the name",
    ),
    choice(
        SettingValue::Head(HeadSize::Large),
        "large",
        "large",
        "Large, at the right",
    ),
];

static POSTS: [Choice; 2] = [
    choice(SettingValue::Post(PlayerPost::Text), "text", "text", "Text"),
    choice(SettingValue::Post(PlayerPost::Card), "card", "card", "Card"),
];

static COLORS: [Choice; 4] = [
    choice(
        SettingValue::Color(ChatColor::Rank),
        "rank",
        "Hypixel rank",
        "Hypixel rank's color",
    ),
    choice(
        SettingValue::Color(ChatColor::Plus),
        "plus",
        "+ of MVP+",
        "Color of the + in MVP+ and MVP++",
    ),
    choice(
        SettingValue::Color(ChatColor::GuildRank),
        "guild_rank",
        "guild rank",
        "Guild rank's color",
    ),
    choice(
        SettingValue::Color(ChatColor::Plain),
        "none",
        "none",
        "No color",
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

// The kinds of the pick-one settings, with their tables. The patterns below list the same kinds.
static TABLES: [(SettingKind, &[Choice]); 6] = [
    (SettingKind::Links, &LINKS),
    (SettingKind::Logins, &LOGINS),
    (SettingKind::Look, &LOOKS),
    (SettingKind::Head, &HEADS),
    (SettingKind::Post, &POSTS),
    (SettingKind::Color, &COLORS),
];

macro_rules! pick_one_kind {
    () => {
        $crate::bridge::setting_value::SettingKind::Links
            | $crate::bridge::setting_value::SettingKind::Logins
            | $crate::bridge::setting_value::SettingKind::Look
            | $crate::bridge::setting_value::SettingKind::Head
            | $crate::bridge::setting_value::SettingKind::Post
            | $crate::bridge::setting_value::SettingKind::Color
    };
}

macro_rules! pick_one_value {
    () => {
        $crate::bridge::setting_value::SettingValue::Links(_)
            | $crate::bridge::setting_value::SettingValue::Logins(_)
            | $crate::bridge::setting_value::SettingValue::Look(_)
            | $crate::bridge::setting_value::SettingValue::Head(_)
            | $crate::bridge::setting_value::SettingValue::Post(_)
            | $crate::bridge::setting_value::SettingValue::Color(_)
    };
}

pub(super) use {pick_one_kind, pick_one_value};

// Built once, because the start error holds a &'static str.
static WORDS: LazyLock<Vec<(SettingKind, String)>> = LazyLock::new(|| {
    TABLES
        .iter()
        .map(|&(kind, _)| (kind, kind.words()))
        .collect()
});

impl SettingKind {
    pub(super) fn choices(self) -> &'static [Choice] {
        TABLES
            .iter()
            .find(|(kind, _)| *kind == self)
            .map_or(&[], |&(_, choices)| choices)
    }

    // What a variable of a pick-one setting must hold, such as "on, latest, or off".
    pub(super) fn choice_words(self) -> &'static str {
        WORDS
            .iter()
            .find(|(kind, _)| *kind == self)
            .map(|(_, words)| words.as_str())
            .expect("a pick-one setting has choices")
    }

    // The words of a pick-one setting, such as "on, latest, or off".
    pub(super) fn words(self) -> String {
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
    pub(super) fn choice(&self) -> &'static Choice {
        TABLES
            .iter()
            .flat_map(|(_, choices)| choices.iter())
            .find(|choice| choice.value == *self)
            .expect("each choice has a row")
    }
}

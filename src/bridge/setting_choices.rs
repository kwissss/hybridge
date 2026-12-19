use super::setting_value::{SettingKind, SettingValue};
use super::{ChatStyle, LinkEncoder, LoginNotices};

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
static STYLES: [Choice; 5] = [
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
        SettingValue::Style(ChatStyle::HeadCard),
        "head_card",
        "card with head image",
        "Card with head image",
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

impl SettingKind {
    pub(super) fn choices(self) -> &'static [Choice] {
        match self {
            SettingKind::Links => &LINKS,
            SettingKind::Logins => &LOGINS,
            SettingKind::Style => &STYLES,
            _ => &[],
        }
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
        LINKS
            .iter()
            .chain(&LOGINS)
            .chain(&STYLES)
            .find(|choice| choice.value == *self)
            .expect("each choice has a row")
    }
}

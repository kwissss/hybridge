use super::{ChatColor, ChatLook, HeadSize, LinkEncoder, LoginNotices, PlayerPost};

// A choice of a pick-one setting: its word in a variable, the store, and the menu, its name in
// the panel's title, the audit entry, and the change history, and its label in the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choice {
    pub(super) word: &'static str,
    pub(super) name: &'static str,
    label: &'static str,
}

// The choices of a pick-one setting in the order of its menu, and their words as the start
// error lists them, such as "on, latest, or off".
#[derive(Debug, PartialEq)]
pub struct Choices {
    rows: &'static [Choice],
    pub(super) words: &'static str,
}

// The type of a pick-one setting's member in Settings, which pick_one! gives its choices.
pub(super) trait PickOne: Sized {
    const CHOICES: &'static Choices;

    fn choice(self) -> Choice;

    fn from_word(word: &str) -> Option<Self>;
}

// The match on the type makes the compiler ask for a row for each of its values, and two rows
// with one word warn of an unreachable pattern.
macro_rules! pick_one {
    ($type:ident { $($value:ident: $word:literal, $name:literal, $label:literal;)+ }) => {
        impl PickOne for $type {
            const CHOICES: &'static Choices = &Choices {
                rows: &[$(Choice { word: $word, name: $name, label: $label }),+],
                words: words!($($word),+),
            };

            fn choice(self) -> Choice {
                match self {
                    $($type::$value => Choice { word: $word, name: $name, label: $label },)+
                }
            }

            fn from_word(word: &str) -> Option<Self> {
                match word {
                    $($word => Some($type::$value),)+
                    _ => None,
                }
            }
        }
    };
}

macro_rules! words {
    ($first:literal, $last:literal) => {
        concat!($first, " or ", $last)
    };
    ($($word:literal),+) => {
        words!(@list $($word),+)
    };
    (@list $before:literal, $last:literal) => {
        concat!($before, ", or ", $last)
    };
    (@list $word:literal, $($rest:literal),+) => {
        concat!($word, ", ", words!(@list $($rest),+))
    };
}

pick_one!(ChatLook {
    Card: "card", "card", "Card";
    Embed: "embed", "embed", "Embed";
    AsPlayer: "player", "as the player", "As the player";
});

pick_one!(HeadSize {
    Off: "off", "off", "No head";
    Small: "small", "small", "Small, before the name";
    Large: "large", "large", "Large, at the right";
});

pick_one!(PlayerPost {
    Text: "text", "text", "Text";
    Card: "card", "card", "Card";
});

pick_one!(ChatColor {
    Rank: "rank", "Hypixel rank", "Hypixel rank's color";
    Plus: "plus", "+ of MVP+", "Color of the + in MVP+ and MVP++";
    GuildRank: "guild_rank", "guild rank", "Guild rank's color";
    Plain: "none", "none", "No color";
});

pick_one!(LinkEncoder {
    Pridge: "pridge", "Pridge", "Pridge links";
    Placeholder: "none", "[link] and [image]", "[link] and [image]";
});

pick_one!(LoginNotices {
    On: "on", "all", "All logins and logouts";
    Grouped: "grouped", "grouped", "Grouped in one post";
    Latest: "latest", "latest only", "Only each player's latest";
    Off: "off", "off", "Off";
});

// Settings::set gives a pick-one member only a choice of its own setting.
pub(super) fn picked<T: PickOne>(choice: Choice) -> T {
    T::from_word(choice.word)
        .unwrap_or_else(|| unreachable!("{choice:?} is not a choice of this setting"))
}

impl Choices {
    pub(super) fn find(&self, word: &str) -> Option<Choice> {
        self.rows.iter().find(|choice| choice.word == word).copied()
    }

    // The label and the word of each choice, for the setting's menu.
    pub(super) fn menu(&self) -> Vec<(String, String)> {
        self.rows
            .iter()
            .map(|choice| (choice.label.into(), choice.word.into()))
            .collect()
    }
}

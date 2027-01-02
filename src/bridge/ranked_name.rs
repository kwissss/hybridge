use std::fmt;

use super::discord_text::OutsideText;

// A player as a line from Hypixel names them, such as "[VIP] Steve". `Display` shows the name with
// the Hypixel rank before it, escaped for Discord. Everything else, such as a button's ID, a
// command, a link, or a lookup, takes only the `name`.
#[derive(Debug, Clone, PartialEq)]
pub struct RankedName {
    // Without its brackets. None for a player without a Hypixel rank.
    rank: Option<String>,
    pub name: String,
}

impl RankedName {
    // The text starts with the player, and more words can follow the name.
    pub(super) fn read(text: &str) -> Self {
        let (rank, rest) = text
            .strip_prefix('[')
            .and_then(|inner| inner.split_once(']'))
            .map_or((None, text), |(rank, rest)| (Some(rank), rest.trim_start()));
        Self {
            rank: rank.map(String::from),
            name: rest.split(' ').next().unwrap_or_default().into(),
        }
    }

    // The same player by the name that the player directory gives.
    pub(super) fn spelled(self, name: &str) -> Self {
        Self {
            name: name.into(),
            ..self
        }
    }
}

impl fmt::Display for RankedName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let named = match &self.rank {
            Some(rank) => format!("[{rank}] {}", self.name),
            None => self.name.clone(),
        };
        OutsideText::from(named).fmt(formatter)
    }
}

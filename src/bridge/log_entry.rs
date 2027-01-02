use std::fmt::Display;

use super::head_emojis::HEAD_GAP;
use super::head_places::START;
use super::{Card, Core, Mark, PlayerUuid};

// An entry or an alert of the log channel, in the three parts of docs/standards/discord-messages.md:
// the header, the facts in the order in which they come, and the small line. Its card goes into
// `Action::audit` or `Action::alert`, and the core adds the time of the event, and the head or the
// icon once the card leaves.
pub(super) struct LogEntry {
    icon: Mark,
    header: &'static str,
    color: u32,
    head: Option<PlayerUuid>,
    uuid: Option<PlayerUuid>,
    facts: Vec<(String, String)>,
}

impl LogEntry {
    // A failure takes the error icon.
    pub(super) fn new(icon: Mark, header: &'static str, color: u32) -> Self {
        Self {
            icon,
            header,
            color,
            head: None,
            uuid: None,
            facts: Vec::new(),
        }
    }

    // For an entry about a player. The head takes the place of the icon when there is one, and the
    // small line has the UUID.
    pub(super) fn about(mut self, player: Option<PlayerUuid>) -> Self {
        self.head = player;
        self.uuid(player)
    }

    // For an entry that keeps its icon, such as a failure, and still names a player.
    pub(super) fn uuid(mut self, player: Option<PlayerUuid>) -> Self {
        self.uuid = player;
        self
    }

    // The value is Discord text, so outside text goes in as an `OutsideText`. An empty one leaves the
    // fact out.
    pub(super) fn fact(mut self, label: &str, value: impl Display) -> Self {
        let value = value.to_string();
        if !value.is_empty() {
            self.facts.push((label.into(), value));
        }
        self
    }

    pub(super) fn fact_if(self, label: &str, value: Option<impl Display>) -> Self {
        match value {
            Some(value) => self.fact(label, value),
            None => self,
        }
    }
}

impl From<LogEntry> for Card {
    fn from(entry: LogEntry) -> Self {
        let header = format!("{}**{}**", icon_place(entry.icon), entry.header);
        let uuid = (entry.uuid).map_or_else(String::new, |uuid| uuid.to_string());
        let mut card =
            Card::new(entry.color, entry.head, vec![header], Vec::new()).with_facts(entry.facts);
        card.sections.push(format!("{SMALL}{uuid}"));
        card
    }
}

const SMALL: &str = "-# ";

// As a head place, which no outside text can hold.
fn icon_place(icon: Mark) -> String {
    format!("{START}{}>", icon.name())
}

// Where the small line of a `LogEntry` is, once its card is made.
pub(super) fn small_line(card: &mut Card) -> Option<&mut String> {
    let last = card.sections.last_mut()?;
    last.starts_with(SMALL).then_some(last)
}

impl Core {
    // The icon stands in for a head that is missing.
    pub(super) fn put_icon(&self, card: &mut Card, has_head: bool) {
        let Some(header) = card.sections.first_mut() else {
            return;
        };
        for icon in Mark::ALL {
            if let Some(rest) = header.strip_prefix(&icon_place(icon)) {
                *header = match has_head {
                    true => rest.into(),
                    false => format!("{}{HEAD_GAP}{rest}", self.mark(icon)),
                };
                return;
            }
        }
    }
}

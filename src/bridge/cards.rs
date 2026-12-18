use std::time::{SystemTime, UNIX_EPOCH};

use super::{Button, PlayerUuid};

// Discord's own green and red.
pub const GREEN: u32 = 0x57F287;
pub const RED: u32 = 0xED4245;
pub const YELLOW: u32 = 0xFEE75C;

pub fn unix(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

// An underscore in a player name would start italics.
pub fn escaped(name: &str) -> String {
    name.replace('_', "\\_")
}

pub fn head(player: PlayerUuid) -> String {
    format!("https://mc-heads.net/avatar/{player}")
}

// A live chat line names the player by the current name, so the head of that name is the
// player's own. A name from anywhere else can belong to someone else by now.
pub fn chat_line_head(name: &str) -> String {
    format!("https://mc-heads.net/avatar/{name}")
}

// A post for players in the shape of Discord's layout components, which the adapter draws: a box
// in the color, the player's head, a divider between sections, and the buttons at the bottom.
#[derive(Debug, PartialEq)]
pub struct Card {
    pub color: u32,
    pub head: Option<CardHead>,
    pub sections: Vec<String>,
    pub buttons: Vec<Button>,
}

// The player whose head a card shows. The card's text names the player.
#[derive(Debug, PartialEq)]
pub enum CardHead {
    // Large beside the first section, on a card about one player in depth.
    Thumbnail(PlayerUuid),
    // The player's head emoji at the start of the first section. The core puts it in the text
    // before the card goes out, or leaves it out.
    Emoji(PlayerUuid),
    // The card of the guild notification with this number, which waits for its player's UUID.
    Notification(u64),
    // The card of relayed lines whose chat line with this number waits for its author's UUID.
    ChatLine(u64),
}

impl Card {
    // The player's head emoji goes before the first section.
    pub fn new(
        color: u32,
        player: Option<PlayerUuid>,
        sections: Vec<String>,
        buttons: Vec<Button>,
    ) -> Self {
        Self {
            color,
            head: player.map(CardHead::Emoji),
            sections,
            buttons,
        }
    }

    // A card about one player in depth, with the player's head large beside the first section.
    pub fn in_depth(
        color: u32,
        player: Option<PlayerUuid>,
        sections: Vec<String>,
        buttons: Vec<Button>,
    ) -> Self {
        Self {
            head: player.map(CardHead::Thumbnail),
            ..Self::new(color, None, sections, buttons)
        }
    }

    // The bridge's notes, answers, and audit entries: the title in bold over the text.
    pub fn titled(title: &str, text: &str, color: u32) -> Self {
        let section = if text.is_empty() {
            format!("**{title}**")
        } else {
            format!("**{title}**\n{text}")
        };
        Self::new(color, None, vec![section], Vec::new())
    }

    // Facts such as the member and the reply of an audit entry, one a line, in a section of
    // their own.
    pub fn with_facts(mut self, facts: Vec<(String, String)>) -> Self {
        let lines: Vec<String> = facts
            .into_iter()
            .map(|(name, value)| {
                if value.contains('\n') {
                    format!("**{name}**\n{value}")
                } else {
                    format!("**{name}** · {value}")
                }
            })
            .collect();
        if !lines.is_empty() {
            self.sections.push(lines.join("\n"));
        }
        self
    }
}

pub fn notice(text: &str, color: u32) -> Card {
    Card::titled(text, "", color)
}

pub fn notification(text: &str, player: Option<PlayerUuid>, color: u32) -> Card {
    Card::new(
        color,
        player,
        vec![format!("**{}**", escaped(text))],
        Vec::new(),
    )
}

pub fn login_prompt(link: &str) -> Card {
    Card::titled(
        "Microsoft login",
        &format!("Log in the bridge account here: {link}"),
        YELLOW,
    )
}

pub fn alert(text: String, color: u32) -> Card {
    Card::new(color, None, vec![text], Vec::new())
}

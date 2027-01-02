use std::time::{SystemTime, UNIX_EPOCH};

use super::discord_text::OutsideText;
use super::held_posts::HeadWait;
use super::{Button, PlayerUuid};

// Discord's own green and red.
pub const GREEN: u32 = 0x57F287;
pub const RED: u32 = 0xED4245;
pub const YELLOW: u32 = 0xFEE75C;

pub fn unix(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

// The small text that says when the Hypixel API gave an answer about a player.
pub fn hypixel_read(at: SystemTime) -> String {
    format!("Updated <t:{}:R>.", unix(at))
}

// Discord shows a head small, so a 128 pixel face is enough. A head emoji is 128 pixels too.
pub fn head(player: PlayerUuid) -> String {
    format!("https://nmsr.nickac.dev/face/{player}?width=128")
}

// The face of the skin with this ID on Minecraft's texture server.
pub fn head_of_texture(texture: &str) -> String {
    format!("https://nmsr.nickac.dev/face/{texture}?width=128")
}

// A live chat line names the player by the current name, so the head of that name is the
// player's own. A name from anywhere else can belong to someone else by now.
pub fn chat_line_head(name: &str) -> String {
    format!("https://nmsr.nickac.dev/face/{name}?width=128")
}

// A post for players in the shape of Discord's layout components, which the adapter draws: a box
// in the color, the player's head, a divider between sections, and the buttons at the bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub color: Option<u32>,
    pub head: Option<CardHead>,
    // What the card waits for before it goes out. Core::handle takes it out of every card that
    // leaves the core, so the adapter never sees it.
    pub(super) waits: Option<HeadWait>,
    pub sections: Vec<String>,
    pub buttons: Vec<Button>,
    pub footnote: Option<String>,
    // The sections sit apart with a small gap instead of a divider.
    pub spaced: bool,
    // No divider stands above the buttons, as on a card without a heading.
    pub undivided_buttons: bool,
}

// The head that the adapter draws. The card's text names the player.
#[derive(Debug, Clone, PartialEq)]
pub enum CardHead {
    // Large beside the first section, on a card about one player in depth.
    Thumbnail(PlayerUuid),
    // A picture from this URL beside the first section, such as the icon of the Discord server.
    Picture(String),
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
            color: Some(color),
            head: None,
            waits: player.map(HeadWait::Emoji),
            sections,
            buttons,
            footnote: None,
            spaced: false,
            undivided_buttons: false,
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

    // Facts such as the MOTD before and after, one a line, in a section of their own.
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

impl Card {
    // An audit entry in one section beside its picture: the title in bold, a line about what
    // happened, a labeled line for each fact, and a footer in small text.
    pub fn entry(
        color: u32,
        head: Option<CardHead>,
        title: &str,
        text: &str,
        facts: &[(&str, String)],
        footer: &str,
    ) -> Self {
        let mut lines = vec![format!("**{title}**")];
        if !text.is_empty() {
            lines.push(text.into());
        }
        lines.extend(
            facts
                .iter()
                .map(|(label, value)| format!("**{label}:** {value}")),
        );
        lines.push(format!("-# {footer}"));
        Self {
            head,
            ..Self::new(color, None, vec![lines.join("\n")], Vec::new())
        }
    }

    // The small line of a log entry, or the footer of an entry from `entry`, ends with the time.
    pub fn stamp(&mut self, at: SystemTime) {
        let Some(last) = self.sections.last_mut() else {
            return;
        };
        let footer = last.rsplit('\n').next().unwrap_or_default();
        if footer.starts_with("-# ") {
            let gap = if footer == "-# " { "" } else { " · " };
            last.push_str(&format!("{gap}<t:{}:f>", unix(at)));
        }
    }
}

// One card without a color bar. Each line brings its own mark for small text, "-# ".
pub fn small_lines(lines: &[String]) -> Card {
    Card {
        color: None,
        head: None,
        waits: None,
        sections: vec![lines.join("\n")],
        buttons: Vec::new(),
        footnote: None,
        spaced: false,
        undivided_buttons: false,
    }
}

pub fn notification(text: &str, player: Option<PlayerUuid>, color: u32) -> Card {
    Card::new(
        color,
        player,
        vec![format!("**{}**", OutsideText::from(text))],
        Vec::new(),
    )
}

pub fn login_prompt(link: &str) -> Card {
    Card::titled(
        "Microsoft login",
        &format!(
            "Open {link} in a private browser window, and log in with the bridge account, not your own."
        ),
        YELLOW,
    )
}

pub fn alert(text: String, color: u32) -> Card {
    Card::new(color, None, vec![text], Vec::new())
}

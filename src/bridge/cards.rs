use super::Button;
use super::commands::valid_player_name;

// A post for players in the shape of Discord's layout components, which the adapter draws: a box
// in the color, the player's head beside the first section, a divider between sections, and the
// buttons at the bottom.
#[derive(Debug, PartialEq)]
pub struct Card {
    pub color: u32,
    // The player whose head shows.
    pub head: Option<String>,
    // The UUID of the head's player, if the player directory knows it.
    pub head_uuid: Option<String>,
    pub sections: Vec<String>,
    pub buttons: Vec<Button>,
}

impl Card {
    // The adapter puts the player in a URL, so only a valid name gets a head.
    pub fn new(
        color: u32,
        player: Option<&str>,
        sections: Vec<String>,
        buttons: Vec<Button>,
    ) -> Self {
        Self {
            color,
            head: player
                .filter(|player| valid_player_name(player))
                .map(Into::into),
            head_uuid: None,
            sections,
            buttons,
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

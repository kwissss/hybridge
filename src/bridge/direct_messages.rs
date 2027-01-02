use super::discord_text::OutsideText;
use super::{Button, Card, CardHead, Core};

impl Core {
    // The guild's name for a direct message, which has to say where it comes from.
    pub(super) fn guild_in_dm(&self) -> OutsideText {
        let guild = self.shown_guild.name().cloned();
        guild.unwrap_or_else(|| "the guild".into())
    }

    // A card for the direct messages with a member: the icon of the Discord server beside the
    // first section, and after the other buttons a link back to the server.
    pub(super) fn direct_message(
        &self,
        color: u32,
        sections: Vec<String>,
        mut buttons: Vec<Button>,
    ) -> Card {
        buttons.extend(self.bridge_server().map(|server| {
            let address = format!("https://discord.com/channels/{server}");
            Button::link("Open the Discord server", address)
        }));
        Card {
            head: self.access().icon().map(CardHead::Picture),
            ..Card::new(color, None, sections, buttons)
        }
    }
}

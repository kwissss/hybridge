use super::discord_text::OutsideText;
use super::{Button, Card, CardHead, Core};

const UNKNOWN_GUILD: &str = "the guild";

impl Core {
    // The guild's name for a direct message, which has to say where it comes from.
    pub(super) fn guild_in_dm(&self) -> OutsideText {
        let guild = self.shown_guild.name().cloned();
        guild.unwrap_or_else(|| UNKNOWN_GUILD.into())
    }

    // For a direct message at the start, which goes out before Hypixel shows the guild.
    pub(super) fn kept_guild_in_dm(&self) -> OutsideText {
        self.kept_guild_name().unwrap_or(UNKNOWN_GUILD).into()
    }

    // A member of several servers has to see which one a direct message comes from.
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

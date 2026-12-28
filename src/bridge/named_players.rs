use super::chat_line::{ChatLine, ClassifiedLine};
use super::directory::{Player, valid_player_name};
use super::{Core, Event, PlayerUuid};

// A player as a trace or a log line names them, with at least one of the two. The name is no
// `ShownName`, which gives the UUID in place of an unknown name.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedPlayer {
    pub uuid: Option<PlayerUuid>,
    pub name: Option<String>,
}

impl From<&Player> for NamedPlayer {
    fn from(player: &Player) -> Self {
        Self {
            uuid: Some(player.uuid),
            name: Some(player.name.plain().into()),
        }
    }
}

impl NamedPlayer {
    // A word that cannot be a player's name is text that somebody typed, so it names nobody.
    pub(super) fn unknown(name: &str) -> Option<Self> {
        valid_player_name(name).then(|| Self {
            uuid: None,
            name: Some(name.into()),
        })
    }
}

impl Core {
    pub(super) fn named_player(&self, uuid: PlayerUuid) -> NamedPlayer {
        NamedPlayer {
            uuid: Some(uuid),
            name: self.name_of(uuid).map(String::from),
        }
    }

    // The player who is linked to the Discord user of the event.
    pub(super) fn linked_player(&self, event: &Event) -> Option<NamedPlayer> {
        let member = match event {
            Event::DiscordMessage(message) => message.user,
            Event::SlashCommand(command) => command.user,
            Event::Press(press) => press.user,
            _ => return None,
        };
        let link = self.links.of_discord(member)?;
        Some(self.named_player(link.uuid))
    }

    // The author of a chat line, or the player whom the line is about.
    pub(super) fn player_of_line(&self, line: &ClassifiedLine) -> Option<NamedPlayer> {
        // A line of the MOTD as Hypixel lists it, such as "| 1. Steve has muted everyone". Staff
        // choose its words, and they can read as a notification.
        if line.text.trim_start().starts_with('|') {
            return None;
        }
        let name = match line.chat.as_ref()? {
            ChatLine::Message { name, .. }
            | ChatLine::JoinRequest { player: name }
            | ChatLine::GuildNotification {
                player: Some(name), ..
            } => name,
            _ => return None,
        };
        Some(NamedPlayer {
            uuid: self.uuid_of(name),
            ..NamedPlayer::unknown(name)?
        })
    }
}

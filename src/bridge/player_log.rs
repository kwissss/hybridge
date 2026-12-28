use std::num::NonZeroU64;

use super::chat_line::Notification;
use super::{NamedPlayer, PlayerUuid};

// What a log line says about a player. The effects write its parts as fields, so an operator can
// search for the player.
#[derive(Debug, PartialEq)]
pub enum PlayerLog {
    JoinedGuild(NamedPlayer),
    LeftGuild(NamedPlayer),
    Kicked(NamedPlayer),
    Linked {
        discord: NonZeroU64,
        player: NamedPlayer,
    },
    Unlinked {
        discord: NonZeroU64,
        player: NamedPlayer,
    },
    Renamed {
        uuid: PlayerUuid,
        old: String,
        new: String,
    },
}

impl PlayerLog {
    // A notification that moves no player into or out of the guild gets no line.
    pub(super) fn of_notification(kind: Notification, player: NamedPlayer) -> Option<Self> {
        match kind {
            Notification::JoinedGuild => Some(Self::JoinedGuild(player)),
            Notification::LeftGuild => Some(Self::LeftGuild(player)),
            Notification::Kicked => Some(Self::Kicked(player)),
            _ => None,
        }
    }
}

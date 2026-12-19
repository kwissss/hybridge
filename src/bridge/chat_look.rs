use std::num::NonZeroU64;
use std::time::Instant;

use super::Core;
use super::disabled::Feature;

// How relayed lines from the game look in Discord.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChatLook {
    // The name in bold over the lines, in a card.
    Card,
    // The name as the author of an embed, over the lines.
    Embed,
    // A webhook posts the lines as the player.
    AsPlayer,
}

// Where a card shows the player's head.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeadSize {
    Off,
    // The head emoji before the name.
    Small,
    // The head as the card's thumbnail.
    Large,
}

// The side color of a card or an embed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChatColor {
    // The color of the player's Hypixel rank.
    Rank,
    // The color of the + in MVP+ and MVP++, and the rank color for other ranks.
    Plus,
    // The color of the guild rank's tag, and the rank color without a tag.
    GuildRank,
    Plain,
}

// What a webhook posts as the player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerPost {
    Text,
    Card,
}

// The colors that the game gives the parts of a line's name.
#[derive(Debug, Clone, Copy)]
pub struct NameColors {
    pub rank: u32,
    // The + of MVP+ and MVP++.
    pub plus: Option<u32>,
    // The guild rank's tag.
    pub tag: Option<u32>,
}

// The player of a line, as the game shows them.
#[derive(Debug, Clone)]
pub struct Speaker {
    pub name: String,
    // The Hypixel rank and the guild rank's tag without brackets, such as "MVP+" and "SWEAT".
    pub rank: Option<String>,
    pub tag: Option<String>,
    pub colors: NameColors,
}

// The look of one post with the settings that apply to it, as they were at its first line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub(super) shape: Shape,
    hypixel_rank: bool,
    guild_rank: bool,
    color: ChatColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    Card { head: HeadSize, time: bool },
    Embed { head: bool, time: bool },
    // A webhook posts a card, or the text.
    AsPlayer { card: bool },
}

// After a webhook refusal, the lines go as embeds. Discord shows the time of a webhook's post,
// so this embed has none.
const INSTEAD_OF_WEBHOOK: Shape = Shape::Embed {
    head: true,
    time: false,
};

impl Look {
    pub(super) fn instead_of_webhook(self) -> Look {
        Look {
            shape: INSTEAD_OF_WEBHOOK,
            ..self
        }
    }

    // The name in the post, such as "[MVP+] Steve".
    pub(super) fn name(&self, speaker: &Speaker) -> String {
        match speaker.rank.as_ref().filter(|_| self.hypixel_rank) {
            Some(rank) => format!("[{rank}] {}", speaker.name),
            None => speaker.name.clone(),
        }
    }

    // The guild rank's tag, which a card and an embed show under the lines.
    pub(super) fn tag<'a>(&self, speaker: &'a Speaker) -> Option<&'a str> {
        speaker.tag.as_deref().filter(|_| self.guild_rank)
    }

    // The name of a webhook's post, such as "[MVP+] Steve [SWEAT]".
    pub(super) fn webhook_name(&self, speaker: &Speaker) -> String {
        match self.tag(speaker) {
            Some(tag) => format!("{} [{tag}]", self.name(speaker)),
            None => self.name(speaker),
        }
    }

    pub(super) fn color(&self, colors: NameColors) -> Option<u32> {
        match self.color {
            ChatColor::Rank => Some(colors.rank),
            ChatColor::Plus => Some(colors.plus.unwrap_or(colors.rank)),
            ChatColor::GuildRank => Some(colors.tag.unwrap_or(colors.rank)),
            ChatColor::Plain => None,
        }
    }

    // What a post shows of its player, the same for each of its lines.
    pub(super) fn shown(&self, speaker: &Speaker) -> (String, Option<u32>) {
        (self.webhook_name(speaker), self.color(speaker.colors))
    }

    pub(super) fn as_player(&self) -> bool {
        matches!(self.shape, Shape::AsPlayer { .. })
    }
}

impl Core {
    // Discord refuses a webhook whose name holds "discord" or "clyde", so such a player's lines
    // go as embeds.
    pub(super) fn look(&self, channel: NonZeroU64, speaker: &Speaker, now: Instant) -> Look {
        let settings = &self.settings;
        let shape = match settings.chat_look() {
            ChatLook::Card => Shape::Card {
                head: settings.card_head(),
                time: settings.chat_time(),
            },
            ChatLook::Embed => Shape::Embed {
                head: settings.embed_head(),
                time: settings.chat_time(),
            },
            ChatLook::AsPlayer => Shape::AsPlayer {
                card: settings.player_post() == PlayerPost::Card,
            },
        };
        let look = Look {
            shape,
            hypixel_rank: settings.chat_hypixel_rank(),
            guild_rank: settings.chat_guild_rank(),
            color: settings.chat_color(),
        };
        let lower = look.webhook_name(speaker).to_ascii_lowercase();
        let refused = self.chat_posts.refused(channel, now)
            || !self.can_run(Feature::ChatLook)
            || lower.contains("discord")
            || lower.contains("clyde");
        if look.as_player() && refused {
            look.instead_of_webhook()
        } else {
            look
        }
    }
}

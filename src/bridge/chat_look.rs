use std::num::NonZeroU64;
use std::time::Instant;

use super::Core;
use super::chat_authors::Author;
use super::disabled::Feature;
use super::discord_access::ChannelPermission;
use super::setting::{Key, Settings};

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

// The author of relayed lines, as the game shows them, and as far as the lookup of their UUID
// has come.
#[derive(Clone)]
pub(super) struct LineAuthor {
    pub(super) name: String,
    // The Hypixel rank and the guild rank's tag without brackets, such as "MVP+" and "SWEAT".
    pub(super) rank: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) colors: NameColors,
    pub(super) lookup: Author,
}

// The look of one post with the settings that apply to it, as they were at its line.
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

impl Shape {
    // Whether a post of this shape shows a setting of the chat look.
    pub(super) fn shows(self, key: Key) -> bool {
        match key {
            Key::CardHead => matches!(self, Shape::Card { .. }),
            Key::EmbedHead => matches!(self, Shape::Embed { .. }),
            Key::PlayerPost => matches!(self, Shape::AsPlayer { .. }),
            Key::ChatTime => !matches!(self, Shape::AsPlayer { .. }),
            Key::ChatColor => self != Shape::AsPlayer { card: false },
            _ => true,
        }
    }

    // What the posts of this shape are, as an alert names them.
    pub(super) fn plural(self) -> &'static str {
        match self {
            Shape::Card { .. } => "cards",
            Shape::Embed { .. } => "embeds",
            Shape::AsPlayer { .. } => "posts as the player",
        }
    }
}

impl Settings {
    pub(super) fn chat_shape(&self) -> Shape {
        match self.chat_look() {
            ChatLook::Card => Shape::Card {
                head: self.card_head(),
                time: self.chat_time(),
            },
            ChatLook::Embed => Shape::Embed {
                head: self.embed_head(),
                time: self.chat_time(),
            },
            ChatLook::AsPlayer => Shape::AsPlayer {
                card: self.player_post() == PlayerPost::Card,
            },
        }
    }
}

impl Look {
    pub(super) fn instead_of_webhook(self) -> Look {
        Look {
            shape: INSTEAD_OF_WEBHOOK,
            ..self
        }
    }

    // A card with the parts of the embed, its head small before the name.
    fn as_card(self) -> Look {
        let Shape::Embed { head, time } = self.shape else {
            return self;
        };
        let head = if head { HeadSize::Small } else { HeadSize::Off };
        Look {
            shape: Shape::Card { head, time },
            ..self
        }
    }

    // The name in the post, such as "[MVP+] Steve".
    pub(super) fn name(&self, author: &LineAuthor) -> String {
        match author.rank.as_ref().filter(|_| self.hypixel_rank) {
            Some(rank) => format!("[{rank}] {}", author.name),
            None => author.name.clone(),
        }
    }

    // The guild rank's tag, which a card and an embed show under the lines.
    pub(super) fn tag<'a>(&self, author: &'a LineAuthor) -> Option<&'a str> {
        author.tag.as_deref().filter(|_| self.guild_rank)
    }

    // The name of a webhook's post, such as "[MVP+] Steve [SWEAT]".
    pub(super) fn webhook_name(&self, author: &LineAuthor) -> String {
        match self.tag(author) {
            Some(tag) => format!("{} [{tag}]", self.name(author)),
            None => self.name(author),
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

    pub(super) fn as_player(&self) -> bool {
        matches!(self.shape, Shape::AsPlayer { .. })
    }
}

impl Core {
    // Discord refuses a webhook whose name holds "discord" or "clyde", so such a player's lines
    // go as embeds.
    pub(super) fn look(&self, channel: NonZeroU64, author: &LineAuthor, now: Instant) -> Look {
        let settings = &self.settings;
        let look = Look {
            shape: settings.chat_shape(),
            hypixel_rank: settings.chat_hypixel_rank(),
            guild_rank: settings.chat_guild_rank(),
            color: settings.chat_color(),
        };
        let lower = look.webhook_name(author).to_ascii_lowercase();
        let refused = self.chat_posts.refused(channel, now)
            || !self.can_run(Feature::ChatLook)
            || lower.contains("discord")
            || lower.contains("clyde");
        let look = if look.as_player() && refused {
            look.instead_of_webhook()
        } else {
            look
        };
        self.postable_look(channel, look)
    }

    // Discord refuses an embed from a bot without Embed Links in the channel, but not a card.
    pub(super) fn postable_look(&self, channel: NonZeroU64, look: Look) -> Look {
        if self.access().has_in(channel, ChannelPermission::EmbedLinks) {
            look
        } else {
            look.as_card()
        }
    }
}

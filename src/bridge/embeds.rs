use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::Action;

// Lines from about this long go into one Discord post, to stay under Discord's rate limit.
pub const BATCH_WINDOW: Duration = Duration::from_secs(1);
// Discord's limits for the embeds of one message.
const MAX_EMBEDS: usize = 10;
const MAX_DESCRIPTION: usize = 4096;
const MAX_POST_TEXT: usize = 6000;
// Hypixel shows players without a rank in gray.
const NO_RANK_COLOR: u32 = 0xAAAAAA;

#[derive(Debug, PartialEq)]
pub struct ChatEmbed {
    pub author_line: String,
    pub icon_url: String,
    pub color: u32,
    pub description: String,
}

pub fn chat_embed(rank: Option<(&str, Option<u32>)>, name: &str, message: String) -> ChatEmbed {
    let (author_line, color) = match rank {
        Some((rank, color)) => (format!("[{rank}] {name}"), color),
        None => (name.to_string(), None),
    };
    ChatEmbed {
        author_line,
        icon_url: format!("https://mc-heads.net/avatar/{name}"),
        color: color.unwrap_or(NO_RANK_COLOR),
        description: message,
    }
}

// Reads the player name back from an author line that chat_embed wrote.
pub fn relayed_player(author_line: &str) -> &str {
    author_line
        .split_once("] ")
        .map_or(author_line, |(_, name)| name)
}

pub struct Batch {
    pub channel: NonZeroU64,
    pub opened: Instant,
    embeds: Vec<ChatEmbed>,
}

impl Batch {
    pub fn new(channel: NonZeroU64, opened: Instant) -> Self {
        Self {
            channel,
            opened,
            embeds: Vec::new(),
        }
    }

    // A player's next line joins their embed, so each embed keeps one author and color.
    pub fn add(&mut self, embed: ChatEmbed) -> Result<(), ChatEmbed> {
        let text = self.text_length();
        let length = embed.description.chars().count();
        if let Some(last) = self.embeds.last_mut()
            && last.author_line == embed.author_line
            && last.color == embed.color
            && last.description.chars().count() + 1 + length <= MAX_DESCRIPTION
            && text + 1 + length <= MAX_POST_TEXT
        {
            last.description.push('\n');
            last.description.push_str(&embed.description);
            return Ok(());
        }
        if self.embeds.len() < MAX_EMBEDS
            && text + embed.author_line.chars().count() + length <= MAX_POST_TEXT
        {
            self.embeds.push(embed);
            return Ok(());
        }
        Err(embed)
    }

    pub fn post(self) -> Action {
        Action::PostEmbeds {
            channel: self.channel,
            embeds: self.embeds,
        }
    }

    fn text_length(&self) -> usize {
        self.embeds
            .iter()
            .map(|embed| embed.author_line.chars().count() + embed.description.chars().count())
            .sum()
    }
}

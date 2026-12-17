use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Action, Chat, Core, Relayed};

// Lines from about this long go into one Discord post, to stay under Discord's rate limit.
pub const BATCH_WINDOW: Duration = Duration::from_secs(1);
// Discord's limits for the embeds of one message.
const MAX_DESCRIPTION: usize = 4096;
const MAX_POST_TEXT: usize = 6000;
// Hypixel shows players without a rank in gray.
const NO_RANK_COLOR: u32 = 0xAAAAAA;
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

#[derive(Debug, PartialEq)]
pub struct Embed {
    pub author: Option<String>,
    pub icon_url: Option<String>,
    pub color: u32,
    pub description: String,
    // Name and value of each field, shown side by side.
    pub fields: Vec<(String, String)>,
}

impl Embed {
    fn author_length(&self) -> usize {
        self.author
            .as_deref()
            .map_or(0, |author| author.chars().count())
    }
}

pub fn notice(text: &str, color: u32) -> Embed {
    Embed {
        author: Some(text.into()),
        icon_url: None,
        color,
        description: String::new(),
        fields: Vec::new(),
    }
}

pub fn notification_embed(text: &str, player: Option<&str>, color: u32) -> Embed {
    Embed {
        author: Some(text.into()),
        icon_url: player.map(head),
        color,
        description: String::new(),
        fields: Vec::new(),
    }
}

pub fn head(player: &str) -> String {
    format!("https://mc-heads.net/avatar/{player}")
}

pub fn login_prompt(link: &str) -> Embed {
    Embed {
        author: Some("Microsoft login".into()),
        icon_url: None,
        color: YELLOW,
        description: format!("Log in the bridge account here: {link}"),
        fields: Vec::new(),
    }
}

pub fn alert(text: String, color: u32) -> Embed {
    Embed {
        author: None,
        icon_url: None,
        color,
        description: text,
        fields: Vec::new(),
    }
}

pub fn chat_embed(rank: Option<(&str, Option<u32>)>, name: &str, message: String) -> Embed {
    let (author_line, color) = match rank {
        Some((rank, color)) => (format!("[{rank}] {name}"), color),
        None => (name.to_string(), None),
    };
    Embed {
        author: Some(author_line),
        icon_url: Some(head(name)),
        color: color.unwrap_or(NO_RANK_COLOR),
        description: message,
        fields: Vec::new(),
    }
}

// Reads the player name back from an embed that chat_embed wrote. Only a chat
// embed has the head of the named player as its icon.
pub fn relayed_player<'a>(author_line: &'a str, icon_url: Option<&str>) -> Option<&'a str> {
    let name = author_line
        .split_once("] ")
        .map_or(author_line, |(_, name)| name);
    (icon_url == Some(head(name).as_str())).then_some(name)
}

pub struct Batch {
    pub channel: NonZeroU64,
    pub opened: Instant,
    embeds: Vec<Embed>,
    relayed: Vec<Relayed>,
}

impl Batch {
    pub fn new(channel: NonZeroU64, opened: Instant) -> Self {
        Self {
            channel,
            opened,
            embeds: Vec::new(),
            relayed: Vec::new(),
        }
    }

    // A relayed line from the game names its chat, and a bridge answer names none.
    pub fn add(&mut self, embed: Embed, chat: Option<Chat>) -> Result<(), Embed> {
        self.join(embed)?;
        if let Some(chat) = chat {
            match self.relayed.iter_mut().find(|relayed| relayed.chat == chat) {
                Some(relayed) => relayed.messages += 1,
                None => self.relayed.push(Relayed { chat, messages: 1 }),
            }
        }
        Ok(())
    }

    // A post holds one player, so a reply to it names that player.
    fn join(&mut self, embed: Embed) -> Result<(), Embed> {
        if let Some(first) = self.embeds.first()
            && (first.author != embed.author || first.color != embed.color)
        {
            return Err(embed);
        }
        let text = self.text_length();
        let length = embed.description.chars().count();
        if let Some(last) = self.embeds.last_mut()
            && last.description.chars().count() + 1 + length <= MAX_DESCRIPTION
            && text + 1 + length <= MAX_POST_TEXT
        {
            last.description.push('\n');
            last.description.push_str(&embed.description);
            return Ok(());
        }
        if text + embed.author_length() + length <= MAX_POST_TEXT {
            self.embeds.push(embed);
            return Ok(());
        }
        Err(embed)
    }

    pub fn post(self) -> Action {
        Action::PostEmbeds {
            channel: self.channel,
            embeds: self.embeds,
            relayed: self.relayed,
        }
    }

    fn text_length(&self) -> usize {
        self.embeds
            .iter()
            .map(|embed| embed.author_length() + embed.description.chars().count())
            .sum()
    }
}

impl Core {
    pub(super) fn add_to_batch(
        &mut self,
        channel: NonZeroU64,
        embed: Embed,
        chat: Option<Chat>,
        now: Instant,
    ) -> Vec<Action> {
        let index = match self
            .batches
            .iter()
            .position(|batch| batch.channel == channel)
        {
            Some(index) => index,
            None => {
                self.batches.push(Batch::new(channel, now));
                self.batches.len() - 1
            }
        };
        let Err(embed) = self.batches[index].add(embed, chat) else {
            return vec![];
        };
        let mut fresh = Batch::new(channel, now);
        let _ = fresh.add(embed, chat);
        vec![std::mem::replace(&mut self.batches[index], fresh).post()]
    }

    pub(super) fn post_now(&mut self, channel: NonZeroU64, embed: Embed) -> Vec<Action> {
        let post = Action::PostEmbeds {
            channel,
            embeds: vec![embed],
            relayed: Vec::new(),
        };
        self.post_after_batches(channel, post)
    }

    // Lines that wait for their post go out first, so the new post keeps its place.
    pub(super) fn post_after_batches(&mut self, channel: NonZeroU64, post: Action) -> Vec<Action> {
        let mut actions: Vec<Action> = self
            .batches
            .extract_if(.., |batch| batch.channel == channel)
            .map(Batch::post)
            .collect();
        actions.push(post);
        actions
    }
}

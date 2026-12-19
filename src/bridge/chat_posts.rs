use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::cards::{RED, alert, chat_line_head, escaped, unix};
use super::chat_authors::Author;
use super::components::COMPONENTS;
use super::directory::valid_player_name;
use super::disabled::Feature;
use super::head_emojis::{HEAD_GAP, HEAD_ROOM};
use super::posts::Owner;
use super::{Action, Card, Chat, Core, MessageRef, PlayerUuid, Post, Relayed};

// Lines from about this long go into one Discord post, to stay under Discord's rate limit.
pub const BATCH_WINDOW: Duration = Duration::from_secs(1);
// Hypixel shows players without a rank in gray.
pub const NO_RANK_COLOR: u32 = 0xAAAAAA;
// After Discord refuses the webhook of a channel, its lines go as embeds this long, and then the
// bridge tries the webhook again.
const REFUSAL: Duration = Duration::from_secs(3600);
// The container, and in it the section of the name, the text, the time and the thumbnail.
const HEAD_CARD_COMPONENTS: usize = 6;
// The time under a card's text, such as "-# <t:1700000000:t>".
const TIME_ROOM: usize = 20;
// Replies to older posts name nobody.
const REMEMBERED_POSTS: usize = 1000;

// How relayed lines from the game look in Discord.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChatStyle {
    // The head and name as the author of an embed, in the rank color.
    Embed,
    // The name in bold, the lines, and the time, in a card of the rank color.
    Card,
    // The card style with the player's head as the card's thumbnail.
    HeadCard,
    // A webhook posts the card as the player.
    PlayerCard,
    // A webhook posts the lines as the player.
    Player,
}

impl ChatStyle {
    pub(super) fn as_player(self) -> bool {
        matches!(self, ChatStyle::PlayerCard | ChatStyle::Player)
    }
}

// The one embed of the bridge: a relayed chat line in the embed style.
#[derive(Debug, PartialEq)]
pub struct ChatEmbed {
    pub name: String,
    pub head: String,
    pub color: u32,
    pub text: String,
}

// The lines of one player in one post, in the chat style.
#[derive(Debug, PartialEq)]
pub enum RelayedLines {
    Embeds(Vec<ChatEmbed>),
    Card(Card),
    PlayerCard { player: AsPlayer, card: Card },
    Player { player: AsPlayer, text: String },
}

// The name and head that a webhook posts as.
#[derive(Debug, PartialEq)]
pub struct AsPlayer {
    pub name: String,
    pub avatar: String,
}

// One post of relayed lines, and the messages of each chat in it.
#[derive(Debug, PartialEq)]
pub struct ChatPost {
    pub channel: NonZeroU64,
    pub lines: RelayedLines,
    pub relayed: Vec<Relayed>,
}

// A line for Discord: the player's name without the rank, and the rank color.
pub struct RelayLine {
    pub name: String,
    pub color: u32,
    pub text: String,
    pub author: Author,
}

// Reads the player name back from an embed of the embed style. Only a chat embed has the head
// of the named player as its icon.
pub fn relayed_player<'a>(author_line: &'a str, icon_url: Option<&str>) -> Option<&'a str> {
    (icon_url == Some(chat_line_head(author_line).as_str())).then_some(author_line)
}

// Reads the player name back from a card of the card or head card style, whose first text is
// only the name in bold, after the player's head emoji if it has one. A card from before the
// name had a text of its own holds the lines under it.
pub fn carded_player(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    let first = match first.split_once(HEAD_GAP) {
        Some((head, name)) if head.starts_with("<:") && head.ends_with('>') => name,
        _ => first,
    };
    let name = first
        .strip_prefix("**")?
        .strip_suffix("**")?
        .replace("\\_", "_");
    valid_player_name(&name).then_some(name)
}

// Game text keeps the markdown that players use on purpose, such as bold and spoilers. Markdown
// that could make a line pass for something else shows as typed: a heading, subtext or block
// quote at the start of a line, a masked link, and a `<...>` token such as a mention or a
// timestamp. A backslash shows as typed too, so it cannot undo the escape before `<` or `[`.
fn shown_as_typed(text: &str) -> String {
    let lines = text.split('\n').map(|line| {
        let mut shown = String::with_capacity(line.len());
        let indent = line.len() - line.trim_start_matches(' ').len();
        for (at, character) in line.char_indices() {
            let starts_block = at == indent
                && ["#", "-#", ">"]
                    .iter()
                    .any(|mark| line[at..].starts_with(mark));
            if starts_block || matches!(character, '\\' | '<' | '[') {
                shown.push('\\');
            }
            shown.push(character);
        }
        shown
    });
    lines.collect::<Vec<_>>().join("\n")
}

pub struct Batch {
    pub channel: NonZeroU64,
    pub opened: Instant,
    style: ChatStyle,
    name: String,
    // A post holds one player, so its first line names the author.
    author: Author,
    color: u32,
    parts: Vec<String>,
    relayed: Vec<Relayed>,
}

impl Batch {
    fn new(channel: NonZeroU64, style: ChatStyle, line: &RelayLine, opened: Instant) -> Self {
        Self {
            channel,
            opened,
            style,
            name: line.name.clone(),
            author: line.author,
            color: line.color,
            parts: Vec::new(),
            relayed: Vec::new(),
        }
    }

    // A relayed line from the game names its chat, and a bridge answer names none.
    fn add(
        &mut self,
        style: ChatStyle,
        line: RelayLine,
        chat: Option<Chat>,
    ) -> Result<(), RelayLine> {
        self.join(style, line)?;
        if let Some(chat) = chat {
            match self.relayed.iter_mut().find(|relayed| relayed.chat == chat) {
                Some(relayed) => relayed.messages += 1,
                None => self.relayed.push(Relayed { chat, messages: 1 }),
            }
        }
        Ok(())
    }

    // A post holds one player, so a reply to it names that player.
    fn join(&mut self, style: ChatStyle, line: RelayLine) -> Result<(), RelayLine> {
        if style != self.style || line.name != self.name || line.color != self.color {
            return Err(line);
        }
        if let Some(last) = self.parts.last() {
            let mut parts = self.parts.clone();
            parts.pop();
            parts.push(format!("{last}\n{}", line.text));
            if self.fits(&parts) {
                self.parts = parts;
                return Ok(());
            }
        }
        let mut parts = self.parts.clone();
        parts.push(line.text);
        if self.fits(&parts) {
            self.parts = parts;
            return Ok(());
        }
        Err(RelayLine {
            text: parts.pop().unwrap_or_default(),
            ..line
        })
    }

    // Discord's limits: 10 embeds of 4096 characters and 6000 in all, the text of a card 4000,
    // 40 components in a card, and the content of a message 2000.
    fn fits(&self, parts: &[String]) -> bool {
        let length = |text: &str| text.chars().count();
        let text: usize = parts.iter().map(|part| length(part)).sum();
        let name = length(&self.name);
        match self.style {
            ChatStyle::Embed => {
                parts.len() <= 10
                    && parts.iter().all(|part| length(part) <= 4096)
                    && text + name * parts.len() <= 6000
            }
            ChatStyle::Card => {
                parts.len() == 1 && HEAD_ROOM + length(&self.title()) + text + TIME_ROOM <= 4000
            }
            ChatStyle::HeadCard => {
                parts.len() == 1
                    && HEAD_CARD_COMPONENTS <= COMPONENTS
                    && length(&self.title()) + text + TIME_ROOM <= 4000
            }
            ChatStyle::PlayerCard => parts.len() == 1 && text <= 4000,
            ChatStyle::Player => parts.len() == 1 && text <= 2000,
        }
    }

    fn title(&self) -> String {
        format!("**{}**", escaped(&self.name))
    }

    fn card(&self, sections: Vec<String>) -> Card {
        Card::new(self.color, None, sections, Vec::new())
    }

    fn as_player(&self, avatar: String) -> AsPlayer {
        AsPlayer {
            name: self.name.clone(),
            avatar,
        }
    }

    fn lines(&self, at: SystemTime) -> RelayedLines {
        let text = self.parts.join("\n");
        let avatar = chat_line_head(&self.name);
        match self.style {
            ChatStyle::Embed => RelayedLines::Embeds(
                self.parts
                    .iter()
                    .map(|part| ChatEmbed {
                        name: self.name.clone(),
                        head: avatar.clone(),
                        color: self.color,
                        text: part.clone(),
                    })
                    .collect(),
            ),
            ChatStyle::Card | ChatStyle::HeadCard => {
                let time = format!("-# <t:{}:t>", unix(at));
                let head = if self.style == ChatStyle::HeadCard {
                    self.author.thumbnail()
                } else {
                    self.author.head()
                };
                let card = Card {
                    head,
                    spaced: true,
                    ..self.card(vec![self.title(), text, time])
                };
                RelayedLines::Card(card)
            }
            ChatStyle::PlayerCard => RelayedLines::PlayerCard {
                player: self.as_player(avatar),
                card: self.card(vec![text]),
            },
            ChatStyle::Player => RelayedLines::Player {
                player: self.as_player(avatar),
                text,
            },
        }
    }
}

#[derive(Default)]
pub(super) struct ChatPosts {
    // The lines that wait for their post, at most one batch for each channel.
    batches: Vec<Batch>,
    // By the message ID of a post in a player style, its author.
    players: VecDeque<(NonZeroU64, Author)>,
    // When Discord last refused the webhook of each channel.
    refused: HashMap<NonZeroU64, Instant>,
}

impl ChatPosts {
    pub fn player_of(&self, message: NonZeroU64) -> Option<&PlayerUuid> {
        self.players
            .iter()
            .find(|(post, _)| *post == message)
            .and_then(|(_, author)| match author {
                Author::Found(uuid) => Some(uuid),
                Author::Finding(_) | Author::Unknown => None,
            })
    }

    fn refused(&self, channel: NonZeroU64, now: Instant) -> bool {
        self.refused
            .get(&channel)
            .is_some_and(|&at| now.duration_since(at) < REFUSAL)
    }
}

impl Core {
    // Discord refuses a webhook whose name holds "discord" or "clyde", so such a player's lines
    // go as embeds.
    fn chat_style(&self, channel: NonZeroU64, name: &str, now: Instant) -> ChatStyle {
        let style = self.settings.chat_style();
        let lower = name.to_ascii_lowercase();
        let refused = self.chat_posts.refused(channel, now)
            || !self.can_run(Feature::ChatStyle)
            || lower.contains("discord")
            || lower.contains("clyde");
        if style.as_player() && refused {
            ChatStyle::Embed
        } else {
            style
        }
    }

    pub(super) fn add_to_batch(
        &mut self,
        channel: NonZeroU64,
        mut line: RelayLine,
        chat: Option<Chat>,
        now: Instant,
    ) -> Vec<Action> {
        line.text = shown_as_typed(&line.text);
        let style = self.chat_style(channel, &line.name, now);
        let index = match self
            .chat_posts
            .batches
            .iter()
            .position(|batch| batch.channel == channel)
        {
            Some(index) => index,
            None => {
                self.chat_posts
                    .batches
                    .push(Batch::new(channel, style, &line, now));
                self.chat_posts.batches.len() - 1
            }
        };
        let Err(line) = self.chat_posts.batches[index].add(style, line, chat) else {
            return vec![];
        };
        let mut fresh = Batch::new(channel, style, &line, now);
        let _ = fresh.add(style, line, chat);
        let full = std::mem::replace(&mut self.chat_posts.batches[index], fresh);
        vec![self.post_batch(full)]
    }

    // A post in the embed or card style names its player itself, and the core waits for the
    // message ID of a webhook's post.
    pub(super) fn post_batch(&mut self, batch: Batch) -> Action {
        let post = ChatPost {
            channel: batch.channel,
            lines: batch.lines(self.wall_time(batch.opened)),
            relayed: batch.relayed.clone(),
        };
        if !batch.style.as_player() {
            return Action::PostChat(post);
        }
        self.posts.post(Owner::Chat(batch), Post::Chat(post)).1
    }

    pub(super) fn post_due_batches(&mut self, now: Instant) -> Vec<Action> {
        let (due, open): (Vec<Batch>, _) = std::mem::take(&mut self.chat_posts.batches)
            .into_iter()
            .partition(|batch| now.duration_since(batch.opened) >= BATCH_WINDOW);
        self.chat_posts.batches = open;
        due.into_iter()
            .map(|batch| self.post_batch(batch))
            .collect()
    }

    pub(super) fn post_all_batches(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.chat_posts.batches)
            .into_iter()
            .map(|batch| self.post_batch(batch))
            .collect()
    }

    pub(super) fn post_now(&mut self, channel: NonZeroU64, card: Card) -> Vec<Action> {
        self.post_after_batches(channel, Action::PostCard { channel, card })
    }

    // Lines that wait for their post go out first, so the new post keeps its place.
    pub(super) fn post_after_batches(&mut self, channel: NonZeroU64, post: Action) -> Vec<Action> {
        if !self.access().can_post(channel) {
            return vec![];
        }
        let waiting: Vec<Batch> = self
            .chat_posts
            .batches
            .extract_if(.., |batch| batch.channel == channel)
            .collect();
        let mut actions: Vec<Action> = waiting
            .into_iter()
            .map(|batch| self.post_batch(batch))
            .collect();
        actions.push(post);
        actions
    }

    // The lookup of the author can answer before or after Discord names the message.
    pub(super) fn chat_posted(&mut self, batch: Batch, message: Option<MessageRef>) {
        let Some(message) = message else {
            return;
        };
        let players = &mut self.chat_posts.players;
        if players.len() == REMEMBERED_POSTS {
            players.pop_front();
        }
        players.push_back((message.message, batch.author));
    }

    pub(super) fn chat_post_author_found(&mut self, line: u64, author: Author) {
        let finding = Author::Finding(line);
        let batches = self
            .chat_posts
            .batches
            .iter_mut()
            .chain(self.posts.chat_batches());
        let authors = batches.map(|batch| &mut batch.author);
        let posted = self.chat_posts.players.iter_mut().map(|(_, author)| author);
        for waiting in authors.chain(posted) {
            if *waiting == finding {
                *waiting = author;
            }
        }
    }

    pub(super) fn forget_webhook_refusal(&mut self, channel: NonZeroU64) {
        self.chat_posts.refused.remove(&channel);
    }

    // Without Manage Webhooks, the lines go as embeds, and the alert says once how to fix it.
    pub(super) fn webhook_refused(&mut self, mut batch: Batch, now: Instant) -> Vec<Action> {
        let channel = batch.channel;
        let alerted = self.chat_posts.refused(channel, now);
        self.chat_posts.refused.insert(channel, now);
        batch.style = ChatStyle::Embed;
        let mut actions = vec![self.post_batch(batch)];
        if !alerted {
            let text = format!(
                "Hybridge needs the Manage Webhooks permission in <#{channel}> to post chat lines \
                 as the player, so it posts them as embeds for now. Give the bot Manage Webhooks \
                 in that channel, or pick another chat style on the Messages page of /config."
            );
            actions.push(Action::alert(alert(text, RED)));
        }
        actions
    }
}

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::cards::{RED, alert, chat_line_head, escaped, unix};
use super::chat_authors::Author;
use super::chat_look::{HeadSize, Look, Shape, Speaker};
use super::components::COMPONENTS;
use super::directory::valid_player_name;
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
// The container, and in it the section of the name, the text, the footer and the thumbnail.
const HEAD_CARD_COMPONENTS: usize = 6;
// The longest time in a card's footer, for the room that it takes.
const LONGEST_TIME: &str = "<t:99999999999:t>";
// Replies to older posts name nobody.
const REMEMBERED_POSTS: usize = 1000;

// The one embed of the bridge: relayed chat lines in the embed look. The guild rank's tag goes
// in the footer, and the time in Unix seconds is the embed's timestamp.
#[derive(Debug, PartialEq)]
pub struct ChatEmbed {
    pub name: String,
    pub head: Option<String>,
    pub color: Option<u32>,
    pub text: String,
    pub footer: Option<String>,
    pub time: Option<u64>,
}

// The lines of one player in one post, in the chat look.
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

// A line for Discord and its player, who is boxed to keep a refused line small.
pub struct RelayLine {
    pub speaker: Box<Speaker>,
    pub text: String,
    pub author: Author,
}

// The name without the Hypixel rank before it, as in "[MVP+] Steve".
fn without_rank(name: &str) -> &str {
    match name.split_once("] ") {
        Some((_, rest)) if name.starts_with('[') => rest,
        _ => name,
    }
}

// Reads the player name back from an embed of the embed look. A chat embed without a head has no
// icon, and with one it has the head of the named player.
pub fn relayed_player<'a>(author_line: &'a str, icon_url: Option<&str>) -> Option<&'a str> {
    let name = without_rank(author_line);
    let head = icon_url.is_none_or(|icon| icon == chat_line_head(name));
    (head && valid_player_name(name)).then_some(name)
}

// Reads the player name back from the name of a webhook's post as the player, such as
// "[MVP+] Steve [SWEAT]".
pub fn webhook_player(name: &str) -> Option<&str> {
    let name = without_rank(name);
    let name = match name.rsplit_once(" [") {
        Some((name, tag)) if tag.ends_with(']') => name,
        _ => name,
    };
    valid_player_name(name).then_some(name)
}

// Reads the player name back from a card of the card look, whose first text is only the name in
// bold, after the player's head emoji if it has one. A card from before the name had a text of
// its own holds the lines under it.
pub fn carded_player(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    let first = match first.split_once(HEAD_GAP) {
        Some((head, name)) if head.starts_with("<:") && head.ends_with('>') => name,
        _ => first,
    };
    let name = first.strip_prefix("**")?.strip_suffix("**")?;
    let name = without_rank(name).replace("\\_", "_");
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
    pub(super) look: Look,
    // A post holds one player, so its first line names the speaker and the author.
    speaker: Box<Speaker>,
    author: Author,
    parts: Vec<String>,
    relayed: Vec<Relayed>,
}

impl Batch {
    fn new(channel: NonZeroU64, look: Look, line: &RelayLine, opened: Instant) -> Self {
        Self {
            channel,
            opened,
            look,
            speaker: line.speaker.clone(),
            author: line.author,
            parts: Vec::new(),
            relayed: Vec::new(),
        }
    }

    // A relayed line from the game names its chat, and a bridge answer names none.
    fn add(&mut self, look: Look, line: RelayLine, chat: Option<Chat>) -> Result<(), RelayLine> {
        self.join(look, line)?;
        if let Some(chat) = chat {
            match self.relayed.iter_mut().find(|relayed| relayed.chat == chat) {
                Some(relayed) => relayed.messages += 1,
                None => self.relayed.push(Relayed { chat, messages: 1 }),
            }
        }
        Ok(())
    }

    // A post holds one player, so a reply to it names that player.
    fn join(&mut self, look: Look, line: RelayLine) -> Result<(), RelayLine> {
        if look != self.look || look.shown(&line.speaker) != look.shown(&self.speaker) {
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

    // Discord's limits: 10 embeds of 4096 characters and 6000 in all with their names and
    // footers, the text of a card 4000, 40 components in a card, the name of a webhook's post 80,
    // and the content of a message 2000.
    fn fits(&self, parts: &[String]) -> bool {
        let length = |text: &str| text.chars().count();
        let text: usize = parts.iter().map(|part| length(part)).sum();
        match self.look.shape {
            Shape::Embed { .. } => {
                let name = length(&self.look.name(&self.speaker));
                let footer = self.look.tag(&self.speaker).map_or(0, length);
                parts.len() <= 10
                    && parts.iter().all(|part| length(part) <= 4096)
                    && text + (name + footer) * parts.len() <= 6000
            }
            Shape::Card { head, .. } => {
                let head = if head == HeadSize::Small {
                    HEAD_ROOM
                } else {
                    0
                };
                let footer = self
                    .footer(LONGEST_TIME)
                    .map_or(0, |footer| length(&footer));
                parts.len() == 1
                    && HEAD_CARD_COMPONENTS <= COMPONENTS
                    && head + length(&self.title()) + text + footer <= 4000
            }
            Shape::AsPlayer { card } => {
                let most = if card { 4000 } else { 2000 };
                let name = length(&self.look.webhook_name(&self.speaker));
                parts.len() == 1 && text <= most && name <= 80
            }
        }
    }

    fn title(&self) -> String {
        format!("**{}**", escaped(&self.look.name(&self.speaker)))
    }

    // The small line under a card's lines, such as "-# SWEAT · <t:1700000000:t>".
    fn footer(&self, time: &str) -> Option<String> {
        let Shape::Card { time: timed, .. } = self.look.shape else {
            return None;
        };
        let tag = self.look.tag(&self.speaker).map(escaped);
        let parts: Vec<String> = tag.into_iter().chain(timed.then(|| time.into())).collect();
        (!parts.is_empty()).then(|| format!("-# {}", parts.join(" · ")))
    }

    fn card(&self, sections: Vec<String>) -> Card {
        Card {
            color: self.look.color(self.speaker.colors),
            head: None,
            sections,
            buttons: Vec::new(),
            footnote: None,
            spaced: false,
        }
    }

    fn as_player(&self, avatar: String) -> AsPlayer {
        AsPlayer {
            name: self.look.webhook_name(&self.speaker),
            avatar,
        }
    }

    fn lines(&self, at: SystemTime) -> RelayedLines {
        let text = self.parts.join("\n");
        let avatar = chat_line_head(&self.speaker.name);
        match self.look.shape {
            Shape::Embed { head, time } => RelayedLines::Embeds(
                self.parts
                    .iter()
                    .map(|part| ChatEmbed {
                        name: self.look.name(&self.speaker),
                        head: head.then(|| avatar.clone()),
                        color: self.look.color(self.speaker.colors),
                        text: part.clone(),
                        footer: self.look.tag(&self.speaker).map(String::from),
                        time: time.then(|| unix(at)),
                    })
                    .collect(),
            ),
            Shape::Card { head, .. } => {
                let mut sections = vec![self.title(), text];
                sections.extend(self.footer(&format!("<t:{}:t>", unix(at))));
                let head = match head {
                    HeadSize::Off => None,
                    HeadSize::Small => self.author.head(),
                    HeadSize::Large => self.author.thumbnail(),
                };
                RelayedLines::Card(Card {
                    head,
                    spaced: true,
                    ..self.card(sections)
                })
            }
            Shape::AsPlayer { card: true } => RelayedLines::PlayerCard {
                player: self.as_player(avatar),
                card: self.card(vec![text]),
            },
            Shape::AsPlayer { card: false } => RelayedLines::Player {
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
    // By the message ID of a post as the player, its author.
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

    pub(super) fn refused(&self, channel: NonZeroU64, now: Instant) -> bool {
        self.refused
            .get(&channel)
            .is_some_and(|&at| now.duration_since(at) < REFUSAL)
    }
}

impl Core {
    pub(super) fn add_to_batch(
        &mut self,
        channel: NonZeroU64,
        mut line: RelayLine,
        chat: Option<Chat>,
        now: Instant,
    ) -> Vec<Action> {
        line.text = shown_as_typed(&line.text);
        let look = self.look(channel, &line.speaker, now);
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
                    .push(Batch::new(channel, look, &line, now));
                self.chat_posts.batches.len() - 1
            }
        };
        let Err(line) = self.chat_posts.batches[index].add(look, line, chat) else {
            return vec![];
        };
        let mut fresh = Batch::new(channel, look, &line, now);
        let _ = fresh.add(look, line, chat);
        let full = std::mem::replace(&mut self.chat_posts.batches[index], fresh);
        vec![self.post_batch(full)]
    }

    // A post in the embed or card look names its player itself, and the core waits for the
    // message ID of a webhook's post.
    pub(super) fn post_batch(&mut self, batch: Batch) -> Action {
        let post = ChatPost {
            channel: batch.channel,
            lines: batch.lines(self.wall_time(batch.opened)),
            relayed: batch.relayed.clone(),
        };
        if !batch.look.as_player() {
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
        batch.look = batch.look.instead_of_webhook();
        let mut actions = vec![self.post_batch(batch)];
        if !alerted {
            let text = format!(
                "Hybridge needs the Manage Webhooks permission in <#{channel}> to post chat lines \
                 as the player, so it posts them as embeds for now. Give the bot Manage Webhooks \
                 in that channel, or pick another chat look on the Chat look page of /config."
            );
            actions.push(Action::alert(alert(text, RED)));
        }
        actions
    }
}

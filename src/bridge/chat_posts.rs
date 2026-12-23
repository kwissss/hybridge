use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::cards::{RED, alert, chat_line_head, unix};
use super::chat_authors::Author;
use super::chat_look::{LineAuthor, Look, Shape};
use super::directory::valid_player_name;
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::head_emojis::HEAD_GAP;
use super::posts::Owner;
use super::{Action, AlertKind, Card, Chat, ChatLook, Core, MessageRef, PlayerUuid, Post, Relayed};

// Hypixel shows players without a rank in gray.
pub const NO_RANK_COLOR: u32 = 0xAAAAAA;
// After Discord refuses the webhook of a channel, its lines go as embeds this long, and then the
// bridge tries the webhook again.
const REFUSAL: Duration = Duration::from_secs(3600);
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

// The line of a post, in the chat look.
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

// The post of one relayed line, and the chat of a line from the game.
#[derive(Debug, PartialEq)]
pub struct ChatPost {
    pub channel: NonZeroU64,
    pub lines: RelayedLines,
    pub relayed: Vec<Relayed>,
}

// A line for Discord and its author, who is boxed to keep a waiting post small.
pub struct RelayLine {
    pub(super) author: Box<LineAuthor>,
    pub text: String,
    // An outside service wrote the text, and no player wrote its markdown on purpose.
    pub outside: bool,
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
// bold, after the player's head emoji if it has one.
pub fn carded_player(first: &str) -> Option<String> {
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

// A relayed line in its look. A post as the player keeps it until Discord names the message.
pub struct LinePost {
    channel: NonZeroU64,
    at: Instant,
    pub(super) look: Look,
    author: Box<LineAuthor>,
    text: String,
    relayed: Vec<Relayed>,
}

impl LinePost {
    // A relayed line from the game names its chat, and a bridge answer names none.
    fn new(
        channel: NonZeroU64,
        look: Look,
        line: RelayLine,
        chat: Option<Chat>,
        at: Instant,
    ) -> Self {
        Self {
            channel,
            at,
            look,
            author: line.author,
            text: line.text,
            relayed: chat
                .map(|chat| Relayed { chat, messages: 1 })
                .into_iter()
                .collect(),
        }
    }

    fn title(&self) -> String {
        format!("**{}**", OutsideText::from(self.look.name(&self.author)))
    }

    // The small line under a card's lines, such as "-# SWEAT · <t:1700000000:t>".
    fn footer(&self, time: &str) -> Option<String> {
        let Shape::Card { time: timed, .. } = self.look.shape else {
            return None;
        };
        let tag = self.look.tag(&self.author).map(OutsideText::from);
        let parts: Vec<String> = tag
            .map(|tag| tag.to_string())
            .into_iter()
            .chain(timed.then(|| time.into()))
            .collect();
        (!parts.is_empty()).then(|| format!("-# {}", parts.join(" · ")))
    }

    fn card(&self, sections: Vec<String>) -> Card {
        Card {
            color: self.look.color(self.author.colors),
            head: None,
            waits: None,
            sections,
            buttons: Vec::new(),
            footnote: None,
            spaced: false,
        }
    }

    fn as_player(&self, avatar: String) -> AsPlayer {
        AsPlayer {
            name: self.look.webhook_name(&self.author),
            avatar,
        }
    }

    fn lines(&self, at: SystemTime) -> RelayedLines {
        let text = self.text.clone();
        let avatar = chat_line_head(&self.author.name);
        match self.look.shape {
            Shape::Embed { head, time } => RelayedLines::Embeds(vec![ChatEmbed {
                name: self.look.name(&self.author),
                head: head.then_some(avatar),
                color: self.look.color(self.author.colors),
                text,
                footer: self.look.tag(&self.author).map(String::from),
                time: time.then(|| unix(at)),
            }]),
            Shape::Card { head, .. } => {
                let mut sections = vec![self.title(), text];
                sections.extend(self.footer(&format!("<t:{}:t>", unix(at))));
                let mut card = Card {
                    spaced: true,
                    ..self.card(sections)
                };
                self.author.lookup.show_head(head, &mut card);
                RelayedLines::Card(card)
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

// Why Discord refused the webhook of a channel.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum WebhookRefusal {
    NoPermission,
    ChannelFull,
}

#[derive(Default)]
pub(super) struct ChatPosts {
    // By the message ID of a post as the player, its author.
    players: VecDeque<(NonZeroU64, Author)>,
    // When Discord last refused the webhook of each channel, and why. A post as the player clears
    // it.
    refused: HashMap<NonZeroU64, (Instant, WebhookRefusal)>,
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
            .is_some_and(|&(at, _)| now.duration_since(at) < REFUSAL)
    }
}

impl Core {
    pub(super) fn post_line(
        &mut self,
        channel: NonZeroU64,
        mut line: RelayLine,
        chat: Option<Chat>,
        now: Instant,
    ) -> Vec<Action> {
        line.text = if line.outside {
            OutsideText::from(&line.text).to_string()
        } else {
            shown_as_typed(&line.text)
        };
        let look = self.look(channel, &line.author, now);
        vec![self.post_chat(LinePost::new(channel, look, line, chat, now))]
    }

    // A post in the embed or card look names its player itself, and the core waits for the
    // message ID of a webhook's post.
    fn post_chat(&mut self, line: LinePost) -> Action {
        let post = ChatPost {
            channel: line.channel,
            lines: line.lines(self.wall_time(line.at)),
            relayed: line.relayed.clone(),
        };
        if !line.look.as_player() {
            return Action::PostChat(post);
        }
        self.posts.post(Owner::Chat(line), Post::Chat(post)).1
    }

    // The lookup of the author can answer before or after Discord names the message.
    pub(super) fn chat_posted(&mut self, line: LinePost, message: Option<MessageRef>) {
        let Some(message) = message else {
            return;
        };
        self.forget_webhook_refusal(message.channel);
        let players = &mut self.chat_posts.players;
        if players.len() == REMEMBERED_POSTS {
            players.pop_front();
        }
        players.push_back((message.message, line.author.lookup));
    }

    pub(super) fn chat_post_author_found(&mut self, line: u64, author: Author) {
        let finding = Author::Finding(line);
        let authors = self.posts.line_posts().map(|line| &mut line.author.lookup);
        let posted = self.chat_posts.players.iter_mut().map(|(_, author)| author);
        for waiting in authors.chain(posted) {
            if *waiting == finding {
                *waiting = author;
            }
        }
    }

    // A change of the look or a channel later leaves the lookup to the first post.
    pub(super) fn prepare_webhooks(&self) -> Vec<Action> {
        if self.settings.chat_look() != ChatLook::AsPlayer || !self.can_run(Feature::ChatLook) {
            return vec![];
        }
        [Chat::Guild, Chat::Officer]
            .into_iter()
            .filter_map(|chat| self.bridge_channel(chat))
            .map(Action::PrepareWebhook)
            .collect()
    }

    pub(super) fn forget_webhook_refusal(&mut self, channel: NonZeroU64) {
        self.chat_posts.refused.remove(&channel);
    }

    // Without a webhook, the lines go as embeds, and the alert says once how to fix it.
    pub(super) fn webhook_refused(
        &mut self,
        mut line: LinePost,
        refusal: WebhookRefusal,
        now: Instant,
    ) -> Vec<Action> {
        let channel = line.channel;
        let recent = self.chat_posts.refused(channel, now);
        let last = self.chat_posts.refused.insert(channel, (now, refusal));
        let alerted = match refusal {
            WebhookRefusal::NoPermission => recent,
            WebhookRefusal::ChannelFull => last.is_some_and(|(_, last)| last == refusal),
        };
        line.look = self.postable_look(channel, line.look.instead_of_webhook());
        let instead = line.look.shape.plural();
        let mut actions = vec![self.post_chat(line)];
        if !alerted {
            let text = match refusal {
                WebhookRefusal::NoPermission => format!(
                    "Hybridge needs the Manage Webhooks permission in <#{channel}> to post chat \
                     lines as the player, so it posts them as {instead} for now. Give the bot \
                     Manage Webhooks in that channel, or pick another chat look on the Chat look \
                     page of /config."
                ),
                WebhookRefusal::ChannelFull => format!(
                    "<#{channel}> has no room for another webhook, so chat lines show there as \
                     {instead} for now. Delete a webhook in that channel, then wait up to an hour."
                ),
            };
            actions.push(Action::alert(AlertKind::WebhookRefused, alert(text, RED)));
        }
        actions
    }
}

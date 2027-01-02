use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::blank_marks::BlankMarkPost;
use super::cards::{RED, chat_line_head, unix};
use super::chat_authors::Author;
use super::chat_look::{LineAuthor, Look, Shape};
use super::directory::valid_player_name;
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::head_emojis::HEAD_GAP;
use super::log_entry::LogEntry;
use super::posts::Owner;
use super::reactions::PlayerLine;
use super::{
    Action, AlertKind, Card, Chat, ChatLook, Core, Mark, PlayerUuid, Post, PostOutcome, Relayed,
};

// Hypixel shows players without a rank in gray.
pub const NO_RANK_COLOR: u32 = 0xAAAAAA;
// After Discord refuses the webhook of a channel, its lines go as cards this long, and then the
// bridge tries the webhook again.
const REFUSAL: Duration = Duration::from_secs(3600);
// Replies to older posts name nobody, and reactions to them do nothing.
const REMEMBERED_POSTS: usize = 1000;

// The line of a post, in the chat look.
#[derive(Debug, PartialEq)]
pub enum RelayedLines {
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
    // The only Discord members that the post may ping.
    pub pings: Vec<NonZeroU64>,
    pub relayed: Vec<Relayed>,
}

// A line for Discord and its author, who is boxed to keep a waiting post small.
pub struct RelayLine {
    pub(super) author: Box<LineAuthor>,
    pub text: String,
}

// The name without the Hypixel rank before it, as in "[MVP+] Steve".
fn without_rank(name: &str) -> &str {
    match name.split_once("] ") {
        Some((_, rest)) if name.starts_with('[') => rest,
        _ => name,
    }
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

// The text of an answer and its last line in small text, which a card shows with a gap between them.
fn apart(text: String) -> (String, Option<String>) {
    match text.rsplit_once('\n') {
        Some((text, last)) if last.starts_with("-# ") => (text.into(), Some(last.into())),
        _ => (text, None),
    }
}

// A relayed line in its look. A post of a player's line and a post as the player keep it until
// Discord names the message.
pub struct LinePost {
    channel: NonZeroU64,
    at: Instant,
    pub(super) look: Look,
    author: Box<LineAuthor>,
    text: String,
    pings: Vec<NonZeroU64>,
    // The chat of a line from the game, and its number there.
    from_game: Option<(Chat, u64)>,
    // While the post shows the blank mark.
    pub(super) blank: Option<BlankMarkPost>,
}

impl LinePost {
    // A relayed line from the game names its chat, and a bridge answer names none.
    fn new(
        channel: NonZeroU64,
        look: Look,
        line: RelayLine,
        from_game: Option<(Chat, u64)>,
        at: Instant,
    ) -> Self {
        Self {
            channel,
            at,
            look,
            author: line.author,
            text: line.text,
            pings: Vec::new(),
            from_game,
            blank: None,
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
            undivided_buttons: false,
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
            Shape::Card { head, .. } => {
                let footer = self.footer(&format!("<t:{}:t>", unix(at)));
                let (text, detail) = apart(text);
                // One section, because Discord takes only three beside a large head.
                let small: Vec<String> = detail.into_iter().chain(footer).collect();
                let mut sections = vec![self.title(), text];
                sections.extend((!small.is_empty()).then(|| small.join("\n")));
                let mut card = Card {
                    spaced: true,
                    undivided_buttons: false,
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

struct RememberedPost {
    message: NonZeroU64,
    author: Author,
    // None for an answer of the bridge.
    line: Option<PlayerLine>,
}

#[derive(Default)]
pub(super) struct ChatPosts {
    posts: VecDeque<RememberedPost>,
    // When Discord last refused the webhook of each channel, and why. A post as the player clears
    // it.
    refused: HashMap<NonZeroU64, (Instant, WebhookRefusal)>,
}

impl ChatPosts {
    pub fn player_of(&self, message: NonZeroU64) -> Option<&PlayerUuid> {
        self.posts
            .iter()
            .find(|post| post.message == message)
            .and_then(|post| match &post.author {
                Author::Found(uuid) => Some(uuid),
                Author::Finding(_) | Author::Unknown => None,
            })
    }

    // The player's line that the post shows.
    pub(super) fn player_line(&mut self, message: NonZeroU64) -> Option<&mut PlayerLine> {
        (self.posts.iter_mut())
            .find(|post| post.message == message)?
            .line
            .as_mut()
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
        // Only a line from the game names its chat. An answer of the bridge is Discord text,
        // escaped already, and it pings nobody.
        let pings = if chat.is_some() {
            let (text, pings) = self.with_name_pings(&shown_as_typed(&line.text));
            line.text = text;
            pings
        } else {
            Vec::new()
        };
        let look = self.look(channel, &line.author, now);
        let from_game = chat.map(|chat| (chat, self.reactions.count_line(chat)));
        let post = LinePost {
            pings,
            ..LinePost::new(channel, look, line, from_game, now)
        };
        vec![self.post_chat(post)]
    }

    // A card names its player itself, so the core needs the message ID only of a webhook's post,
    // and of a player's line for the reactions to it.
    fn post_chat(&mut self, line: LinePost) -> Action {
        let post = ChatPost {
            channel: line.channel,
            lines: line.lines(self.wall_time(line.at)),
            pings: line.pings.clone(),
            relayed: (line.from_game.iter())
                .map(|&(chat, _)| Relayed { chat, messages: 1 })
                .collect(),
        };
        if !line.look.as_player() && line.from_game.is_none() {
            return Action::PostChat(post);
        }
        self.posts.post(Owner::Chat(line), Post::Chat(post)).1
    }

    // The lookup of the author can answer before or after Discord names the message.
    pub(super) fn chat_posted(
        &mut self,
        line: LinePost,
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        // A card did not go through the webhook, so it says nothing about a refusal.
        if outcome != PostOutcome::Failed && line.look.as_player() {
            self.forget_webhook_refusal(line.channel);
        }
        let Some(message) = outcome.message() else {
            return vec![];
        };
        let posts = &mut self.chat_posts.posts;
        if posts.len() == REMEMBERED_POSTS {
            posts.pop_front();
        }
        posts.push_back(RememberedPost {
            message: message.message,
            author: line.author.lookup,
            line: (line.from_game).map(|(chat, number)| PlayerLine::new(chat, number, line.at)),
        });
        match line.blank {
            Some(blank) => self.blank_mark_posted(blank, Some(message), now),
            None => vec![],
        }
    }

    pub(super) fn chat_post_author_found(&mut self, line: u64, author: Author) {
        let finding = Author::Finding(line);
        let authors = self.posts.line_posts().map(|line| &mut line.author.lookup);
        let posted = (self.chat_posts.posts.iter_mut()).map(|post| &mut post.author);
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

    // Without a webhook, the lines go as cards, and the alert says once how to fix it.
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
        line.look = line.look.instead_of_webhook();
        let mut actions = vec![self.post_chat(line)];
        if !alerted {
            let (effect, to_do) = match refusal {
                WebhookRefusal::NoPermission => (
                    "Hybridge posts chat lines as cards for now, and not as the player.",
                    "Give the bot Manage Webhooks in that channel. Or pick another chat look on \
                     the Chat look page in `/config`.",
                ),
                WebhookRefusal::ChannelFull => (
                    "Chat lines show as cards for now, because the channel has no room for \
                     another webhook.",
                    "Delete a webhook in that channel. Then wait up to an hour.",
                ),
            };
            let entry = LogEntry::new(Mark::Error, "Chat look not possible", RED)
                .fact("Channel", format!("<#{channel}>"))
                .fact("Effect", effect)
                .fact("What to do", to_do);
            actions.push(Action::alert(AlertKind::WebhookRefused, entry));
        }
        actions
    }
}

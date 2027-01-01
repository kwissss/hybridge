use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::emoji_names::emoji_names;
use super::in_game::{GameLine, censor, speaker};
use super::{Action, Chat, Core, DiscordUser, LostReason};

// The numbers from here to MAX_AGE are first guesses, which the logged timings can correct.

// How long the first reaction of a line waits for reactions of others to join it.
const WAIT: Duration = Duration::from_secs(3);

// A line is old at the first of these two, because the line in the game quotes no message, so
// players could not tell what a reaction to an old one is about.
const MAX_NEWER_LINES: u64 = 20;
const MAX_AGE: Duration = Duration::from_secs(600);

// The reaction lines that one message gets, also when one of them was lost.
const MAX_LINES: u32 = 3;

// A member's reaction to a message on Discord.
#[derive(Debug, PartialEq)]
pub struct Reaction {
    pub channel: NonZeroU64,
    pub message: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub emoji: ReactedEmoji,
}

#[derive(Debug, PartialEq)]
pub enum ReactedEmoji {
    Unicode(String),
    // By its name on its server, without the colons.
    Custom(String),
}

// What the core did with a reaction to a player's line, and the numbers behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeenReaction {
    pub message: NonZeroU64,
    pub chat: Chat,
    pub result: ReactionResult,
    // From the arrival of the line from the game.
    pub message_age: Duration,
    pub newer_lines: u64,
    // From the first reaction to the message that counted.
    pub since_first: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReactionResult {
    Banned,
    Muted,
    Unlinked,
    Repeated,
    Old,
    Joined,
    Capped,
    Started,
}

impl ReactionResult {
    // The names label a metric and log lines, so a new name breaks dashboards and alerts.
    pub fn name(self) -> &'static str {
        match self {
            ReactionResult::Banned => "banned",
            ReactionResult::Muted => "muted",
            ReactionResult::Unlinked => "unlinked",
            ReactionResult::Repeated => "repeated",
            ReactionResult::Old => "old",
            ReactionResult::Joined => "joined",
            ReactionResult::Capped => "capped",
            ReactionResult::Started => "started",
        }
    }
}

// What became of a reaction line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReactionLineOutcome {
    pub message: NonZeroU64,
    pub chat: Chat,
    // None when the game showed the line.
    pub lost: Option<LostReason>,
    pub reactions: u32,
    pub second_try: bool,
    pub since_first: Duration,
}

// A reaction line tells a player in the game how members reacted on Discord to what the player said.
// This is what the send queue keeps of it for its outcome.
pub(super) struct ReactionLine {
    pub(super) message: NonZeroU64,
    pub(super) chat: Chat,
    pub(super) reactions: u32,
    // The time of its first reaction.
    pub(super) first: Instant,
}

// A line that a player wrote in the game, with the reactions to its post on Discord.
pub(super) struct PlayerLine {
    chat: Chat,
    // Its number among the lines of its chat, and its arrival from the game.
    number: u64,
    at: Instant,
    // Each member who used up their one reaction to it.
    members: Vec<NonZeroU64>,
    first: Option<Instant>,
    lines: u32,
}

impl PlayerLine {
    pub(super) fn new(chat: Chat, number: u64, at: Instant) -> Self {
        Self {
            chat,
            number,
            at,
            members: Vec::new(),
            first: None,
            lines: 0,
        }
    }
}

// The first reaction of a line that is not in the send queue yet.
struct Wait {
    reaction: Reaction,
    others: u32,
    since: Instant,
}

#[derive(Default)]
pub(super) struct Reactions {
    // In the order that they started. A message has at most one.
    waits: Vec<Wait>,
    guild_lines: u64,
    officer_lines: u64,
}

impl Reactions {
    fn lines(&self, chat: Chat) -> u64 {
        match chat {
            Chat::Guild => self.guild_lines,
            Chat::Officer => self.officer_lines,
        }
    }

    // A player's line that the bridge relays, or a member's message that it queues for the game.
    // Returns the number of the line in its chat.
    pub(super) fn count_line(&mut self, chat: Chat) -> u64 {
        let lines = match chat {
            Chat::Guild => &mut self.guild_lines,
            Chat::Officer => &mut self.officer_lines,
        };
        *lines += 1;
        *lines
    }
}

impl Core {
    // None for a reaction that does not count at all, such as one of a bot or to a post that is
    // no player's line.
    pub(super) fn reacted(&mut self, reaction: Reaction, now: Instant) -> Option<Action> {
        if !self.settings.reactions()
            || reaction.author.bot
            || !self.bridge_account.can_speak()
            || self.chat_of(reaction.channel).is_none()
        {
            return None;
        }
        let banned = self.ban_of(reaction.user, now).is_some();
        let muted = self.muted_for(reaction.user, now).is_some();
        let unlinked = self.lacks_link(reaction.user);
        let message = reaction.message;
        let line = self.chat_posts.player_line(message)?;
        let message_age = now.duration_since(line.at);
        let newer_lines = self.reactions.lines(line.chat) - line.number;
        let old = message_age >= MAX_AGE || newer_lines >= MAX_NEWER_LINES;
        let mut waits = self.reactions.waits.iter_mut();
        let wait = waits.find(|wait| wait.reaction.message == message);
        let result = if banned {
            ReactionResult::Banned
        } else if muted {
            ReactionResult::Muted
        } else if unlinked {
            ReactionResult::Unlinked
        } else if line.members.contains(&reaction.user) {
            ReactionResult::Repeated
        } else {
            line.members.push(reaction.user);
            line.first.get_or_insert(now);
            if old {
                ReactionResult::Old
            } else if let Some(wait) = wait {
                wait.others += 1;
                ReactionResult::Joined
            } else if line.lines == MAX_LINES {
                ReactionResult::Capped
            } else {
                self.reactions.waits.push(Wait {
                    reaction,
                    others: 0,
                    since: now,
                });
                ReactionResult::Started
            }
        };
        Some(Action::ReactionSeen(SeenReaction {
            message,
            chat: line.chat,
            result,
            message_age,
            newer_lines,
            since_first: line.first.map(|first| now.duration_since(first)),
        }))
    }

    pub(super) fn drop_reaction_waits(&mut self) {
        self.reactions.waits.clear();
    }

    // Nothing goes out and nothing is recorded while the switch is off, also not a line whose wait
    // ended before.
    pub(super) fn drop_reactions_while_off(&mut self) {
        if !self.settings.reactions() {
            self.drop_reaction_waits();
            self.send_queue.drop_reaction_lines();
        }
    }

    pub(super) fn end_reaction_waits(&mut self, now: Instant) {
        let ended = |wait: &mut Wait| now.duration_since(wait.since) >= WAIT;
        let ended: Vec<Wait> = self.reactions.waits.extract_if(.., ended).collect();
        for wait in ended {
            self.queue_reaction_line(wait);
        }
    }

    // Nothing for a player without a known name, because a UUID never goes into the game.
    fn queue_reaction_line(&mut self, wait: Wait) {
        let Wait {
            reaction,
            others,
            since,
        } = wait;
        let reaction = Reaction {
            author: self.as_in_game(reaction.user, reaction.author),
            ..reaction
        };
        let message = reaction.message;
        let player = (self.chat_posts.player_of(message)).and_then(|uuid| self.name_of(*uuid));
        let Some(player) = player.map(String::from) else {
            return;
        };
        let Some(line) = self.chat_posts.player_line(message) else {
            return;
        };
        line.lines += 1;
        let chat = line.chat;
        let text = line_text(&reaction, &player, others, self.settings.filtered_words());
        let reaction = ReactionLine {
            message,
            chat,
            reactions: others + 1,
            first: since,
        };
        // The filter went over each part already, and it must not change the words of the bridge.
        let line = GameLine::chat(chat, &text, &[]);
        self.send_queue.push_reaction(chat, line, reaction);
    }
}

fn line_text(reaction: &Reaction, player: &str, others: u32, filtered_words: &[String]) -> String {
    let DiscordUser {
        display_name,
        username,
        ..
    } = &reaction.author;
    let member = speaker(display_name, username, filtered_words);
    let player = speaker(player, player, filtered_words);
    let emoji = match &reaction.emoji {
        ReactedEmoji::Unicode(emoji) => emoji_names(emoji),
        ReactedEmoji::Custom(name) => format!(":{name}:"),
    };
    let (emoji, _) = censor(&emoji, filtered_words);
    let others = match others {
        0 => String::new(),
        1 => " (+1 other)".into(),
        others => format!(" (+{others} others)"),
    };
    format!("{member} [to] {player}: reacted {emoji}{others}")
}

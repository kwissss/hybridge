use std::time::{Instant, SystemTime};

use super::commands::link::LINK;
use super::commands::{Definition, Invocation};
use super::directory::{Player, Unknown, Waiting};
use super::{Action, Caller, CardHead, Chat, Core, PlayerUuid};

// The chat lines from the game that wait for the UUID of their author, one lookup for each line.
#[derive(Default)]
pub(super) struct ChatAuthors {
    pub(super) finding: Waiting<Line>,
    next: u64,
}

pub(super) struct Line {
    number: u64,
    chat: Chat,
    // The time of the line, which is the author's last seen time.
    at: SystemTime,
    command: Option<(&'static Definition, Vec<String>)>,
}

// The author of relayed lines, as far as the lookup of their chat line has come.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Author {
    // The chat line with this number waits for its lookup.
    Finding(u64),
    Found(PlayerUuid),
    // Mojang cannot name the author.
    Unknown,
}

impl Author {
    pub fn head(self) -> Option<CardHead> {
        match self {
            Author::Finding(number) => Some(CardHead::ChatLine(number)),
            Author::Found(uuid) => Some(CardHead::Emoji(uuid)),
            Author::Unknown => None,
        }
    }

    pub fn thumbnail(self) -> Option<CardHead> {
        match self {
            Author::Finding(number) => Some(CardHead::ChatLineThumbnail(number)),
            Author::Found(uuid) => Some(CardHead::Thumbnail(uuid)),
            Author::Unknown => None,
        }
    }
}

impl Core {
    // Before the relay of the line, so that its post gets the answer however soon it comes.
    pub(super) fn next_chat_line(&mut self) -> u64 {
        self.chat_authors.next += 1;
        self.chat_authors.next
    }

    // After the relay of the line, which does not wait.
    pub(super) fn find_author(
        &mut self,
        name: &str,
        number: u64,
        chat: Chat,
        command: Option<(&'static Definition, Vec<String>)>,
        now: Instant,
    ) -> Vec<Action> {
        let line = Line {
            number,
            chat,
            at: self.wall_time(now),
            command,
        };
        self.chat_authors.finding.push(name, line);
        self.find_uuid(name, now)
    }

    // Each feature keeps its own rule for an author whom the player directory found no UUID for.
    pub(super) fn author_found(
        &mut self,
        line: Line,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let author = match &found {
            Ok(player) => Author::Found(player.uuid),
            Err(_) => Author::Unknown,
        };
        self.chat_post_author_found(line.number, author);
        self.held_card_found(CardHead::ChatLine(line.number), author.head(), Vec::new());
        let waits = CardHead::ChatLineThumbnail(line.number);
        self.held_card_found(waits, author.thumbnail(), Vec::new());
        let mut actions = Vec::new();
        if let Ok(player) = &found {
            actions.extend(self.seen_found(player.uuid, line.at, true));
        }
        // A muted account cannot answer, and Discord must not show a reply the game never saw.
        let Some((definition, arguments)) = line.command else {
            return actions;
        };
        if !self.bridge_account.can_speak() {
            return actions;
        }
        match found {
            Ok(author) => {
                let caller = Caller::Game(author);
                let invocation = Invocation::in_game(definition, arguments, caller, line.chat);
                actions.extend(self.run_command(invocation, now));
            }
            Err(unknown) => {
                let text = unknown.text();
                if definition.name == LINK.name
                    && let Some(code) = arguments.first()
                {
                    actions.extend(self.link_code_unknown(code, &text, now));
                }
                actions.extend(self.reply_in_game(line.chat, text, now));
            }
        }
        actions
    }
}

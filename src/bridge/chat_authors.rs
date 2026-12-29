use std::time::{Instant, SystemTime};

use super::commands::link::LINK;
use super::commands::{Definition, Invocation};
use super::directory::{Player, Unknown, Waiting};
use super::held_posts::HeadWait;
use super::shown_name::ShownName;
use super::{
    Action, Caller, Card, CardHead, Chat, CommandAnswer, Core, HeadSize, PlayerUuid, Requester,
};

// The chat lines from the game that wait for the UUID of their author, one lookup for each line.
#[derive(Default)]
pub(super) struct ChatAuthors {
    pub(super) finding: Waiting<Line>,
    next: u64,
}

pub(super) struct Line {
    number: u64,
    chat: Chat,
    command: Option<Typed>,
    at: SystemTime,
}

pub(super) enum Typed {
    // With the profile name of a lookup.
    Command(&'static Definition, Vec<String>, Option<&'static str>),
    // For soopy.dev, the name and the arguments.
    Soopy(String),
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
    pub fn show_head(self, size: HeadSize, card: &mut Card) {
        match (self, size) {
            (_, HeadSize::Off) | (Author::Unknown, _) => {}
            (Author::Finding(number), HeadSize::Small) => {
                card.waits = Some(HeadWait::ChatLine(number));
            }
            (Author::Found(uuid), HeadSize::Small) => card.waits = Some(HeadWait::Emoji(uuid)),
            (Author::Finding(number), HeadSize::Large) => {
                card.waits = Some(HeadWait::ChatLineThumbnail(number));
            }
            (Author::Found(uuid), HeadSize::Large) => card.head = Some(CardHead::Thumbnail(uuid)),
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
        uuid: Option<PlayerUuid>,
        number: u64,
        chat: Chat,
        command: Option<Typed>,
        now: Instant,
    ) -> Vec<Action> {
        let line = Line {
            number,
            chat,
            command,
            at: self.wall_time(now),
        };
        let Some(uuid) = uuid else {
            self.chat_authors.finding.push(name, line);
            return self.find_uuid(name, now);
        };
        // The commands of the author's earlier lines, which can wait for the name, run first.
        let mut actions = self.named_in_chat(uuid, name, now);
        // The kept name can be the old one of a renamed player, and Soopy looks players up by name.
        let author = Player {
            uuid,
            name: ShownName::new(name),
        };
        actions.extend(self.author_found(line, Ok(author), now));
        actions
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
        let uuid = found.as_ref().ok().map(|player| player.uuid);
        self.held_card_found(HeadWait::ChatLine(line.number), uuid, Vec::new());
        let waits = HeadWait::ChatLineThumbnail(line.number);
        self.held_card_found(waits, uuid, Vec::new());
        if let Some(uuid) = uuid {
            self.seen_in_chat(uuid, line.at);
        }
        let mut actions = Vec::new();
        // A muted account cannot answer, and Discord must not show a reply the game never saw.
        let Some(command) = line.command else {
            return actions;
        };
        if !self.bridge_account.can_speak() {
            return actions;
        }
        let requester = if self.settings.game_commands() {
            Requester::game(line.chat)
        } else if matches!(&command, Typed::Command(definition, ..) if definition.always_in_game) {
            Requester::unanswered()
        } else {
            return actions;
        };
        match (found, command) {
            (Ok(author), Typed::Soopy(command)) => {
                actions.extend(self.ask_soopy(command, &Caller::Game(author), requester, now));
            }
            (Ok(author), Typed::Command(definition, arguments, profile)) => {
                let caller = Caller::Game(author);
                let invocation = Invocation {
                    requester,
                    profile,
                    ..Invocation::in_game(definition, arguments, caller, line.chat)
                };
                actions.extend(self.run_command(invocation, now));
            }
            (Err(unknown), command) => {
                let text = unknown.text();
                if let Typed::Command(definition, arguments, _) = &command
                    && definition.name == LINK.name
                    && let Some(code) = arguments.first()
                {
                    actions.extend(self.link_code_unknown(code, &text, now));
                }
                let answer = CommandAnswer::in_game(text.plain().into());
                actions.extend(self.answer(requester, answer));
            }
        }
        actions
    }
}

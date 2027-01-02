use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW};
use super::chat_line::ClassifiedLine;
use super::commands::guild::Reply;
use super::commands::moderation::Credit;
use super::commands::{Definition, guild, replies};
use super::discord_text::OutsideText;
use super::game_permissions::GamePermission;
use super::{Action, Core, PlayerUuid};

pub(super) const NO_ANSWER: &str = "Hypixel did not answer.";

// A guild command in flight that waits for one reply to its game line, such as a kick, a boop,
// or a MOTD step. It knows how it reads Hypixel's reply, the guild permission that a refusal
// shows is missing, and what its outcome feeds. Its reply and other lines also take their usual
// way.
pub(super) trait GuildCommand: Send + 'static {
    // What the game line is, for the trace of its send, such as `g kick`.
    fn kind(&self) -> &'static str;

    // None when the line is not the reply.
    fn read(&self, line: &ReplyLine) -> Option<Outcome>;

    // The guild permission that the game line needs, which Hypixel's refusal shows the bridge
    // account's rank lacks.
    fn permission(&self) -> Option<GamePermission> {
        None
    }

    // Whether the game line changes the guild that the bridge account is in.
    fn changes_guild(&self) -> bool {
        false
    }

    // The guild notification of the same line names the officer instead of the bridge account.
    fn credit(&self, _outcome: &Outcome) -> Option<Credit> {
        None
    }

    // The name of the player whom the command is about.
    fn about(&self) -> Option<&str> {
        None
    }

    // Whether it carries out an officer's command, so its line goes ahead of waiting chat.
    fn by_officer(&self) -> bool {
        false
    }

    // The plain words for Hypixel's refusal of a repeated message. None for a line that sends no
    // message.
    fn repeat_refusal(&self) -> Option<String> {
        None
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action>;
}

// A chat line as a guild command in flight reads it for its reply.
pub(super) struct ReplyLine<'a> {
    pub(super) line: &'a ClassifiedLine,
    // The bridge account's name, which a reply names when the account did it.
    pub(super) account: Option<&'a str>,
    // The line is the guild's join line of the bridge account, by the player's UUID.
    pub(super) own_join: bool,
    // Whether the player directory gives the name another UUID, or another guild command in flight
    // is about the player with that name.
    pub(super) somebody_elses: &'a dyn Fn(&str, PlayerUuid) -> bool,
}

// A guild command of a definition with a `Guild`, which gives its kind, how it reads Hypixel's one
// reply, and the guild permission that its game line needs.
pub(super) trait EntryCommand: Send + 'static {
    fn definition(&self) -> &'static Definition;

    // The player's name.
    fn player(&self) -> &str;

    // The player's UUID, if the game line has it instead of the name.
    fn uuid(&self) -> Option<PlayerUuid>;

    // Whether a reply of Hypixel's shows that the command worked.
    fn succeeded(&self, reply: &Reply) -> bool {
        (guild::of(self.definition()).succeeded)(reply)
    }

    // Whether the outcome has Hypixel's reply in Hybridge's own words. Otherwise it has the line.
    fn explains(&self) -> bool {
        true
    }

    fn credit(&self, _outcome: &Outcome) -> Option<Credit> {
        None
    }

    fn by_officer(&self) -> bool {
        false
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action>;
}

impl<T: EntryCommand> GuildCommand for T {
    fn kind(&self) -> &'static str {
        guild::of(self.definition()).kind
    }

    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        let guild = guild::of(self.definition());
        let player = self.player();
        let succeeded = |reply: &Reply| self.succeeded(reply);
        let (reply, success) = replies::answer(succeeded, player, self.uuid(), line)?;
        let forbidden = !success && replies::lacks_permission(&reply);
        let reply = match self.explains() {
            true => (guild.explain)(player, reply),
            false => reply,
        };
        Some(match (success, forbidden) {
            (true, _) => Outcome::Answered(reply),
            (false, true) => Outcome::Forbidden(reply),
            (false, false) => Outcome::Failed(reply),
        })
    }

    fn permission(&self) -> Option<GamePermission> {
        guild::of(self.definition()).permission
    }

    fn changes_guild(&self) -> bool {
        guild::of(self.definition()).changes_guild
    }

    fn credit(&self, outcome: &Outcome) -> Option<Credit> {
        EntryCommand::credit(self, outcome)
    }

    fn about(&self) -> Option<&str> {
        Some(self.player())
    }

    fn by_officer(&self) -> bool {
        EntryCommand::by_officer(self)
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        EntryCommand::answered(self, core, outcome, now)
    }
}

// What a guild command in flight gets once.
#[derive(Clone)]
pub(super) enum Outcome {
    // Hypixel's reply, in Hybridge's words where the command's `Guild` has its own.
    Answered(String),
    // Hypixel's rejection.
    Failed(String),
    // Hypixel's refusal for a guild permission that the bridge account's rank lacks.
    Forbidden(String),
    NoAnswer,
}

impl Outcome {
    pub(super) fn text(&self) -> &str {
        match self {
            Outcome::Answered(text) | Outcome::Failed(text) | Outcome::Forbidden(text) => text,
            Outcome::NoAnswer => NO_ANSWER,
        }
    }

    pub(super) fn map(self, change: impl FnOnce(String) -> String) -> Self {
        match self {
            Outcome::Answered(text) => Outcome::Answered(change(text)),
            Outcome::Failed(text) => Outcome::Failed(change(text)),
            Outcome::Forbidden(text) => Outcome::Forbidden(change(text)),
            Outcome::NoAnswer => Outcome::NoAnswer,
        }
    }

    // The reply as an audit entry shows it, with its color.
    pub(super) fn reply(self) -> (OutsideText, u32) {
        match self {
            Outcome::Answered(reply) => (reply.into(), GREEN),
            Outcome::Failed(reply) | Outcome::Forbidden(reply) => (reply.into(), RED),
            Outcome::NoAnswer => (NO_ANSWER.into(), YELLOW),
        }
    }
}

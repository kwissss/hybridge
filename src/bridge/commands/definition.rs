use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::all;
use super::approval_cards::RequestWords;
use super::guild::Guild;
use super::player_commands::AskedPlayer;
use crate::bridge::directory::Player;
use crate::bridge::limits::DailyLimit;
use crate::bridge::officer_actions::Asker;
use crate::bridge::officer_replies::Reply;
use crate::bridge::{
    Action, Caller, Card, Chat, Core, DiscordUser, Interaction, Key, MentionNames, PlayerUuid,
    Requester, Settings,
};

// How a command runs.
pub enum Run {
    // The core answers from what it knows. A command for everyone also works in the game, and
    // from a bridge channel it shows there too.
    Answer(fn(&mut Core, Invocation, Instant) -> Vec<Action>),
    // The core answers, and the command works with the prefix only. It is about public data, so
    // the players in the game and the members on Discord both see the answer.
    Chat(fn(&mut Core, Invocation, Instant) -> Vec<Action>),
    // The core answers, but on Discord the command never shows in the game, such as a link or
    // a ban.
    Private(fn(&mut Core, Invocation, Instant) -> Vec<Action>),
    // The core answers on Discord only, because the answer does not fit in the game.
    Discord(fn(&mut Core, Invocation, Instant) -> Vec<Action>),
    // An officer action that the core runs, such as a ban. Its first gate works out the level
    // of the member who asks.
    Officer(fn(&mut Core, ModerationCommand, Instant) -> Vec<Action>),
    // The bridge account runs a guild command, and the reply goes into an audit entry.
    Guild(Guild),
    // The bridge account runs a guild command that only shows something, and the member sees
    // Hypixel's output or the facts in it.
    Query(Query),
}

pub struct Query {
    // The game line, which a player argument follows.
    pub line: &'static str,
    // What the output also teaches the bridge, such as the guild's level from the guild info.
    pub learn: Option<fn(&mut Core, &[&str])>,
    pub facts: Option<ReadFacts>,
}

// Turns the lines of a whole output into a card with its facts. None when a line is missing or
// unknown, and then the output shows as it came.
pub type ReadFacts = fn(&Core, &[&str], SystemTime) -> Option<Card>;

// A command as one member or player ran it.
pub struct Invocation {
    pub(in crate::bridge) definition: &'static Definition,
    pub(in crate::bridge) arguments: Vec<String>,
    pub(in crate::bridge) caller: Caller,
    pub(in crate::bridge) requester: Requester,
    // Everyone in the game; on Discord, the member's level and username.
    pub(in crate::bridge) level: Level,
    pub(in crate::bridge) username: String,
    // On Discord, the member's name as the server shows it.
    pub(in crate::bridge) display_name: String,
    // The names of the mentions in a Discord message with the prefix.
    pub(in crate::bridge) names: MentionNames,
    // The profile that a lookup reads, or None for the selected one.
    pub(in crate::bridge) profile: Option<&'static str>,
    // The linked player of the member whom the player argument mentions.
    pub(in crate::bridge) mentioned: Option<Player>,
}

impl Invocation {
    // A command that answers in the game, such as one with the prefix.
    pub(in crate::bridge) fn in_game(
        definition: &'static Definition,
        arguments: Vec<String>,
        caller: Caller,
        chat: Chat,
    ) -> Self {
        Self {
            definition,
            arguments,
            caller,
            requester: Requester::game(chat),
            level: Level::Everyone,
            username: String::new(),
            display_name: String::new(),
            names: MentionNames::default(),
            profile: None,
            mentioned: None,
        }
    }

    // A command that answers only the member on Discord.
    pub(in crate::bridge) fn on_discord(
        definition: &'static Definition,
        arguments: Vec<String>,
        user: NonZeroU64,
        author: &DiscordUser,
        interaction: Interaction,
        level: Level,
    ) -> Self {
        Self {
            definition,
            arguments,
            caller: Caller::Discord(user),
            requester: Requester::slash(interaction, None),
            level,
            username: author.username.clone(),
            display_name: author.display_name.clone(),
            names: MentionNames::default(),
            profile: None,
            mentioned: None,
        }
    }

    // The first argument, where an optional one that is missing counts as none.
    pub(in crate::bridge) fn argument(&self) -> Option<String> {
        self.arguments
            .first()
            .filter(|argument| !argument.is_empty())
            .cloned()
    }

    pub(in crate::bridge) fn named_player(&self) -> Option<AskedPlayer> {
        (self.mentioned.clone().map(AskedPlayer::Known))
            .or_else(|| self.argument().map(AskedPlayer::Named))
    }
}

// A moderation command as a member asked for it, before its first gate works out their level.
pub struct ModerationCommand {
    pub(in crate::bridge) definition: &'static Definition,
    pub(in crate::bridge) arguments: Vec<String>,
    // The UUID of the player in the first argument, from a button that is about that player.
    pub(in crate::bridge) player: Option<PlayerUuid>,
    pub(in crate::bridge) asker: Asker,
    pub(in crate::bridge) reply: Reply,
    // The names of the mentions in a message with the prefix. None for another entry, whose private
    // answer shows a mention.
    pub(in crate::bridge) names: Option<MentionNames>,
}

// Higher levels can use everything that lower levels can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Everyone,
    Officer,
    Admin,
}

impl Level {
    pub fn members(self) -> &'static str {
        match self {
            Level::Everyone => "members",
            Level::Officer => "officers",
            Level::Admin => "admins",
        }
    }
}

pub struct Definition {
    pub name: &'static str,
    // Short names for the prefix only, because Discord lists each slash command by one name.
    pub aliases: &'static [&'static str],
    // Names that players know from other guilds. They work as the short names do, but no help text
    // shows them.
    pub other_names: &'static [&'static str],
    pub title: &'static str,
    pub description: &'static str,
    // The group in help, for each command for everyone except help itself.
    pub category: Option<Category>,
    // The arguments and the description that help shows in the game, for a command that works
    // differently there than its slash command.
    pub game_help: Option<GameHelp>,
    pub level: Level,
    pub cooldown: Duration,
    // A slash command requires all its arguments.
    pub arguments: &'static [Argument],
    // With the prefix, the command also takes the name of a profile, anywhere after the player. The
    // name is not in the arguments, and help shows it as the last one.
    pub takes_profile: bool,
    // With the prefix, the word after the player can also come before the player.
    pub word_first: bool,
    pub run: Run,
    // The daily limit that an officer's use counts against.
    pub limit: Option<DailyLimit>,
    // The setting that makes an officer's use wait for an approval request.
    pub approval: Option<fn(&Settings) -> bool>,
    // The words of that request. /setrank has them too, because one to a lower rank needs the
    // approval of a demotion.
    pub request: Option<&'static RequestWords>,
    // With the prefix in a bridge channel, the member gets the link hint and the command does not
    // run, because only a line from the game proves who owns the account.
    pub link_hint: bool,
    // With the prefix in the game, the command also runs while game commands are off, and then
    // it answers nothing there.
    pub always_in_game: bool,
    // The slash command starts its cooldown in `run`, because not each use of it has one.
    pub starts_own_cooldown: bool,
    // The refusal of a member without the right has no title, as the officer commands that go
    // through the gates of an `OfficerAction` have it.
    pub untitled_refusal: bool,
    // An admin command that the Permissions page can turn on for any role.
    pub grantable: bool,
    // The names that the prefix takes in place of the command's own name, which is then only chat.
    // The name is also the first argument, so !f7 looks up the floor F7. Help shows each
    // group by its first and last name.
    pub prefix_names: &'static [&'static [&'static str]],
    // The commands that run instead when the prefix finds one of these words after the name, as
    // !dice stats runs /dicestats.
    pub second_words: &'static [(&'static str, &'static Definition)],
    // The switch that turns the command on. While it is off, the command with the prefix is only
    // chat, its slash command says so, and help leaves it out.
    pub switch: Option<Switch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    SkyBlock,
    Guild,
    Fun,
    Chips,
}

impl Category {
    // The heading, and in any case the word that help takes.
    pub fn name(self) -> &'static str {
        match self {
            Category::SkyBlock => "SkyBlock",
            Category::Guild => "Guild",
            Category::Fun => "Fun",
            Category::Chips => "Chips",
        }
    }

    pub(super) fn commands(self) -> impl Iterator<Item = &'static Definition> {
        all().filter(move |definition| definition.category == Some(self))
    }

    pub(super) fn is_on(self, settings: &Settings) -> bool {
        self.commands().any(|definition| definition.is_on(settings))
    }
}

pub struct GameHelp {
    // With a space in front, such as " <code>".
    pub arguments: &'static str,
    pub description: &'static str,
}

pub struct Switch {
    // Names the setting in the answer of a slash command that is off.
    pub key: Key,
    pub is_on: fn(&Settings) -> bool,
}

impl Definition {
    // A command with the defaults. It overrides only what is special about it, so a new field needs
    // no edit in the other commands. The level and the cooldown are parameters because no default
    // is safe: a forgotten level would open an admin command to everyone.
    pub(super) const fn new(
        name: &'static str,
        title: &'static str,
        description: &'static str,
        level: Level,
        cooldown: Duration,
        run: Run,
    ) -> Self {
        Self {
            name,
            aliases: &[],
            other_names: &[],
            title,
            description,
            category: None,
            game_help: None,
            level,
            cooldown,
            arguments: &[],
            takes_profile: false,
            word_first: false,
            run,
            limit: None,
            approval: None,
            request: None,
            link_hint: false,
            always_in_game: false,
            starts_own_cooldown: false,
            untitled_refusal: false,
            grantable: false,
            prefix_names: &[],
            second_words: &[],
            switch: None,
        }
    }

    pub(in crate::bridge) fn is_on(&self, settings: &Settings) -> bool {
        (self.switch.as_ref()).is_none_or(|switch| (switch.is_on)(settings))
    }

    // The setting that keeps the command off. A setting that belongs to a switch does nothing while
    // that is off, so then it is the switch.
    pub(super) fn off_key(&self, settings: &Settings) -> Option<Key> {
        let switch = (self.switch.as_ref()).filter(|_| !self.is_on(settings))?;
        Some(match switch.key.belongs() {
            Some(belongs) if !settings.in_use(switch.key) => belongs.switch,
            _ => switch.key,
        })
    }

    pub(in crate::bridge) fn with_second_word(&self, word: &str) -> Option<&'static Definition> {
        (self.second_words.iter())
            .find(|(second, _)| second.eq_ignore_ascii_case(word))
            .map(|(_, definition)| *definition)
    }

    // The word as the first argument, where it is a choice of it, so !cw week runs
    // /coleweighttop week.
    pub(super) fn choice(&self, word: &str) -> Option<&'static str> {
        let Kind::Choice(values) = self.arguments.first()?.kind else {
            return None;
        };
        (values.iter().copied()).find(|value| value.eq_ignore_ascii_case(word))
    }
}

pub struct Argument {
    pub name: &'static str,
    pub description: &'static str,
    pub max_length: u16,
    // A missing optional argument comes as an empty text.
    pub required: bool,
    pub kind: Kind,
}

// What an argument holds, and how the prefix splits it from the rest of the message: it is one word,
// unless the variant or `works_with_prefix` says otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    // A player's name as text, or a mention of a linked Discord member.
    Player,
    // A yes or no choice, which comes as "true" or "false".
    Flag,
    // A Discord member, which comes as their ID. Only slash commands take one.
    Member,
    // One of these texts, which Discord offers as a menu. With the prefix it is any one word, so the
    // command answers one that it does not know.
    Choice(&'static [&'static str]),
    // A player's name as text, for which Discord suggests guild members.
    GuildMember,
    // A guild rank as text, for which Discord suggests the ranks below the bridge account's. It
    // can hold spaces, so with the prefix it takes the rest of the message.
    Rank,
    // Text that can hold spaces, such as a question, so with the prefix it takes the rest of the
    // message.
    Rest,
    // A sum, which takes the rest of the message with the signs at its end, because one of them can be
    // the bracket that closes it. Only commands with the prefix take one.
    Sum,
    // A guild rank as text, to filter by. With the prefix it is the longest start of the rest that
    // names a rank of the guild.
    RankFilter,
    // One of these words as text. With the prefix, another word counts as none.
    Word(&'static [&'static str]),
    // A duration as text, such as 2 weeks, before a text with spaces. With the prefix the two
    // share the rest of the message: the longest start that reads as a duration is this one.
    DurationAndRest,
}

impl Kind {
    // Whether the prefix can take the argument. The first one that it cannot take ends them.
    pub(super) fn works_with_prefix(self) -> bool {
        !matches!(self, Kind::Flag | Kind::Member | Kind::GuildMember)
    }
}

// Minecraft names have at most 16 characters.
pub(super) const PLAYER: Argument = Argument {
    name: "player",
    description: "Minecraft name",
    max_length: 16,
    required: true,
    kind: Kind::Player,
};

// The characters of a UUID with dashes, which staff can type for a player.
const UUID_LENGTH: u16 = 36;

// Hypixel reads everyone as the whole guild chat.
pub(super) const PLAYER_OR_EVERYONE: Argument = Argument {
    name: "player",
    description: "Minecraft name, or everyone for all of guild chat",
    max_length: UUID_LENGTH,
    required: true,
    kind: Kind::GuildMember,
};

pub(super) const GUILD_MEMBER: Argument = Argument {
    kind: Kind::GuildMember,
    ..PLAYER
};

pub(super) const MEMBER_OR_UUID: Argument = Argument {
    max_length: UUID_LENGTH,
    ..GUILD_MEMBER
};

pub(super) const OPTIONAL_PLAYER: Argument = Argument {
    required: false,
    ..PLAYER
};

// For staff, who can type a UUID too.
pub(super) const PLAYER_OR_MENTION: Argument = Argument {
    max_length: UUID_LENGTH,
    ..PLAYER
};

// A mention with `!` and an ID of 20 digits, the longest that Discord can have, has 24 characters.
pub(super) const OPTIONAL_PLAYER_OR_MENTION: Argument = Argument {
    max_length: 24,
    ..OPTIONAL_PLAYER
};

// The cooldown of a command whose answer can show that the player's name was wrong, so that the
// corrected command runs, and of help, whose answer names the next !help to type.
pub(in crate::bridge) const CORRECTION_COOLDOWN: Duration = Duration::from_secs(3);

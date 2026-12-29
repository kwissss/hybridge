pub(super) mod accept;
pub(super) mod approvals;
mod auctions;
mod back;
pub(super) mod ban;
mod bazaar;
pub(super) mod bestiary;
pub(super) mod bestiary_kills;
pub(super) mod boop;
pub(super) mod catacombs;
mod coinflip;
pub(super) mod coleweight;
mod coleweight_top;
pub(super) mod collection;
mod competition;
pub(super) mod confirmations;
pub(super) mod demote;
mod dice;
mod dice_stats;
mod dice_text;
mod dice_top;
mod eight_ball;
pub(super) mod essence;
mod events;
pub(super) mod floor;
pub(super) mod force_link;
pub(super) mod fun;
pub(super) mod guild;
mod guild_info;
mod help;
mod history;
pub(super) mod inactivity;
pub(super) mod invite;
mod join;
pub(super) mod kick;
pub(super) mod kuudra;
mod leave;
pub(super) mod level;
pub(super) mod link;
pub(super) mod list;
mod log;
pub(super) mod logout;
pub(super) mod mayor;
mod member;
pub(super) mod moderation;
pub(super) mod mute;
pub(super) mod networth;
mod next_mayor;
pub(super) mod next_rank;
mod next_rank_text;
pub(super) mod online;
mod pick;
pub(super) mod player_commands;
pub(super) mod prices;
mod profile_lookups;
pub(super) mod promote;
pub(super) mod purse;
mod queries;
mod quest;
pub(super) mod raw;
mod reconnect;
pub(super) mod replies;
pub(super) mod run;
pub(super) mod seen;
pub(super) mod set_rank;
pub(super) mod skills;
pub(super) mod skyblock;
pub(super) mod slayer;
mod slow;
mod status;
mod top;
mod top_week;
pub(super) mod trophy_fish;
pub(super) mod unban;
pub(super) mod unlink;
pub(super) mod unmute;

use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::RED;
pub use super::directory::valid_player_name;
use super::limits::DailyLimit;
use super::officer_actions::Asker;
use super::officer_replies::Reply;
use super::{
    Action, Caller, Card, Chat, Core, DiscordUser, Interaction, Key, MentionNames, Requester,
    Settings,
};
use guild::Guild;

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
    // Hypixel's output.
    Query(Query),
}

pub struct Query {
    // The game line, which a player argument follows.
    pub line: &'static str,
    // What the output also teaches the bridge, such as the guild's level from the guild info.
    pub learn: Option<fn(&mut Core, &[&str])>,
}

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
        }
    }

    // The first argument, where an optional one that is missing counts as none.
    pub(in crate::bridge) fn argument(&self) -> Option<String> {
        self.arguments
            .first()
            .filter(|argument| !argument.is_empty())
            .cloned()
    }
}

// A moderation command as a member asked for it, before its first gate works out their level.
pub struct ModerationCommand {
    pub(in crate::bridge) definition: &'static Definition,
    pub(in crate::bridge) arguments: Vec<String>,
    pub(in crate::bridge) asker: Asker,
    pub(in crate::bridge) reply: Reply,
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
    pub run: Run,
    // The daily limit that an officer's use counts against.
    pub limit: Option<DailyLimit>,
    // The setting that makes an officer's use wait for an approval request.
    pub approval: Option<fn(&Settings) -> bool>,
    // With the prefix in a bridge channel, the member gets the link hint and the command does not
    // run, because only a line from the game proves who owns the account.
    pub link_hint: bool,
    // With the prefix in the game, the command also runs while game commands are off, and then
    // it answers nothing there.
    pub always_in_game: bool,
    // An admin command that the Permissions page can turn on for any role.
    pub grantable: bool,
    // The names that the prefix takes in place of the command's own name, which is then only chat.
    // The name is also the first argument, so !f7 looks up F7. Help shows each group by its
    // first and last name.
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
}

impl Category {
    // The heading, and in any case the word that help takes.
    pub fn name(self) -> &'static str {
        match self {
            Category::SkyBlock => "SkyBlock",
            Category::Guild => "Guild",
            Category::Fun => "Fun",
        }
    }

    fn commands(self) -> impl Iterator<Item = &'static Definition> {
        all().filter(move |definition| definition.category == Some(self))
    }

    fn is_on(self, settings: &Settings) -> bool {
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
    pub(in crate::bridge) fn is_on(&self, settings: &Settings) -> bool {
        (self.switch.as_ref()).is_none_or(|switch| (switch.is_on)(settings))
    }

    // The setting that keeps the command off. A setting that belongs to a switch does nothing while
    // that is off, so then it is the switch.
    fn off_key(&self, settings: &Settings) -> Option<Key> {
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
    fn choice(&self, word: &str) -> Option<&'static str> {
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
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
    fn works_with_prefix(self) -> bool {
        !matches!(self, Kind::Flag | Kind::Member | Kind::GuildMember)
    }
}

// Minecraft names have at most 16 characters.
const PLAYER: Argument = Argument {
    name: "player",
    description: "Minecraft name",
    max_length: 16,
    required: true,
    kind: Kind::Text,
};

// Hypixel reads everyone as the whole guild chat.
const PLAYER_OR_EVERYONE: Argument = Argument {
    name: "player",
    description: "Minecraft name, or everyone for all of guild chat",
    max_length: 16,
    required: true,
    kind: Kind::GuildMember,
};

const GUILD_MEMBER: Argument = Argument {
    kind: Kind::GuildMember,
    ..PLAYER
};

const OPTIONAL_PLAYER: Argument = Argument {
    required: false,
    ..PLAYER
};

// The cooldown of a command whose answer can show that the player's name was wrong, so that the
// corrected command runs, and of help, whose answer names the next !help to type.
pub(super) const CORRECTION_COOLDOWN: Duration = Duration::from_secs(3);

// Every command but /raw, in the order in which help shows them.
const COMMANDS: &[Definition] = &[
    level::LEVEL,
    skills::SKILLS,
    catacombs::CATACOMBS,
    slayer::SLAYER,
    bestiary::BESTIARY,
    floor::FLOOR,
    kuudra::KUUDRA,
    trophy_fish::TROPHY_FISH,
    essence::ESSENCE,
    purse::PURSE,
    networth::NETWORTH,
    collection::COLLECTION,
    coleweight::COLEWEIGHT,
    coleweight_top::COLEWEIGHT_TOP,
    competition::COMPETITION,
    online::ONLINE,
    seen::SEEN,
    list::LIST,
    next_rank::NEXT_RANK,
    mayor::MAYOR,
    next_mayor::NEXT_MAYOR,
    events::EVENTS,
    boop::BOOP,
    eight_ball::EIGHT_BALL,
    coinflip::COINFLIP,
    dice::DICE,
    pick::PICK,
    dice_stats::DICE_STATS,
    dice_top::DICE_TOP,
    status::STATUS,
    help::HELP,
    reconnect::RECONNECT,
    logout::LOGOUT,
    mute::MUTE,
    unmute::UNMUTE,
    invite::INVITE,
    kick::KICK,
    promote::PROMOTE,
    demote::DEMOTE,
    set_rank::SETRANK,
    accept::ACCEPT,
    leave::LEAVE,
    join::JOIN,
    slow::SLOW,
    guild_info::GUILD_INFO,
    quest::QUEST,
    top::TOP,
    member::MEMBER,
    history::HISTORY,
    log::LOG,
    link::LINK,
    unlink::UNLINK,
    force_link::FORCELINK,
    inactivity::INACTIVITY,
    back::BACK,
    ban::BAN,
    unban::UNBAN,
    bazaar::BAZAAR,
    auctions::AUCTIONS,
];

pub fn all() -> impl Iterator<Item = &'static Definition> {
    COMMANDS.iter()
}

// A form of the command that works, for an example in a hint. The slash form works in every channel,
// and the prefix only in the bridge channels.
pub fn example(definition: &Definition, prefix: &str) -> String {
    if has_slash(definition) {
        return format!("/{}", definition.name);
    }
    let name = (definition.prefix_names.iter().copied().flatten()).next();
    format!(
        "{prefix}{}",
        name.map_or(definition.name.into(), |name| name.to_lowercase())
    )
}

pub fn has_slash(definition: &Definition) -> bool {
    !matches!(definition.run, Run::Chat(_))
}

// The slash commands, where only a debug setting turns on the raw ones.
pub fn slash(raw: bool) -> impl Iterator<Item = &'static Definition> {
    all()
        .filter(|definition| has_slash(definition))
        .chain(raw.then_some(&raw::RAW))
}

// The command as the member wrote it, for an audit entry.
pub fn written(definition: &Definition, arguments: &[String]) -> String {
    std::iter::once(format!("/{}", definition.name))
        .chain(arguments.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn find(name: &str) -> Option<&'static Definition> {
    all().find(|definition| {
        std::iter::once(&definition.name)
            .chain(definition.aliases)
            .any(|known| known.eq_ignore_ascii_case(name))
    })
}

// The command that a name with the prefix runs, and the first argument if the name is one.
pub fn typed(name: &str) -> Option<(&'static Definition, Option<&'static str>)> {
    let argument = all().find_map(|definition| {
        (definition.prefix_names.iter().copied().flatten())
            .find(|known| known.eq_ignore_ascii_case(name))
            .map(|known| (definition, Some(*known)))
    });
    argument.or_else(|| {
        find(name)
            .filter(|definition| definition.prefix_names.is_empty())
            .map(|definition| (definition, None))
    })
}

// The core answers these itself, so they also work with the prefix in the game.
pub fn works_in_game(definition: &Definition) -> bool {
    definition.level == Level::Everyone
        && matches!(
            definition.run,
            Run::Answer(_) | Run::Chat(_) | Run::Private(_)
        )
}

pub fn starts_officer_action(definition: &Definition) -> bool {
    matches!(definition.run, Run::Guild(_) | Run::Officer(_))
}

pub fn officer_prefix(definition: &Definition) -> bool {
    matches!(&definition.run, Run::Guild(guild) if guild.prefix)
}

pub fn failure_card(title: &str, text: &str) -> Card {
    Card::titled(title, text, RED)
}

// The audit entry of a command that names no player, or that stopped before it found one.
pub fn audit_entry(
    title: &str,
    member: NonZeroU64,
    command: &str,
    reply: &str,
    color: u32,
) -> Card {
    let facts = [("By", format!("<@{member}>")), ("Command", command.into())];
    Card::entry(color, None, title, reply, &facts, "")
}

use std::time::Duration;

use super::replies::{lacks_permission, mentions_player};
use super::{
    Argument, Definition, GUILD_MEMBER, Kind, Level, PLAYER, PLAYER_OR_EVERYONE, Run,
    valid_player_name,
};
use crate::bridge::cards::unix;
use crate::bridge::directory::{Missing, Player};
use crate::bridge::{Core, answer_style, durations, in_game};

// What a guild command reads to build its game line.
pub struct GuildInput<'a> {
    // The first argument. A command that names something else puts that here, such as the
    // guild's name for /leave, so the reply and the audit entry show it.
    pub(in crate::bridge) player: String,
    pub(in crate::bridge) second: String,
    pub(in crate::bridge) filtered_words: &'a [String],
    pub(in crate::bridge) account: Option<&'a str>,
    pub(in crate::bridge) guild: Option<&'a str>,
}

// A part of a chat line that might answer the command.
pub struct Reply<'a> {
    pub(in crate::bridge) line: &'a str,
    pub(in crate::bridge) player: &'a str,
    // A mute, unmute, or kick names who did it, so one by an officer in the game does not count.
    pub(in crate::bridge) by_bridge: bool,
}

// A command that cannot be undone from Discord, so the member types the name first.
pub struct NameCheck {
    pub(in crate::bridge) title: &'static str,
    pub(in crate::bridge) label: &'static str,
    pub(in crate::bridge) action: &'static str,
    pub(in crate::bridge) wrong: &'static str,
    pub(in crate::bridge) doing: &'static str,
}

// How a guild command changes a guild rank, which the officer's rank limit must allow.
#[derive(PartialEq)]
pub enum RankChange {
    // To the rank that the second argument names, once the invited player joins. Without one,
    // the player keeps the guild's default rank, which needs no check.
    OnJoining,
    // A guild member to the rank that the second argument names.
    Named,
    // A guild member one rank up.
    Up,
    // A guild member one rank down.
    Down,
}

pub struct Guild {
    // The game line, or why the arguments do not fit.
    pub(in crate::bridge) line: fn(&mut GuildInput) -> Result<String, &'static str>,
    // Whether a reply of Hypixel's shows that the command worked.
    pub(in crate::bridge) succeeded: fn(&Reply) -> bool,
    // Asked before the command runs, from the player and the second argument.
    pub(in crate::bridge) question: Option<fn(&str, &str) -> String>,
    pub(in crate::bridge) name_check: Option<NameCheck>,
    // Hypixel's reply in Hybridge's own words, where Hypixel's misleads an officer on Discord.
    pub(in crate::bridge) explain: fn(&str, String) -> String,
    // The guild notification of a success names the officer who ran it.
    pub(in crate::bridge) credit: bool,
    // Runs without a connection to Hypixel, because it is the way out of a broken session.
    pub(in crate::bridge) offline: bool,
    // Also runs with the command prefix from a bridge channel on Discord, never in the game.
    pub(in crate::bridge) prefix: bool,
    // The rank change, which passes the officer's rank limit before it runs.
    pub(in crate::bridge) rank: Option<RankChange>,
    pub(in crate::bridge) player_check: Option<PlayerCheck>,
    // The title of the audit entry of a success, for a command on a player.
    pub(in crate::bridge) done: Option<&'static str>,
}

// What the player must be for the command to run, checked once the player directory gives the
// UUID, or why not.
type PlayerCheck = fn(&Core, &Player) -> Result<(), String>;

const fn plain(
    line: fn(&mut GuildInput) -> Result<String, &'static str>,
    succeeded: fn(&Reply) -> bool,
) -> Guild {
    Guild {
        line,
        succeeded,
        question: None,
        name_check: None,
        explain: as_hypixel_says,
        credit: true,
        offline: false,
        prefix: false,
        rank: None,
        player_check: None,
        done: None,
    }
}

const fn officer(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    guild: Guild,
) -> Definition {
    Definition {
        name,
        aliases: &[],
        title,
        description,
        level: Level::Officer,
        cooldown: Duration::ZERO,
        arguments,
        run: Run::Guild(guild),
    }
}

// Like a moderation command, a logout asks for a typed name first and leaves an audit entry.
pub const LOGOUT: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "logout",
        "Log out",
        "Log the bridge account out and get a new login link",
        &[],
        Guild {
            question: Some(logout_question),
            name_check: Some(NameCheck {
                title: "Log out the bridge account",
                label: "Account name",
                action: "log it out",
                wrong: "bridge account's name",
                doing: "Logging out",
            }),
            offline: true,
            ..plain(logout_line, never)
        },
    )
};

pub const MUTE: Definition = officer(
    "mute",
    "Mute",
    "Mute a guild member in guild chat",
    &[
        PLAYER_OR_EVERYONE,
        Argument {
            name: "duration",
            description: "How long, for example 30m, 1h30m, or 2 weeks",
            max_length: 32,
            required: true,
            kind: Kind::Text,
        },
    ],
    Guild {
        done: Some("Member muted"),
        ..plain(mute_line, muted)
    },
);

pub const UNMUTE: Definition = officer(
    "unmute",
    "Unmute",
    "Unmute a guild member",
    &[PLAYER_OR_EVERYONE],
    Guild {
        done: Some("Member unmuted"),
        ..plain(unmute_line, unmuted)
    },
);

// The notice of an invite names no one who acted.
pub const INVITE: Definition = officer(
    "invite",
    "Invite",
    "Invite a player to the guild",
    &[
        PLAYER,
        Argument {
            name: "rank",
            description: "Their rank once they join",
            max_length: 32,
            required: false,
            kind: Kind::Rank,
        },
    ],
    Guild {
        explain: invite_explained,
        credit: false,
        prefix: true,
        rank: Some(RankChange::OnJoining),
        player_check: Some(invitable),
        done: Some("Player invited"),
        ..plain(invite_line, invited)
    },
);

pub const KICK: Definition = officer(
    "kick",
    "Kick",
    "Kick a member from the guild",
    &[
        GUILD_MEMBER,
        Argument {
            name: "reason",
            description: "The reason",
            max_length: 100,
            required: true,
            kind: Kind::Text,
        },
    ],
    Guild {
        question: Some(kick_question),
        name_check: Some(NameCheck {
            title: "Kick the player",
            label: "Player name",
            action: "kick them",
            wrong: "player's name",
            doing: "Kicking",
        }),
        done: Some("Member kicked"),
        ..plain(kick_line, kicked)
    },
);

pub const PROMOTE: Definition = officer(
    "promote",
    "Promote",
    "Promote a guild member by one rank",
    &[GUILD_MEMBER],
    Guild {
        rank: Some(RankChange::Up),
        player_check: Some(in_guild),
        done: Some("Member promoted"),
        ..plain(promote_line, promoted)
    },
);

pub const DEMOTE: Definition = officer(
    "demote",
    "Demote",
    "Demote a guild member by one rank",
    &[GUILD_MEMBER],
    Guild {
        rank: Some(RankChange::Down),
        player_check: Some(in_guild),
        done: Some("Member demoted"),
        ..plain(demote_line, demoted)
    },
);

pub const SETRANK: Definition = officer(
    "setrank",
    "Set Rank",
    "Give a guild member a guild rank",
    &[
        GUILD_MEMBER,
        Argument {
            name: "rank",
            description: "The guild rank",
            max_length: 32,
            required: true,
            kind: Kind::Text,
        },
    ],
    Guild {
        rank: Some(RankChange::Named),
        player_check: Some(in_guild),
        done: Some("Rank changed"),
        ..plain(setrank_line, rank_set)
    },
);

// The notice of an accepted request names no one who acted.
pub const ACCEPT: Definition = officer(
    "accept",
    "Accept",
    "Accept a player's request to join the guild",
    &[PLAYER],
    Guild {
        explain: accept_explained,
        credit: false,
        done: Some("Join request accepted"),
        ..plain(accept_line, accepted)
    },
);

pub const LEAVE: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "leave",
        "Leave",
        "Make the bridge account leave its guild",
        &[],
        Guild {
            question: Some(leave_question),
            name_check: Some(NameCheck {
                title: "Leave the guild",
                label: "Guild name",
                action: "leave it",
                wrong: "guild's name",
                doing: "Leaving",
            }),
            ..plain(leave_line, never)
        },
    )
};

pub const JOIN: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "join",
        "Join",
        "Make the bridge account ask to join a guild",
        &[Argument {
            name: "guild",
            description: "The name of the guild",
            max_length: 32,
            required: true,
            kind: Kind::Text,
        }],
        plain(join_line, never),
    )
};

pub const SLOW: Definition = officer(
    "slow",
    "Slow Chat",
    "Turn slow chat on or off, with 10 seconds between messages",
    &[],
    plain(slow_line, slowed),
);

pub(super) const COMMANDS: &[Definition] = &[
    LOGOUT, MUTE, UNMUTE, INVITE, KICK, PROMOTE, DEMOTE, SETRANK, ACCEPT, LEAVE, JOIN, SLOW,
];

// The guild command of a definition, for code that only ever sees guild commands.
pub(in crate::bridge) fn of(definition: &Definition) -> &Guild {
    match &definition.run {
        Run::Guild(guild) => guild,
        _ => unreachable!("/{} is not a guild command", definition.name),
    }
}

// A member or a banned player would only waste the invite.
fn invitable(core: &Core, player: &Player) -> Result<(), String> {
    let Player { uuid, name } = player;
    // Without a member list, a member's last seen time shows that they are in the guild.
    let member = core
        .listed(*uuid)
        .unwrap_or_else(|| core.last_seen.has(*uuid));
    if member {
        return Err(already_member(name));
    }
    let Some(ban) = core.bans.of(*uuid) else {
        return Ok(());
    };
    let ends = match ban.until {
        Some(until) => format!("until <t:{}:f>", unix(until)),
        None => "without an end".into(),
    };
    Err(format!(
        "{name} is banned {ends}. Lift the ban with /unban to invite them. Reason: {}",
        ban.reason
    ))
}

// Before the first member list, the rank limit waits for it, and this check runs again then.
fn in_guild(core: &Core, player: &Player) -> Result<(), String> {
    match core.listed(player.uuid) {
        Some(false) => Err(format!("{} is not in the guild.", player.name)),
        _ => Ok(()),
    }
}

// The player goes into a guild command, so a space would add arguments.
fn player(input: &GuildInput) -> Result<String, &'static str> {
    if valid_player_name(&input.player) {
        Ok(input.player.clone())
    } else {
        Err("That is not a valid player name.")
    }
}

// A rank or guild name goes last in the guild command, so a space in it adds no argument.
fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'_')
}

// Text that shows in the game passes the filtered words.
fn censored(text: &str, input: &GuildInput) -> String {
    in_game::censor(text, input.filtered_words).0
}

// A login in progress already waits for its link, so there is nothing to log out.
fn logout_line(input: &mut GuildInput) -> Result<String, &'static str> {
    let account = input
        .account
        .ok_or("No bridge account is logged in. The login link is in the log channel.")?;
    input.player = account.to_string();
    Ok(String::new())
}

// Hypixel refuses a longer mute with "You cannot mute someone for more than one month".
const LONGEST_MUTE: Duration = Duration::from_secs(30 * 86_400);

fn mute_line(input: &mut GuildInput) -> Result<String, &'static str> {
    let player = player(input)?;
    let duration = durations::parse(&input.second).ok_or(durations::UNREADABLE)?;
    if duration > LONGEST_MUTE {
        return Err("Hypixel mutes for 30 days at most. Write a shorter duration.");
    }
    Ok(format!("g mute {player} {}", durations::hypixel(duration)))
}

fn unmute_line(input: &mut GuildInput) -> Result<String, &'static str> {
    Ok(format!("g unmute {}", player(input)?))
}

fn invite_line(input: &mut GuildInput) -> Result<String, &'static str> {
    Ok(format!("g invite {}", player(input)?))
}

fn kick_line(input: &mut GuildInput) -> Result<String, &'static str> {
    let player = player(input)?;
    Ok(format!(
        "g kick {player} {}",
        censored(&input.second, input)
    ))
}

fn promote_line(input: &mut GuildInput) -> Result<String, &'static str> {
    Ok(format!("g promote {}", player(input)?))
}

fn demote_line(input: &mut GuildInput) -> Result<String, &'static str> {
    Ok(format!("g demote {}", player(input)?))
}

fn setrank_line(input: &mut GuildInput) -> Result<String, &'static str> {
    let player = player(input)?;
    if !valid_name(&input.second) {
        return Err("That is not a valid rank name.");
    }
    Ok(format!("g setrank {player} {}", input.second))
}

fn accept_line(input: &mut GuildInput) -> Result<String, &'static str> {
    Ok(format!("g accept {}", player(input)?))
}

// Without a known guild name, Hypixel's guild info shows it first.
fn leave_line(input: &mut GuildInput) -> Result<String, &'static str> {
    input.player = input.guild.unwrap_or_default().to_string();
    Ok("g leave".into())
}

// A guild name goes last in the guild command, so a space in it adds no argument.
fn join_line(input: &mut GuildInput) -> Result<String, &'static str> {
    if !valid_name(&input.player) {
        return Err("That is not a valid guild name.");
    }
    Ok(format!("g join {}", input.player))
}

fn slow_line(_: &mut GuildInput) -> Result<String, &'static str> {
    Ok("g slow".into())
}

fn names_player(reply: &Reply, markers: &[&str]) -> bool {
    markers.iter().any(|marker| reply.line.contains(marker))
        && mentions_player(reply.line, reply.player)
}

fn everyone(reply: &Reply) -> bool {
    reply.player.eq_ignore_ascii_case("everyone")
}

fn muted(reply: &Reply) -> bool {
    reply.by_bridge
        && if everyone(reply) {
            reply.line.contains(" has muted the guild chat for ")
        } else {
            names_player(reply, &[" has muted "])
        }
}

fn unmuted(reply: &Reply) -> bool {
    reply.by_bridge
        && if everyone(reply) {
            reply.line.contains(" has unmuted the guild chat!")
        } else {
            names_player(reply, &[" has unmuted "])
        }
}

fn invited(reply: &Reply) -> bool {
    names_player(reply, &["You invited ", "You sent an offline invite to "])
}

fn kicked(reply: &Reply) -> bool {
    reply.by_bridge && names_player(reply, &[" was kicked from the guild by "])
}

fn promoted(reply: &Reply) -> bool {
    names_player(reply, &[" was promoted from "])
}

fn demoted(reply: &Reply) -> bool {
    names_player(reply, &[" was demoted from "])
}

// Hypixel shows a new rank as a promotion or a demotion.
fn rank_set(reply: &Reply) -> bool {
    names_player(reply, &[" was promoted from ", " was demoted from "])
}

fn accepted(reply: &Reply) -> bool {
    names_player(reply, &[" joined the guild!"])
}

fn slowed(reply: &Reply) -> bool {
    reply.by_bridge
        && (reply.line.contains(" enabled the chat throttle!")
            || reply.line.contains(" disabled the chat throttle!"))
}

// No reply of Hypixel's marks a success; a refusal or the timeout answers.
fn never(_: &Reply) -> bool {
    false
}

fn as_hypixel_says(_: &str, reply: String) -> String {
    reply
}

// Without a join request, Hypixel reads /guild accept as accepting an invitation to the
// player's guild, and its refusal is about the bridge account, not the player.
fn accept_explained(player: &str, reply: String) -> String {
    if reply == "Already in a guild!" {
        return format!("{player} has no request to join the guild.");
    }
    reply
}

// Hypixel's invite lasts this long, for an offline player once they come online.
pub(in crate::bridge) const INVITE_LASTS: Duration = Duration::from_secs(5 * 60);

pub(in crate::bridge) fn offline_invite(player: &str) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    format!("Invited {player}. They're offline, and have {lasts} to accept once they're on.")
}

pub(in crate::bridge) fn already_member(player: &str) -> String {
    format!("{player} is already in the guild.")
}

fn invite_explained(player: &str, reply: String) -> String {
    let lasts = answer_style::duration(INVITE_LASTS);
    let has = |marker: &str| reply.contains(marker);
    if has("You invited ") {
        format!("Invited {player}, who has {lasts} to accept.")
    } else if has("You sent an offline invite to ") {
        offline_invite(player)
    } else if has(" is already in another guild!") {
        format!("{player} is in another guild. They must leave it first.")
    } else if has(" is already in your guild!") {
        already_member(player)
    } else if has("You've already invited ") {
        format!("{player} already has an invite. Wait for them to accept it.")
    } else if has("You cannot invite this player to your guild!") {
        format!(
            "{player} blocks guild invites. Ask them to allow them in their Hypixel social \
             settings."
        )
    } else if has("Can't find a player by the name of") {
        Missing::NoPlayer.text(player)
    } else if has("Your guild is full!") {
        "The guild is full. Make room before the next invite.".into()
    } else if lacks_permission(&reply) {
        "The bridge account's guild rank can't invite. Give it that permission in the game.".into()
    } else {
        reply
    }
}

fn logout_question(account: &str, _: &str) -> String {
    format!("Log out **{account}**? Guild chat stops until someone logs in with the new link.")
}

fn kick_question(player: &str, reason: &str) -> String {
    format!("Kick {player}? Reason: {reason}")
}

pub(in crate::bridge) fn leave_question(guild: &str, _: &str) -> String {
    format!("Leave **{guild}**? Guild chat stops until the bridge account joins a guild again.")
}

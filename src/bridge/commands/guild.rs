use std::fmt;
use std::time::Duration;

pub(in crate::bridge) use super::guild_command::of;
pub use super::guild_command::{Credited, Guild, GuildInput, LineError, RankChange, Reply, Second};
use super::guild_command::{NameCheck, officer, plain};
use super::replies::{lacks_permission, mentions_player};
use super::{
    Argument, Definition, GUILD_MEMBER, Kind, Level, PLAYER, PLAYER_OR_EVERYONE, valid_player_name,
};
use crate::bridge::cards::unix;
use crate::bridge::chat_line::{ChatLine, LEFT_GUILD};
use crate::bridge::directory::{Missing, Player};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::limits::DailyLimit;
use crate::bridge::member_list::Membership;
use crate::bridge::{Core, Settings, answer_style, durations};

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
            logs_out: true,
            ..plain("logout", logout_line, never)
        },
    )
};

pub const MUTE: Definition = Definition {
    limit: Some(DailyLimit::Mute),
    ..officer(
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
            rank: Some(RankChange::Kept),
            player_check: Some(in_guild),
            done: Some("Member muted"),
            permission: Some(GamePermission::MuteMembers),
            second: Second::Length,
            everyone: true,
            ..plain("g mute", mute_line, muted)
        },
    )
};

pub const UNMUTE: Definition = officer(
    "unmute",
    "Unmute",
    "Unmute a guild member",
    &[PLAYER_OR_EVERYONE],
    Guild {
        done: Some("Member unmuted"),
        permission: Some(GamePermission::MuteMembers),
        everyone: true,
        ..plain("g unmute", unmute_line, unmuted)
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
        credit: Credited::Nobody,
        invites: true,
        prefix: true,
        rank: Some(RankChange::OnJoining),
        player_check: Some(invitable),
        done: Some("Player invited"),
        permission: Some(GamePermission::Invite),
        second: Second::Rank,
        ..plain("g invite", invite_line, invited)
    },
);

pub const KICK: Definition = Definition {
    limit: Some(DailyLimit::Kick),
    approval: Some(Settings::kick_approval),
    ..officer(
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
            rank: Some(RankChange::Kept),
            player_check: Some(in_guild),
            done: Some("Member kicked"),
            permission: Some(GamePermission::Kick),
            second: Second::Reason,
            credit: Credited::Kicker,
            ..plain("g kick", kick_line, kicked)
        },
    )
};

pub const PROMOTE: Definition = officer(
    "promote",
    "Promote",
    "Promote a guild member by one rank",
    &[GUILD_MEMBER],
    Guild {
        rank: Some(RankChange::Up),
        player_check: Some(in_guild),
        done: Some("Member promoted"),
        permission: Some(GamePermission::ChangeRanks),
        ..plain("g promote", promote_line, promoted)
    },
);

pub const DEMOTE: Definition = Definition {
    approval: Some(Settings::demote_approval),
    ..officer(
        "demote",
        "Demote",
        "Demote a guild member by one rank",
        &[GUILD_MEMBER],
        Guild {
            rank: Some(RankChange::Down),
            player_check: Some(in_guild),
            done: Some("Member demoted"),
            permission: Some(GamePermission::ChangeRanks),
            ..plain("g demote", demote_line, demoted)
        },
    )
};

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
            kind: Kind::Rank,
        },
    ],
    Guild {
        rank: Some(RankChange::Named),
        player_check: Some(in_guild),
        done: Some("Rank changed"),
        permission: Some(GamePermission::ChangeRanks),
        second: Second::Rank,
        ..plain("g setrank", setrank_line, rank_set)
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
        credit: Credited::Nobody,
        done: Some("Join request accepted"),
        permission: Some(GamePermission::Invite),
        accepts_join_request: true,
        ..plain("g accept", accept_line, accepted)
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
            names_guild: true,
            ..plain("g leave", leave_line, left)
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
        plain("g join", join_line, joined),
    )
};

pub const SLOW: Definition = officer(
    "slow",
    "Slow Chat",
    "Turn slow chat on or off, with 10 seconds between messages",
    &[],
    plain("g slow", slow_line, slowed),
);

pub(super) const COMMANDS: &[Definition] = &[
    LOGOUT, MUTE, UNMUTE, INVITE, KICK, PROMOTE, DEMOTE, SETRANK, ACCEPT, LEAVE, JOIN, SLOW,
];

// A member or a banned player would only waste the invite.
fn invitable(core: &Core, player: &Player) -> Result<(), String> {
    let Player { uuid, name } = player;
    let member = match core.membership(*uuid) {
        Membership::In => true,
        Membership::Outside => false,
        // Without the member list's answer, a member's last seen time shows that they are in
        // the guild.
        Membership::Unknown => core.last_seen.has(*uuid),
    };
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
        OutsideText::from(&ban.reason)
    ))
}

// Before the first member list, the rank limit waits for it, and this check runs again then.
fn in_guild(core: &Core, player: &Player) -> Result<(), String> {
    match core.membership(player.uuid) {
        Membership::Outside => Err(format!("{} is not in the guild.", player.name)),
        Membership::In | Membership::Unknown => Ok(()),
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

// A login in progress already waits for its link, so there is nothing to log out.
fn logout_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let account = input
        .account
        .ok_or("No bridge account is logged in. The login link is in the log channel.")?;
    input.player = account.to_string();
    Ok(GameLine::fixed(""))
}

// Hypixel refuses a longer mute with "You cannot mute someone for more than one month".
const LONGEST_MUTE: Duration = Duration::from_secs(30 * 86_400);

fn mute_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let player = player(input)?;
    let duration = durations::parse(&input.second).ok_or(durations::UNREADABLE)?;
    if duration > LONGEST_MUTE {
        return Err("Hypixel mutes for 30 days at most. Write a shorter duration.".into());
    }
    Ok(GameLine::checked(format!(
        "g mute {player} {}",
        durations::hypixel(duration)
    )))
}

fn unmute_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g unmute {}", player(input)?)))
}

fn invite_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g invite {}", player(input)?)))
}

fn kick_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let player = player(input)?;
    GameLine::free_text(
        &format!("g kick {player}"),
        &input.second,
        input.filtered_words,
    )
    .map_err(LineError::Reason)
}

fn promote_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g promote {}", player(input)?)))
}

fn demote_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g demote {}", player(input)?)))
}

fn setrank_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let player = player(input)?;
    if !valid_name(&input.second) {
        return Err("That is not a valid rank name.".into());
    }
    Ok(GameLine::checked(format!(
        "g setrank {player} {}",
        input.second
    )))
}

pub(super) fn accept_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g accept {}", player(input)?)))
}

// Without a known guild name, Hypixel's guild info shows it first.
fn leave_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    input.player = input.guild.unwrap_or_default().to_string();
    Ok(GameLine::fixed("g leave"))
}

// A guild name goes last in the guild command, so a space in it adds no argument.
fn join_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    if !valid_name(&input.player) {
        return Err("That is not a valid guild name.".into());
    }
    Ok(GameLine::checked(format!("g join {}", input.player)))
}

fn slow_line(_: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::fixed("g slow"))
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

pub(in crate::bridge) fn promoted(reply: &Reply) -> bool {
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

// The guild announces the bridge account's own join, and Hypixel shows it to the account.
pub(super) fn joined(reply: &Reply) -> bool {
    matches!(reply.chat, Some(ChatLine::AccountJoined { .. })) || reply.own_join
}

fn left(reply: &Reply) -> bool {
    reply.line == LEFT_GUILD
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

pub(in crate::bridge) fn already_member(player: impl fmt::Display) -> String {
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
    format!(
        "Log out **{}**? Guild chat stops until someone logs in with the new link.",
        OutsideText::from(account)
    )
}

fn kick_question(player: &str, reason: &str) -> String {
    format!(
        "Kick {}? Reason: {}",
        OutsideText::from(player),
        OutsideText::from(reason)
    )
}

pub(in crate::bridge) fn leave_question(guild: &str, _: &str) -> String {
    format!(
        "Leave **{}**? Guild chat stops until the bridge account joins a guild again.",
        OutsideText::from(guild)
    )
}

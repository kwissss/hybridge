use std::time::Duration;

use super::guild::{
    Guild, GuildInput, LineError, RankChange, Reply, Second, everyone, in_guild, names_player,
    officer, plain, player,
};
use super::{Argument, Definition, Kind, PLAYER_OR_EVERYONE};
use crate::bridge::durations;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::limits::DailyLimit;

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

fn muted(reply: &Reply) -> bool {
    reply.by_bridge
        && if everyone(reply) {
            reply.line.contains(" has muted the guild chat for ")
        } else {
            names_player(reply, &[" has muted "])
        }
}

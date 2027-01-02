use std::time::Duration;

use super::guild::{
    Done, Guild, GuildInput, LineError, RankChange, Reply, Second, everyone, in_guild,
    names_player, officer, plain, player,
};
use super::{Argument, Definition, Kind, PLAYER_OR_EVERYONE};
use crate::bridge::Mark;
use crate::bridge::cards::RED;
use crate::bridge::durations;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::limits::DailyLimit;
use crate::bridge::line_parser::Subject;
use crate::bridge::mute_sync;
use crate::bridge::officer_answers::HypixelAnswer;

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
            success: |answer| (muted_text(answer), RED),
            refusal: not_muted,
            rank: Some(RankChange::Kept),
            player_check: Some(in_guild),
            done: Some(Done::Entry {
                header: "Member muted",
                icon: Mark::PageChat,
                color: RED,
            }),
            permission: Some(GamePermission::MuteMembers),
            second: Second::Length,
            everyone: Some("Guild chat muted"),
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

const GUILD_CHAT_MUTED: &str = " has muted the guild chat for ";

fn muted(reply: &Reply) -> bool {
    reply.by_bridge
        && match everyone(reply) {
            true => reply.line.contains(GUILD_CHAT_MUTED),
            false => {
                !reply.line.contains(GUILD_CHAT_MUTED)
                    && names_player(reply, &Subject::AfterMarker, &[" has muted "])
            }
        }
}

fn muted_text(answer: &HypixelAnswer) -> Option<String> {
    let (player, length) = match answer.line.split_once(GUILD_CHAT_MUTED) {
        Some((_, length)) => ("the guild chat".into(), length),
        None => {
            let (_, muted) = answer.line.split_once(" has muted ")?;
            let (player, length) = muted.split_once(" for ")?;
            (answer.named(player)?, length)
        }
    };
    let length = durations::in_words(mute_sync::length(length)?);
    Some(format!("Hybridge muted {player} for {length}."))
}

fn not_muted(answer: &HypixelAnswer) -> Option<String> {
    let higher = "You cannot mute a guild member with a higher guild rank!";
    answer.line.contains(higher).then(|| {
        format!(
            "Hybridge can't mute {}, because their guild rank is higher than the rank of the \
             bridge account.",
            answer.player()
        )
    })
}

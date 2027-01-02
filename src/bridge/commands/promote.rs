use super::guild::{
    Done, Guild, GuildInput, LineError, RankChange, Reply, in_guild, names_player, officer, plain,
    player,
};
use super::{Definition, MEMBER_OR_UUID};
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;

pub const PROMOTE: Definition = officer(
    "promote",
    "Promote",
    "Promote a guild member by one rank",
    &[MEMBER_OR_UUID],
    Guild {
        rank: Some(RankChange::Up),
        player_check: Some(in_guild),
        done: Some(Done::RankChange),
        permission: Some(GamePermission::ChangeRanks),
        ..plain("g promote", promote_line, promoted)
    },
);

fn promote_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g promote {}", player(input)?)))
}

fn promoted(reply: &Reply) -> bool {
    names_player(reply, &Subject::First, &[" was promoted from "])
}

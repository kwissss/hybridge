use super::guild::{
    Done, Guild, GuildInput, LineError, RankChange, Reply, Second, in_guild, names_player, officer,
    plain, player, valid_name,
};
use super::{Argument, Definition, Kind, MEMBER_OR_UUID};
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;

pub const SETRANK: Definition = officer(
    "setrank",
    "Set Rank",
    "Give a guild member a guild rank",
    &[
        MEMBER_OR_UUID,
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
        done: Some(Done::RankChange),
        permission: Some(GamePermission::ChangeRanks),
        second: Second::Rank,
        ..plain("g setrank", setrank_line, rank_set)
    },
);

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

// Hypixel shows a new rank as a promotion or a demotion.
fn rank_set(reply: &Reply) -> bool {
    names_player(
        reply,
        &Subject::First,
        &[" was promoted from ", " was demoted from "],
    )
}

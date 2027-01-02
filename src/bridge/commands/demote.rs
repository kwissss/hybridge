use super::approval_cards::RequestWords;
use super::guild::{
    Done, Guild, GuildInput, LineError, RankChange, Reply, in_guild, names_player, officer, plain,
    player,
};
use super::promote::moved_text;
use super::{Definition, MEMBER_OR_UUID};
use crate::bridge::Settings;
use crate::bridge::cards::RED;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;

pub(super) const DEMOTION: &RequestWords = &RequestWords {
    asks: "Demote",
    noun: "demotion",
    doing: "Demoting",
    done: "demoted",
    place: "",
};

pub const DEMOTE: Definition = Definition {
    approval: Some(Settings::demote_approval),
    request: Some(DEMOTION),
    ..officer(
        "demote",
        "Demote",
        "Demote a guild member by one rank",
        &[MEMBER_OR_UUID],
        Guild {
            success: |answer| (moved_text(answer, "demoted"), RED),
            rank: Some(RankChange::Down),
            player_check: Some(in_guild),
            done: Some(Done::RankChange),
            permission: Some(GamePermission::ChangeRanks),
            ..plain("g demote", demote_line, demoted)
        },
    )
};

fn demote_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g demote {}", player(input)?)))
}

fn demoted(reply: &Reply) -> bool {
    names_player(reply, &Subject::First, &[" was demoted from "])
}

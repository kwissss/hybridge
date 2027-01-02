use super::guild::{
    Done, Guild, GuildInput, LineError, RankChange, Reply, in_guild, names_player, officer, plain,
    player,
};
use super::{Definition, MEMBER_OR_UUID};
use crate::bridge::cards::GREEN;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;
use crate::bridge::officer_answers::HypixelAnswer;

pub const PROMOTE: Definition = officer(
    "promote",
    "Promote",
    "Promote a guild member by one rank",
    &[MEMBER_OR_UUID],
    Guild {
        success: |answer| (moved_text(answer, "promoted"), GREEN),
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

// Hypixel's line about a rank change, such as "[VIP] Steve was promoted from Member to Officer".
pub(super) fn moved_text(answer: &HypixelAnswer, moved: &str) -> Option<String> {
    let (player, ranks) = answer.line.split_once(&format!(" was {moved} from "))?;
    let player = answer.named(player)?;
    ranks.contains(" to ").then(|| {
        let ranks = OutsideText::from(ranks);
        format!("Hybridge {moved} {player} from {ranks}.")
    })
}

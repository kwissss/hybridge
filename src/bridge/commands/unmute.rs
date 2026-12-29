use super::guild::{
    Guild, GuildInput, LineError, Reply, everyone, names_player, officer, plain, player,
};
use super::{Definition, PLAYER_OR_EVERYONE};
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;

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

fn unmute_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g unmute {}", player(input)?)))
}

fn unmuted(reply: &Reply) -> bool {
    reply.by_bridge
        && if everyone(reply) {
            reply.line.contains(" has unmuted the guild chat!")
        } else {
            names_player(reply, &[" has unmuted "])
        }
}

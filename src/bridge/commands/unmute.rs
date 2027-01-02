use super::guild::{
    Done, Guild, GuildInput, LineError, Reply, everyone, names_player, officer, plain, player,
};
use super::{Definition, PLAYER_OR_EVERYONE};
use crate::bridge::Mark;
use crate::bridge::cards::GREEN;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;
use crate::bridge::officer_answers::HypixelAnswer;

pub const UNMUTE: Definition = officer(
    "unmute",
    "Unmute",
    "Unmute a guild member",
    &[PLAYER_OR_EVERYONE],
    Guild {
        success: |answer| (unmuted_text(answer), GREEN),
        done: Some(Done::Entry {
            header: "Member unmuted",
            icon: Mark::PageChat,
            color: GREEN,
        }),
        permission: Some(GamePermission::MuteMembers),
        everyone: Some("Guild chat unmuted"),
        ..plain("g unmute", unmute_line, unmuted)
    },
);

fn unmute_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g unmute {}", player(input)?)))
}

const GUILD_CHAT_UNMUTED: &str = " has unmuted the guild chat!";

fn unmuted(reply: &Reply) -> bool {
    reply.by_bridge
        && match everyone(reply) {
            true => reply.line.contains(GUILD_CHAT_UNMUTED),
            false => {
                !reply.line.contains(GUILD_CHAT_UNMUTED)
                    && names_player(reply, &Subject::AfterMarker, &[" has unmuted "])
            }
        }
}

fn unmuted_text(answer: &HypixelAnswer) -> Option<String> {
    if answer.line.contains(GUILD_CHAT_UNMUTED) {
        return Some("Hybridge unmuted the guild chat.".into());
    }
    let (_, player) = answer.line.split_once(" has unmuted ")?;
    Some(format!("Hybridge unmuted {}.", answer.named(player)?))
}

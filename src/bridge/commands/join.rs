use super::guild::{Guild, GuildInput, LineError, Reply, officer, plain, valid_name};
use super::{Argument, Definition, Kind, Level};
use crate::bridge::chat_line::ChatLine;
use crate::bridge::in_game::GameLine;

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
        Guild {
            changes_guild: false,
            ..plain("g join", join_line, joined)
        },
    )
};

// A guild name goes last in the guild command, so a space in it adds no argument.
fn join_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    if !valid_name(&input.player) {
        return Err("That is not a valid guild name.".into());
    }
    Ok(GameLine::checked(format!("g join {}", input.player)))
}

// The guild announces the bridge account's own join, and Hypixel shows it to the account.
pub(super) fn joined(reply: &Reply) -> bool {
    matches!(reply.chat, Some(ChatLine::AccountJoined { .. })) || reply.own_join
}

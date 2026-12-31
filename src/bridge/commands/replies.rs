use super::guild::Reply;
use crate::bridge::guild_commands::ReplyLine;
use crate::bridge::{PlayerUuid, rejections};

const NO_SUCH_RANK: &str = "I couldn't find a rank by the name of";

// Hypixel's rejections of a guild command. A line that holds a colon is chat.
const COMMAND_REJECTIONS: [&str; 35] = [
    "You must be the Guild Master to use that command",
    "You do not have permission to use this command!",
    "Your guild rank does not have permission to use this!",
    "You do not have permission to kick people from the guild!",
    "You do not have permission to invite players!",
    "You cannot mute a guild member with a higher guild rank!",
    "You cannot mute yourself from the guild!",
    "You cannot mute someone for more than one month",
    "You cannot mute someone for less than a minute",
    "This player is already muted!",
    "You cannot kick this player!",
    "You cannot kick yourself from the guild!",
    "You can only promote up to your own rank",
    "You can only demote up to your own rank",
    "is the guild master so can't be promoted anymore!",
    "is the guild master so can't be demoted!",
    "is already the lowest rank you've created!",
    " is not in your guild!",
    "is already in another guild!",
    "is already in your guild!",
    "You cannot invite this player to your guild!",
    "You've already invited",
    "Your guild is full!",
    "Already in a guild!",
    "You haven't been invited to a guild by ",
    "You're already in a guild!",
    "You cannot leave until you /guild disband or /guild transfer!",
    "Can't find a player by the name of",
    "Invalid usage!",
    "is not muted!",
    "They already have that rank!",
    "There is no line #",
    "The Guild MOTD can only be 9 lines!",
    NO_SUCH_RANK,
    "I'm sorry, but you do not have permission to perform this command.",
];

// Hypixel's refusals for a guild permission that the bridge account's rank lacks.
const PERMISSION_REFUSALS: [&str; 4] = [
    "You do not have permission to use this command!",
    "Your guild rank does not have permission to use this!",
    "You do not have permission to kick people from the guild!",
    "You do not have permission to invite players!",
];

pub(in crate::bridge) fn lacks_permission(line: &str) -> bool {
    PERMISSION_REFUSALS
        .iter()
        .any(|refusal| line.contains(refusal))
}

pub(in crate::bridge) fn no_such_rank(line: &str) -> bool {
    line.contains(NO_SUCH_RANK)
}

// A line that rejects any send, such as one sent too fast, also rejects a guild command.
pub(in crate::bridge) fn rejects(line: &str) -> bool {
    COMMAND_REJECTIONS
        .iter()
        .any(|rejection| line.contains(rejection))
        || rejections::rejection(line).is_some()
}

// The reply among the parts of a chat line, and whether the command succeeded.
pub(in crate::bridge) fn answer(
    succeeded: impl Fn(&Reply) -> bool,
    player: &str,
    uuid: Option<PlayerUuid>,
    line: &ReplyLine,
) -> Option<(String, bool)> {
    for part in line.line.parts().filter(|part| !part.contains(':')) {
        // A reply of Hypixel can hold the UUID of the line, which no answer shows.
        let part = &match uuid {
            Some(uuid) => {
                (part.replace(uuid.as_str(), player)).replace(&uuid.with_dashes(), player)
            }
            None => part.to_string(),
        };
        let by_bridge = (line.account).is_some_and(|account| mentions_player(part, account));
        let reply = Reply {
            line: part,
            player,
            uuid,
            somebody_elses: line.somebody_elses,
            by_bridge,
            chat: line.line.chat.as_ref(),
            own_join: line.own_join,
        };
        if succeeded(&reply) {
            // A reply in guild chat, such as slow chat's, keeps only its text.
            let text = part.strip_prefix("Guild > ").unwrap_or(part);
            return Some((text.to_string(), true));
        }
        if rejects(part) {
            return Some((part.to_string(), false));
        }
    }
    None
}

// Hypixel writes a player with a rank in brackets and ends a line with punctuation.
pub(in crate::bridge) fn mentions_player(line: &str, player: &str) -> bool {
    line.split([' ', '!', '.', ',', '\'', '[', ']'])
        .any(|word| word.eq_ignore_ascii_case(player))
}

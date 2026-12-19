use super::guild::Reply;
use crate::bridge::chat_line::{self, ChatLine};

// Hypixel's rejections of a guild command. A line that holds a colon is chat.
const COMMAND_REJECTIONS: [&str; 33] = [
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
    "You're already in a guild!",
    "You cannot leave until you /guild disband or /guild transfer!",
    "Can't find a player by the name of",
    "Invalid usage!",
    "is not muted!",
    "They already have that rank!",
    "There is no line #",
    "The Guild MOTD can only be 9 lines!",
    "I couldn't find a rank by the name of",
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

// A line that rejects any send, such as one sent too fast, also rejects a guild command.
pub(in crate::bridge) fn rejects(line: &str) -> bool {
    COMMAND_REJECTIONS
        .iter()
        .any(|rejection| line.contains(rejection))
        || matches!(chat_line::parse(line), Some(ChatLine::Rejected(_)))
}

// The reply among the parts of a chat line, and whether the command succeeded.
pub(in crate::bridge) fn answer(
    succeeded: fn(&Reply) -> bool,
    player: &str,
    line: &str,
    colors: &[(usize, u32)],
    bridge_account: Option<&str>,
) -> Option<(String, bool)> {
    let account_joined = matches!(
        chat_line::parse_colored(line, colors),
        Some(ChatLine::AccountJoined { .. })
    );
    // Hypixel sometimes glues the closing dashed line to the reply.
    let parts = line
        .lines()
        .map(|part| part.trim().trim_end_matches('-'))
        .filter(|part| !part.is_empty() && !part.contains(':'));
    for part in parts {
        let by_bridge = bridge_account.is_some_and(|account| mentions_player(part, account));
        let reply = Reply {
            line: part,
            player,
            by_bridge,
            account_joined,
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

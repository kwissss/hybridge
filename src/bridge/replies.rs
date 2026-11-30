use super::chat_line::{self, ChatLine};
use super::commands::Command;

// Hypixel's rejections of a guild command. A line that holds a colon is chat.
const COMMAND_REJECTIONS: [&str; 32] = [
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
    "I couldn't find a rank by the name of",
];

// A line that rejects any send, such as one sent too fast, also rejects a guild command.
pub(super) fn rejects(line: &str) -> bool {
    COMMAND_REJECTIONS
        .iter()
        .any(|rejection| line.contains(rejection))
        || matches!(chat_line::parse(line), Some(ChatLine::Rejected(_)))
}

// The reply among the parts of a chat line, and whether the command succeeded.
pub(super) fn answer(
    command: Command,
    player: &str,
    line: &str,
    bridge_account: Option<&str>,
) -> Option<(String, bool)> {
    // Hypixel sometimes glues the closing dashed line to the reply.
    let parts = line
        .lines()
        .map(|part| part.trim().trim_end_matches('-'))
        .filter(|part| !part.is_empty() && !part.contains(':'));
    for part in parts {
        if succeeded(command, player, part, bridge_account) {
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

// A mute, unmute, or kick names who did it, so one by an officer in the game does not count.
fn succeeded(command: Command, player: &str, line: &str, bridge_account: Option<&str>) -> bool {
    let by_bridge = bridge_account.is_some_and(|account| mentions_player(line, account));
    let everyone = player.eq_ignore_ascii_case("everyone");
    let markers: &[&str] = match command {
        Command::Mute if by_bridge && everyone => {
            return line.contains(" has muted the guild chat for ");
        }
        Command::Unmute if by_bridge && everyone => {
            return line.contains(" has unmuted the guild chat!");
        }
        // These name no player, so the marker alone answers.
        Command::MotdAdd | Command::MotdSet => return line.starts_with("Set line #"),
        Command::MotdClear => return line == "Cleared Guild MOTD",
        Command::Slow if by_bridge => {
            return line.contains(" enabled the chat throttle!")
                || line.contains(" disabled the chat throttle!");
        }
        Command::Mute if by_bridge => &[" has muted "],
        Command::Unmute if by_bridge => &[" has unmuted "],
        Command::Kick if by_bridge => &[" was kicked from the guild by "],
        Command::Promote => &[" was promoted from "],
        Command::Demote => &[" was demoted from "],
        // Hypixel shows a new rank as a promotion or a demotion.
        Command::SetRank => &[" was promoted from ", " was demoted from "],
        Command::Invite => &["You invited ", "You sent an offline invite to "],
        Command::Accept => &[" joined the guild!"],
        _ => return false,
    };
    markers.iter().any(|marker| line.contains(marker)) && mentions_player(line, player)
}

// Hypixel writes a player with a rank in brackets and ends a line with punctuation.
fn mentions_player(line: &str, player: &str) -> bool {
    line.split([' ', '!', '.', ',', '\'', '[', ']'])
        .any(|word| word.eq_ignore_ascii_case(player))
}

// Some replies of Hypixel mislead an officer on Discord, so Hybridge says it in its own words.
pub(super) fn explained(command: Command, player: &str, reply: String) -> String {
    // Without a join request, Hypixel reads /guild accept as accepting an invitation to the
    // player's guild, and its refusal is about the bridge account, not the player.
    if command == Command::Accept && reply == "Already in a guild!" {
        return format!("{} has no request to join the guild.", player);
    }
    // Hypixel points to its in-game command, but the officer is on Discord.
    if command == Command::MotdSet && reply.starts_with("There is no line #") {
        return format!(
            "There is no line {player}. Add lines with /motd add, and see their numbers with /motd list."
        );
    }
    reply
}

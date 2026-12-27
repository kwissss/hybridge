use std::fmt;

use super::discord_text::OutsideText;

// Stands before and after a bold part of an answer's line. Unicode keeps this noncharacter for use
// inside a program. A member can still type it, so a picked option and a Discord name go through
// `without_bold` first. Elsewhere it only shows as a stray `**` in the bridge channel.
const MARK: &str = "\u{FDD0}";

// A part of an answer's line that the bridge channel shows in bold. The text comes plain, and
// `on_discord` escapes it with the rest of the line.
pub(super) fn bold(text: impl fmt::Display) -> String {
    format!("{MARK}{text}{MARK}")
}

// The line as the game gets it. The game shows `**` as typed.
pub(super) fn without_bold(line: &str) -> String {
    line.replace(MARK, "")
}

// The line as Discord text, with its bold parts.
pub(super) fn on_discord(line: &str) -> String {
    OutsideText::from(line).to_string().replace(MARK, "**")
}

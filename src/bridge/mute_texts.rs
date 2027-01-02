use super::chat_line::Notification;
use super::directory::valid_player_name;
use super::line_parser::skip_bracketed;
use super::mute_sync::length;

// Hypixel's line about a mute or an unmute of one player, in its parts. Each player has the
// Hypixel rank before the name, as in "[VIP] Steve", when they have one.
pub(super) struct MuteLine<'a> {
    pub by: &'a str,
    pub verb: &'static str,
    pub player: &'a str,
    pub length: Option<&'a str>,
}

impl<'a> MuteLine<'a> {
    // None for a line in any other form.
    pub(super) fn read(kind: Notification, line: &'a str) -> Option<Self> {
        let (by, verb, player, length) = match kind {
            Notification::Muted => {
                let (by, rest) = line.split_once(" has muted ")?;
                let (player, time) = rest.split_once(" for ")?;
                length(time)?;
                (by, "muted", player, Some(time))
            }
            Notification::Unmuted => {
                let (by, player) = line.split_once(" has unmuted ")?;
                (by, "unmuted", player, None)
            }
            _ => return None,
        };
        let names_players = [by, player]
            .into_iter()
            .all(|named| valid_player_name(skip_bracketed(named)));
        names_players.then_some(Self {
            by,
            verb,
            player,
            length,
        })
    }
}

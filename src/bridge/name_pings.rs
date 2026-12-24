use std::num::NonZeroU64;

use super::Core;
use super::directory::valid_player_name;
use super::member_list::Membership;

impl Core {
    // The line of a player as Discord text, with a mention in place of each `@` and full name of a
    // linked guild member, and the members whom it mentions. The text comes escaped, because the
    // escape would take a mention apart. It puts no backslash inside a name or after the `@`.
    pub(super) fn with_name_pings(&self, text: &str) -> (String, Vec<NonZeroU64>) {
        let mut shown = String::with_capacity(text.len());
        let mut pings = Vec::new();
        let mut copied = 0;
        for (at, _) in text.match_indices('@') {
            // An address, such as me@example.com or https://example.com/@Steve, names nobody.
            if text[..at].ends_with(|before| in_word(before) || before == '/') {
                continue;
            }
            let rest = &text[at + 1..];
            let name = &rest[..rest.find(|c| !in_word(c)).unwrap_or(rest.len())];
            let Some(member) = self.member_to_ping(name) else {
                continue;
            };
            shown.push_str(&text[copied..at]);
            shown.push_str(&format!("<@{member}>"));
            copied = at + 1 + name.len();
            if !pings.contains(&member) {
                pings.push(member);
            }
        }
        shown.push_str(&text[copied..]);
        (shown, pings)
    }

    fn member_to_ping(&self, name: &str) -> Option<NonZeroU64> {
        // A player can have one of these names, but they mean everybody on Discord.
        let everybody = ["everyone", "here"];
        if !valid_player_name(name) || everybody.iter().any(|all| name.eq_ignore_ascii_case(all)) {
            return None;
        }
        let link = self.link_of_player(name)?;
        (self.membership(link.uuid) == Membership::In).then_some(link.discord)
    }
}

// Letters outside ASCII are in no name, but a name that goes on with one is another word.
fn in_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

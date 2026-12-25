use std::num::NonZeroU64;
use std::ops::Range;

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
        let kept = links_and_code(text);
        for (at, _) in text.match_indices('@') {
            if kept.iter().any(|kept| kept.contains(&at)) {
                continue;
            }
            // An address, such as me@example.com or example.com/@Steve, names nobody.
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

// Where a mention would break a link or show as raw text.
fn links_and_code(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        let rest = &text[at..];
        if let Some(length) = link_length(rest).or_else(|| code_length(rest)) {
            found.push(at..at + length);
            at += length;
        } else {
            at += ticks(rest).max(character.len_utf8());
        }
    }
    found
}

// Discord ends a link at a space or a `<`.
fn link_length(text: &str) -> Option<usize> {
    let schemes = ["https://", "http://"];
    let starts = |scheme: &&str| {
        (text.get(..scheme.len())).is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    };
    schemes.iter().find(|scheme| starts(scheme))?;
    let end = text.find(|c: char| c.is_whitespace() || c == '<');
    Some(end.unwrap_or(text.len()))
}

// A code block ends at the next three backticks. Inline code ends at as many backticks as it
// starts with, and Discord takes a start of fewer backticks when the full one has no end.
fn code_length(text: &str) -> Option<usize> {
    let open = ticks(text);
    if open >= 3
        && let Some(end) = text[open..].find("```")
    {
        return Some(open + end + 3);
    }
    (1..=open).rev().find_map(|count| {
        let (end, _) = text.match_indices(&"`".repeat(count)).find(|&(at, _)| {
            at >= open && !text[..at].ends_with('`') && ticks(&text[at..]) == count
        })?;
        Some(end + count)
    })
}

fn ticks(text: &str) -> usize {
    text.len() - text.trim_start_matches('`').len()
}

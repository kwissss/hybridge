use super::head_emojis::HEAD_GAP;
use super::{Card, PlayerUuid};

// Starts a place. `OutsideText` and relayed chat escape the `<`, and text in code goes through
// `in_code`, so no text from outside can hold a place. Unicode keeps the noncharacter for use
// inside a program.
pub(super) const START: &str = "<\u{FDD1}";
const MARK: &str = "\u{FDD1}";
const UUID: usize = 32;
// With it, a place has 56 characters, as the longest head emoji has: `<:`, a name of 32, `:`, an
// ID of 20 digits, and `>`. So a text that is cut by its characters has room for each head.
const END: &str = "--------------------->";

// The place of the player's head in the text of a card, with the space after it. The core puts the
// head emoji there before the card leaves, or takes the place out with its space. Empty for a
// player whom the bridge has no UUID for.
pub(super) fn head_place(player: Option<PlayerUuid>) -> String {
    player.map_or_else(String::new, |uuid| format!("{START}{uuid}{END} "))
}

// The place of the player whom the card's `HeadWait::Notification` looks up.
pub(super) fn awaited_head_place() -> String {
    format!("{START}{:-<UUID$}{END} ", "")
}

// Plain text from outside for a code span or block, where no escape works.
pub(super) fn in_code(text: &str) -> String {
    text.replace(MARK, "")
}

// The card with the head in each place. A head at the start of a line has a wide space after it.
pub(super) fn with_heads(card: &Card, mut head: impl FnMut(PlayerUuid) -> Option<String>) -> Card {
    let mut card = card.clone();
    for text in card.sections.iter_mut().chain(&mut card.footnote) {
        *text = replaced(text, |player, line| {
            let Some(head) = player.and_then(&mut head) else {
                return String::new();
            };
            let gap = match line {
                "" | "-# " | "# " | "## " | "### " => HEAD_GAP,
                _ => " ",
            };
            format!("{head}{gap}")
        });
    }
    card
}

// Gives the awaited place to the player, or takes it out for None, and says whether the card had
// one.
pub(super) fn fill_awaited(card: &mut Card, player: Option<PlayerUuid>) -> bool {
    let mut had = false;
    for text in &mut card.sections {
        *text = replaced(text, |named, _| {
            had |= named.is_none();
            head_place(named.or(player))
        });
    }
    had
}

// Calls `shown` for each place, with its player and the line before it. None is the awaited player.
fn replaced(text: &str, mut shown: impl FnMut(Option<PlayerUuid>, &str) -> String) -> String {
    let mut done = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(START) {
        let (before, place) = rest.split_at(at);
        done.push_str(before);
        let escaped = done.len() - done.trim_end_matches('\\').len();
        let player = place[START.len()..].split_at_checked(UUID);
        let after = player.and_then(|(_, rest)| rest.strip_prefix(END));
        let (Some((uuid, _)), Some(after), 0) = (player, after, escaped % 2) else {
            done.push_str(START);
            rest = &place[START.len()..];
            continue;
        };
        let line = done.rsplit('\n').next().unwrap_or_default();
        let text = shown(PlayerUuid::parse(uuid), line);
        done.push_str(&text);
        rest = after.strip_prefix(' ').unwrap_or(after);
    }
    done.push_str(rest);
    done
}

use std::time::Instant;

use super::cards::GREEN;
use super::head_emojis::Ready;
use super::held_posts::HeadWait;
use super::marks::Mark;
use super::{Action, Button, Card, Core, PlayerUuid};

// A row of a list with places on Discord, such as the full standings: the place, the player's
// head, and the text.
pub(super) struct BoardRow {
    // A medal, or a number such as "#4".
    pub place: String,
    // None for a name of Hypixel whose UUID the bridge does not know.
    pub player: Option<PlayerUuid>,
    // From the name on, as Discord text.
    pub text: String,
}

// The widths of the digits 0 to 9 in hundredths of an em, measured in screenshots of Discord.
const DIGITS: [u32; 10] = [59, 34, 50, 53, 53, 53, 53, 46, 51, 53];
// A third, a quarter, and a sixth of an em are 4, 3, and 2 twelfths. No mix is 1 twelfth wide.
// Each entry has its width in twelfths.
const SPACES: [(u32, &str); 16] = [
    (0, ""),
    (2, "\u{2006}"),
    (3, "\u{2005}"),
    (4, "\u{2004}"),
    (5, "\u{2005}\u{2006}"),
    (6, "\u{2004}\u{2006}"),
    (7, "\u{2004}\u{2005}"),
    (8, "\u{2004}\u{2004}"),
    (9, "\u{2004}\u{2005}\u{2006}"),
    (10, "\u{2004}\u{2004}\u{2006}"),
    (11, "\u{2004}\u{2004}\u{2005}"),
    (12, "\u{2004}\u{2004}\u{2004}"),
    (13, "\u{2004}\u{2004}\u{2005}\u{2006}"),
    (14, "\u{2004}\u{2004}\u{2004}\u{2006}"),
    (15, "\u{2004}\u{2004}\u{2004}\u{2005}"),
    (16, "\u{2004}\u{2004}\u{2004}\u{2004}"),
];
// The width that every width here is a whole multiple of: a hundredth of an em is 12 of these,
// and a twelfth is 100.
const HUNDREDTH: u32 = 12;
const TWELFTH: u32 = 100;
// How much wider than the widest place the common width can be. With this much room, each row
// is at most half a twelfth off.
const MOST_ROOM: u32 = 2 * TWELFTH;

// The spaces whose width comes closest to this one, and how far off it is.
fn closest(width: u32) -> (u32, &'static str) {
    let off = SPACES.map(|(twelfths, spaces)| ((twelfths * TWELFTH).abs_diff(width), spaces));
    off.into_iter()
        .min_by_key(|(off, _)| *off)
        .unwrap_or((0, ""))
}

// The narrow spaces after each place of a page, which bring the heads into one line. All medals
// have one width, so they need none.
fn place_spaces(rows: &[BoardRow]) -> Vec<&'static str> {
    let widths: Vec<Option<u32>> = (rows.iter())
        .map(|row| {
            let digits = row.place.strip_prefix('#')?.chars();
            let widths = digits.filter_map(|digit| DIGITS.get(digit.to_digit(10)? as usize));
            Some(widths.sum::<u32>() * HUNDREDTH)
        })
        .collect();
    let numbers = || widths.iter().flatten();
    let widest = numbers().copied().max().unwrap_or(0);
    let farthest_off = |common: &u32| {
        let off = numbers().map(|width| closest(common - width).0);
        off.max().unwrap_or(0)
    };
    let common = (widest..=widest + MOST_ROOM)
        .min_by_key(farthest_off)
        .unwrap_or(widest);
    (widths.iter())
        .map(|width| width.map_or("", |width| closest(common - width).1))
        .collect()
}

// The players of these rows, so that the heads that are missing upload once the card goes out.
pub(super) fn heads_of(rows: &[BoardRow]) -> HeadWait {
    HeadWait::Rows(rows.iter().filter_map(|row| row.player).collect())
}

// A board without rows: a sentence says why there are none.
pub(super) fn empty_board(title: &str, sentence: &str, small: &[String]) -> Card {
    Card::new(GREEN, None, sections(title, sentence, small), Vec::new())
}

fn sections(title: &str, middle: &str, small: &[String]) -> Vec<String> {
    let mut sections = vec![format!("### {title}"), middle.into()];
    if !small.is_empty() {
        sections.push(format!("-# {}", small.join(" · ")));
    }
    sections
}

impl Core {
    // The row of a player at this place, with a value such as "9.75". Discord counts a list such as
    // "1." itself, so it would hide a shared place.
    pub(super) fn board_row(&self, place: usize, player: PlayerUuid, value: &str) -> BoardRow {
        BoardRow {
            place: format!("#{place}"),
            player: Some(player),
            text: format!("**{}** · {value}", self.shown_name(&player)),
        }
    }

    // The rows of one page, whose heads stand in one line. The blank mark holds the place of a
    // missing head. The card of the rows takes `heads_of`, or nothing uploads a missing head.
    pub(super) fn board_rows(&self, rows: &[BoardRow]) -> Vec<String> {
        let spaces = place_spaces(rows).into_iter();
        (rows.iter().zip(spaces))
            .map(|(row, spaces)| {
                let BoardRow {
                    place,
                    player,
                    text,
                } = row;
                let head = player.and_then(|player| self.head_shown(player));
                let head = head.unwrap_or_else(|| self.mark(Mark::Blank));
                let gap = if head.is_empty() { "" } else { " " };
                format!("{place}{spaces} {head}{gap}{text}")
            })
            .collect()
    }

    // A board such as /coleweighttop: the heading, the rows, and the facts in small text, with
    // a divider between them.
    pub(super) fn board_card(
        &self,
        title: &str,
        rows: &[BoardRow],
        small: &[String],
        buttons: Vec<Button>,
    ) -> Card {
        let sections = sections(title, &self.board_rows(rows).join("\n"), small);
        Card {
            waits: Some(heads_of(rows)),
            ..Card::new(GREEN, None, sections, buttons)
        }
    }

    // The heads of a card's rows that the app lacks start to upload. Those that it has come
    // first, so a full app deletes none of them to make room.
    pub(super) fn upload_row_heads(
        &mut self,
        mut players: Vec<PlayerUuid>,
        now: Instant,
        out: &mut Vec<Action>,
    ) -> Ready {
        players.sort_by_key(|player| self.head_shown(*player).is_none());
        for player in players {
            self.head_emoji(player, now, out);
        }
        Ready::Without
    }

    pub(super) fn row_heads_uploading(&self, card: &Card) -> bool {
        let Some(HeadWait::Rows(players)) = &card.waits else {
            return false;
        };
        let listed = self.head_emojis.listed.as_ref();
        listed.is_some_and(|listed| players.iter().any(|one| listed.uploading.contains(one)))
    }

    // Whether a head of the card's rows can still come. Until the list of the app's emojis is
    // there, nothing uploads.
    pub(super) fn row_heads_missing(&self, card: &Card) -> bool {
        let Some(HeadWait::Rows(players)) = &card.waits else {
            return false;
        };
        let Some(listed) = &self.head_emojis.listed else {
            return true;
        };
        let missing =
            |one: &PlayerUuid| self.head_shown(*one).is_none() && !listed.failed.contains(one);
        players.iter().any(missing)
    }
}

use std::time::SystemTime;

use crate::bridge::answer_style::thousands;
use crate::bridge::board_rows::{BoardRow, empty_board};
use crate::bridge::directory::valid_player_name;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::line_parser::skip_bracketed;
use crate::bridge::{Card, Core};

const TITLE: &str = "Top members · today";

// Hypixel's list of today. The header has its own date, so only its ends are checked:
// "Top Guild Experience      01/01/2027 (today)".
pub(super) fn top_today(core: &Core, lines: &[&str], _: SystemTime) -> Option<Card> {
    if let [line] = lines
        && line.starts_with("No one earned guild experience on the ")
    {
        let nobody = "Nobody earned guild experience today.";
        return Some(empty_board(TITLE, nobody, &[]));
    }
    let (header, rows) = lines.split_first()?;
    if rows.is_empty()
        || !header.starts_with("Top Guild Experience ")
        || !header.ends_with(" (today)")
    {
        return None;
    }
    // Each place follows the one before it, so a list with a missing row is no board.
    let rows: Option<Vec<BoardRow>> = (1..)
        .zip(rows)
        .map(|(place, line)| row(core, place, line))
        .collect();
    Some(core.board_card(TITLE, &rows?, &[], Vec::new()))
}

// "1. [VIP] Alex  27,357 Guild Experience"
fn row(core: &Core, place: u32, line: &str) -> Option<BoardRow> {
    let (player, experience) = line
        .strip_prefix(&format!("{place}. "))?
        .strip_suffix(" Guild Experience")?
        .rsplit_once(' ')?;
    let player = player.trim_end();
    let name = skip_bracketed(player);
    if !valid_player_name(name) {
        return None;
    }
    let experience: u64 = experience.replace(',', "").parse().ok()?;
    Some(BoardRow {
        place: format!("#{place}"),
        player: core.uuid_of(name),
        text: format!(
            "**{}** · {}",
            OutsideText::from(player),
            thousands(experience)
        ),
    })
}

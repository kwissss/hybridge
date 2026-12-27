use std::num::NonZeroU64;
use std::time::Instant;

use super::auto_ranks::Judgement;
use super::components::Paging;
use super::guild_data::old_guild_data_note;
use super::guild_ranks::Rank;
use super::panel_pages::Area;
use super::panel_view::{Block, Style, page_button};

// The promotions of the page's rules, while the preview shows.
pub(super) struct Preview {
    pub(super) page: usize,
    // When the admin pressed Save, which counts the days in the guild.
    pub(super) at: Instant,
    // The rank that became the start on Save, if Save removed its conditions.
    pub(super) new_start: Option<Rank>,
}

pub(super) fn preview_rows(judgement: &Judgement) -> Vec<String> {
    let promotions = (judgement.promotions.iter())
        .map(|promotion| format!("{} · {} → {}", promotion.name, promotion.from, promotion.to));
    let held = (judgement.held.iter())
        .map(|(name, rank)| format!("{name} · {rank} · on hold after a demotion"));
    promotions.chain(held).collect()
}

pub(super) fn preview_blocks(
    panel: NonZeroU64,
    judgement: &Judgement,
    preview: &Preview,
) -> Vec<Block> {
    let count = judgement.promotions.len();
    let mut lines = vec!["### Preview".to_string()];
    if let Some(rank) = &preview.new_start {
        lines.push(format!(
            "-# {rank} is now the start, so its conditions were removed."
        ));
    }
    lines.push(match count {
        0 => "**Nobody would move up now.**".into(),
        1 => "**1 member would move up now.** Check the list, then confirm.".into(),
        _ => format!("**{count} members would move up now.** Check the list, then confirm."),
    });
    let rows = preview_rows(judgement);
    let paging = Paging::of_rows(&rows, preview.page);
    lines.extend(paging.shown(&rows).iter().cloned());
    lines.extend(paging.line());
    if let Some(waiting) = judgement.waiting {
        lines.push(format!("-# {waiting}"));
    }
    if let Some(at) = judgement.old_guild_data {
        lines.push(old_guild_data_note(at));
    }
    lines.extend(unknown_line(judgement));
    match judgement.no_join_date {
        0 => {}
        1 => lines.push(
            "-# 1 member has no join date yet, so days in the guild can't count for them.".into(),
        ),
        count => lines.push(format!(
            "-# {count} members have no join date yet, so days in the guild can't count for \
             them."
        )),
    }
    if judgement.known < judgement.wanted.len() {
        lines.push(format!(
            "-# SkyBlock levels known for {} of {}. The list fills in as they come.",
            judgement.known,
            judgement.wanted.len()
        ));
    }
    lines.extend(place_lines(judgement));
    let mut blocks = vec![Block::Text(lines.join("\n"))];
    blocks.extend(paging.buttons(panel, Area::AutoRanks));
    blocks.push(confirm_row(panel, judgement.complete()));
    blocks
}

pub(super) fn unknown_line(judgement: &Judgement) -> Option<String> {
    let members = match judgement.unknown.len() {
        0 => return None,
        1 => "1 member".into(),
        count => format!("{count} members"),
    };
    Some(format!(
        "-# Still looking up {members}, so they're not on the list yet."
    ))
}

// What the reads of the places gave so far.
pub(super) fn place_lines(judgement: &Judgement) -> Vec<String> {
    let mut lines = Vec::new();
    if !judgement.places_missing.is_empty() {
        lines.push(format!(
            "-# Coleweight places read for {} of {}. The list fills in as they come.",
            judgement.places_wanted - judgement.places_missing.len(),
            judgement.places_wanted
        ));
    }
    match judgement.places_failed {
        0 => {}
        1 => lines.push(
            "-# Couldn't check the coleweight of 1 member, so they stay at their rank.".into(),
        ),
        count => lines.push(format!(
            "-# Couldn't check the coleweight of {count} members, so they stay at their rank."
        )),
    }
    lines
}

pub(super) fn confirm_row(panel: NonZeroU64, complete: bool) -> Block {
    let button = |action, label, style| page_button(panel, Area::AutoRanks, action, label, style);
    let mut row = Vec::new();
    if complete {
        row.push(button("confirm", "Confirm", Style::Success));
    }
    row.push(button("cancel", "Cancel", Style::Secondary));
    Block::Buttons(row)
}

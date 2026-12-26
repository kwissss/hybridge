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
    match judgement.unknown.len() {
        0 => {}
        1 => lines.push("-# Still looking up 1 member, so they're not on the list yet.".into()),
        count => lines.push(format!(
            "-# Still looking up {count} members, so they're not on the list yet."
        )),
    }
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
    let mut blocks = vec![Block::Text(lines.join("\n"))];
    blocks.extend(paging.buttons(panel, Area::AutoRanks));
    let mut row = Vec::new();
    if judgement.complete() {
        row.push(page_button(
            panel,
            Area::AutoRanks,
            "confirm",
            "Confirm",
            Style::Success,
        ));
    }
    row.push(page_button(
        panel,
        Area::AutoRanks,
        "cancel",
        "Cancel",
        Style::Secondary,
    ));
    blocks.push(Block::Buttons(row));
    blocks
}

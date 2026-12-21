use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::answer_style::plural;
use super::{Core, Mark};

use super::commands::Level;
use super::components::{Paging, Parts};
use super::connection::NOT_CONNECTED;
use super::hypixel_answers::Asked;
use super::officer_actions::Asker;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, page_button};
use super::purge::{PurgeRun, Review};
use super::setting::{Key, SettingValue};
use super::setting_fields::SettingRows;

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {} Purge\nKicks members who fail a stay condition",
                core.mark(Mark::PagePurge)
            )
        },
        button: "Open",
    }),
    opened: |core, _, now| core.read_guild_data(Asked::BySomebody, now),
    control: |core, pressed| {
        core.purge_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    closed: |core, panel| core.purge_closed(panel),
    needs_member_list: true,
    // A running purge goes on after the panel leaves the page, so its Back leads above the page.
    back: |core, panel| match (&core.purge.run, core.purge_review(panel)) {
        (Some(run), _) if run.current.is_some() => Some(Control::Area(Area::Purge.parent())),
        (Some(_), _) => Some(Control::Page(Area::Purge, "done".into())),
        (None, Some(_)) => Some(Control::Page(Area::Purge, "cancel".into())),
        (None, None) => None,
    },
    ..Page::new(
        "purge",
        Level::Admin,
        Blocks::Own(|core, panel, _| core.purge_page(panel)),
    )
};

#[derive(Default)]
pub(super) struct PurgeView {
    pub(super) review: Option<Review>,
}

impl Core {
    fn purge_review(&self, panel: NonZeroU64) -> Option<&Review> {
        self.panels.view::<PurgeView>(panel)?.review.as_ref()
    }

    fn purge_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let mut parts = Parts::from(vec![Block::Text(
            "## Purge\nKicks members who fail a stay condition, once you check the list. Protected ranks and members with an inactivity notice are never on it.".into(),
        )]);
        if let Some(run) = &self.purge.run {
            parts.extend(self.run_blocks(panel, run));
            return parts;
        }
        if let Some(review) = self.purge_review(panel) {
            parts.extend(review_blocks(panel, review));
            return parts;
        }
        parts.push(Block::Divider { big: false });
        if self.settings.lookups() {
            parts.settings(self.some_setting_fields(
                panel,
                &[
                    Key::PurgeLastSeen,
                    Key::PurgeExperience,
                    Key::PurgeNewMembers,
                ],
            ));
        } else {
            parts.settings(self.some_setting_fields(panel, &[Key::PurgeLastSeen]));
            parts.push(Block::Text(
                "-# The other stay conditions need a Hypixel API key.".into(),
            ));
        }
        parts.settings(self.protected_ranks(panel));
        parts.push(Block::Divider { big: false });
        parts.push(Block::Section {
            text: "**Find members to purge**\nShows the list before any kick.".into(),
            button: page_button(panel, Area::Purge, "review", "Find", Style::Secondary),
        });
        parts
    }

    fn protected_ranks(&self, panel: NonZeroU64) -> SettingRows {
        let key = Key::ProtectedRanks;
        let mut rows = self.some_setting_fields(panel, &[key]);
        if self.settings.locked(key).is_some() {
            return rows;
        }
        let picker = self.every_rank_picker(self.settings.protected_ranks());
        rows.blocks.extend(picker.note.clone().map(Block::Text));
        let reach = self.rank_reach();
        if let Some(own) = reach.account()
            && reach.ranks().is_empty()
        {
            rows.blocks.push(Block::Text(format!(
                "-# The bridge account's rank, {}, can't kick anyone yet. Protected ranks take effect once it has a higher rank.",
                self.guild_ranks().rank(own)
            )));
        }
        rows.blocks
            .extend(picker.buttons(panel, Area::Purge, "protect"));
        rows
    }

    fn purge_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        if let Some(rank) = action.strip_prefix("protect:") {
            let mut ranks = self.settings.protected_ranks().to_vec();
            self.toggle_rank(&mut ranks, &rank.into(), |rank| rank, |rank| rank);
            let new = SettingValue::RankList(ranks);
            return Answer::Redraw(self.change(panel, Key::ProtectedRanks, new, press, now));
        }
        let view = self.panels.view_mut::<PurgeView>(panel);
        if let Some(review) = view.and_then(|view| view.review.as_mut())
            && let Some(page) = review_paging(review).turned(action)
        {
            review.page = page;
            return Answer::Redraw(vec![]);
        }
        match action {
            "review" | "kick" if self.purge.run.is_some() => {
                Answer::Refusal("A purge is running. Stop it or wait for it to end.".into())
            }
            "review" => match self.purge_list(now) {
                Ok(review) => {
                    if let Some(view) = self.panels.view_mut::<PurgeView>(panel) {
                        view.review = Some(review);
                    }
                    Answer::Redraw(vec![])
                }
                Err(problem) => Answer::Refusal(problem),
            },
            "cancel" => {
                if let Some(view) = self.panels.view_mut::<PurgeView>(panel) {
                    view.review = None;
                }
                Answer::Redraw(vec![])
            }
            "kick" if !self.connections.minecraft() => Answer::Refusal(NOT_CONNECTED.into()),
            "kick" => Answer::Redraw(self.start_purge(panel, Asker::on_panel(press), now)),
            "stop" => {
                self.stop_purge("Stopped.");
                Answer::Redraw(vec![])
            }
            "done" => {
                self.purge.run.take_if(|run| run.done());
                Answer::Redraw(vec![])
            }
            _ => Answer::Redraw(vec![]),
        }
    }
}

fn review_blocks(panel: NonZeroU64, review: &Review) -> Vec<Block> {
    let count = review.members.len();
    if count == 0 {
        let mut text = "No member fails the stay conditions.".to_string();
        text.push_str(&notes(review));
        return vec![Block::Text(text)];
    }
    let paging = review_paging(review);
    let mut lines = vec![if count == 1 {
        "**1 member fails the stay conditions.** Check the list first.".to_string()
    } else {
        format!("**{count} members fail the stay conditions.** Check the list first.")
    }];
    lines.extend(
        paging
            .shown(&review.members)
            .iter()
            .map(|(_, row)| row.clone()),
    );
    lines.extend(paging.line());
    let mut text = lines.join("\n");
    text.push_str(&notes(review));
    let mut blocks = vec![Block::Text(text)];
    blocks.extend(paging.buttons(panel, Area::Purge));
    blocks.push(Block::Buttons(vec![page_button(
        panel,
        Area::Purge,
        "kick",
        &format!("Kick {}", plural(count as u64, "member")),
        Style::Danger,
    )]));
    blocks
}

fn review_paging(review: &Review) -> Paging {
    let lengths = review.members.iter().map(|(_, row)| row.len() + 1);
    Paging::new(lengths, review.page)
}

// The members whom the list leaves out for now, and why.
fn notes(review: &Review) -> String {
    let reasons = [
        (review.unseen, "the stay conditions have no data on them"),
        (
            review.offline,
            "Hybridge was offline for part of the time since it last saw them",
        ),
    ];
    let mut text = String::new();
    for (count, why) in reasons.into_iter().filter(|(count, _)| *count > 0) {
        let verb = if count == 1 { "is" } else { "are" };
        text.push_str(&format!(
            "\n-# {} {verb} not on the list yet, because {why}.",
            plural(count as u64, "member")
        ));
    }
    text
}

impl Core {
    fn run_blocks(&self, panel: NonZeroU64, run: &PurgeRun) -> Vec<Block> {
        let done = run.kicked + run.failed.len();
        if let Some(current) = &run.current {
            let current = self.shown_name(current);
            let text = match run.stopped {
                Some(_) => format!("Stopping after the kick of **{current}**…"),
                None => format!("Kicking **{current}**… {done} of {} done.", run.total),
            };
            let mut blocks = vec![Block::Text(text)];
            if run.stopped.is_none() {
                blocks.push(Block::Buttons(vec![page_button(
                    panel,
                    Area::Purge,
                    "stop",
                    "Stop",
                    Style::Danger,
                )]));
            }
            return blocks;
        }
        let mut text = format!(
            "Kicked {} of {}.",
            run.kicked,
            plural(run.total as u64, "member")
        );
        if let Some(why) = run.stopped {
            text = format!("{why} {text}");
        }
        if !run.failed.is_empty() {
            let failed: Vec<String> = run
                .failed
                .iter()
                .map(|uuid| self.shown_name(uuid).to_string())
                .collect();
            text.push_str(&format!("\n-# Hypixel did not kick {}.", failed.join(", ")));
        }
        vec![Block::Text(text)]
    }
}

use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::plural;
use super::{
    Action, Card, Cause, Core, FormField, Mark, PanelResponse, PlayerUuid, Press, Response,
};

use super::commands::Level;
use super::components::{Paging, Parts, grouped};
use super::connection::NOT_CONNECTED;
use super::officer_actions::Asker;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{BLURPLE, Block, PanelButton, Select, Style, page_button};
use super::purge::{NoData, PurgeRun, Review};
use super::setting::{Key, SettingValue};
use super::setting_fields::SettingRows;

const SPARED: &str = "**Spared** · ";
const NO_DATA_TITLE: &str = "Not on the list yet";
const WRONG_COUNT: &str = "Wrong number, so nobody was kicked. Press the Kick button to try again.";

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_, _| "Purge\nKicks members who fail a stay condition".into(),
        button: "Open",
    }),
    opened: |core, opened| core.read_guild_data(Cause::Purge(opened.by), opened.now),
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
        Mark::PagePurge,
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
            "## Purge\nKicks members who fail a stay condition, once you check the list. Protected ranks and members with an inactivity notice are never on it. Once a notice runs out or its member ends it, they stay off the list for 3 more days.".into(),
        )]);
        if let Some(run) = &self.purge.run {
            parts.extend(self.run_blocks(panel, run));
            return parts;
        }
        if let Some(review) = self.purge_review(panel) {
            parts.extend(self.review_blocks(panel, review));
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
                "-# The other stay conditions need a Hypixel key.".into(),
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
            && let Some(page) = review_paging(review, review.page).turned(action)
        {
            review.page = page;
            return Answer::Redraw(vec![]);
        }
        if let Some(page) = action.strip_prefix("spare:") {
            let view = self.panels.view_mut::<PurgeView>(panel);
            if let Some(review) = view.and_then(|view| view.review.as_mut())
                && let Ok(page) = page.parse()
            {
                spare(review, page, &press.values);
            }
            return Answer::Redraw(vec![]);
        }
        match action {
            "review" | "kick" | "kick_count" if self.purge.run.is_some() => {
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
            "no_data" => match self.purge_review(panel) {
                Some(review) => Answer::Reply(vec![Action::Respond {
                    interaction: press.interaction.clone(),
                    response: Response::PrivateCard(no_data_card(review)),
                }]),
                None => Answer::Redraw(vec![]),
            },
            "kick" | "kick_count" if !self.connections.minecraft() => {
                Answer::Refusal(NOT_CONNECTED.into())
            }
            "kick" => match self.purge_review(panel) {
                Some(review) => Answer::Form(count_form(panel, review)),
                None => Answer::Redraw(vec![]),
            },
            "kick_count" => {
                let Some(review) = self.purge_review(panel) else {
                    return Answer::Redraw(vec![]);
                };
                let count = review.to_kick().count();
                let typed = press.values.first().map(|value| value.trim().parse());
                if count == 0 || typed != Some(Ok(count)) {
                    return Answer::Refusal(WRONG_COUNT.into());
                }
                Answer::Redraw(self.start_purge(panel, Asker::on_panel(press), now))
            }
            "stop" => {
                self.stop_pressed();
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

// A kick can't be undone, so the admin types how many members the purge kicks.
fn count_form(panel: NonZeroU64, review: &Review) -> PanelResponse {
    PanelResponse::Form {
        id: Control::Page(Area::Purge, "kick_count".into()).id(panel),
        title: kick_label(review),
        fields: vec![FormField {
            label: "How many members to kick".into(),
            value: String::new(),
            long: false,
            max_length: 4,
            required: true,
        }],
    }
}

fn kick_label(review: &Review) -> String {
    format!("Kick {}", plural(review.to_kick().count() as u64, "member"))
}

// The lengths leave the marks out, so a page keeps its members when one of them is spared.
fn review_paging(review: &Review, page: usize) -> Paging {
    Paging::of_rows(review.members.iter().map(|(_, row)| row), page)
}

// The picks are all the spared members of the menu's page.
fn spare(review: &mut Review, page: usize, picks: &[String]) {
    let Some(index) = page.checked_sub(1) else {
        return;
    };
    let paging = review_paging(review, index);
    if paging.number() != page {
        return;
    }
    for (uuid, _) in paging.shown(&review.members) {
        if picks.iter().any(|pick| pick == uuid.as_str()) {
            review.spared.insert(*uuid);
        } else {
            review.spared.remove(uuid);
        }
    }
}

// The members whom the list leaves out for now, and why.
fn note(count: usize, why: &str) -> Option<String> {
    let verb = if count == 1 { "is" } else { "are" };
    (count > 0).then(|| {
        format!(
            "-# {} {verb} not on the list yet, because {why}.",
            plural(count as u64, "member")
        )
    })
}

fn offline_note(review: &Review) -> Option<String> {
    let why = "Hybridge couldn't see the guild for part of the time since it last saw them";
    note(review.offline, why)
}

fn no_data_section(panel: NonZeroU64, review: &Review) -> Option<Block> {
    let why = "the stay conditions have no data on them";
    note(review.no_data.len(), why).map(|text| Block::Section {
        text,
        button: page_button(
            panel,
            Area::Purge,
            "no_data",
            "Show names",
            Style::Secondary,
        ),
    })
}

fn no_data_card(review: &Review) -> Card {
    let groups: Vec<(String, Vec<String>)> = [
        (NoData::NotSeen, "**Not seen yet**"),
        (NoData::NoPlayer, "**No player found with this name**"),
        (NoData::NoExperience, "**No guild experience read yet**"),
    ]
    .into_iter()
    .map(|(why, heading)| {
        let names = (review.no_data.iter())
            .filter(|(reason, _)| *reason == why)
            .map(|(_, name)| name.to_string());
        (heading.to_string(), names.collect::<Vec<_>>())
    })
    .filter(|(_, names)| !names.is_empty())
    .collect();
    let text = grouped(&groups, NO_DATA_TITLE.len() + "****\n".len());
    Card::titled(NO_DATA_TITLE, &text, BLURPLE)
}

impl Core {
    fn review_blocks(&self, panel: NonZeroU64, review: &Review) -> Vec<Block> {
        let count = review.members.len();
        if count == 0 {
            let mut lines = vec!["No member fails the stay conditions.".to_string()];
            lines.extend(offline_note(review));
            let mut blocks = vec![Block::Text(lines.join("\n"))];
            blocks.extend(no_data_section(panel, review));
            return blocks;
        }
        let paging = review_paging(review, review.page);
        let shown = paging.shown(&review.members);
        let mut lines = vec![if count == 1 {
            "**1 member fails the stay conditions.** Check the list first.".to_string()
        } else {
            format!("**{count} members fail the stay conditions.** Check the list first.")
        }];
        lines.extend(shown.iter().map(|(uuid, row)| {
            let mark = if review.spared.contains(uuid) {
                SPARED
            } else {
                ""
            };
            format!("{mark}{row}")
        }));
        lines.extend(paging.line());
        lines.extend(offline_note(review));
        let mut blocks = vec![Block::Text(lines.join("\n"))];
        blocks.extend(no_data_section(panel, review));
        blocks.push(self.spare_menu(panel, review, &paging));
        blocks.extend(paging.buttons(panel, Area::Purge));
        blocks.push(Block::Buttons(vec![PanelButton {
            disabled: review.to_kick().next().is_none(),
            ..page_button(
                panel,
                Area::Purge,
                "kick",
                &kick_label(review),
                Style::Danger,
            )
        }]));
        blocks
    }

    // The ID names the page, unlike the ID of a button that turns pages. A pick holds only the
    // members who stay picked, so one that comes in after a press of Next must not put back the
    // spared members of the next page.
    fn spare_menu(&self, panel: NonZeroU64, review: &Review, paging: &Paging) -> Block {
        let shown = paging.shown(&review.members);
        let action = format!("spare:{}", paging.number());
        Block::Select(Select::Choices {
            id: Control::Page(Area::Purge, action).id(panel),
            placeholder: "Spare members on this page".into(),
            options: shown
                .iter()
                .map(|(uuid, _)| {
                    let name = self.shown_name(uuid);
                    (name.plain().to_string(), uuid.to_string())
                })
                .collect(),
            selected: shown
                .iter()
                .filter(|(uuid, _)| review.spared.contains(uuid))
                .map(|(uuid, _)| uuid.to_string())
                .collect(),
        })
    }

    fn run_blocks(&self, panel: NonZeroU64, run: &PurgeRun) -> Vec<Block> {
        let done = run.kicked + run.failed.len() + run.away.len() + run.unlisted.len();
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
        let names = |members: &[PlayerUuid]| {
            let names: Vec<String> = (members.iter())
                .map(|uuid| self.shown_name(uuid).to_string())
                .collect();
            names.join(", ")
        };
        if !run.failed.is_empty() {
            text.push_str(&format!(
                "\n-# Hypixel didn't confirm the kick of {}.",
                names(&run.failed)
            ));
        }
        if !run.away.is_empty() {
            text.push_str(&format!(
                "\n-# Spared because of an inactivity notice: {}.",
                names(&run.away)
            ));
        }
        if !run.unlisted.is_empty() {
            text.push_str(&format!(
                "\n-# No longer on the list: {}.",
                names(&run.unlisted)
            ));
        }
        vec![Block::Text(text)]
    }
}

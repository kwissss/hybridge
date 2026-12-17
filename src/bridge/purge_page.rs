use std::num::NonZeroU64;
use std::time::Instant;

use super::Core;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Control};
use super::panel_view::{Block, PanelButton, Style, button};
use super::purge::{Review, Run};
use super::setting::{Key, SettingValue};

const PAGE_SIZE: usize = 25;

fn page_button(panel: NonZeroU64, action: &str, label: &str, style: Style) -> PanelButton {
    button(
        panel,
        Control::Page(Area::Purge, action.into()),
        label,
        style,
    )
}

fn members(count: usize) -> String {
    if count == 1 {
        "1 member".into()
    } else {
        format!("{count} members")
    }
}

impl Core {
    pub(super) fn purge_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![Block::Text(
            "## 🧹 Purge\nKicks the members who fail a stay condition, after you check the list. Members of protected ranks and members who are away with an inactivity notice are never on it.".into(),
        )];
        if let Some(run) = &self.purge.run {
            blocks.extend(run_blocks(panel, run));
            return blocks;
        }
        if let Some(review) = &self.purge.review {
            blocks.extend(review_blocks(panel, review));
            return blocks;
        }
        blocks.push(Block::Divider { big: false });
        blocks.extend(self.condition(
            panel,
            Key::PurgeLastSeen,
            "Last seen",
            "members not seen in the game for more days fail",
            "Change days",
        ));
        if self.settings.lookups {
            blocks.extend(self.condition(
                panel,
                Key::PurgeExperience,
                "Guild experience",
                "members with less guild experience in 7 days fail",
                "Change amount",
            ));
            blocks.extend(self.condition(
                panel,
                Key::PurgeNewMembers,
                "New members",
                "members who joined fewer days ago are never on the list",
                "Change days",
            ));
        } else {
            blocks.push(Block::Text(
                "-# Guild experience and new members need a Hypixel API key.".into(),
            ));
        }
        blocks.extend(self.protected_ranks(panel));
        blocks.push(Block::Divider { big: false });
        blocks.push(Block::Buttons(vec![page_button(
            panel,
            "review",
            "Find members to purge",
            Style::Secondary,
        )]));
        blocks
    }

    fn condition(
        &self,
        panel: NonZeroU64,
        key: Key,
        title: &str,
        note: &str,
        label: &str,
    ) -> Vec<Block> {
        let value = self.settings.get(key).describe(key);
        match self.locked(key) {
            Some(variable) => vec![Block::Text(format!(
                "**{title}** 🔒 {value}\n-# Set by `{variable}`, so it cannot change here."
            ))],
            None => vec![
                Block::Text(format!("**{title} · {value}** · {note}")),
                Block::Buttons(vec![button(
                    panel,
                    Control::Form(key),
                    label,
                    Style::Secondary,
                )]),
            ],
        }
    }

    fn protected_ranks(&self, panel: NonZeroU64) -> Vec<Block> {
        let key = Key::ProtectedRanks;
        let value = self.settings.get(key).describe(key);
        if let Some(variable) = self.locked(key) {
            return vec![Block::Text(format!(
                "**Protected ranks** 🔒 {value}\n-# Set by `{variable}`, so it cannot change here."
            ))];
        }
        let mut blocks = vec![Block::Text(format!(
            "**Protected ranks · {value}** · press a rank to protect it or to end its protection"
        ))];
        let protected = &self.settings.stay.protected_ranks;
        let mut ranks = self.roster_ranks();
        for rank in protected {
            if !ranks.contains(rank) {
                ranks.push(rank.clone());
            }
        }
        if !self.roster_known() {
            blocks.push(Block::Text(
                "-# Reading the guild's ranks from its member list…".into(),
            ));
        }
        // Discord fits 5 buttons in a row.
        for row in ranks.chunks(5) {
            blocks.push(Block::Buttons(
                row.iter()
                    .map(|rank| {
                        let style = if protected.contains(rank) {
                            Style::Success
                        } else {
                            Style::Secondary
                        };
                        page_button(panel, &format!("protect:{rank}"), rank, style)
                    })
                    .collect(),
            ));
        }
        blocks
    }

    pub(super) fn purge_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Answer {
        if let Some(rank) = action.strip_prefix("protect:") {
            let mut ranks = self.settings.stay.protected_ranks.clone();
            if ranks.iter().any(|known| known == rank) {
                ranks.retain(|known| known != rank);
            } else {
                ranks.push(rank.into());
            }
            let new = SettingValue::Words(ranks);
            return Answer::Redraw(self.change(panel, Key::ProtectedRanks, new, input.user, now));
        }
        if let Some(page) = action
            .strip_prefix("page:")
            .and_then(|page| page.parse().ok())
        {
            if let Some(review) = self.purge.review.as_mut() {
                review.page = page;
            }
            return Answer::Redraw(vec![]);
        }
        match action {
            "review" if self.purge.run.is_some() => {
                Answer::Refusal("A purge is running. Stop it, or wait until it ends.".into())
            }
            "review" => match self.purge_list(now) {
                Ok(review) => {
                    self.purge.review = Some(review);
                    Answer::Redraw(vec![])
                }
                Err(problem) => Answer::Refusal(problem.into()),
            },
            "cancel" => {
                self.purge.review = None;
                Answer::Redraw(vec![])
            }
            "kick" if !self.connections.minecraft() => {
                Answer::Refusal("The bridge is not connected to Hypixel.".into())
            }
            "kick" => Answer::Redraw(self.start_purge(panel, input.user, input.name.clone())),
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
        if review.unseen > 0 {
            text.push_str(&unseen_note(review.unseen));
        }
        return vec![
            Block::Text(text),
            Block::Buttons(vec![page_button(panel, "cancel", "Back", Style::Secondary)]),
        ];
    }
    let pages = count.div_ceil(PAGE_SIZE);
    let page = review.page.min(pages - 1);
    let mut lines = vec![if count == 1 {
        "**1 member fails the stay conditions.** Check the list before the kicks.".to_string()
    } else {
        format!("**{count} members fail the stay conditions.** Check the list before the kicks.")
    }];
    lines.extend(
        review
            .members
            .iter()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
            .map(|(_, row)| row.clone()),
    );
    if pages > 1 {
        lines.push(format!("-# Page {} of {pages}", page + 1));
    }
    let mut text = lines.join("\n");
    if review.unseen > 0 {
        text.push_str(&unseen_note(review.unseen));
    }
    let mut blocks = vec![Block::Text(text)];
    let mut row = Vec::new();
    if page > 0 {
        row.push(page_button(
            panel,
            &format!("page:{}", page - 1),
            "Previous",
            Style::Secondary,
        ));
    }
    if page + 1 < pages {
        row.push(page_button(
            panel,
            &format!("page:{}", page + 1),
            "Next",
            Style::Secondary,
        ));
    }
    if !row.is_empty() {
        blocks.push(Block::Buttons(row));
    }
    blocks.push(Block::Buttons(vec![
        page_button(
            panel,
            "kick",
            &format!("Kick {}", members(count)),
            Style::Danger,
        ),
        page_button(panel, "cancel", "Cancel", Style::Secondary),
    ]));
    blocks
}

fn unseen_note(unseen: usize) -> String {
    let verb = if unseen == 1 { "is" } else { "are" };
    format!(
        "\n-# {} {verb} not on the list, because the bridge has not seen them yet.",
        members(unseen)
    )
}

fn run_blocks(panel: NonZeroU64, run: &Run) -> Vec<Block> {
    let done = run.kicked + run.failed.len();
    if let Some(current) = &run.current {
        let text = match run.stopped {
            Some(_) => format!("Stopping after the kick of **{current}**…"),
            None => format!("Kicking **{current}**… {done} of {} done.", run.total),
        };
        let mut blocks = vec![Block::Text(text)];
        if run.stopped.is_none() {
            blocks.push(Block::Buttons(vec![page_button(
                panel,
                "stop",
                "Stop",
                Style::Danger,
            )]));
        }
        return blocks;
    }
    let mut text = format!("Kicked {} of {}.", run.kicked, members(run.total));
    if let Some(why) = run.stopped {
        text = format!("{why} {text}");
    }
    if !run.failed.is_empty() {
        text.push_str(&format!(
            "\n-# Hypixel did not kick {}.",
            run.failed.join(", ")
        ));
    }
    vec![
        Block::Text(text),
        Block::Buttons(vec![page_button(panel, "done", "Done", Style::Secondary)]),
    ]
}

use std::num::NonZeroU64;
use std::time::Instant;

use super::auto_ranks::{Judgement, Preview, RankRule};
use super::cards::escaped;
use super::commands::Level;
use super::components::{BUTTONS_IN_A_ROW, Paging, turned};
use super::panel::{PanelInput, settings_audit};
use super::panel_pages::{Answer, Area, Blocks, Control, Page};
use super::panel_view::{Block, Select, Style, page_button};
use super::{Action, Core, FormField, PanelResponse};

// Admins reach the page from the Members page.
pub(super) static PAGE: Page = Page {
    opened: |core, panel, now| core.auto_ranks_opened(panel, now),
    control: |core, click| {
        core.auto_ranks_control(click.panel, click.action, click.input, click.now)
    },
    ..Page::new(
        "auto_ranks",
        Level::Admin,
        Blocks::Own(|core, panel, _| core.auto_ranks_page(panel)),
    )
};

const OFF: &str = "Write a whole number above 0, such as 30, or off.";

fn condition_field(label: &str, value: Option<u32>) -> FormField {
    FormField {
        label: label.into(),
        value: value.map_or_else(|| "off".into(), |value| value.to_string()),
        long: false,
        max_length: 10,
        required: true,
    }
}

fn condition(text: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    match text.parse::<u32>() {
        Ok(value) if value > 0 => Ok(Some(value)),
        _ => Err(OFF.into()),
    }
}

fn rule_line(rule: &RankRule) -> String {
    let conditions = rule.conditions();
    let rank = escaped(&rule.rank);
    if conditions.is_empty() {
        format!("**{rank}** · no conditions, so its members only move up")
    } else {
        format!("**{rank}** · {}", conditions.join(" · "))
    }
}

fn rules_text(rules: &[RankRule]) -> String {
    if rules.is_empty() {
        return "none".into();
    }
    let rules: Vec<String> = rules
        .iter()
        .map(|rule| match rule.conditions() {
            conditions if conditions.is_empty() => rule.rank.clone(),
            conditions => format!("{} with {}", rule.rank, conditions.join(" and ")),
        })
        .collect();
    rules.join("; ")
}

impl Core {
    fn auto_ranks_opened(&mut self, panel: NonZeroU64, now: Instant) -> Vec<Action> {
        let ranks = &mut self.auto_ranks;
        ranks.draft = ranks.rules.clone();
        ranks.preview = None;
        ranks.retry_levels();
        self.members_opened(panel, now)
    }

    fn auto_ranks_page(&self, panel: NonZeroU64) -> Vec<Block> {
        let mut blocks = vec![
            Block::Text(
                "## 📈 Automatic ranks\nOnce a day, the bridge promotes each member of a chosen rank to the highest chosen rank whose conditions they meet. Ranks only go up, so officers demote by hand.".into(),
            ),
            Block::Divider { big: false },
        ];
        blocks.extend(self.setting_fields(panel, Area::AutoRanks));
        blocks.push(Block::Divider { big: false });
        match &self.auto_ranks.preview {
            Some(preview) => {
                let judgement = self.judge(&self.auto_ranks.draft, preview.at);
                blocks.extend(preview_blocks(panel, &judgement, preview.page));
            }
            None => blocks.extend(self.draft_blocks(panel)),
        }
        blocks
    }

    fn draft_blocks(&self, panel: NonZeroU64) -> Vec<Block> {
        let draft = &self.auto_ranks.draft;
        let mut ranks = self.guild_ranks().names().to_vec();
        for rule in draft {
            if !ranks.contains(&rule.rank) {
                ranks.push(rule.rank.clone());
            }
        }
        let chosen = |rank: &str| draft.iter().find(|rule| rule.rank == rank);
        let mut lines = vec![
            "### Rules\nPress a rank to choose it, then pick a chosen rank to set the conditions to reach it.".to_string(),
        ];
        lines.extend(ranks.iter().filter_map(|rank| chosen(rank)).map(rule_line));
        if !self.member_list_known() {
            lines.push("-# Reading the guild's ranks from its member list…".into());
        }
        if *draft != self.auto_ranks.rules {
            lines.push("-# The changes take effect after Save and Confirm.".into());
        }
        let mut blocks = vec![Block::Text(lines.join("\n"))];
        for row in ranks.chunks(BUTTONS_IN_A_ROW) {
            blocks.push(Block::Buttons(
                row.iter()
                    .map(|rank| {
                        let style = match chosen(rank) {
                            Some(_) => Style::Success,
                            None => Style::Secondary,
                        };
                        page_button(
                            panel,
                            Area::AutoRanks,
                            &format!("choose:{rank}"),
                            rank,
                            style,
                        )
                    })
                    .collect(),
            ));
        }
        if !draft.is_empty() {
            blocks.push(Block::Select(Select::Choice {
                id: Control::Page(Area::AutoRanks, "edit".into()).id(panel),
                placeholder: "Set the conditions of a rank".into(),
                options: ranks
                    .iter()
                    .filter(|rank| chosen(rank).is_some())
                    .map(|rank| (rank.clone(), rank.clone()))
                    .collect(),
                selected: String::new(),
            }));
        }
        blocks.push(Block::Buttons(vec![page_button(
            panel,
            Area::AutoRanks,
            "save",
            "Save",
            Style::Success,
        )]));
        blocks
    }

    fn auto_ranks_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
        now: Instant,
    ) -> Answer {
        if let Some(page) = turned(action) {
            if let Some(preview) = self.auto_ranks.preview.as_mut() {
                preview.page = page;
            }
            return Answer::Redraw(vec![]);
        }
        if let Some(rank) = action.strip_prefix("choose:") {
            let draft = &mut self.auto_ranks.draft;
            if draft.iter().any(|rule| rule.rank == rank) {
                draft.retain(|rule| rule.rank != rank);
            } else {
                draft.push(RankRule {
                    rank: rank.into(),
                    ..RankRule::default()
                });
            }
            return Answer::Redraw(vec![]);
        }
        if let Some(rank) = action.strip_prefix("conditions:") {
            return self.set_conditions(rank, &input.values);
        }
        match action {
            "edit" => {
                let rule = input
                    .values
                    .first()
                    .and_then(|rank| self.auto_ranks.draft.iter().find(|rule| rule.rank == *rank));
                let Some(rule) = rule else {
                    return Answer::Redraw(vec![]);
                };
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(Area::AutoRanks, format!("conditions:{}", rule.rank))
                        .id(panel),
                    title: format!("Conditions to reach {}", rule.rank),
                    fields: vec![
                        condition_field(
                            "Least guild experience in 7 days, or off",
                            rule.experience,
                        ),
                        condition_field("Least days in the guild, or off", rule.days),
                        condition_field("Least SkyBlock level, or off", rule.level),
                    ],
                })
            }
            "save" => {
                self.auto_ranks.preview = Some(Preview { page: 0, at: now });
                self.auto_ranks.retry_levels();
                Answer::Redraw(vec![])
            }
            "cancel" => {
                self.auto_ranks.preview = None;
                Answer::Redraw(vec![])
            }
            "confirm" if self.auto_ranks.preview.is_none() => Answer::Redraw(vec![]),
            "confirm" if !self.judge(&self.auto_ranks.draft, now).complete() => Answer::Refusal(
                "The preview is not complete yet. Confirm once it shows every member.".into(),
            ),
            "confirm" => {
                let audit = format!(
                    "<@{}> changed the rank rules from {} to {}.",
                    input.user,
                    rules_text(&self.auto_ranks.rules),
                    rules_text(&self.auto_ranks.draft)
                );
                Answer::Redraw(vec![self.confirm_rules(), settings_audit(audit)])
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn set_conditions(&mut self, rank: &str, values: &[String]) -> Answer {
        let conditions: Vec<Option<u32>> =
            match values.iter().map(|value| condition(value)).collect() {
                Ok(conditions) => conditions,
                Err(text) => return Answer::Refusal(text),
            };
        let rule = self
            .auto_ranks
            .draft
            .iter_mut()
            .find(|rule| rule.rank == rank);
        if let (&[experience, days, level], Some(rule)) = (conditions.as_slice(), rule) {
            rule.experience = experience;
            rule.days = days;
            rule.level = level;
        }
        Answer::Redraw(vec![])
    }
}

fn preview_blocks(panel: NonZeroU64, judgement: &Judgement, page: usize) -> Vec<Block> {
    let promotions = &judgement.promotions;
    let count = promotions.len();
    let mut lines = vec!["### Preview".to_string()];
    lines.push(match count {
        0 => "**No member would be promoted now.**".into(),
        1 => "**1 member would be promoted now.** Check the list, then confirm the rules.".into(),
        _ => format!(
            "**{count} members would be promoted now.** Check the list, then confirm the rules."
        ),
    });
    let paging = Paging::new(count, page);
    lines.extend(paging.shown(promotions).iter().map(|promotion| {
        format!(
            "**{}** · {} → {}",
            escaped(&promotion.name),
            promotion.from,
            promotion.to
        )
    }));
    lines.extend(paging.line());
    if let Some(waiting) = judgement.waiting {
        lines.push(format!("-# {waiting}"));
    }
    match judgement.unknown.len() {
        0 => {}
        1 => lines.push("-# Mojang has not given the UUID of 1 member yet.".into()),
        count => lines.push(format!(
            "-# Mojang has not given the UUIDs of {count} members yet."
        )),
    }
    match judgement.no_join_date {
        0 => {}
        1 => lines.push(
            "-# 1 member has no join date yet, so the days in the guild cannot move them.".into(),
        ),
        count => lines.push(format!(
            "-# {count} members have no join date yet, so the days in the guild cannot move \
             them."
        )),
    }
    if judgement.known < judgement.wanted.len() {
        lines.push(format!(
            "-# SkyBlock levels known for {} of {}. The list fills in as they arrive.",
            judgement.known,
            judgement.wanted.len()
        ));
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

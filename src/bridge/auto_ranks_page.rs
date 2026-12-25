use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::auto_ranks::{Judgement, Preview, RankRule, has_conditions};

use super::commands::Level;
use super::components::{Paging, Parts, missing_list_line};
use super::guild_data::old_guild_data_note;
use super::guild_ranks::Rank;
use super::hypixel_answers::Asked;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Select, Style, page_button};
use super::rank_picker::{RANKS_OFFLINE, READING_RANKS};
use super::rank_reach::RANK_UNKNOWN;
use super::setting::Key;
use super::{Action, Core, FormField, Mark, PanelResponse};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Automatic ranks\nDaily promotions {}",
                core.shown(Key::AutoRanks)
            )
        },
        button: "Edit",
    }),
    opened: |core, _, now| core.auto_ranks_opened(now),
    needs_member_list: true,
    control: |core, pressed| {
        core.auto_ranks_control(pressed.panel, pressed.action, pressed.press, pressed.now)
    },
    ..Page::new(
        "auto_ranks",
        Level::Admin,
        Mark::PageAutoRanks,
        Blocks::Own(|core, panel, _| core.auto_ranks_page(panel)),
    )
};

const ADD_RANKS: &str = "Press a rank to add it. Each rank above the start needs a condition.";
const OUTSIDE_GUILD: &str =
    "The bridge account isn't in a guild. The guild's ranks show here once it joins one.";
const RANKS_FAILED: &str = "Hypixel didn't send the guild's ranks. Open the page again.";
const NO_RANKS: &str =
    "The guild has no ranks to climb yet. Add ranks in the game, then open this page again.";
// Without a key, only the member list names ranks, and it names only the ranks that members hold.
const NO_HELD_RANKS: &str = "No member holds a rank to climb yet. Ranks that nobody holds show here with a Hypixel API key, or once a member holds one.";
const NONE_BELOW: &str = "Nobody can move up, because no rank is below the bridge account's rank.";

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

fn rule_line(rule: &RankRule, start: bool) -> String {
    let conditions = rule.conditions();
    let rank = &rule.rank;
    if start {
        format!("**{rank}** · Start")
    } else if conditions.is_empty() {
        format!("**{rank}** · needs a condition")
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
            conditions if conditions.is_empty() => rule.rank.to_string(),
            conditions => format!("{} with {}", rule.rank, conditions.join(" and ")),
        })
        .collect();
    rules.join("; ")
}

// The page's rules, which take effect only after the preview and an admin's Confirm.
struct Draft {
    rules: Vec<RankRule>,
    // The rules in use when the draft started, so a Confirm after another panel's Confirm can't
    // undo it.
    from: Vec<RankRule>,
}

#[derive(Default)]
pub(super) struct AutoRanksView {
    preview: Option<Preview>,
    // Starts with the panel's first change. Until then, the page shows the rules in use.
    draft: Option<Draft>,
}

impl Core {
    fn auto_ranks_opened(&mut self, now: Instant) -> Vec<Action> {
        self.auto_ranks.retry_levels();
        self.read_guild_data(Asked::BySomebody, now)
    }

    fn draft(&self, panel: NonZeroU64) -> &[RankRule] {
        let view = self.panels.view::<AutoRanksView>(panel);
        match view.and_then(|view| view.draft.as_ref()) {
            Some(draft) => &draft.rules,
            None => &self.auto_ranks.rules,
        }
    }

    fn draft_mut(&mut self, panel: NonZeroU64) -> Option<&mut Vec<RankRule>> {
        let rules = &self.auto_ranks.rules;
        let view = self.panels.view_mut::<AutoRanksView>(panel)?;
        let draft = view.draft.get_or_insert_with(|| Draft {
            rules: rules.clone(),
            from: rules.clone(),
        });
        Some(&mut draft.rules)
    }

    // The rules of each panel that shows the page.
    pub(super) fn drafts(&self) -> Vec<Vec<RankRule>> {
        self.panels
            .views::<AutoRanksView>()
            .map(|view| match &view.draft {
                Some(draft) => draft.rules.clone(),
                None => self.auto_ranks.rules.clone(),
            })
            .collect()
    }

    fn rules_moved(&self, panel: NonZeroU64) -> bool {
        let view = self.panels.view::<AutoRanksView>(panel);
        view.and_then(|view| view.draft.as_ref())
            .is_some_and(|draft| draft.from != self.auto_ranks.rules)
    }

    fn auto_ranks_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let mut parts = Parts::from(vec![
            Block::Text("## Automatic ranks".into()),
            Block::Divider { big: false },
        ]);
        parts.settings(self.setting_fields(panel, Area::AutoRanks));
        parts.push(Block::Divider { big: false });
        match self.rank_preview(panel) {
            Some(preview) => {
                let judgement = self.judge(self.draft(panel), preview.at);
                parts.extend(preview_blocks(panel, &judgement, preview));
            }
            None => {
                self.draft_parts(panel, &mut parts);
                parts.extend(self.holds_text().map(Block::Text));
            }
        }
        parts
    }

    fn draft_parts(&self, panel: NonZeroU64, parts: &mut Parts) {
        let draft = self.draft(panel);
        let picker = self.rank_picker(draft.iter().map(|rule| &rule.rank));
        let mut shown = self.ladder(draft);
        let start = shown.first().map(|rule| rule.rank.clone());
        let ranks = self.guild_ranks();
        shown.extend(
            draft
                .iter()
                .filter(|rule| ranks.place(&rule.rank).is_none()),
        );
        let closed = self.ladder_closed();
        let mut lines = vec![format!(
            "### Ladder\n{}",
            closed.as_deref().unwrap_or(ADD_RANKS)
        )];
        lines.extend(
            shown
                .iter()
                .map(|rule| rule_line(rule, start.as_ref() == Some(&rule.rank))),
        );
        lines.extend(
            self.out_of_reach(draft)
                .into_iter()
                .map(|line| parts.mark_problem_and_quote(&line)),
        );
        if closed.is_some() {
            parts.push(Block::Text(lines.join("\n")));
            return;
        }
        if draft != self.auto_ranks.rules {
            lines.push("-# Save and confirm to apply the changes.".into());
        }
        parts.push(Block::Text(lines.join("\n")));
        parts.extend(picker.buttons(panel, Area::AutoRanks, "choose"));
        let options: Vec<(String, String)> = shown
            .iter()
            .filter(|rule| start.as_ref() != Some(&rule.rank))
            .map(|rule| (rule.rank.as_str().into(), rule.rank.as_str().into()))
            .collect();
        if !options.is_empty() {
            parts.push(Block::Select(Select::Choice {
                id: Control::Page(Area::AutoRanks, "edit".into()).id(panel),
                placeholder: "Set the conditions of a rank".into(),
                options,
                selected: String::new(),
            }));
        }
        parts.push(Block::Buttons(vec![page_button(
            panel,
            Area::AutoRanks,
            "save",
            "Save",
            Style::Success,
        )]));
    }

    // Why no rank can be added to the ladder now.
    fn ladder_closed(&self) -> Option<String> {
        if let Some(why) = self.member_list_missing() {
            return Some(missing_list_line(why));
        }
        if self.bridge_account.outside_guild() {
            return Some(OUTSIDE_GUILD.into());
        }
        let reach = self.rank_reach();
        if !reach.ranks().is_empty() {
            return None;
        }
        Some(String::from(if !self.connections.minecraft() {
            RANKS_OFFLINE
        } else if self.guild_data.listing() {
            READING_RANKS
        } else if !self.member_list_known() {
            RANKS_FAILED
        } else {
            match reach.account() {
                None => RANK_UNKNOWN,
                Some(own) if self.guild_ranks().above(own).is_some() => NONE_BELOW,
                Some(_) if !self.settings.lookups() => NO_HELD_RANKS,
                Some(_) => NO_RANKS,
            }
        }))
    }

    fn auto_ranks_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Answer {
        let turned = self.rank_preview(panel).and_then(|preview| {
            let judgement = self.judge(self.draft(panel), preview.at);
            Paging::of_rows(preview_rows(&judgement), preview.page).turned(action)
        });
        if let (Some(page), Some(preview)) = (turned, self.rank_preview_mut(panel)) {
            preview.page = page;
            return Answer::Redraw(vec![]);
        }
        if let Some(rank) = action.strip_prefix("choose:") {
            let mut draft = self.draft(panel).to_vec();
            self.toggle_rank(
                &mut draft,
                &rank.into(),
                |rule| &rule.rank,
                |rank| RankRule {
                    rank,
                    ..RankRule::default()
                },
            );
            if let Some(rules) = self.draft_mut(panel) {
                *rules = draft;
            }
            return Answer::Redraw(vec![]);
        }
        if let Some(rank) = action.strip_prefix("conditions:") {
            return self.set_conditions(panel, &rank.into(), &press.values);
        }
        match action {
            "edit" => {
                let rule = press.values.first().and_then(|rank| {
                    self.draft(panel)
                        .iter()
                        .find(|rule| rule.rank == Rank::from(rank.as_str()))
                });
                let Some(rule) = rule else {
                    return Answer::Redraw(vec![]);
                };
                Answer::Form(PanelResponse::Form {
                    id: Control::Page(
                        Area::AutoRanks,
                        format!("conditions:{}", rule.rank.as_str()),
                    )
                    .id(panel),
                    title: format!("Conditions to reach {}", rule.rank.as_str()),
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
                if let Some(refusal) = self.ladder_refusal(panel) {
                    return refusal;
                }
                let start = self
                    .ladder(self.draft(panel))
                    .first()
                    .map(|rule| rule.rank.clone());
                let mut new_start = None;
                if let Some(rule) = self
                    .draft_mut(panel)
                    .into_iter()
                    .flatten()
                    .find(|rule| Some(&rule.rank) == start.as_ref())
                {
                    if has_conditions(rule) {
                        new_start = Some(rule.rank.clone());
                    }
                    (rule.experience, rule.days, rule.level) = (None, None, None);
                }
                if let Some(view) = self.panels.view_mut::<AutoRanksView>(panel) {
                    view.preview = Some(Preview {
                        page: 0,
                        at: now,
                        new_start,
                    });
                }
                self.auto_ranks.retry_levels();
                Answer::Redraw(vec![])
            }
            "cancel" => {
                self.drop_rank_preview(panel);
                Answer::Redraw(vec![])
            }
            "confirm" if self.rank_preview(panel).is_none() => Answer::Redraw(vec![]),
            // Before the member list, Save could not place the ranks on the ladder.
            "confirm" if self.rules_moved(panel) => Answer::Refusal(
                "The rules changed since you opened this page. Open it again.".into(),
            ),
            "confirm" if let Some(refusal) = self.ladder_refusal(panel) => refusal,
            "confirm" if !self.judge(self.draft(panel), now).complete() => Answer::Refusal(
                "The preview isn't done yet. Confirm once it shows every member.".into(),
            ),
            "confirm" => {
                let draft = self.draft(panel).to_vec();
                self.drop_rank_preview(panel);
                let what = "rank rules".into();
                Answer::Redraw(
                    self.change_kept(panel, press, now, what, Area::AutoRanks, |core| {
                        let before = rules_text(&core.auto_ranks.rules);
                        let part = core.confirm_rules(draft)?;
                        Some((before, rules_text(&core.auto_ranks.rules), part))
                    }),
                )
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn rank_preview(&self, panel: NonZeroU64) -> Option<&Preview> {
        self.panels.view::<AutoRanksView>(panel)?.preview.as_ref()
    }

    fn rank_preview_mut(&mut self, panel: NonZeroU64) -> Option<&mut Preview> {
        self.panels
            .view_mut::<AutoRanksView>(panel)?
            .preview
            .as_mut()
    }

    fn drop_rank_preview(&mut self, panel: NonZeroU64) {
        if let Some(view) = self.panels.view_mut::<AutoRanksView>(panel) {
            view.preview = None;
        }
    }

    fn ladder_refusal(&self, panel: NonZeroU64) -> Option<Answer> {
        let rank = self.needs_condition(self.draft(panel))?;
        Some(Answer::Refusal(format!(
            "{rank} needs a condition. Pick {rank} in the menu to set one."
        )))
    }

    fn set_conditions(&mut self, panel: NonZeroU64, rank: &Rank, values: &[String]) -> Answer {
        let conditions: Vec<Option<u32>> =
            match values.iter().map(|value| condition(value)).collect() {
                Ok(conditions) => conditions,
                Err(text) => return Answer::Refusal(text),
            };
        let rule = self
            .draft_mut(panel)
            .into_iter()
            .flatten()
            .find(|rule| rule.rank == *rank);
        if let (&[experience, days, level], Some(rule)) = (conditions.as_slice(), rule) {
            rule.experience = experience;
            rule.days = days;
            rule.level = level;
        }
        Answer::Redraw(vec![])
    }
}

fn preview_rows(judgement: &Judgement) -> Vec<String> {
    let promotions = (judgement.promotions.iter())
        .map(|promotion| format!("{} · {} → {}", promotion.name, promotion.from, promotion.to));
    let held = (judgement.held.iter())
        .map(|(name, rank)| format!("{name} · {rank} · on hold after a demotion"));
    promotions.chain(held).collect()
}

fn preview_blocks(panel: NonZeroU64, judgement: &Judgement, preview: &Preview) -> Vec<Block> {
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

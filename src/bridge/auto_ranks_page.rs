use std::num::NonZeroU64;
use std::time::Instant;

use super::Press;
use super::answer_style::and_list;
use super::auto_rank_preview::{Preview, preview_blocks, preview_rows};
use super::coleweight::LEADERBOARD_PLACES;
use super::commands::Level;
use super::components::{Paging, Parts, missing_list_line};
use super::guild_ranks::Rank;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Select, Style, page_button};
use super::rank_demotion_preview::DemotionPreview;
use super::rank_picker::{RANKS_OFFLINE, READING_RANKS};
use super::rank_reach::RANK_UNKNOWN;
use super::rank_rule::{RankRule, has_conditions};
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
const NO_HELD_RANKS: &str = "No member holds a rank to climb yet. Ranks that nobody holds show here with a Hypixel key, or once a member holds one.";
const NONE_BELOW: &str = "Nobody can move up, because no rank is below the bridge account's rank.";

pub(super) const NOT_DONE: &str = "The preview isn't done yet. Confirm once it shows every member.";
const NO_KEY: &str = "Guild experience and SkyBlock levels need a Hypixel key.";
const OFF: &str = "Write a whole number above 0, such as 30, or off.";
const PLACE_OFF: &str = "Write a coleweight place from 1 to 5,000, such as 1000, or off.";

fn condition_field(label: &str, value: Option<u32>) -> FormField {
    FormField {
        label: label.into(),
        value: value.map_or_else(|| "off".into(), |value| value.to_string()),
        long: false,
        max_length: 10,
        required: true,
    }
}

fn condition(text: &str, highest: u32, refusal: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    match text.parse::<u32>() {
        Ok(value) if (1..=highest).contains(&value) => Ok(Some(value)),
        _ => Err(refusal.into()),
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

// The daily run gives no rank with a level or guild experience.
fn some_only_asked(rules: &[RankRule]) -> bool {
    !rules.iter().all(RankRule::given_daily)
}

fn rules_text(rules: &[RankRule]) -> String {
    if rules.is_empty() {
        return "none".into();
    }
    let rules: Vec<String> = rules
        .iter()
        .map(|rule| match rule.conditions() {
            conditions if conditions.is_empty() => rule.rank.to_string(),
            conditions => format!("{} with {}", rule.rank, and_list(&conditions)),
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
    // Of the switch for demotions, before it turns on.
    pub(super) demotions: Option<DemotionPreview>,
}

impl Core {
    fn auto_ranks_opened(&mut self, now: Instant) -> Vec<Action> {
        self.read_guild_data(now)
    }

    // The ranks that a member gets only with !nextrank. None when the daily run gives them all.
    fn asked_ranks_line(&self, rules: &[RankRule]) -> Option<String> {
        if !some_only_asked(rules) {
            return None;
        }
        let prefix = self.settings.command_prefix();
        Some(format!(
            "-# The daily run doesn't give ranks with a SkyBlock level or guild experience. \
             Members get them with `{prefix}nextrank`."
        ))
    }

    // Why nobody can get some ranks of the rules, while no key is set.
    fn missing_key(&self, rules: &[RankRule]) -> Option<&'static str> {
        (some_only_asked(rules) && !self.settings.lookups()).then_some(NO_KEY)
    }

    fn draft(&self, panel: NonZeroU64) -> &[RankRule] {
        let view = self.panels.view::<AutoRanksView>(panel);
        view.map_or(&self.auto_ranks.rules, |view| self.view_rules(view))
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

    // The rules of each panel that shows a preview, whose places it needs.
    pub(super) fn previewed(&self) -> Vec<Vec<RankRule>> {
        let mut rules = Vec::new();
        for view in self.panels.views::<AutoRanksView>() {
            if view.demotions.is_some() {
                rules.push(self.place_rules());
            } else if view.preview.is_some() {
                rules.push(self.view_rules(view).to_vec());
            }
        }
        rules
    }

    fn view_rules<'a>(&'a self, view: &'a AutoRanksView) -> &'a [RankRule] {
        match &view.draft {
            Some(draft) => &draft.rules,
            None => &self.auto_ranks.rules,
        }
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
        if let Some(blocks) = self.demotion_preview_blocks(panel) {
            parts.extend(blocks);
            return parts;
        }
        match self.rank_preview(panel) {
            Some(preview) => {
                let rules = self.draft(panel);
                parts.extend(preview_blocks(
                    panel,
                    &self.judge(rules, preview.at),
                    preview,
                    self.asked_ranks_line(rules),
                    self.missing_key(rules),
                ));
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
            self.closed_ranks(draft)
                .into_iter()
                .map(|line| parts.mark_problem_and_quote(&line)),
        );
        lines.extend(
            self.held_ranks_line(draft)
                .map(|line| parts.mark_problem_and_quote(&line)),
        );
        lines.extend(self.asked_ranks_line(draft));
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
        if let Some(answer) = self.demotion_preview_control(panel, action, press, now) {
            return answer;
        }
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
                            "Minimum guild experience in 7 days, or off",
                            rule.experience,
                        ),
                        condition_field("Minimum days in the guild, or off", rule.days),
                        condition_field("Minimum SkyBlock level, or off", rule.level),
                        condition_field(
                            "Coleweight top (100 = top 100), or off",
                            rule.global_place,
                        ),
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
                    *rule = RankRule {
                        rank: rule.rank.clone(),
                        ..RankRule::default()
                    };
                }
                if let Some(view) = self.panels.view_mut::<AutoRanksView>(panel) {
                    view.preview = Some(Preview {
                        page: 0,
                        at: now,
                        new_start,
                    });
                }
                self.retry_places();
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
            "confirm"
                if self.missing_key(self.draft(panel)).is_some()
                    || !self.judge(self.draft(panel), now).complete() =>
            {
                Answer::Refusal(NOT_DONE.into())
            }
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
        // The last field of the form is the place.
        let limits = [(u32::MAX, OFF); 3]
            .into_iter()
            .chain([(LEADERBOARD_PLACES, PLACE_OFF)]);
        let conditions: Result<Vec<Option<u32>>, String> = (values.iter().zip(limits))
            .map(|(value, (highest, refusal))| condition(value, highest, refusal))
            .collect();
        let conditions = match conditions {
            Ok(conditions) => conditions,
            Err(text) => return Answer::Refusal(text),
        };
        let mut rules = self.draft_mut(panel).into_iter().flatten();
        if let Some(rule) = rules.find(|rule| rule.rank == *rank) {
            let RankRule {
                experience,
                days,
                level,
                global_place,
                ..
            } = rule;
            for (kept, new) in [experience, days, level, global_place]
                .into_iter()
                .zip(conditions)
            {
                *kept = new;
            }
        }
        Answer::Redraw(vec![])
    }
}

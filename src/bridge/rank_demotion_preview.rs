use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::thousands;
use super::auto_rank_old_names::left_out_line;
use super::auto_rank_preview::{confirm_row, place_lines, unknown_line};
use super::auto_ranks_page::{AutoRanksView, NOT_DONE};
use super::coleweight::top;
use super::components::Paging;
use super::lost_ranks::PlaceCheck;
use super::panel_pages::{Answer, Area};
use super::panel_view::Block;
use super::setting::{Key, SettingValue};
use super::{Core, Press, RankRule};

// The members who would lose their rank once demotions for a lost place turn on.
pub(super) struct DemotionPreview {
    page: usize,
    // When the admin pressed the switch.
    at: Instant,
}

impl Core {
    // A variable that sets the switch skips the preview.
    pub(super) fn demotion_preview_wanted(&self) -> bool {
        !self.settings.demote_lost_place() && self.settings.locked(Key::DemoteLostPlace).is_none()
    }

    pub(super) fn preview_demotions(&mut self, panel: NonZeroU64, now: Instant) {
        if let Some(view) = self.panels.view_mut::<AutoRanksView>(panel) {
            view.demotions = Some(DemotionPreview { page: 0, at: now });
            self.retry_places();
        }
    }

    // The rules in use without their other conditions, which play no role in a demotion, so the
    // preview waits for the places alone.
    pub(super) fn place_rules(&self) -> Vec<RankRule> {
        (self.auto_ranks.rules.iter())
            .map(|rule| RankRule {
                rank: rule.rank.clone(),
                global_place: rule.global_place,
                ..RankRule::default()
            })
            .collect()
    }

    fn rows_at_risk(&self, rules: &[RankRule], now: Instant) -> Vec<String> {
        if !self.settings.coleweight() {
            return vec![];
        }
        let mut rows: Vec<(String, String)> = (self.listed_members().into_iter())
            .filter_map(|member| {
                let (name, rank) = (&member.name, member.rank?);
                let Some(PlaceCheck::Lost { needed, place }) =
                    self.place_check(rules, member.uuid?, now)
                else {
                    return None;
                };
                let own = match place {
                    Some(place) => format!("coleweight place {}", thousands(place.into())),
                    None => "SkyBlock API hidden".into(),
                };
                let row = format!("{name} · {rank} · {own}, needs {}", top(needed));
                Some((name.sort_key(), row))
            })
            .collect();
        rows.sort();
        rows.into_iter().map(|(_, row)| row).collect()
    }

    pub(super) fn demotion_preview_blocks(&self, panel: NonZeroU64) -> Option<Vec<Block>> {
        let view = self.panels.view::<AutoRanksView>(panel)?;
        let DemotionPreview { page, at } = *view.demotions.as_ref()?;
        let rules = self.place_rules();
        let judgement = self.judge(&rules, at);
        let rows = self.rows_at_risk(&rules, at);
        let members = match rows.len() {
            0 => None,
            1 => Some("1 member is".into()),
            count => Some(format!("{count} members are")),
        };
        let mut lines = vec!["### Preview".to_string()];
        lines.push(match members {
            None => "**Nobody is below the coleweight place of their rank.**".into(),
            Some(members) => format!(
                "**{members} below the coleweight place of their rank.** They get 7 days to meet it \
                 again. Check the list, then confirm."
            ),
        });
        let paging = Paging::of_rows(&rows, page);
        lines.extend(paging.shown(&rows).iter().cloned());
        lines.extend(paging.line());
        lines.extend(judgement.waiting.map(|waiting| format!("-# {waiting}")));
        lines.extend(unknown_line(&judgement));
        lines.extend(left_out_line(&judgement));
        lines.extend(place_lines(&judgement));
        if !self.settings.coleweight() {
            lines.push(
                "-# Coleweight is off on the Commands page, so nobody can lose a place.".into(),
            );
        } else if rules.iter().all(|rule| rule.global_place.is_none()) {
            lines.push("-# No rank of the ladder asks for a coleweight place.".into());
        }
        let mut blocks = vec![Block::Text(lines.join("\n"))];
        blocks.extend(paging.buttons(panel, Area::AutoRanks));
        blocks.push(confirm_row(panel, judgement.complete()));
        Some(blocks)
    }

    // None while the panel shows no preview of the switch.
    pub(super) fn demotion_preview_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        press: &Press,
        now: Instant,
    ) -> Option<Answer> {
        let view = self.panels.view::<AutoRanksView>(panel)?;
        let page = view.demotions.as_ref()?.page;
        let rules = self.place_rules();
        let turned = Paging::of_rows(self.rows_at_risk(&rules, now), page).turned(action);
        let complete = self.judge(&rules, now).complete();
        let view = self.panels.view_mut::<AutoRanksView>(panel)?;
        if let (Some(page), Some(preview)) = (turned, &mut view.demotions) {
            preview.page = page;
            return Some(Answer::Redraw(vec![]));
        }
        Some(match action {
            "cancel" => {
                view.demotions = None;
                Answer::Redraw(vec![])
            }
            "confirm" if !complete => Answer::Refusal(NOT_DONE.into()),
            "confirm" => {
                view.demotions = None;
                let on = SettingValue::Flag(true);
                let actions = self.change(panel, Key::DemoteLostPlace, on, press, now);
                // The members of the preview get their week and their warning now.
                self.run_ranks_again();
                Answer::Redraw(actions)
            }
            _ => Answer::Redraw(vec![]),
        })
    }
}

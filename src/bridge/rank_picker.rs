use std::num::NonZeroU64;

use super::Core;
use super::components::{BUTTONS_IN_A_ROW, missing_list_line};
use super::guild_ranks::Rank;
use super::panel_pages::Area;
use super::panel_view::{Block, Style, page_button};

pub(super) const READING_RANKS: &str = "-# Reading the guild's ranks from its member list…";
pub(super) const RANKS_OFFLINE: &str =
    "-# The guild's ranks show once the bridge connects to Hypixel.";

pub(super) struct PickedRank {
    pub(super) name: Rank,
    pub(super) chosen: bool,
}

// The offered guild ranks in the guild's order with the guild's spelling, then each
// chosen rank that is not offered, and the note to show while the member list is unread.
pub(super) struct RankPicker {
    pub(super) ranks: Vec<PickedRank>,
    pub(super) note: Option<String>,
}

impl RankPicker {
    // A row of toggle buttons for each 5 ranks, with the action "{prefix}:{rank}".
    pub(super) fn buttons(&self, panel: NonZeroU64, area: Area, prefix: &str) -> Vec<Block> {
        self.ranks
            .chunks(BUTTONS_IN_A_ROW)
            .map(|row| {
                Block::Buttons(
                    row.iter()
                        .map(|rank| {
                            let style = if rank.chosen {
                                Style::Success
                            } else {
                                Style::Secondary
                            };
                            let action = format!("{prefix}:{}", rank.name.as_str());
                            page_button(panel, area, &action, rank.name.as_str(), style)
                        })
                        .collect(),
                )
            })
            .collect()
    }
}

impl Core {
    // Only the ranks in the bridge account's rank reach.
    pub(super) fn rank_picker<'a>(&self, chosen: impl IntoIterator<Item = &'a Rank>) -> RankPicker {
        self.picker(self.rank_reach().ranks(), chosen)
    }

    // For the protected ranks and the rank roles, so admins can protect a rank before the bridge
    // account can kick anyone.
    pub(super) fn every_rank_picker<'a>(
        &self,
        chosen: impl IntoIterator<Item = &'a Rank>,
    ) -> RankPicker {
        self.picker(self.guild_ranks().ranks(), chosen)
    }

    fn picker<'a>(
        &self,
        offered: &[Rank],
        chosen: impl IntoIterator<Item = &'a Rank>,
    ) -> RankPicker {
        let chosen: Vec<&Rank> = chosen.into_iter().collect();
        let mut ranks: Vec<PickedRank> = offered
            .iter()
            .map(|name| PickedRank {
                name: name.clone(),
                chosen: chosen.contains(&name),
            })
            .collect();
        for rank in chosen {
            if !ranks.iter().any(|known| known.name == *rank) {
                ranks.push(PickedRank {
                    name: rank.clone(),
                    chosen: true,
                });
            }
        }
        let note = (!self.member_list_known()).then(|| match self.member_list_missing() {
            Some(why) => missing_list_line(why),
            None => READING_RANKS.into(),
        });
        RankPicker { ranks, note }
    }

    // Removes the rank, or adds it with the guild's spelling.
    pub(super) fn toggle_rank<T>(
        &self,
        chosen: &mut Vec<T>,
        rank: &Rank,
        name: impl Fn(&T) -> &Rank,
        add: impl FnOnce(Rank) -> T,
    ) {
        let before = chosen.len();
        chosen.retain(|item| name(item) != rank);
        if chosen.len() == before {
            chosen.push(add(self.guild_ranks().spelling(rank)));
        }
    }
}

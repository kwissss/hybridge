use std::num::NonZeroU64;

use super::Core;
use super::components::BUTTONS_IN_A_ROW;
use super::panel_pages::Area;
use super::panel_view::{Block, Style, page_button};

// Hypixel takes a rank name in any case, so the pages match ranks as the features do.
pub(super) fn same_rank(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

pub(super) struct PickedRank {
    pub(super) name: String,
    pub(super) chosen: bool,
}

// The offered guild ranks in the member list's order with the guild's spelling, then each
// chosen rank that is not offered, and the note to show while the member list is unread.
pub(super) struct RankPicker {
    pub(super) ranks: Vec<PickedRank>,
    pub(super) note: Option<&'static str>,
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
                            let action = format!("{prefix}:{}", rank.name);
                            page_button(panel, area, &action, &rank.name, style)
                        })
                        .collect(),
                )
            })
            .collect()
    }
}

impl Core {
    // Only the ranks that the bridge account can give, which are below its own rank, or below
    // Guild Master while its rank is not known.
    pub(super) fn rank_picker<'a>(&self, chosen: impl IntoIterator<Item = &'a str>) -> RankPicker {
        let ranks = self.guild_ranks().names();
        let below = self.account_place().map_or(1, |own| own + 1);
        self.picker(&ranks[below.min(ranks.len())..], chosen)
    }

    pub(super) fn every_rank_picker<'a>(
        &self,
        chosen: impl IntoIterator<Item = &'a str>,
    ) -> RankPicker {
        self.picker(self.guild_ranks().names(), chosen)
    }

    fn picker<'a>(
        &self,
        offered: &[String],
        chosen: impl IntoIterator<Item = &'a str>,
    ) -> RankPicker {
        let chosen: Vec<&str> = chosen.into_iter().collect();
        let mut ranks: Vec<PickedRank> = offered
            .iter()
            .map(|name| PickedRank {
                name: name.clone(),
                chosen: chosen.iter().any(|rank| same_rank(rank, name)),
            })
            .collect();
        for rank in chosen {
            if !ranks.iter().any(|known| same_rank(&known.name, rank)) {
                ranks.push(PickedRank {
                    name: rank.into(),
                    chosen: true,
                });
            }
        }
        let note = (!self.member_list_known()).then(|| {
            if self.connections.minecraft() {
                "-# Reading the guild's ranks from its member list…"
            } else {
                "-# The guild's ranks show once the bridge is connected to Hypixel."
            }
        });
        RankPicker { ranks, note }
    }

    pub(super) fn guild_spelling(&self, rank: &str) -> String {
        let ranks = self.guild_ranks();
        ranks
            .place(rank)
            .map_or(rank, |place| ranks.name(place))
            .into()
    }

    // Removes the rank in any case, or adds it with the guild's spelling.
    pub(super) fn toggle_rank<T>(
        &self,
        chosen: &mut Vec<T>,
        rank: &str,
        name: impl Fn(&T) -> &str,
        add: impl FnOnce(String) -> T,
    ) {
        let before = chosen.len();
        chosen.retain(|item| !same_rank(name(item), rank));
        if chosen.len() == before {
            chosen.push(add(self.guild_spelling(rank)));
        }
    }
}

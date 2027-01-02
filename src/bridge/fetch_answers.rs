use std::time::Instant;

use super::bestiary::Bestiary;
use super::collections::Collections;
use super::hypixel_news::Listed;
use super::item_list::ItemList;
use super::{Action, Core, Fetch, Fetched, NetworthTable};

impl Core {
    pub(super) fn fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let key = self.fetches.key_of(&fetched.fetch);
        let Some(fetched) = self.fetches.answered(fetched, now) else {
            return vec![];
        };
        let body = fetched.body();
        let mut actions = match fetched.fetch {
            Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_) | Fetch::NameOfUuid(_) => {
                self.directory_fetched(fetched, now)
            }
            Fetch::Profiles(_)
            | Fetch::Player(_)
            | Fetch::OnlineStatus(_)
            | Fetch::Museum(_)
            | Fetch::Garden(_)
            | Fetch::Bingo(_)
            | Fetch::KeyCheck
            | Fetch::GuildKeyCheck
            | Fetch::Guild(_)
            | Fetch::GuildOf(_)
            | Fetch::GuildByName(_) => {
                let outcomes = self.lookups.fetched(fetched, key, now);
                self.hypixel_outcomes(outcomes, now)
            }
            Fetch::HypixelStatus => self.status_fetched(body, Listed::Incident),
            Fetch::HypixelMaintenance => self.status_fetched(body, Listed::Maintenance),
            Fetch::SkyBlockVersion => self.version_fetched(body, now),
            Fetch::PatchNotes => self.patch_notes_fetched(&fetched.result, now),
            Fetch::Election => self.election_fetched(body, now),
            Fetch::FireSales => self.fire_sales_fetched(body, now),
            Fetch::BingoEvent => self.bingo_event_fetched(body, now),
            Fetch::ItemNames => {
                let mut actions = self.list_fetched::<ItemList>(body, now);
                actions.extend(self.prices_stored(now));
                actions
            }
            Fetch::Bazaar => self.bazaar_fetched(body, now),
            Fetch::LowestBins => self.lowest_bins_fetched(body, now),
            Fetch::NetworthPrices => {
                self.networth_table(NetworthTable::Prices, body.is_some(), now)
            }
            Fetch::NetworthItems => self.networth_table(NetworthTable::Items, body.is_some(), now),
            Fetch::BestiaryFamilies => self.list_fetched::<Bestiary>(body, now),
            Fetch::Collections => self.list_fetched::<Collections>(body, now),
            Fetch::Coleweight(uuid) => self.coleweight_fetched(uuid, body, now),
            Fetch::ColeweightLeaderboard => self.leaderboard_fetched(body, now),
            Fetch::ColeweightCosts => self.coleweight_costs_fetched(body),
            Fetch::LatestRelease => self.release_fetched(&fetched.result).into_iter().collect(),
        };
        actions.extend(self.fetch_tick(now));
        actions
    }
}

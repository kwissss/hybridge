use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use super::commands::sack::{SACK, sack_answer};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::market_prices::NameRow;
use super::{Core, Fetch};

// Each name of Hypixel's list of items with its IDs, in the order of the alphabet. A few items
// share a name.
pub(super) struct SackItems(Arc<[(Words, String, Vec<String>)]>);

impl List for SackItems {
    const FETCH: Fetch = Fetch::ItemNames;
    const NO_MATCH: &'static str = "No item has that name. Check the spelling.";

    fn of(body: &str) -> Option<Self> {
        let rows: Vec<NameRow> = serde_json::from_str(body).ok()?;
        let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, name) in rows {
            if let Some(name) = item_names::clean(&name) {
                names.entry(name).or_default().push(id);
            }
        }
        let items: Vec<_> = (names.into_iter())
            .map(|(name, ids)| (Words::of(&name), name, ids))
            .collect();
        (!items.is_empty()).then(|| Self(items.into()))
    }

    fn find(&self, typed: &str) -> Option<Lookup> {
        let typed = Words::typed(typed);
        let words = || self.0.iter().map(|(words, ..)| words);
        let exact = best(&typed, words(), Match::Exact);
        let of_all = exact.or_else(|| {
            [Match::Words, Match::Typo]
                .into_iter()
                .find_map(|how| best(&typed, words(), how))
        })?;
        let items = Arc::clone(&self.0);
        Some(Lookup::line(&SACK, move |profile| {
            let counts = &profile.member["inventory"]["sacks_counts"];
            let in_sacks = if exact.is_none() {
                in_sacks(&typed, &items, counts)
            } else {
                None
            };
            let (_, name, ids) = &items[in_sacks.unwrap_or(of_all)];
            sack_answer(profile, name, ids)
        }))
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.sack_items
    }
}

// The place of the best match among the items that the sacks list. A name that is unclear means
// one of them before any other item, most of which no sack can hold.
fn in_sacks(
    typed: &Words,
    items: &[(Words, String, Vec<String>)],
    counts: &Value,
) -> Option<usize> {
    let listed: Vec<usize> = (items.iter().enumerate())
        .filter(|(_, (.., ids))| ids.iter().any(|id| counts.get(id).is_some()))
        .map(|(at, _)| at)
        .collect();
    [Match::Words, Match::Typo]
        .into_iter()
        .find_map(|how| best(typed, listed.iter().map(|at| &items[*at].0), how))
        .map(|at| listed[at])
}

use std::collections::BTreeMap;

use super::commands::sack::{SACK, sack_answer};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::market_prices::NameRow;
use super::{Core, Fetch};

// Each name of Hypixel's list of items with its IDs, in the order of the alphabet. A few items
// share a name.
pub(super) struct SackItems(Vec<(Words, String, Vec<String>)>);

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
        (!items.is_empty()).then_some(Self(items))
    }

    fn find(&self, typed: &str) -> Option<Lookup> {
        let typed = Words::typed(typed);
        [Match::Exact, Match::Words, Match::Typo]
            .into_iter()
            .find_map(|how| best(&typed, self.0.iter().map(|(words, ..)| words), how))
            .map(|at| {
                let (_, name, ids) = self.0[at].clone();
                Lookup::line(&SACK, move |profile| sack_answer(profile, &name, &ids))
            })
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.sack_items
    }
}

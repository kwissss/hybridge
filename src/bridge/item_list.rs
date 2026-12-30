// Hypixel's list of items, which the prices and the sacks read.
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::Value;

use super::commands::sack::{SACK, sack_answer};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::{Core, Fetch};

// The ID and the name of an item, as the API adapter gives a row of the list.
pub type NameRow = (String, String);

pub(super) struct Item {
    pub name: String,
    pub words: Words,
    // A few items share a name.
    pub ids: Vec<String>,
}

pub(super) struct ItemList {
    pub names_by_id: Arc<HashMap<String, String>>,
    // In the order of the alphabet.
    pub items: Arc<[Item]>,
}

impl List for ItemList {
    const FETCH: Fetch = Fetch::ItemNames;
    const NO_MATCH: &'static str = "No item has that name. Check the spelling.";

    fn of(body: &str) -> Option<Self> {
        let rows: Vec<NameRow> = serde_json::from_str(body).ok()?;
        let mut names_by_id = HashMap::new();
        let mut ids_by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, name) in rows {
            if let Some(name) = item_names::clean(&name) {
                names_by_id.insert(id.clone(), name.clone());
                ids_by_name.entry(name).or_default().push(id);
            }
        }
        let items: Arc<[Item]> = (ids_by_name.into_iter())
            .map(|(name, ids)| Item {
                words: Words::of(&name),
                name,
                ids,
            })
            .collect();
        (!items.is_empty()).then_some(Self {
            names_by_id: Arc::new(names_by_id),
            items,
        })
    }

    fn find(&self, typed: &str) -> Option<Lookup> {
        let typed = Words::typed(typed);
        let words = || self.items.iter().map(|item| &item.words);
        let exact = best(&typed, words(), Match::Exact);
        let of_all = exact.or_else(|| {
            [Match::Words, Match::Typo]
                .into_iter()
                .find_map(|how| best(&typed, words(), how))
        })?;
        let items = Arc::clone(&self.items);
        Some(Lookup::line(&SACK, move |profile| {
            let counts = &profile.member["inventory"]["sacks_counts"];
            let in_sacks = if exact.is_none() {
                in_sacks(&typed, &items, counts)
            } else {
                None
            };
            let item = &items[in_sacks.unwrap_or(of_all)];
            sack_answer(profile, &item.name, &item.ids)
        }))
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.item_list
    }
}

// The place of the best match among the items that the sacks list. A name that is unclear means
// one of them before any other item, most of which no sack can hold. A name that starts with the
// typed word comes first, or "gold" would mean Enchanted Gold before Gold Ingot.
fn in_sacks(typed: &Words, items: &[Item], counts: &Value) -> Option<usize> {
    let listed: Vec<usize> = (items.iter().enumerate())
        .filter(|(_, item)| item.ids.iter().any(|id| counts.get(id).is_some()))
        .map(|(at, _)| at)
        .collect();
    let leading: Vec<usize> = (listed.iter().copied())
        .filter(|at| typed.leads(&items[*at].words))
        .collect();
    [
        (&leading, Match::Words),
        (&listed, Match::Words),
        (&listed, Match::Typo),
    ]
    .into_iter()
    .find_map(|(among, how)| {
        best(typed, among.iter().map(|at| &items[*at].words), how).map(|at| among[at])
    })
}

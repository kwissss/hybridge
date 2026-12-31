use super::commands::collection::{COLLECTION, collection_answer, own_amount};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::{Core, Fetch};

// The row of a collection in the small table that the API adapter makes, as a JSON array: the ID
// of its item, its name, and the amount that each tier needs.
pub type CollectionRow = (String, String, Vec<u64>);

#[derive(Debug, Clone)]
pub struct Collection {
    pub item: String,
    pub name: String,
    pub tiers: Vec<u64>,
}

pub(super) struct Collections(Vec<(Words, Collection)>);

impl List for Collections {
    const FETCH: Fetch = Fetch::Collections;
    const NO_MATCH: &'static str = "No collection has that name. Check the spelling.";

    fn of(body: &str) -> Option<Self> {
        let rows: Vec<CollectionRow> = serde_json::from_str(body).ok()?;
        let collections: Vec<(Words, Collection)> = (rows.into_iter())
            .filter_map(|(item, name, tiers)| {
                let name = item_names::clean(&name)?;
                Some((Words::of(&name), Collection { item, name, tiers }))
            })
            .collect();
        (!collections.is_empty()).then_some(Self(collections))
    }

    fn find(&self, typed: &str) -> Option<Lookup> {
        let typed = Words::of(typed);
        [Match::Exact, Match::Words, Match::Typo]
            .into_iter()
            .find_map(|how| best(&typed, self.0.iter().map(|(words, _)| words), how))
            .map(|at| {
                let collection = self.0[at].1.clone();
                let counted = collection.clone();
                Lookup::with_counts(
                    &COLLECTION,
                    move |data| vec![own_amount(data.member, &counted)],
                    move |profile, counts, settings, _| {
                        collection_answer(profile, &collection, counts, settings)
                    },
                )
            })
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.collections
    }
}

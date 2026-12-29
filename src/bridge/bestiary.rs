use super::commands::bestiary::BESTIARY;
use super::commands::bestiary_kills::{area_answer, family_answer};
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::{Core, Fetch};

// The row of a family in the small table that the API adapter makes, as a JSON array: its name, its
// category and then its subcategory if it has one, its mob IDs, and the kills that each tier needs.
pub type FamilyRow = (String, Vec<String>, Vec<String>, Vec<u64>);

#[derive(Debug, Clone)]
pub struct Family {
    pub name: String,
    // Its subcategory, or its category without one. It tells two families with one name apart.
    pub area: String,
    pub mobs: Vec<String>,
    pub tiers: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct Area {
    pub name: String,
    pub families: Vec<Family>,
}

pub(super) struct Bestiary {
    // The families by their names, where one name can stand for several.
    families: Vec<(Words, Vec<Family>)>,
    // The categories and the subcategories, where those with one name are one area.
    areas: Vec<(Words, Area)>,
}

impl List for Bestiary {
    const FETCH: Fetch = Fetch::BestiaryFamilies;
    const NO_MATCH: &'static str = "No family or area has that name. Check the spelling.";

    fn of(body: &str) -> Option<Self> {
        let rows: Vec<FamilyRow> = serde_json::from_str(body).ok()?;
        let mut families: Vec<(Words, Vec<Family>)> = Vec::new();
        let mut areas: Vec<(Words, Area)> = Vec::new();
        for (name, area_names, mobs, tiers) in rows {
            let mut area_names: Vec<String> = (area_names.iter())
                .filter_map(|area| item_names::clean(area))
                .collect();
            // The Fishing category has a subcategory with its own name.
            area_names.dedup();
            let Some((name, area)) = item_names::clean(&name).zip(area_names.last().cloned())
            else {
                continue;
            };
            let family = Family {
                name,
                area,
                mobs,
                tiers,
            };
            for name in area_names {
                match areas.iter_mut().find(|(_, area)| area.name == name) {
                    Some((_, area)) => area.families.push(family.clone()),
                    None => {
                        let families = vec![family.clone()];
                        areas.push((Words::of(&name), Area { name, families }));
                    }
                }
            }
            match (families.iter_mut()).find(|(_, same)| same[0].name == family.name) {
                Some((_, same)) => same.push(family),
                None => families.push((Words::of(&family.name), vec![family])),
            }
        }
        (!families.is_empty()).then_some(Self { families, areas })
    }

    fn find(&self, typed: &Words) -> Option<Lookup> {
        [Match::Exact, Match::Words, Match::Typo]
            .into_iter()
            .find_map(|how| {
                let families = self.families.iter().map(|(words, _)| words);
                let areas = self.areas.iter().map(|(words, _)| words);
                best(typed, families, how)
                    .map(|at| {
                        let families = self.families[at].1.clone();
                        Lookup::new(&BESTIARY, move |profile, _| {
                            Ok(family_answer(profile, &families))
                        })
                    })
                    .or_else(|| {
                        best(typed, areas, how).map(|at| {
                            let area = self.areas[at].1.clone();
                            Lookup::new(&BESTIARY, move |profile, filtered_words| {
                                Ok(area_answer(profile, &area, filtered_words))
                            })
                        })
                    })
            })
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.bestiary
    }
}

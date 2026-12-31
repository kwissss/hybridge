use std::sync::Arc;

use super::answer_pages::page_number;
use super::commands::bestiary::BESTIARY;
use super::commands::bestiary_kills::{area_answer, family_answer, family_numbers};
use super::commands::run::without_signs;
use super::item_names;
use super::item_search::{Match, Words, best};
use super::list_lookups::{List, ListLookups};
use super::lookup_answers::Lookup;
use super::{Core, Fetch};

// The row of a family in the small table that the API adapter makes, as a JSON array: its name, its
// category and then its subcategory if it has one, its mob IDs, and the kills that each tier needs.
pub type FamilyRow = (String, Vec<String>, Vec<String>, Vec<u64>);

// The mobs of one name, whatever their level, whose kills count together toward the tiers.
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
    // Each family once, also one that is in two areas.
    pub(super) unique_families: Arc<[Family]>,
}

impl List for Bestiary {
    const FETCH: Fetch = Fetch::BestiaryFamilies;
    const NO_MATCH: &'static str = "No family or area has that name. Check the spelling.";

    fn of(body: &str) -> Option<Self> {
        let rows: Vec<FamilyRow> = serde_json::from_str(body).ok()?;
        let mut families: Vec<(Words, Vec<Family>)> = Vec::new();
        let mut areas: Vec<(Words, Area)> = Vec::new();
        let mut unique_families: Vec<Family> = Vec::new();
        for (name, area_names, mut mobs, tiers) in rows {
            mobs.sort_unstable();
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
            if unique_families
                .iter()
                .all(|other| other.mobs != family.mobs)
            {
                unique_families.push(family.clone());
            }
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
        (!families.is_empty()).then_some(Self {
            families,
            areas,
            unique_families: unique_families.into(),
        })
    }

    // The whole text can be a name with a number at its end, so it counts before a page does.
    fn find(&self, typed: &str) -> Option<Lookup> {
        self.named(typed, 1).or_else(|| {
            let (name, last) = typed.rsplit_once(' ')?;
            self.named(name, page_number(without_signs(last))?)
        })
    }

    fn lookups(core: &mut Core) -> &mut ListLookups<Self> {
        &mut core.bestiary
    }
}

impl Bestiary {
    fn named(&self, typed: &str, page: usize) -> Option<Lookup> {
        let typed = Words::of(typed);
        [Match::Exact, Match::Words, Match::Typo]
            .into_iter()
            .find_map(|how| {
                let families = self.families.iter().map(|(words, _)| words);
                let areas = self.areas.iter().map(|(words, _)| words);
                best(&typed, families, how)
                    .map(|at| {
                        let families = self.families[at].1.clone();
                        let counted = families.clone();
                        Lookup::with_counts(
                            &BESTIARY,
                            move |data| family_numbers(data.member, &counted),
                            move |profile, counts, settings, _| {
                                family_answer(profile, &families, counts, settings)
                            },
                        )
                    })
                    .or_else(|| {
                        best(&typed, areas, how).map(|at| {
                            let area = self.areas[at].1.clone();
                            Lookup::new(&BESTIARY, move |profile, settings, _| {
                                Ok(area_answer(profile, &area, page, settings))
                            })
                        })
                    })
            })
    }
}

use std::time::{Duration, Instant};

use super::cached::{Cached, State};
use super::commands::Invocation;
use super::fetch_queue::unavailable;
use super::item_names;
use super::item_search::{Match, Words, best};
use super::lookup_answers::{Lookup, NO_API_KEY};
use super::{Action, CommandAnswer, Core, Fetch};

const FAMILIES_COUNT: Duration = Duration::from_secs(86_400);

// The row of a family in the small table that the API adapter makes, as a JSON array: its name, its
// category and then its subcategory if it has one, its mob IDs, and the kills that each tier needs.
pub type FamilyRow = (String, Vec<String>, Vec<String>, Vec<u64>);

#[derive(Debug, Clone)]
pub struct Family {
    pub name: String,
    // Its subcategory, or its category without one. It tells two families with one name apart.
    pub place: String,
    pub mobs: Vec<String>,
    pub tiers: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct Area {
    pub name: String,
    pub families: Vec<Family>,
}

struct Table {
    // The families by their names, where one name can stand for several.
    families: Vec<(Words, Vec<Family>)>,
    // The categories and the subcategories, where those with one name are one area.
    areas: Vec<(Words, Area)>,
}

impl Table {
    // None for a body that holds no row, which counts as a failed read.
    fn of(body: &str) -> Option<Self> {
        let rows: Vec<FamilyRow> = serde_json::from_str(body).ok()?;
        let mut families: Vec<(Words, Vec<Family>)> = Vec::new();
        let mut areas: Vec<(Words, Area)> = Vec::new();
        for (name, places, mobs, tiers) in rows {
            let mut places: Vec<String> = (places.iter())
                .filter_map(|place| item_names::clean(place))
                .collect();
            // The Fishing category has a subcategory with its own name.
            places.dedup();
            let Some((name, place)) = item_names::clean(&name).zip(places.last().cloned()) else {
                continue;
            };
            let family = Family {
                name,
                place,
                mobs,
                tiers,
            };
            for name in places {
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
                    .map(|at| Lookup::BestiaryFamily(self.families[at].1.clone()))
                    .or_else(|| {
                        best(typed, areas, how)
                            .map(|at| Lookup::BestiaryArea(self.areas[at].1.clone()))
                    })
            })
    }
}

#[derive(Default)]
pub(super) struct Bestiary {
    table: Cached<Table>,
    // With what the member typed for the family.
    waiting: Vec<(Words, Invocation)>,
}

impl Core {
    pub(super) fn ask_bestiary(
        &mut self,
        typed: &str,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        // Without an API key the table helps nobody.
        if !self.settings.lookups() {
            let answer = CommandAnswer::in_game(NO_API_KEY.into());
            return self.answer(invocation.requester, answer);
        }
        self.bestiary_step(Words::of(typed), invocation, now)
    }

    // Starts the lookup, or asks for the table that it still needs.
    fn bestiary_step(&mut self, typed: Words, invocation: Invocation, now: Instant) -> Vec<Action> {
        if self.bestiary.table.state(FAMILIES_COUNT, now) == State::Missing {
            self.bestiary.waiting.push((typed, invocation));
            return self.fetch(Fetch::BestiaryFamilies, now);
        }
        // The families change rarely, so the old ones still count after a failed read.
        let failure = match self.bestiary.table.value() {
            None => unavailable(&Fetch::BestiaryFamilies),
            Some(table) => match table.find(&typed) {
                Some(lookup) => return self.start_lookup(lookup, invocation, now),
                None => "No family or area has that name. Check the spelling.".into(),
            },
        };
        self.answer(invocation.requester, CommandAnswer::in_game(failure))
    }

    pub(super) fn bestiary_fetched(&mut self, body: Option<&str>, now: Instant) -> Vec<Action> {
        self.bestiary.table.store(body.and_then(Table::of), now);
        let waiting = std::mem::take(&mut self.bestiary.waiting);
        (waiting.into_iter())
            .flat_map(|(typed, invocation)| self.bestiary_step(typed, invocation, now))
            .collect()
    }
}

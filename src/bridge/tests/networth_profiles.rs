// The networth of a named profile, also while a member asks about another profile of the player. The
// engine has its own tests, so here an answer stands in for it.
use serde_json::{Value, json};

use super::lookups::{answers, prefix_from};
use super::networth::only_total;
use super::profiles::{body, profile, selected};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

pub(super) const APPLE_ID: &str = "11111111-1111-1111-1111-111111111111";
pub(super) const PEAR_ID: &str = "22222222-2222-2222-2222-222222222222";
const APPLE: &str = "PolarBlunk (Apple) networth 5M, purse 1K, bank hidden";
const PEAR: &str = "PolarBlunk (Pear) networth 7M, purse 2K, bank hidden, museum hidden";

fn with_coins(mut profile: Value, id: &str, purse: u64) -> Value {
    profile["profile_id"] = id.into();
    profile["members"][POLARBLUNK.as_str()] = member(purse);
    profile
}

fn member(purse: u64) -> Value {
    json!({
        "currencies": { "coin_purse": purse },
        "inventory": { "inv_contents": { "type": 0, "data": "H4sI" } },
    })
}

pub(super) fn apple() -> Value {
    with_coins(selected(profile("Apple", 1)), APPLE_ID, 1_000)
}

pub(super) fn pear() -> Value {
    with_coins(profile("Pear", 1), PEAR_ID, 2_000)
}

pub(super) fn museum(id: &str) -> Fetch {
    Fetch::Museum(ProfileId::parse(id).unwrap())
}

fn donations() -> Value {
    json!({ "value": 1, "items": {} })
}

pub(super) struct World {
    core: Core,
    now: Instant,
    actions: Vec<Action>,
    // Each member has a cooldown of their own.
    asked: u64,
}

impl World {
    pub(super) fn new() -> Self {
        let (core, now) = settled_core();
        Self {
            core,
            now,
            actions: Vec::new(),
            asked: 0,
        }
    }

    fn handle(&mut self, event: Event) {
        self.actions.extend(self.core.handle(event, self.now));
    }

    pub(super) fn asks(&mut self, command: &str) {
        self.asked += 1;
        self.handle(prefix_from(6 + self.asked, command));
    }

    fn requests(&self, fetch: &Fetch) -> usize {
        let asks = |action: &&Action| matches!(action, Action::Fetch(asked) if asked == fetch);
        self.actions.iter().filter(asks).count()
    }

    // The answer to a request that went out once.
    pub(super) fn answer(&mut self, fetch: Fetch, body: &str) {
        assert_eq!(self.requests(&fetch), 1, "{fetch:?}");
        self.handle(fetched(fetch, body));
    }

    pub(super) fn player_is_known(&mut self) {
        self.answer(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    }

    pub(super) fn profiles_come(&mut self, profiles: &[Value]) {
        self.answer(Fetch::Profiles(POLARBLUNK), &body(profiles));
    }

    fn prices_come(&mut self) {
        self.answer(Fetch::NetworthPrices, "");
        self.answer(Fetch::NetworthItems, "");
    }

    // PolarBlunk shows the museum of Apple and hides that of Pear.
    fn museum_comes(&mut self, id: &str) {
        let members = match id {
            APPLE_ID => json!({ POLARBLUNK.as_str(): donations() }),
            _ => json!({}),
        };
        let body = json!({ "success": true, "members": members });
        self.answer(museum(id), &body.to_string());
    }

    fn questions(&self) -> Vec<(&str, &NetworthQuestion)> {
        (self.actions.iter())
            .filter_map(|action| match action {
                Action::CalculateNetworth {
                    player: POLARBLUNK,
                    profile,
                    question,
                } => Some((profile.as_str(), &**question)),
                _ => None,
            })
            .collect()
    }

    fn total_comes(&mut self, profile: &str, total: f64) {
        self.handle(Event::NetworthCalculated {
            player: POLARBLUNK,
            profile: profile.into(),
            total: Ok(only_total(total)),
        });
    }

    fn totals_come(&mut self) {
        self.total_comes("Apple", 5_000_000.0);
        self.total_comes("Pear", 7_000_000.0);
    }

    pub(super) fn lines(mut self) -> Vec<Action> {
        answers(&mut self.core, self.actions, self.now)
    }
}

#[test]
fn a_profile_name_gives_the_networth_and_the_museum_of_that_profile() {
    let mut world = World::new();
    world.asks("!nw PolarBlunk pear");
    world.player_is_known();
    world.profiles_come(&[apple(), pear()]);
    world.prices_come();
    assert_eq!(world.requests(&museum(APPLE_ID)), 0);
    world.museum_comes(PEAR_ID);
    let question = NetworthQuestion {
        member: member(2_000),
        museum: None,
        bank: 0,
    };
    assert_eq!(world.questions(), [("Pear", &question)]);
    world.totals_come();
    assert_eq!(world.lines(), [gc(PEAR)]);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Second {
    BeforeTheProfiles,
    DuringTheMuseumRead,
    DuringTheCalculation,
}

#[test]
fn two_questions_about_two_profiles_each_get_their_own_museum_and_total() {
    use Second::*;
    for (second, pear_museum_first, pear_total_first) in [
        (BeforeTheProfiles, false, false),
        (BeforeTheProfiles, false, true),
        (BeforeTheProfiles, true, false),
        (BeforeTheProfiles, true, true),
        (DuringTheMuseumRead, false, false),
        (DuringTheMuseumRead, false, true),
        (DuringTheMuseumRead, true, false),
        (DuringTheMuseumRead, true, true),
        // The calculation starts after the museum of Apple.
        (DuringTheCalculation, false, false),
        (DuringTheCalculation, false, true),
    ] {
        let label = format!("{second:?} {pear_museum_first} {pear_total_first}");
        let mut world = World::new();
        world.asks("!nw PolarBlunk");
        if second == BeforeTheProfiles {
            world.asks("!nw PolarBlunk pear");
        }
        world.player_is_known();
        world.profiles_come(&[apple(), pear()]);
        world.prices_come();
        if second == DuringTheMuseumRead {
            world.asks("!nw PolarBlunk pear");
        }
        if pear_museum_first {
            world.museum_comes(PEAR_ID);
            world.museum_comes(APPLE_ID);
        } else {
            world.museum_comes(APPLE_ID);
            if second == DuringTheCalculation {
                assert_eq!(world.questions().len(), 1, "{label}");
                world.asks("!nw PolarBlunk pear");
            }
            world.museum_comes(PEAR_ID);
        }
        let mut questions = world.questions();
        questions.sort_by_key(|(profile, _)| *profile);
        let question = |purse, museum| NetworthQuestion {
            member: member(purse),
            museum,
            bank: 0,
        };
        assert_eq!(
            questions,
            [
                ("Apple", &question(1_000, Some(donations()))),
                ("Pear", &question(2_000, None))
            ],
            "{label}"
        );
        let expected = if pear_total_first {
            world.total_comes("Pear", 7_000_000.0);
            world.total_comes("Apple", 5_000_000.0);
            [gc(PEAR), gc(APPLE)]
        } else {
            world.totals_come();
            [gc(APPLE), gc(PEAR)]
        };
        assert_eq!(world.lines(), expected, "{label}");
    }
}

#[test]
fn the_selected_profile_by_its_name_shares_the_calculation() {
    use Second::*;
    for (first, then) in [("", " apple"), (" APPLE", "")] {
        for second in [BeforeTheProfiles, DuringTheMuseumRead, DuringTheCalculation] {
            let mut world = World::new();
            let asks = |world: &mut World, at| {
                if second == at {
                    world.asks(&format!("!nw PolarBlunk{then}"));
                }
            };
            world.asks(&format!("!nw PolarBlunk{first}"));
            asks(&mut world, BeforeTheProfiles);
            world.player_is_known();
            world.profiles_come(&[apple(), pear()]);
            world.prices_come();
            asks(&mut world, DuringTheMuseumRead);
            world.museum_comes(APPLE_ID);
            asks(&mut world, DuringTheCalculation);
            assert_eq!(world.questions().len(), 1, "{first} {second:?}");
            world.totals_come();
            assert_eq!(world.lines(), [gc(APPLE), gc(APPLE)], "{first} {second:?}");
        }
    }
}

#[test]
fn profiles_without_a_valid_id_each_get_a_total_without_a_museum() {
    let mut world = World::new();
    world.asks("!nw PolarBlunk");
    world.asks("!nw PolarBlunk pear");
    world.player_is_known();
    let [mut apple, mut pear] = [apple(), pear()];
    apple["profile_id"] = Value::Null;
    pear["profile_id"] = "pear".into();
    world.profiles_come(&[apple, pear]);
    world.prices_come();
    world.totals_come();
    assert_eq!(
        world.lines(),
        [
            gc("PolarBlunk (Apple) networth 5M, purse 1K, bank hidden, museum not available"),
            gc("PolarBlunk (Pear) networth 7M, purse 2K, bank hidden, museum not available"),
        ]
    );
}

#[test]
fn a_question_that_fails_leaves_the_others_their_total() {
    let mut world = World::new();
    world.asks("!nw PolarBlunk kiwi");
    world.asks("!nw PolarBlunk pear");
    world.asks("!nw PolarBlunk");
    world.player_is_known();
    let mut pear = pear();
    pear["members"][POLARBLUNK.as_str()]["inventory"] = Value::Null;
    world.profiles_come(&[apple(), pear]);
    world.prices_come();
    world.museum_comes(APPLE_ID);
    world.totals_come();
    assert_eq!(
        world.lines(),
        [
            gc("PolarBlunk has no profile Kiwi, only Apple and Pear."),
            gc("PolarBlunk turned off the Inventory API on Pear."),
            gc(APPLE),
        ]
    );
}

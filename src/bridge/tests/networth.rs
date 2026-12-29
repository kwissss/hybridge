// The networth of a player. The engine that calculates the total has its own tests in
// src/networth/tests.rs, so here an answer stands in for it.
use serde_json::{Value, json};

use super::bold_lines::last_post;
use super::fun::steve_types;
use super::lookup_fetches::random_text;
use super::lookups::{answers, prefix_from, uuid};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

const NO_PRICES: &str = "The networth prices are not available. Try again later.";
const HIDDEN: &str = "PolarBlunk turned off the Inventory API on Apple.";
const LINE: &str = "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M";
const NO_MUSEUM: &str = "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M, museum not available";
const TOTAL: f64 = 12_412_345_678.9;
const HOUR: u64 = 3600;
const DAY: u64 = 86_400;

fn profile_id() -> ProfileId {
    ProfileId::parse("22222222-2222-2222-2222-222222222222").unwrap()
}

fn museum_of(profile: ProfileId) -> Fetch {
    Fetch::Museum(profile)
}

fn member() -> Value {
    json!({
        "currencies": { "coin_purse": 3_900_000_000.5 },
        "profile": { "bank_account": 50_000_000.0 },
        "inventory": { "inv_contents": { "type": 0, "data": "H4sI" } },
    })
}

fn donations() -> Value {
    json!({ "value": 1, "items": {}, "special": [] })
}

fn museums(members: Value) -> Value {
    json!({ "success": true, "members": members })
}

struct World {
    core: Core,
    start: Instant,
    member: Value,
    bank: Option<f64>,
    museum: (u16, Value),
    prices: u16,
    items: u16,
    total: Result<f64, NetworthFailure>,
    // The questions that the engine got.
    calculated: Vec<NetworthQuestion>,
}

impl World {
    fn new() -> Self {
        Self::with(settings())
    }

    fn with(settings: Settings) -> Self {
        let (core, start) = settled_core_with((settings, knows_steve()));
        Self {
            core,
            start,
            member: member(),
            bank: Some(1_000_000_000.0),
            museum: (200, museums(json!({ POLARBLUNK.as_str(): donations() }))),
            prices: 200,
            items: 200,
            total: Ok(TOTAL),
            calculated: vec![],
        }
    }

    fn at(&self, seconds: u64) -> Instant {
        self.start + Duration::from_secs(seconds)
    }

    fn profiles(&self) -> String {
        json!({
            "success": true,
            "profiles": [{
                "profile_id": "22222222-2222-2222-2222-222222222222",
                "cute_name": "Apple",
                "selected": true,
                "banking": self.bank.map(|balance| json!({ "balance": balance })),
                "members": { POLARBLUNK.as_str(): self.member, STEVE.as_str(): self.member },
            }],
        })
        .to_string()
    }

    fn response(&self, fetch: &Fetch) -> Event {
        let (status, body) = match fetch {
            Fetch::UuidOfName(_) => (200, MOJANG_POLARBLUNK.into()),
            Fetch::Profiles(_) => (200, self.profiles()),
            Fetch::Museum(profile) => {
                assert_eq!(*profile, profile_id());
                (self.museum.0, self.museum.1.to_string())
            }
            Fetch::NetworthPrices => (self.prices, String::new()),
            Fetch::NetworthItems => (self.items, String::new()),
            fetch => panic!("{fetch:?}"),
        };
        fetched_with_limit(fetch.clone(), status, &body, None)
    }

    // Handles the event, and then answers each request and each question to the engine that follows.
    fn run(&mut self, event: Event, now: Instant) -> (Vec<Action>, Vec<Fetch>) {
        let mut actions = self.core.handle(event, now);
        let mut requests = Vec::new();
        let mut at = 0;
        while at < actions.len() {
            let answer = match &actions[at] {
                Action::Fetch(fetch) => {
                    requests.push(fetch.clone());
                    Some(self.response(fetch))
                }
                Action::CalculateNetworth { player, question } => {
                    self.calculated.push((**question).clone());
                    Some(Event::NetworthCalculated {
                        player: *player,
                        total: self.total,
                    })
                }
                _ => None,
            };
            actions.extend(
                answer
                    .into_iter()
                    .flat_map(|event| self.core.handle(event, now)),
            );
            at += 1;
        }
        (actions, requests)
    }

    // The line that Steve gets in the game, and the requests that it took.
    fn asks(&mut self, seconds: u64) -> (String, Vec<Fetch>) {
        let now = self.at(seconds);
        let (actions, requests) = self.run(steve_types("!nw PolarBlunk"), now);
        let sent = answers(&mut self.core, actions, now);
        let [Action::SendInGame(line)] = sent.as_slice() else {
            panic!("{seconds}: {sent:?}");
        };
        (line.strip_prefix("gc ").unwrap().into(), requests)
    }

    fn line(&mut self) -> String {
        self.asks(0).0
    }
}

#[test]
fn the_line_shows_the_total_the_coins_and_the_personal_bank() {
    let mut world = World::new();
    let (line, requests) = world.asks(0);
    assert_eq!(line, LINE);
    let [name, profiles, prices, items, museum] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(
        [name, profiles],
        [&uuid("polarblunk"), &Fetch::Profiles(POLARBLUNK)]
    );
    assert_eq!(*museum, museum_of(profile_id()));
    assert_eq!(
        [prices, items],
        [&Fetch::NetworthPrices, &Fetch::NetworthItems]
    );
    let question = NetworthQuestion {
        member: member(),
        museum: Some(donations()),
        bank: 1_000_000_000,
    };
    assert_eq!(world.calculated, [question]);
}

#[test]
fn a_bridge_channel_shows_the_player_and_the_total_in_bold() {
    let mut world = World::new();
    let now = world.start;
    let (actions, _) = world.run(steve_types("!nw PolarBlunk"), now);
    let shown = shown_over_time(&mut world.core, actions, now);
    assert_eq!(
        last_post(&shown),
        "**PolarBlunk** (Apple) networth **12.4B**, purse 3.9B, bank 1B, personal bank 50M\n\
         -# Read from Hypixel <t:1700000003:R>."
    );
}

// PolarBlunk and Steve share the profile and its museum. The world starts at 1700000003.
#[test]
fn a_bridge_channel_shows_the_time_of_the_older_of_the_two_answers() {
    // The museum status of the first read, who asks when, and the time of the read that shows.
    for (museum, first, then, seconds, read) in [
        // The profile is from the first read, and the museum from the second.
        (500, "PolarBlunk", "PolarBlunk", 60, 1_700_000_003),
        // The museum is from the first read, and the profile of the other player from the second.
        (200, "Steve", "PolarBlunk", 60, 1_700_000_003),
        // The museum does not come, so only the profile counts.
        (500, "Steve", "PolarBlunk", 30, 1_700_000_033),
    ] {
        let mut world = World::new();
        world.museum.0 = museum;
        let start = world.start;
        world.run(prefix_from(7, &format!("!nw {first}")), start);
        world.museum.0 = 200;
        let now = world.at(seconds);
        let (actions, _) = world.run(prefix_from(8, &format!("!nw {then}")), now);
        let shown = shown_over_time(&mut world.core, actions, now);
        let age = last_post(&shown).lines().last().unwrap();
        let expected = format!("-# Read from Hypixel <t:{read}:R>.");
        assert_eq!(age, expected, "{first} {then} {seconds}");
    }
}

#[test]
fn an_answer_without_a_total_shows_its_age_only_for_what_the_profile_holds() {
    type Change = fn(&mut World);
    let cases: [(Change, &str); 4] = [
        (
            |world| world.member["inventory"] = json!({}),
            "PolarBlunk turned off the Inventory API on Apple.\n-# Read from Hypixel <t:1700000003:R>.",
        ),
        (
            |world| world.total = Err(NetworthFailure::Undecodable),
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known.\n-# Read from Hypixel <t:1700000003:R>.",
        ),
        (
            |world| world.total = Err(NetworthFailure::Other),
            "The networth of PolarBlunk could not be calculated. Try again later.",
        ),
        (|world| world.prices = 503, NO_PRICES),
    ];
    for (change, expected) in cases {
        let mut world = World::new();
        change(&mut world);
        let now = world.start;
        let (actions, _) = world.run(steve_types("!nw PolarBlunk"), now);
        let shown = shown_over_time(&mut world.core, actions, now);
        assert_eq!(last_post(&shown), expected);
    }
}

#[test]
fn the_line_says_what_the_profile_hides() {
    type Change = fn(&mut World);
    let cases: [(Change, &str); 6] = [
        (
            |world| world.bank = None,
            "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank hidden, personal bank 50M",
        ),
        (
            |world| world.member["profile"] = json!({}),
            "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B",
        ),
        (
            |world| world.member["currencies"] = json!({}),
            "PolarBlunk (Apple) networth 12.4B, purse unknown, bank 1B, personal bank 50M",
        ),
        // Hypixel gives the museums of the others in the co-op.
        (
            |world| world.museum.1 = museums(json!({ STEVE.as_str(): donations() })),
            "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M, museum hidden",
        ),
        (
            |world| world.museum.0 = 500,
            "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M, museum not available",
        ),
        (
            |world| world.museum.1 = museums(Value::Null),
            "PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B, personal bank 50M, museum not available",
        ),
    ];
    for (change, expected) in cases {
        let mut world = World::new();
        change(&mut world);
        assert_eq!(world.line(), expected);
        let [question] = world.calculated.as_slice() else {
            panic!("{expected}: {:?}", world.calculated);
        };
        assert_eq!(
            question.museum.is_none(),
            expected.contains("museum"),
            "{expected}"
        );
        assert_eq!(
            question.bank == 0,
            expected.contains("bank hidden"),
            "{expected}"
        );
    }
}

#[test]
fn a_museum_answer_that_is_json_but_no_object_is_a_failed_read() {
    for body in [
        json!([]),
        json!("x"),
        json!(5),
        Value::Null,
        museums(json!([])),
    ] {
        let mut world = World::new();
        world.museum.1 = body.clone();
        assert_eq!(world.asks(0).0, NO_MUSEUM, "{body}");
        world.museum.1 = museums(json!({ POLARBLUNK.as_str(): donations() }));
        assert_eq!(world.asks(50).0, NO_MUSEUM, "{body}");
        assert_eq!(world.asks(60).0, LINE, "{body}");
    }
}

#[test]
fn a_hidden_inventory_gives_no_total_and_asks_for_nothing_more() {
    for inventory in [Value::Null, json!({}), json!({ "bag_contents": {} })] {
        let mut world = World::new();
        world.member["inventory"] = inventory;
        let (line, requests) = world.asks(0);
        assert_eq!(line, HIDDEN);
        assert_eq!(requests, [uuid("polarblunk"), Fetch::Profiles(POLARBLUNK)]);
    }
}

#[test]
fn an_engine_without_a_total_gives_none() {
    for (failure, expected) in [
        (
            NetworthFailure::Undecodable,
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known.",
        ),
        (
            NetworthFailure::Other,
            "The networth of PolarBlunk could not be calculated. Try again later.",
        ),
    ] {
        let mut world = World::new();
        world.total = Err(failure);
        assert_eq!(world.line(), expected);
        world.total = Ok(TOTAL);
        assert_eq!(world.asks(10).0, LINE);
    }
}

#[test]
fn the_prices_count_for_five_minutes_and_a_failed_read_for_one() {
    let mut world = World::new();
    let prices = |requests: Vec<Fetch>| requests.contains(&Fetch::NetworthPrices);
    for (seconds, status, expected, read) in [
        (0, 503, NO_PRICES, true),
        (50, 200, NO_PRICES, false),
        (60, 200, LINE, true),
        (350, 200, LINE, false),
        (360, 503, NO_PRICES, true),
        (410, 200, NO_PRICES, false),
        (420, 200, LINE, true),
    ] {
        world.prices = status;
        let (line, requests) = world.asks(seconds);
        assert_eq!(
            (line.as_str(), prices(requests)),
            (expected, read),
            "{seconds}"
        );
    }
}

#[test]
fn the_items_count_for_a_day_and_the_old_ones_stay_after_a_failed_read() {
    const NO_ITEMS: &str = "The Hypixel API is not available. Try again later.";
    let mut world = World::new();
    let items = |requests: Vec<Fetch>| requests.contains(&Fetch::NetworthItems);
    for (seconds, status, expected, read) in [
        (0, 503, NO_ITEMS, true),
        (50, 200, NO_ITEMS, false),
        (60, 200, LINE, true),
        (DAY, 200, LINE, false),
        (DAY + 60, 503, LINE, true),
        (DAY + 110, 200, LINE, false),
        (DAY + 120, 200, LINE, true),
    ] {
        if seconds == DAY {
            let before = world.at(DAY - 60);
            member_list_came(&mut world.core, before);
        }
        world.items = status;
        let (line, requests) = world.asks(seconds);
        assert_eq!(
            (line.as_str(), items(requests)),
            (expected, read),
            "{seconds}"
        );
    }
}

#[test]
fn a_networth_of_a_trillion_has_its_own_unit() {
    for (total, shown) in [
        (999_949_999_999.0, "999.9B"),
        (999_950_000_000.0, "1T"),
        (1_247_900_000_000.0, "1.2T"),
    ] {
        let mut world = World::new();
        world.total = Ok(total);
        assert_eq!(world.asks(0).0, LINE.replace("12.4B", shown));
    }
}

#[test]
fn a_museum_counts_for_three_hours_and_a_failed_read_for_a_minute() {
    let mut world = World::new();
    for (seconds, status, expected, read) in [
        (0, 500, NO_MUSEUM, true),
        (50, 200, NO_MUSEUM, false),
        (60, 200, LINE, true),
        (3 * HOUR, 500, LINE, false),
        (3 * HOUR + 60, 500, NO_MUSEUM, true),
    ] {
        world.museum.0 = status;
        let (line, requests) = world.asks(seconds);
        let asked = requests.contains(&museum_of(profile_id()));
        assert_eq!((line.as_str(), asked), (expected, read), "{seconds}");
    }
}

#[test]
fn members_who_ask_for_one_player_share_the_requests_and_the_total() {
    let mut world = World::new();
    let now = world.start;
    // Alice asks while the first answer waits for the requests.
    let mut actions = world.core.handle(prefix_from(7, "!nw PolarBlunk"), now);
    let (more, requests) = world.run(steve_types("!networth PolarBlunk"), now);
    assert_eq!(requests, []);
    let name = world.response(&uuid("polarblunk"));
    actions.extend(more);
    actions.extend(world.run(name, now).0);
    assert_eq!(world.calculated.len(), 1);
    assert_eq!(answers(&mut world.core, actions, now), [gc(LINE), gc(LINE)]);
}

// PolarBlunk and Steve are in one co-op. If the museum counted once for each of them, the kept
// answers would be too large together, and the profile would go. If it did not count, the profile
// would stay after Alex's too.
#[test]
fn a_museum_that_two_lookups_share_counts_once_for_the_size_of_the_kept_answers() {
    let mut world = World::new();
    let now = world.start;
    let mut profiles: Value = serde_json::from_str(&world.profiles()).unwrap();
    profiles["profiles"][0]["members"][STEVE.as_str()] = member();
    let body = |json: &Value, megabytes| {
        let mut json = json.clone();
        json["padding"] = random_text(megabytes).into();
        json.to_string()
    };
    let answer = |fetch, body: &str| fetched_with_limit(fetch, 200, body, None);
    world.core.handle(prefix_from(7, "!nw PolarBlunk"), now);
    let name = world.response(&uuid("polarblunk"));
    world.core.handle(name, now);
    world.core.handle(prefix_from(8, "!nw Steve"), now);
    let later = world.at(1);
    let first = answer(Fetch::Profiles(POLARBLUNK), &body(&profiles, 5));
    let mut actions = world.core.handle(first, now);
    let second = answer(Fetch::Profiles(STEVE), &body(&profiles, 0));
    actions.extend(world.core.handle(second, later));
    let museum = Fetch::Museum(profile_id());
    let asked = actions
        .iter()
        .filter(|action| **action == Action::Fetch(museum.clone()));
    assert_eq!(asked.count(), 1);
    let both = museums(json!({ POLARBLUNK.as_str(): donations(), STEVE.as_str(): donations() }));
    world.core.handle(answer(museum, &body(&both, 10)), later);
    let soon = world.at(10);
    let again = (world.core).handle(prefix_from(9, "!level PolarBlunk"), soon);
    let profile = Action::Fetch(Fetch::Profiles(POLARBLUNK));
    assert!(!again.contains(&profile), "{again:?}");
    assert_eq!(answers(&mut world.core, again, soon).len(), 1);
    let alex = json!({ "id": ALEX.as_str(), "name": "Alex" });
    world.core.handle(prefix_from(10, "!level Alex"), soon);
    let name = answer(uuid("alex"), &alex.to_string());
    world.core.handle(name, soon);
    let third = answer(Fetch::Profiles(ALEX), &body(&profiles, 10));
    world.core.handle(third, soon);
    let dropped = (world.core).handle(prefix_from(11, "!level PolarBlunk"), world.at(20));
    assert!(dropped.contains(&profile), "{dropped:?}");
}

#[test]
fn a_member_who_asks_during_the_calculation_gets_its_total() {
    let mut world = World::new();
    let now = world.start;
    let mut actions = world.core.handle(steve_types("!nw PolarBlunk"), now);
    let mut at = 0;
    while at < actions.len() {
        if let Action::Fetch(fetch) = &actions[at] {
            let answer = world.response(fetch);
            actions.extend(world.core.handle(answer, now));
        }
        at += 1;
    }
    let calculations = |actions: &[Action]| {
        let calculates = |action: &&Action| matches!(action, Action::CalculateNetworth { .. });
        actions.iter().filter(calculates).count()
    };
    assert_eq!(calculations(&actions), 1);
    actions.extend(world.core.handle(prefix_from(7, "!nw PolarBlunk"), now));
    assert_eq!(calculations(&actions), 1);
    let calculated = || Event::NetworthCalculated {
        player: POLARBLUNK,
        total: Ok(TOTAL),
    };
    actions.extend(world.core.handle(calculated(), now));
    assert_eq!(answers(&mut world.core, actions, now), [gc(LINE), gc(LINE)]);
    assert_eq!(world.core.handle(calculated(), now), []);
}

#[test]
fn without_a_name_the_player_is_the_caller() {
    let mut world = World::new();
    let now = world.start;
    let mut actions = world.core.handle(steve_types("!nw"), now);
    actions.retain(|action| matches!(action, Action::Fetch(_)));
    assert_eq!(actions, [Action::Fetch(Fetch::Profiles(STEVE))]);
}

#[test]
fn a_player_without_a_profile_has_no_networth() {
    let mut world = World::new();
    world.member["profile"]["deletion_notice"] = json!({ "timestamp": 1 });
    assert_eq!(world.line(), "PolarBlunk has no SkyBlock profile.");
}

#[test]
fn without_a_key_no_request_goes_out() {
    let mut world = World::with(settings().with_lookups(false));
    let expected = "Lookups need a Hypixel API key. Ask an admin to set one.";
    assert_eq!(world.asks(0), (expected.to_string(), vec![]));
}

#[test]
fn while_networth_is_off_the_command_is_only_chat_and_asks_nobody() {
    let mut world = World::with(settings().with_networth(false));
    let now = world.start;
    let (actions, requests) = world.run(steve_types("!nw PolarBlunk"), now);
    assert_eq!(requests, []);
    assert_eq!(sends_over_time(&mut world.core, actions, now), []);
}

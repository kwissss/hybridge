use serde_json::{Value, json};

use super::fun::steve_types;
use super::lookup_fetches::random_text;
use super::lookups::{answers, prefix_from, uuid};
use super::networth::{
    DAY, HOUR, LINE, NO_MUSEUM, NO_PRICES, World, donations, member, museum_of, museums, profile_id,
};
use super::*;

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
fn a_museum_counts_for_an_hour_and_a_failed_read_for_a_minute() {
    let old = format!("{LINE} (1h old)");
    let mut world = World::new();
    for (seconds, status, expected, read) in [
        (0, 500, NO_MUSEUM, true),
        (50, 200, NO_MUSEUM, false),
        (60, 200, LINE, true),
        (HOUR, 500, LINE, false),
        (HOUR + 60, 500, &old, true),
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

// `!networth` answers from older data when Hypixel does not answer, and its calculation ends after
// the reads.
use super::lookups::{answers, prefix_from};
use super::networth::only_total;
use super::next_rank_promotions::{check, failed};
use super::old_answers::{HOUR, World, good, is_read, only_profiles};
use super::*;

// The calculation of PolarBlunk's networth ends 2 seconds after the question.
fn networth(
    world: &mut World,
    second: u64,
    reads: &dyn Fn(&Fetch) -> Event,
    total: Result<f64, NetworthFailure>,
) -> Vec<Action> {
    let now = world.start + Duration::from_secs(second);
    let answer = |fetch: &Fetch| {
        if is_read(fetch) {
            reads(fetch)
        } else {
            good(fetch)
        }
    };
    let asks = prefix_from(99, "!networth PolarBlunk");
    let mut actions = check(&mut world.core, asks, &answer, now);
    let ended = now + Duration::from_secs(2);
    let calculated = Event::NetworthCalculated {
        player: POLARBLUNK,
        profile: "Apple".into(),
        total: total.map(only_total),
    };
    actions.extend(world.core.handle(calculated, ended));
    answers(&mut world.core, actions, ended)
}

#[test]
fn a_networth_that_ends_after_its_data_is_a_day_old_shows_23_hours() {
    let mut world = World::new();
    world.asks(0, "!networth PolarBlunk", &good);
    let line = "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (23h old)";
    let shown = networth(&mut world, 24 * HOUR - 1, &failed, Ok(7_000_000.0));
    assert!(shown.contains(&gc(line)), "{shown:?}");
}

#[test]
fn a_networth_with_an_unreadable_item_is_as_old_as_the_data_that_can_hold_the_item() {
    let hidden_museum = |fetch: &Fetch| match fetch {
        Fetch::Museum(_) => fetched(fetch.clone(), r#"{"success":true,"members":{}}"#),
        _ => good(fetch),
    };
    for (first, line) in [
        (
            &good as &dyn Fn(&Fetch) -> Event,
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known. (5h old)",
        ),
        (
            &hidden_museum,
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known.",
        ),
    ] {
        let mut world = World::new();
        world.asks(0, "!networth PolarBlunk", first);
        let unreadable = Err(NetworthFailure::Undecodable);
        let shown = networth(&mut world, 5 * HOUR, &only_profiles, unreadable);
        assert!(shown.contains(&gc(line)), "{shown:?}");
    }
}

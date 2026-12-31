use super::lookup_fetches::no_profiles;
use super::next_rank_promotions::failed;
use super::old_answers::{HOUR, UPDATED, World, achievements, good, only_profiles};
use super::*;

#[test]
fn an_answer_from_two_reads_shows_the_age_of_the_older_one() {
    let without_treasures = |fetch: &Fetch| match fetch {
        Fetch::Player(_) => fetched(fetch.clone(), &achievements(0)),
        _ => good(fetch),
    };
    let only_the_rest = |fetch: &Fetch| match fetch {
        Fetch::Profiles(_) => failed(fetch),
        _ => good(fetch),
    };
    let no_profile = |fetch: &Fetch| match fetch {
        Fetch::Profiles(_) => fetched(fetch.clone(), &no_profiles("")),
        _ => failed(fetch),
    };
    let hidden_museum = |fetch: &Fetch| match fetch {
        Fetch::Museum(_) => fetched(fetch.clone(), r#"{"success":true,"members":{}}"#),
        _ => good(fetch),
    };
    type Answers<'a> = &'a dyn Fn(&Fetch) -> Event;
    for (command, first, later, line) in [
        (
            "!networth PolarBlunk",
            &good as Answers,
            &only_profiles as Answers,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (5h old)",
        ),
        (
            "!networth PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (5h old)",
        ),
        (
            "!networth PolarBlunk",
            &hidden_museum,
            &only_profiles,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden, museum hidden (5h old)",
        ),
        (
            "!museum PolarBlunk",
            &good,
            &only_profiles,
            "PolarBlunk (Apple) donated 2 items to the museum, worth 4.2M. (5h old)",
        ),
        (
            "!garden PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) Garden level 12, 1,480 visitors served, 84 unique visitors (5h old)",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &only_profiles,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles (5h old)",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles (5h old)",
        ),
        // The old treasures are not in these lines.
        (
            "!nucleus PolarBlunk",
            &without_treasures,
            &only_profiles,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs",
        ),
        (
            "!nucleus PolarBlunk Mango",
            &good,
            &only_profiles,
            "PolarBlunk has no profile Mango, only Apple.",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &no_profile,
            "PolarBlunk has no SkyBlock profile.",
        ),
    ] {
        let mut world = World::new();
        world.asks(0, command, first);
        let shown = world.asks(5 * HOUR, command, later);
        assert_eq!(shown.line, line, "{command}");
        let old = line.ends_with(" (5h old)");
        assert_eq!(shown.post.ends_with(UPDATED), old, "{line}");
    }
    // The museum came an hour after the profiles, and both are old.
    let mut world = World::new();
    world.asks(0, "!level PolarBlunk", &good);
    world.asks(HOUR - 1, "!museum PolarBlunk", &good);
    let line = world.line(3 * HOUR, "!museum PolarBlunk", &failed);
    assert!(line.ends_with(" (3h old)"), "{line}");
}

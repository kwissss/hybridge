use super::auto_links::MOJANG_STEVE;
use super::lookups::{
    HYPIXEL_NO_PROFILES, HYPIXEL_POLARBLUNK, MOJANG_POLARBLUNK, answered, deferred, edited, failed,
    fetches, level_slash, polarblunk_level, profiles, uuid,
};
use super::*;

#[test]
fn responses_are_cached_until_they_expire() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now);
    let later = now + Duration::from_secs(3599);
    assert_eq!(
        without_saves(core.handle(level_slash("PolarBlunk", "t2"), later)),
        [deferred("t2"), edited("t2", polarblunk_level())]
    );
    // The profiles expire after an hour. The player directory keeps the name.
    let expired = now + Duration::from_secs(3600);
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t3"), expired),
        [deferred("t3"), Action::Fetch(profiles(POLARBLUNK))]
    );
}

#[test]
fn lookups_of_one_player_share_one_fetch() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    assert_eq!(
        core.handle(level_slash("PolarBlunk", "t2"), now),
        [deferred("t2")]
    );
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(
        core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now),
        [
            edited("t1", polarblunk_level()),
            edited("t2", polarblunk_level()),
        ]
    );
}

#[test]
fn hypixel_fetches_wait_while_the_rate_limit_is_used_up() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let used_up = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(30),
    };
    core.handle(
        fetched_with_limit(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK, Some(used_up)),
        now,
    );
    // Steve's name resolves at once, because the Mojang API has its own limit.
    assert_eq!(
        fetches(core.handle(line("Guild > [VIP] Steve [Member]: !level"), at(1))),
        [Action::Fetch(uuid("steve"))]
    );
    assert_eq!(
        without_last_seen(core.handle(answered(uuid("steve"), 200, MOJANG_STEVE), at(1))),
        []
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(29))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(30))),
        [Action::Fetch(profiles(STEVE))]
    );
}

#[test]
fn a_throttled_fetch_is_sent_again_after_the_reset() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let throttled = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(20),
    };
    assert_eq!(
        core.handle(
            fetched_with_limit(
                profiles(POLARBLUNK),
                429,
                r#"{"success":false,"cause":"Key throttle","throttle":true}"#,
                Some(throttled),
            ),
            now,
        ),
        []
    );
    let reset = now + Duration::from_secs(20);
    assert_eq!(
        fetches(core.handle(Event::Tick, reset)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(
            answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK),
            reset
        ),
        [edited("t1", polarblunk_level())]
    );
}

#[test]
fn a_throttle_without_a_reset_time_pauses_for_a_minute() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(level_slash("steve", "t2"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    core.handle(answered(uuid("steve"), 200, MOJANG_STEVE), now);
    let used_up = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(10),
    };
    core.handle(
        fetched_with_limit(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK, Some(used_up)),
        now,
    );
    // That pause is over, and no tick ended it before Steve's throttle came back.
    assert_eq!(
        fetches(core.handle(answered(profiles(STEVE), 429, "{}"), at(10))),
        []
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(69))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(70))),
        [Action::Fetch(profiles(STEVE))]
    );
}

#[test]
fn fetches_in_flight_count_against_the_rate_limit() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let one_left = RateLimit {
        remaining: 1,
        reset: Duration::from_secs(200),
    };
    core.handle(
        fetched_with_limit(
            profiles(POLARBLUNK),
            200,
            HYPIXEL_POLARBLUNK,
            Some(one_left),
        ),
        now,
    );
    core.handle(level_slash("steve", "t2"), now);
    assert_eq!(
        fetches(core.handle(answered(uuid("steve"), 200, MOJANG_STEVE), now)),
        [Action::Fetch(profiles(STEVE))]
    );
    // The one request left is on its way, so Alex's fetch waits for its answer.
    let mojang_alex = r#"{"id":"a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0","name":"Alex"}"#;
    core.handle(level_slash("alex", "t3"), now);
    assert_eq!(
        fetches(core.handle(answered(uuid("alex"), 200, mojang_alex), now)),
        []
    );
    let two_left = RateLimit {
        remaining: 2,
        reset: Duration::from_secs(200),
    };
    assert_eq!(
        fetches(core.handle(
            fetched_with_limit(profiles(STEVE), 200, HYPIXEL_NO_PROFILES, Some(two_left)),
            now,
        )),
        [Action::Fetch(profiles(ALEX))]
    );
}

#[test]
fn unusable_responses_are_not_cached() {
    let (mut core, now) = ready_core();
    core.handle(level_slash("polarblunk", "t1"), now);
    assert_eq!(
        core.handle(answered(uuid("polarblunk"), 200, "not json"), now),
        [edited(
            "t1",
            failed("The Mojang API is not available. Try again later.")
        )]
    );
    assert_eq!(
        fetches(core.handle(level_slash("polarblunk", "t2"), now)),
        [Action::Fetch(uuid("polarblunk"))]
    );
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(
        core.handle(
            answered(profiles(POLARBLUNK), 200, r#"{"success":false}"#),
            now
        ),
        [edited(
            "t2",
            failed("The Hypixel API is not available. Try again later.")
        )]
    );
    assert_eq!(
        fetches(core.handle(level_slash("polarblunk", "t3"), now)),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
}

fn mojang_throttled(name: &str, retry_after: Option<Duration>) -> Event {
    Event::Fetched(Fetched {
        fetch: uuid(name),
        result: Ok(ApiResponse {
            status: 429,
            body: String::new(),
            rate_limit: None,
            retry_after,
        }),
    })
}

#[test]
fn a_mojang_throttle_pauses_mojang_fetches_and_the_name_is_answered_after_it() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(level_slash("polarblunk", "t1"), now);
    assert_eq!(core.handle(mojang_throttled("polarblunk", None), now), []);
    assert_eq!(
        core.handle(level_slash("steve", "t2"), at(1)),
        [deferred("t2")]
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(59))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(60))),
        [
            Action::Fetch(uuid("polarblunk")),
            Action::Fetch(uuid("steve"))
        ]
    );
    assert_eq!(
        without_saves(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), at(60))),
        [Action::Fetch(profiles(POLARBLUNK))]
    );
}

#[test]
fn a_mojang_throttle_with_retry_after_pauses_for_that_long() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(level_slash("polarblunk", "t1"), now);
    core.handle(
        mojang_throttled("polarblunk", Some(Duration::from_secs(10))),
        now,
    );
    assert_eq!(fetches(core.handle(Event::Tick, at(9))), []);
    assert_eq!(
        fetches(core.handle(Event::Tick, at(10))),
        [Action::Fetch(uuid("polarblunk"))]
    );
}

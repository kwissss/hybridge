use super::hypixel_profile_links::{PLAYER, link_asks};
use super::lookups::{
    HYPIXEL_NO_PROFILES, HYPIXEL_POLARBLUNK, MOJANG_POLARBLUNK, POLARBLUNK_LEVEL, answered,
    answers, prefix_from, profiles, uuid,
};
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::player_directory::guild_with;
use super::player_links::{MOJANG_STEVE, directory_knows};
use super::request_causes::logged;
use super::*;

#[test]
fn responses_are_cached_until_they_expire() {
    let (mut core, now) = settled_core();
    core.handle(prefix_from(1, "!level polarblunk"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let first = core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now);
    assert_eq!(answers(&mut core, first, now), [gc(POLARBLUNK_LEVEL)]);
    let later = now + Duration::from_secs(3590);
    let second = core.handle(prefix_from(2, "!level PolarBlunk"), later);
    assert_eq!(fetches(&second), [] as [&Fetch; 0]);
    assert_eq!(answers(&mut core, second, later), [gc(POLARBLUNK_LEVEL)]);
    let last = now + Duration::from_secs(3599);
    assert_eq!(
        fetches(&core.handle(prefix_from(4, "!level PolarBlunk"), last)),
        [] as [&Fetch; 0]
    );
    // The profiles expire after an hour. The player directory keeps the name.
    let expired = now + Duration::from_secs(3600);
    assert_eq!(
        fetches(&core.handle(prefix_from(3, "!level PolarBlunk"), expired)),
        [&profiles(POLARBLUNK)]
    );
}

// Text of random characters, which a compression makes only a quarter smaller.
pub(super) fn random_text(megabytes: usize) -> String {
    const CHARACTERS: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-";
    let mut state = 1_u64;
    (0..megabytes << 20)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            char::from(CHARACTERS[(state >> 58) as usize])
        })
        .collect()
}

pub(super) fn no_profiles(padding: &str) -> String {
    format!(r#"{{"success":true,"profiles":null,"padding":"{padding}"}}"#)
}

// The answer about one player can have several megabytes.
#[test]
fn kept_answers_that_get_too_large_together_go_from_the_oldest() {
    for (label, padding, kept) in [
        ("small", random_text(1), [true, true, true]),
        ("large", random_text(8), [false, true, true]),
        (
            "large, but small when compressed",
            " ".repeat(8 << 20),
            [true, true, true],
        ),
    ] {
        let (mut core, now) = settled_core_with(Kept {
            player_names: directory_knows(&["PolarBlunk", "Steve", "Alex"]),
            ..Kept::default()
        });
        let at = |seconds| now + Duration::from_secs(seconds);
        let players = [("PolarBlunk", POLARBLUNK), ("Steve", STEVE), ("Alex", ALEX)];
        let body = no_profiles(&padding);
        for ((name, player), second) in players.into_iter().zip(0..) {
            let asked = core.handle(prefix_from(1, &format!("!level {name}")), at(second * 20));
            assert_eq!(fetches(&asked), [&profiles(player)], "{name}");
            core.handle(answered(profiles(player), 200, &body), at(second * 20));
        }
        // The newest first, because each new answer can push out another one.
        for (((name, _), kept), member) in players.into_iter().zip(kept).zip([2, 3, 4]).rev() {
            let asked = core.handle(prefix_from(member, &format!("!level {name}")), at(100));
            let shown = (
                fetches(&asked).len(),
                answers(&mut core, asked, at(100)).len(),
            );
            let expected = if kept { (0, 1) } else { (1, 0) };
            assert_eq!(shown, expected, "{label}, {name}");
        }
    }
}

#[test]
fn a_kept_discord_name_counts_for_the_size_of_the_kept_answers() {
    for (megabytes, asks_again) in [(1, false), (8, true)] {
        let (mut core, now) = settled_core_with(Kept {
            player_names: directory_knows(&["PolarBlunk", "Steve", "Alex"]),
            ..Kept::default()
        });
        let at = |seconds| now + Duration::from_secs(seconds);
        let padding = random_text(megabytes);
        assert_eq!(fetches(&link_asks(&mut core, now)), [&PLAYER]);
        let player = format!(r#"{{"success":true,"player":null,"padding":"{padding}"}}"#);
        core.handle(answered(PLAYER, 200, &player), now);
        for ((name, player), second) in [("Steve", STEVE), ("Alex", ALEX)].into_iter().zip([20, 40])
        {
            core.handle(prefix_from(1, &format!("!level {name}")), at(second));
            core.handle(
                answered(profiles(player), 200, &no_profiles(&padding)),
                at(second),
            );
        }
        let again = link_asks(&mut core, at(60));
        assert_eq!(!fetches(&again).is_empty(), asks_again, "{megabytes} MB");
    }
}

// All questions about the guild share one read for an hour, however much members look up.
#[test]
fn large_answers_about_players_do_not_push_out_the_guild_data() {
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk", "Steve", "Alex"]),
        ..Kept::default()
    });
    let at = |seconds| now + Duration::from_secs(seconds);
    let week = |core: &mut Core, now| {
        let mut asked = slash("top", 7, "t1");
        if let Event::SlashCommand(command) = &mut asked {
            command.arguments = vec!["week".into()];
        }
        core.handle(asked, now)
    };
    let guild = Fetch::Guild(BRIDGE_ACCOUNT);
    assert_eq!(fetches(&week(&mut core, now)), [&guild]);
    core.handle(answered(guild, 200, &guild_with(&[(STEVE, 500)])), now);
    let body = no_profiles(&random_text(9));
    let players = [("PolarBlunk", POLARBLUNK), ("Steve", STEVE), ("Alex", ALEX)];
    for ((name, player), second) in players.into_iter().zip([20, 40, 60]) {
        core.handle(prefix_from(1, &format!("!level {name}")), at(second));
        core.handle(answered(profiles(player), 200, &body), at(second));
    }
    let dropped = core.handle(prefix_from(2, "!level PolarBlunk"), at(100));
    assert_eq!(fetches(&dropped), [&profiles(POLARBLUNK)]);
    let again = week(&mut core, at(100));
    assert_eq!(fetches(&again), [] as [&Fetch; 0]);
}

#[test]
fn an_answer_that_is_too_large_alone_is_kept() {
    let (mut core, now) = settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    });
    let body = no_profiles(&random_text(24));
    core.handle(prefix_from(1, "!level PolarBlunk"), now);
    core.handle(answered(profiles(POLARBLUNK), 200, &body), now);
    let again = core.handle(prefix_from(2, "!level PolarBlunk"), now);
    assert_eq!(fetches(&again), [] as [&Fetch; 0]);
}

#[test]
fn lookups_of_one_player_share_one_fetch() {
    let (mut core, now) = settled_core();
    let mut actions = core.handle(prefix_from(1, "!level polarblunk"), now);
    assert_eq!(fetches(&actions), [&uuid("polarblunk")]);
    let second = core.handle(prefix_from(2, "!skills PolarBlunk"), now);
    assert_eq!(fetches(&second), [] as [&Fetch; 0]);
    actions.extend(second);
    let named = core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    assert_eq!(fetches(&named), [&profiles(POLARBLUNK)]);
    actions.extend(named);
    actions.extend(core.handle(answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK), now));
    // An answer without a number that can have a gain does not wait for the player history.
    assert_eq!(
        answers(&mut core, actions, now),
        [
            gc("PolarBlunk turned off the Skills API on Apple."),
            gc(POLARBLUNK_LEVEL),
        ]
    );
}

#[test]
fn hypixel_fetches_wait_while_the_rate_limit_is_used_up() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(prefix_from(1, "!level polarblunk"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let used_up = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(10),
    };
    core.handle(
        fetched_with_limit(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK, Some(used_up)),
        now,
    );
    // Steve's name resolves at once, because the Mojang API has its own limit.
    assert_eq!(
        fetches(&core.handle(line("Guild > [VIP] Steve [Member]: !level"), at(1))),
        [&uuid("steve")]
    );
    assert_eq!(
        without_last_seen(core.handle(answered(uuid("steve"), 200, MOJANG_STEVE), at(1))),
        []
    );
    assert_eq!(fetches(&core.handle(Event::Tick, at(9))), [] as [&Fetch; 0]);
    assert_eq!(
        fetches(&core.handle(Event::Tick, at(10))),
        [&profiles(STEVE)]
    );
}

#[test]
fn a_throttled_fetch_is_sent_again_after_the_reset() {
    let (mut core, now) = settled_core();
    core.handle(prefix_from(1, "!level polarblunk"), now);
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let throttled = RateLimit {
        remaining: 0,
        reset: Duration::from_secs(10),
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
    let reset = now + Duration::from_secs(10);
    assert_eq!(
        fetches(&core.handle(Event::Tick, reset)),
        [&profiles(POLARBLUNK)]
    );
    let answered = core.handle(
        answered(profiles(POLARBLUNK), 200, HYPIXEL_POLARBLUNK),
        reset,
    );
    assert_eq!(answers(&mut core, answered, reset), [gc(POLARBLUNK_LEVEL)]);
}

#[test]
fn a_throttle_without_a_reset_time_pauses_for_a_minute() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(prefix_from(1, "!level polarblunk"), now);
    core.handle(prefix_from(2, "!level steve"), now);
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
        fetches(&core.handle(answered(profiles(STEVE), 429, "{}"), at(10))),
        [] as [&Fetch; 0]
    );
    assert_eq!(
        fetches(&core.handle(prefix_from(3, "!level steve"), at(69))),
        [] as [&Fetch; 0]
    );
    assert_eq!(
        fetches(&core.handle(Event::Tick, at(70))),
        [&profiles(STEVE)]
    );
}

#[test]
fn fetches_in_flight_count_against_the_rate_limit() {
    let (mut core, now) = ready_core();
    core.handle(prefix_from(1, "!level polarblunk"), now);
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
    core.handle(prefix_from(2, "!level steve"), now);
    assert_eq!(
        fetches(&core.handle(answered(uuid("steve"), 200, MOJANG_STEVE), now)),
        [&profiles(STEVE)]
    );
    // The one request left is on its way, so Alex's fetch waits for its answer.
    let mojang_alex = r#"{"id":"a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0","name":"Alex"}"#;
    core.handle(prefix_from(3, "!level alex"), now);
    assert_eq!(
        fetches(&core.handle(answered(uuid("alex"), 200, mojang_alex), now)),
        [] as [&Fetch; 0]
    );
    let two_left = RateLimit {
        remaining: 2,
        reset: Duration::from_secs(200),
    };
    assert_eq!(
        fetches(&core.handle(
            fetched_with_limit(profiles(STEVE), 200, HYPIXEL_NO_PROFILES, Some(two_left)),
            now,
        )),
        [&profiles(ALEX)]
    );
}

#[test]
fn unusable_responses_are_not_cached() {
    let (mut core, now) = settled_core();
    core.handle(prefix_from(1, "!level polarblunk"), now);
    let failed = core.handle(answered(uuid("polarblunk"), 200, "not json"), now);
    assert_eq!(
        answers(&mut core, failed, now),
        [gc("The Mojang API is not available. Try again later.")]
    );
    let now = now + Duration::from_secs(6);
    assert_eq!(
        fetches(&core.handle(prefix_from(2, "!level polarblunk"), now)),
        [&uuid("polarblunk")]
    );
    core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), now);
    let failed = core.handle(
        answered(profiles(POLARBLUNK), 200, r#"{"success":false}"#),
        now,
    );
    assert_eq!(
        answers(&mut core, failed, now),
        [gc("The Hypixel API is not available. Try again later.")]
    );
    // The pause after the failed read ends.
    let now = now + Duration::from_secs(60);
    assert_eq!(
        fetches(&core.handle(prefix_from(3, "!level polarblunk"), now)),
        [&profiles(POLARBLUNK)]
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
    core.handle(prefix_from(1, "!level polarblunk"), now);
    let ten_seconds = Some(Duration::from_secs(10));
    assert_eq!(
        core.handle(mojang_throttled("polarblunk", ten_seconds), now),
        []
    );
    assert_eq!(
        fetches(&core.handle(prefix_from(2, "!level steve"), at(1))),
        [] as [&Fetch; 0]
    );
    assert_eq!(fetches(&core.handle(Event::Tick, at(9))), [] as [&Fetch; 0]);
    assert_eq!(
        fetches(&core.handle(Event::Tick, at(10))),
        [&uuid("polarblunk"), &uuid("steve")]
    );
    assert_eq!(
        without_saves(core.handle(answered(uuid("polarblunk"), 200, MOJANG_POLARBLUNK), at(10))),
        [
            logged(
                "profiles",
                HypixelKey::Application,
                Cause::Command("level", Person::Discord(NonZeroU64::new(1).unwrap()))
            ),
            Action::Fetch(profiles(POLARBLUNK)),
        ]
    );
}

#[test]
fn a_mojang_throttle_without_retry_after_pauses_for_a_minute() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(prefix_from(1, "!level polarblunk"), now);
    core.handle(mojang_throttled("polarblunk", None), now);
    assert_eq!(
        fetches(&core.handle(prefix_from(2, "!level polarblunk"), at(59))),
        [] as [&Fetch; 0]
    );
    assert_eq!(
        fetches(&core.handle(Event::Tick, at(60))),
        [&uuid("polarblunk")]
    );
}

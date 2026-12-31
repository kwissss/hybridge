// What a person hears while Hypixel limits the requests of the bridge.
use super::auto_ranks::profile;
use super::failed_reads::{UNAVAILABLE, no_answer};
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, sent, steve_in_the_guild};
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::fetches;
use super::*;

const LEVEL_OF_STEVE: &str =
    "SkyBlock level for Steve (Apple): 200 | Total XP: 20,000 | XP for level 201: 100";

pub(super) fn limited(wait: &str) -> Action {
    gc(&format!(
        "Hypixel limits the bridge right now. Try again in {wait}."
    ))
}

fn used_up(reset: Duration) -> Option<RateLimit> {
    Some(RateLimit {
        remaining: 0,
        reset,
    })
}

pub(super) fn throttled(fetch: Fetch, seconds: u64) -> Event {
    fetched_with_limit(fetch, 429, "{}", used_up(Duration::from_secs(seconds)))
}

fn level(user: u64, name: &str) -> Event {
    prefix_from(user, &format!("!level {name}"))
}

// The answer goes to officer chat.
fn officer_level(name: &str) -> Event {
    line(&format!("Officer > [VIP] Steve [Officer]: !level {name}"))
}

fn in_officer_chat(action: Action) -> Action {
    match action {
        Action::SendInGame(line) => Action::SendInGame(line.replacen("gc ", "oc ", 1)),
        action => action,
    }
}

fn steve_answers() -> Event {
    fetched(profiles(STEVE), &profile(STEVE, 20_000))
}

// Steve and PolarBlunk are known, and Hypixel has not limited the bridge yet.
fn with_one_key() -> (Core, Instant) {
    steve_in_the_guild(keys(true, false))
}

#[test]
fn a_long_limit_answers_everybody_at_once_and_a_short_one_answers_after_it() {
    for (seconds, wait) in [(10, None), (11, Some("11s")), (240, Some("4m"))] {
        let (mut core, now) = with_one_key();
        let reset = now + Duration::from_secs(seconds);
        core.handle(level(1, "Steve"), now);
        core.handle(officer_level("Steve"), now);
        let both = |answer: &dyn Fn() -> Action| [answer(), in_officer_chat(answer())];
        let paused = core.handle(throttled(profiles(STEVE), seconds), now);
        let at_once = answers(&mut core, paused, now);
        let after = core.handle(Event::Tick, reset);
        match wait {
            Some(wait) => {
                assert_eq!(at_once, both(&|| limited(wait)));
                assert_eq!(fetches(&after), Vec::<&Fetch>::new(), "{seconds}");
            }
            None => {
                assert_eq!(at_once, []);
                assert_eq!(fetches(&after), [&profiles(STEVE)]);
                let good = core.handle(steve_answers(), reset);
                let shown = answers(&mut core, good, reset);
                assert_eq!(shown, both(&|| gc(LEVEL_OF_STEVE)));
            }
        }
    }
}

#[test]
fn a_limit_without_a_reset_counts_as_a_minute() {
    let (mut core, now) = with_one_key();
    core.handle(level(1, "Steve"), now);
    let paused = core.handle(fetched_with_limit(profiles(STEVE), 429, "{}", None), now);
    assert_eq!(answers(&mut core, paused, now), [limited("1m")]);
}

#[test]
fn a_wait_past_the_end_of_the_clock_counts_as_a_minute() {
    let (mut core, now) = with_one_key();
    core.handle(level(1, "Steve"), now);
    let paused = core.handle(throttled(profiles(STEVE), u64::MAX), now);
    assert_eq!(answers(&mut core, paused, now), [limited("1m")]);
}

// Hypixel says with a good answer that it allows no more requests.
#[test]
fn a_question_during_a_long_limit_is_answered_at_once_and_one_after_it_sends_a_request() {
    let (mut core, now) = with_one_key();
    let at = |milliseconds| now + Duration::from_millis(milliseconds);
    core.handle(level(1, "Steve"), now);
    let limit = used_up(Duration::from_secs(30));
    let last = fetched_with_limit(profiles(STEVE), 200, &profile(STEVE, 20_000), limit);
    let good = core.handle(last, now);
    assert_eq!(answers(&mut core, good, now), [gc(LEVEL_OF_STEVE)]);

    let asked = core.handle(level(2, "PolarBlunk"), at(15_500));
    assert_eq!(sent(&asked), []);
    let shown = answers(&mut core, asked, at(15_500));
    assert_eq!(shown, [limited("15s")]);

    let after = core.handle(level(3, "PolarBlunk"), at(30_000));
    assert_eq!(sent(&after), [(profiles(POLARBLUNK), APPLICATION)]);
}

#[test]
fn a_question_with_a_kept_answer_or_a_request_on_its_way_waits_for_no_limit() {
    let (mut core, now) = with_one_key();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(level(1, "Steve"), now);
    core.handle(level(2, "PolarBlunk"), now);
    let paused = core.handle(throttled(profiles(POLARBLUNK), 240), now);
    assert_eq!(answers(&mut core, paused, now), [limited("4m")]);

    let asked = core.handle(level(3, "Steve"), at(10));
    assert_eq!(sent(&asked), []);
    assert_eq!(answers(&mut core, asked, at(10)), []);
    let good = core.handle(steve_answers(), at(20));
    let shown = answers(&mut core, good, at(20));
    assert_eq!(shown, [gc(LEVEL_OF_STEVE), gc(LEVEL_OF_STEVE)]);
    let kept = core.handle(officer_level("Steve"), at(30));
    let shown = answers(&mut core, kept, at(30));
    assert_eq!(shown, [in_officer_chat(gc(LEVEL_OF_STEVE))]);
}

#[test]
fn old_data_stands_in_during_a_limit() {
    let (mut core, now) = with_one_key();
    core.handle(level(1, "Steve"), now);
    core.handle(steve_answers(), now);
    let later = now + Duration::from_secs(2 * 3600);
    core.handle(level(2, "Steve"), later);
    let paused = core.handle(throttled(profiles(STEVE), 240), later);
    let shown = answers(&mut core, paused, later);
    assert_eq!(shown, [gc(&format!("{LEVEL_OF_STEVE} (2h old)"))]);
}

// The text of the failed read only says to try again later, and the limit says when.
#[test]
fn a_limit_goes_before_an_earlier_failed_read_and_starts_no_pause_of_its_own() {
    let (mut core, now) = with_one_key();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(level(1, "PolarBlunk"), now);
    let failed = core.handle(no_answer(&profiles(POLARBLUNK)), now);
    assert_eq!(answers(&mut core, failed, now), [gc(UNAVAILABLE)]);
    core.handle(level(2, "Steve"), at(10));
    let paused = core.handle(throttled(profiles(STEVE), 15), at(10));
    let shown = answers(&mut core, paused, at(10));
    assert_eq!(shown, [limited("15s")]);
    let asked = core.handle(level(3, "PolarBlunk"), at(14));
    let shown = answers(&mut core, asked, at(16));
    assert_eq!(shown, [limited("11s")]);

    let after = core.handle(level(4, "PolarBlunk"), at(25));
    assert_eq!(answers(&mut core, after, at(25)), [gc(UNAVAILABLE)]);
    let steve = core.handle(level(5, "Steve"), at(31));
    assert_eq!(sent(&steve), [(profiles(STEVE), APPLICATION)]);
}

#[test]
fn only_the_limit_of_the_key_that_a_question_uses_counts() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    core.handle(level(1, "PolarBlunk"), now);
    let paused = core.handle(throttled(profiles(POLARBLUNK), 240), now);
    assert_eq!(answers(&mut core, paused, now), [limited("4m")]);

    let later = now + Duration::from_secs(60);
    let member = core.handle(level(2, "Steve"), later);
    assert_eq!(sent(&member), [(profiles(STEVE), GUILD)]);
    // The Guild key does not read Steve, so the question uses the paused key.
    let outside = core.handle(refused(profiles(STEVE), OUTSIDE), later);
    assert_eq!(sent(&outside), []);
    let shown = answers(&mut core, outside, later);
    assert_eq!(shown, [limited("3m")]);
}

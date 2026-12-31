// The cause of a request that waits, goes again, or has several people who ask for it.
use super::auto_ranks::profile;
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, keys, steve_in_the_guild, top_week};
use super::lookups::{prefix_from, profiles};
use super::members_page::{BRIDGE_ACCOUNT, feed, fetches, list_of, listed};
use super::old_name_bridge::{Bridge, TOO_OLD, guild_of, kept};
use super::purge::stay;
use super::request_causes::{Line, admin_opens, admin_presses, lines, member};
use super::*;

const NO_MORE: RateLimit = RateLimit {
    remaining: 0,
    reset: Duration::from_secs(10),
};

fn level(user: u64, name: &str) -> Event {
    prefix_from(user, &format!("!level {name}"))
}

fn levels(key: HypixelKey, user: u64) -> [Line; 1] {
    [("profiles", key, "level", member(user))]
}

#[test]
fn a_request_that_waits_for_the_rate_limit_keeps_its_cause() {
    let (mut core, now) = steve_in_the_guild(keys(true, false));
    core.handle(level(1, "Steve"), now);
    let limit = fetched_with_limit(profiles(STEVE), 200, &profile(STEVE, 20_000), Some(NO_MORE));
    core.handle(limit, now);
    let waits = core.handle(level(2, "PolarBlunk"), now);
    assert_eq!(lines(&waits), []);
    let sent = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(lines(&sent), levels(APPLICATION, 2));
}

#[test]
fn each_try_of_a_throttled_request_gets_a_line_with_the_same_cause() {
    let (mut core, now) = steve_in_the_guild(keys(true, false));
    assert_eq!(
        lines(&core.handle(level(1, "Steve"), now)),
        levels(APPLICATION, 1)
    );
    let throttled = fetched_with_limit(profiles(STEVE), 429, "{}", Some(NO_MORE));
    assert_eq!(lines(&core.handle(throttled, now)), []);
    let again = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(lines(&again), levels(APPLICATION, 1));
}

#[test]
fn a_request_that_moves_to_the_application_key_keeps_its_cause() {
    let (mut core, now) = steve_in_the_guild(keys(true, true));
    assert_eq!(
        lines(&core.handle(level(1, "Steve"), now)),
        levels(GUILD, 1)
    );
    let moved = core.handle(refused(profiles(STEVE), OUTSIDE), now);
    assert_eq!(lines(&moved), levels(APPLICATION, 1));
}

#[test]
fn a_request_that_several_people_wait_for_names_the_first() {
    let (mut core, now) = steve_in_the_guild(keys(true, false));
    let asked = core.handle(level(1, "Steve"), now);
    assert_eq!(lines(&asked), levels(APPLICATION, 1));
    assert_eq!(lines(&core.handle(level(2, "Steve"), now)), []);
    let throttled = fetched_with_limit(profiles(STEVE), 429, "{}", Some(NO_MORE));
    core.handle(throttled, now);
    assert_eq!(lines(&core.handle(level(3, "Steve"), now)), []);
    let again = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(lines(&again), levels(APPLICATION, 1));
}

fn role_sync() -> [Line; 1] {
    [("guild", APPLICATION, "role sync", None)]
}

fn by_top_week() -> [Line; 1] {
    [("guild", APPLICATION, "top week", member(7))]
}

// The read of the guild for the role sync went out.
fn syncing() -> Bridge {
    let mut bridge = Bridge::new((settings(), kept(&[TOO_OLD], &[])));
    bridge.list_with_old_names(&["OldSteve"]);
    assert_eq!(lines(&bridge.actions), role_sync());
    bridge.forget();
    bridge
}

fn guild_answers(status: u16, limit: Option<RateLimit>) -> Event {
    fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), status, "{}", limit)
}

#[test]
fn a_failed_request_in_the_background_goes_again_with_its_cause() {
    let mut bridge = syncing();
    bridge.handle(guild_answers(502, None));
    bridge.wait(Duration::from_secs(30));
    assert_eq!(lines(&bridge.actions), role_sync());
}

// A person asks while the request is on its way, waits for its next try, or waits for the limit.
#[test]
fn a_person_who_asks_for_a_request_in_the_background_is_on_its_next_line() {
    let mut on_its_way = syncing();
    on_its_way.handle(top_week());
    assert_eq!(lines(&on_its_way.actions), []);
    on_its_way.handle(guild_answers(429, Some(NO_MORE)));
    on_its_way.wait(Duration::from_secs(10));
    assert_eq!(lines(&on_its_way.actions), by_top_week());

    let mut waits_for_a_try = syncing();
    waits_for_a_try.handle(guild_answers(502, None));
    waits_for_a_try.handle(top_week());
    assert_eq!(lines(&waits_for_a_try.actions), by_top_week());

    let mut throttled = syncing();
    throttled
        .handle(guild_answers(429, Some(NO_MORE)))
        .handle(top_week());
    assert_eq!(lines(&throttled.actions), []);
    throttled.wait(Duration::from_secs(10));
    assert_eq!(lines(&throttled.actions), by_top_week());
}

// A long limit answers the person, so only the role sync still needs the request.
#[test]
fn a_request_in_the_background_goes_on_after_a_limit_that_answered_a_person() {
    let missing = "The Hypixel API didn't answer, so the guild data is missing.";
    let mut asked_before = syncing();
    asked_before.handle(top_week());
    asked_before.handle(guild_answers(429, None));
    let mut asked_during = syncing();
    asked_during
        .handle(guild_answers(429, None))
        .handle(top_week());
    for mut bridge in [asked_before, asked_during] {
        let shown = format!("{:?}", bridge.actions);
        assert!(shown.contains(missing), "{shown}");
        bridge.forget().wait(Duration::from_secs(60));
        assert_eq!(lines(&bridge.actions), role_sync());
        // It is in the background again, so it goes again after a short failure too.
        bridge.forget().handle(guild_answers(502, None));
        bridge.wait(Duration::from_secs(30));
        assert_eq!(lines(&bridge.actions), role_sync());
    }
}

// The answer ends the request, so the next one has a cause of its own.
#[test]
fn a_request_after_the_answer_names_who_asks_then() {
    let mut bridge = syncing();
    bridge.handle(guild_of(&[BRIDGE_ACCOUNT, BOB]));
    bridge.now += Duration::from_secs(3601);
    bridge.forget().handle(top_week());
    assert_eq!(lines(&bridge.actions), by_top_week());
}

#[test]
fn a_key_check_from_the_start_that_waits_names_the_staff_member_who_opens_the_panel() {
    let (mut core, now) = ready_core();
    let started = core.handle(Event::CheckKey, now);
    assert_eq!(
        lines(&started),
        [("key_check", APPLICATION, "key check", None)]
    );
    let throttled = fetched_with_limit(Fetch::KeyCheck, 429, "{}", Some(NO_MORE));
    core.handle(throttled, now);
    assert_eq!(lines(&core.handle(admin_opens(8, "overview"), now)), []);
    let again = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(
        lines(&again),
        [("key_check", APPLICATION, "key check", member(8))]
    );
}

// The guild data is kept, and Steve left after it.
fn guild_kept() -> (Core, Instant) {
    let start = stay(Some(30), Some(10_000)).with_auto_ranks(true);
    let (mut core, now) = steve_in_the_guild(start);
    core.handle(top_week(), now);
    core.handle(guild_of(&[BRIDGE_ACCOUNT]), now);
    core.handle(line("[VIP] Steve left the guild!"), now);
    (core, now)
}

fn steve_listed() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  ", &[true]),
    ])
}

#[test]
fn the_read_after_a_missed_join_names_who_opened_the_page_that_asked_for_the_list() {
    let (mut core, now) = guild_kept();
    core.handle(admin_opens(7, "overview"), now);
    let mut opened = core.handle(admin_presses(8, "area:purge", &[]), now);
    opened.extend(core.handle(admin_presses(9, "area:auto_ranks", &[]), now));
    assert_eq!(fetches(&opened), Vec::<&Fetch>::new());
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let first = feed(&mut core, steve_listed(), later);
    assert_eq!(lines(&first), [("guild", APPLICATION, "purge", member(8))]);
    core.handle(guild_of(&[BRIDGE_ACCOUNT]), later);
    core.handle(line("[VIP] Steve left the guild!"), later);
    // The list ended the ask of member 8, so the next page has its own.
    let opened = core.handle(admin_presses(9, "area:auto_ranks", &[]), later);
    sends_over_time(&mut core, opened, later);
    let second = feed(&mut core, steve_listed(), later + Duration::from_secs(6));
    assert_eq!(
        lines(&second),
        [("guild", APPLICATION, "automatic ranks", member(9))]
    );
}

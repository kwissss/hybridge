// A failed read of the Hypixel API holds back the next one about the same data for a minute.
use serde_json::json;

use super::auto_rank_runs::logged_in;
use super::auto_ranks::{profile, rule};
use super::guild_key_refusals::{OUTSIDE, refused};
use super::guild_keys::{APPLICATION, GUILD, ONLY_MEMBERS, sent};
use super::join_requests::REQUEST;
use super::lookups::{answers, prefix_from, profiles};
use super::members_page::fetches;
use super::next_rank_promotions::{answered, check, failed};
use super::next_ranks::{asked, member_start, start};
use super::player_links::directory_knows;
use super::waitlist::open_waitlist;
use super::waitlist_level::pressed;
use super::*;

pub(super) const APPLE_ID: &str = "11111111-1111-1111-1111-111111111111";
pub(super) const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";

pub(super) fn polarblunk_has_apple() -> String {
    json!({"success": true, "profiles": [{
        "profile_id": APPLE_ID,
        "cute_name": "Apple",
        "selected": true,
        "members": { POLARBLUNK.as_str(): {} },
    }]})
    .to_string()
}

pub(super) fn no_answer(fetch: &Fetch) -> Event {
    Event::Fetched(Fetched {
        fetch: fetch.clone(),
        result: Err("the request timed out".into()),
    })
}

pub(super) fn unusable(fetch: &Fetch) -> Event {
    fetched(fetch.clone(), r#"{"success":false}"#)
}

#[test]
fn a_question_within_a_minute_of_its_failed_read_sends_no_request() {
    let apple = ProfileId::parse(APPLE_ID).unwrap();
    let ends = [
        ("an error status", failed as fn(&Fetch) -> Event),
        ("no answer", no_answer),
        ("an answer without the data", unusable),
    ];
    for (command, read) in [
        ("!level PolarBlunk", profiles(POLARBLUNK)),
        ("!commissions PolarBlunk", Fetch::Player(POLARBLUNK)),
        ("!museum PolarBlunk", Fetch::Museum(apple)),
        ("!garden PolarBlunk", Fetch::Garden(apple)),
    ] {
        for (label, fails) in ends {
            let (mut core, now) = settled_core_with(Kept {
                player_names: directory_knows(&["PolarBlunk"]),
                ..Kept::default()
            });
            let answer = |fetch: &Fetch| {
                if *fetch == read {
                    fails(fetch)
                } else {
                    fetched(fetch.clone(), &polarblunk_has_apple())
                }
            };
            for (second, sends) in [(0, true), (59, false), (60, true)] {
                let at = now + Duration::from_secs(second);
                // Each member has a cooldown of their own.
                let asks = prefix_from(second + 1, command);
                let actions = check(&mut core, asks, &answer, at);
                let row = format!("{command} after {label}, second {second}");
                assert_eq!(fetches(&actions).contains(&&read), sends, "{row}");
                let shown = answers(&mut core, actions, at);
                assert_eq!(shown, [gc(UNAVAILABLE)], "{row}");
            }
        }
    }
}

// Hypixel fails the read for !level.
pub(super) fn level_fails(core: &mut Core, player: &str, now: Instant) {
    let mut actions = core.handle(prefix_from(1, &format!("!level {player}")), now);
    let requests = sent(&actions);
    assert_eq!(requests.len(), 1, "{requests:?}");
    actions.extend(core.handle(failed(&requests[0].0), now));
    assert_eq!(answers(core, actions, now), [gc(UNAVAILABLE)]);
}

#[test]
fn every_command_shares_the_minute_after_a_failed_read_of_the_profiles() {
    let next_rank = "**Alex**'s next rank is **Elite**.\n⚠️ SkyBlock level 200 (not checked). The Hypixel API is not available. Try again later.";
    let typed = |command: &str| prefix_from(2, &format!("{command} Alex"));
    for (command, asks) in [
        ("!skills", typed as fn(&str) -> Event),
        ("!nucleus", typed),
        ("!museum", typed),
        ("!garden", typed),
        ("!nw", typed),
        ("/nextrank", |_| asked("Alex")),
    ] {
        let rules = vec![member_start(), rule("Elite", None, None, Some(200))];
        let (mut core, now, _) = logged_in(start(rules));
        level_fails(&mut core, "Alex", now);
        for (second, sends) in [(50, false), (60, true)] {
            let at = now + Duration::from_secs(second);
            let actions = check(&mut core, asks(command), &failed, at);
            let row = format!("{command}, second {second}");
            let read = fetches(&actions).contains(&&profiles(ALEX));
            assert_eq!(read, sends, "{row}");
            if command == "/nextrank" {
                assert_eq!(answered(&actions), next_rank, "{row}");
            } else {
                let shown = answers(&mut core, actions, at);
                assert_eq!(shown, [gc(UNAVAILABLE)], "{row}");
            }
        }
    }
}

// Steve is linked, and the guild asks for level 200. No member list came yet, so the bridge asks
// about him with the Guild key when it has one.
pub(super) fn guild_from_level_200(application: bool, guild_key: bool) -> (Core, Instant) {
    let (settings, kept) = open_waitlist();
    let settings = settings
        .with_auto_accept(true)
        .with_min_level(200)
        .with_lookups(application)
        .with_guild_key(guild_key);
    ready_core_with((settings, kept))
}

#[test]
fn a_join_request_asks_within_the_minute_after_a_failed_read() {
    let (mut core, now) = guild_from_level_200(true, true);
    level_fails(&mut core, "Steve", now);
    let later = now + Duration::from_secs(10);
    let requested = core.handle(line(REQUEST), later);
    assert_eq!(sent(&requested), [(profiles(STEVE), GUILD)]);
    // A question that comes meanwhile waits for the same answer.
    let mut level = core.handle(prefix_from(2, "!level Steve"), later);
    assert_eq!(sent(&level), []);
    // The key that reads Steve asks next.
    let outside = core.handle(refused(profiles(STEVE), OUTSIDE), later);
    assert_eq!(sent(&outside), [(profiles(STEVE), APPLICATION)]);
    level.extend(core.handle(fetched(profiles(STEVE), &profile(STEVE, 20_000)), later));
    let shown = "SkyBlock level for Steve (Apple): 200 | Total XP: 20,000 | XP for level 201: 100";
    let accept = Action::SendInGame(format!("g accept {STEVE}"));
    assert_eq!(answers(&mut core, level, later), [gc(shown), accept]);
    // The good answer ends the minute.
    let end = now + Duration::from_secs(20);
    let level = core.handle(prefix_from(3, "!level Steve"), end);
    assert_eq!(sent(&level), []);
    assert_eq!(answers(&mut core, level, end), [gc(shown)]);
}

#[test]
fn a_join_request_that_no_key_reads_says_so_within_the_minute_after_a_failed_read() {
    let (mut core, now) = guild_from_level_200(false, true);
    level_fails(&mut core, "Steve", now);
    let requested = core.handle(line(REQUEST), now);
    assert_eq!(sent(&requested), [(profiles(STEVE), GUILD)]);
    let outside = core.handle(refused(profiles(STEVE), OUTSIDE), now);
    assert_eq!(sent(&outside), []);
    let shown = format!("{outside:?}");
    let level = format!("SkyBlock level 200 (not checked). {ONLY_MEMBERS}");
    assert!(shown.contains(&level), "{shown}");
}

#[test]
fn a_press_on_join_asks_within_the_minute_after_a_failed_read() {
    let (mut core, now) = guild_from_level_200(true, false);
    level_fails(&mut core, "Steve", now);
    let pressed = core.handle(pressed(8, "b1"), now + Duration::from_secs(10));
    assert_eq!(sent(&pressed), [(profiles(STEVE), APPLICATION)]);
}

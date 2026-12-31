// !commissions shows how many commissions a player did. The Hypixel answers are written by hand.
use super::guild_key_refusals::{INVALID, refused};
use super::hypixel_profile_links::link_asks;
use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::player_links::directory_knows;
use super::rejected_keys::API_KEY_REFUSED;
use super::*;

const POLARBLUNKS: Fetch = Fetch::Player(POLARBLUNK);
const UNAVAILABLE: &str = "The Hypixel API is not available. Try again later.";
const HOUR: Duration = Duration::from_secs(3600);

pub(super) fn did(count: u64) -> String {
    format!(
        r#"{{"success":true,"player":{{"achievements":{{"skyblock_hard_working_miner":{count}}}}}}}"#
    )
}

fn knows_both() -> Kept {
    Kept {
        player_names: directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    }
}

fn asks(user: u64) -> Event {
    prefix_from(user, "!commissions PolarBlunk")
}

#[test]
fn each_answer_shows_in_the_game_and_in_the_bridge_channel() {
    for (label, body, game, bridge) in [
        (
            "a count",
            did(2340),
            "PolarBlunk has done 2,340 mining commissions.",
            "**PolarBlunk** has done **2,340** mining commissions.",
        ),
        (
            "one",
            did(1),
            "PolarBlunk has done 1 mining commission.",
            "**PolarBlunk** has done **1** mining commission.",
        ),
        (
            "without the field",
            r#"{"success":true,"player":{"achievements":{}}}"#.into(),
            "PolarBlunk has done no mining commissions.",
            "PolarBlunk has done no mining commissions.",
        ),
        (
            "never on Hypixel",
            r#"{"success":true,"player":null}"#.into(),
            "PolarBlunk has done no mining commissions.",
            "PolarBlunk has done no mining commissions.",
        ),
    ] {
        for command in ["!commissions PolarBlunk", "!comms PolarBlunk"] {
            for question in from_both(command) {
                let (mut core, now) = settled_core_with(knows_both());
                let mut actions = core.handle(question, now);
                actions.extend(core.handle(fetched(POLARBLUNKS, &body), now));
                let shown = told(shown_over_time(&mut core, actions, now));
                assert_eq!(shown, (format!("gc {game}"), bridge.into()), "{label}");
            }
        }
    }
}

#[test]
fn an_answer_counts_for_an_hour_and_says_how_old_it_is() {
    let line = "PolarBlunk has done 2,340 mining commissions.";
    let post = "**PolarBlunk** has done **2,340** mining commissions.";
    let old = "\n-# Updated <t:1700000003:R>.";
    for (later, age) in [
        (Duration::from_secs(60), ""),
        (HOUR - Duration::from_secs(1), old),
    ] {
        let (mut core, now) = settled_core_with(knows_both());
        assert_eq!(fetches(&core.handle(asks(7), now)), [&POLARBLUNKS]);
        core.handle(fetched(POLARBLUNKS, &did(2340)), now);
        let actions = core.handle(asks(8), now + later);
        assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
        let shown = told(shown_over_time(&mut core, actions, now + later));
        assert_eq!(shown, (format!("gc {line}"), format!("{post}{age}")));
        let end = core.handle(asks(9), now + HOUR);
        assert_eq!(fetches(&end), [&POLARBLUNKS]);
    }
}

#[test]
fn a_failed_answer_counts_for_a_minute() {
    for (label, answer, text) in [
        ("an outage", answered(POLARBLUNKS, 502, ""), UNAVAILABLE),
        (
            "a refused key",
            refused(POLARBLUNKS, INVALID),
            API_KEY_REFUSED,
        ),
        (
            "a failure with status 200",
            fetched(POLARBLUNKS, r#"{"success":false,"player":null}"#),
            UNAVAILABLE,
        ),
        (
            "an answer without the player",
            fetched(POLARBLUNKS, r#"{"success":true}"#),
            UNAVAILABLE,
        ),
    ] {
        let (mut core, now) = settled_core_with(knows_both());
        let mut actions = core.handle(asks(7), now);
        actions.extend(core.handle(answer, now));
        assert_eq!(answers(&mut core, actions, now), [gc(text)], "{label}");
        let at = |second| now + Duration::from_secs(second);
        let actions = core.handle(asks(8), at(59));
        assert_eq!(fetches(&actions), [] as [&Fetch; 0], "{label}");
        assert_eq!(answers(&mut core, actions, at(59)), [gc(text)], "{label}");
        if text == UNAVAILABLE {
            let actions = core.handle(asks(9), at(60));
            assert_eq!(fetches(&actions), [&POLARBLUNKS], "{label}");
        }
    }
}

// /link reads the same data of the player, and no failure of !commissions stops it.
#[test]
fn an_answer_that_link_reads_ends_the_minute_of_a_failed_one() {
    let (mut core, now) = settled_core_with(knows_both());
    let at = |second| now + Duration::from_secs(second);
    core.handle(asks(8), now);
    let failed = core.handle(answered(POLARBLUNKS, 502, ""), now);
    assert_eq!(answers(&mut core, failed, now), [gc(UNAVAILABLE)]);
    assert_eq!(fetches(&link_asks(&mut core, at(10))), [&POLARBLUNKS]);
    core.handle(fetched(POLARBLUNKS, &did(2340)), at(10));
    let actions = core.handle(asks(9), at(20));
    assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
    let line = gc("PolarBlunk has done 2,340 mining commissions.");
    assert_eq!(answers(&mut core, actions, at(20)), [line]);
}

#[test]
fn a_question_without_a_key_says_what_is_missing() {
    for question in from_both("!commissions PolarBlunk") {
        let start = settings().with_lookups(false);
        let (mut core, now) = settled_core_with((start, knows_both()));
        let actions = core.handle(question, now);
        assert_eq!(fetches(&actions), [] as [&Fetch; 0]);
        assert_eq!(
            answers(&mut core, actions, now),
            [gc(
                "Lookups need a Hypixel key. The person who hosts the bridge can set one."
            )]
        );
    }
}

#[test]
fn a_question_without_a_player_is_about_the_member_who_asks() {
    let linked = Kept {
        links: vec![super::player_links::link(7, "PolarBlunk")],
        ..knows_both()
    };
    let (mut core, now) = settled_core_with(linked);
    let from_steve = core.handle(line("Guild > [VIP] Steve [Member]: !commissions"), now);
    assert_eq!(fetches(&from_steve), [&Fetch::Player(STEVE)]);
    let from_member = core.handle(prefix_from(7, "!commissions"), now);
    assert_eq!(fetches(&from_member), [&POLARBLUNKS]);
}

// Both read the same data of the player, and the last logout is never taken from a kept answer.
#[test]
fn a_question_during_a_read_of_seen_shares_its_request() {
    let (mut core, now) = settled_core_with(knows_both());
    core.handle(prefix_from(7, "!seen PolarBlunk"), now);
    let status = Fetch::OnlineStatus(POLARBLUNK);
    let mut actions = core.handle(fetched(status, super::seen::OFFLINE), now);
    actions.extend(core.handle(asks(8), now));
    assert_eq!(fetches(&actions), [&POLARBLUNKS]);
    let body = r#"{"success":true,"player":{"lastLogout":1699919353123,"achievements":{"skyblock_hard_working_miner":5}}}"#;
    actions.extend(core.handle(fetched(POLARBLUNKS, body), now));
    let logout = "PolarBlunk was last logged out 22h 24m ago on 2023-11-13 23:49 UTC";
    assert_eq!(
        answers(&mut core, actions, now + Duration::from_secs(1)),
        [gc(logout), gc("PolarBlunk has done 5 mining commissions.")]
    );
    let again = core.handle(asks(9), now + Duration::from_secs(60));
    assert_eq!(fetches(&again), [] as [&Fetch; 0]);
}

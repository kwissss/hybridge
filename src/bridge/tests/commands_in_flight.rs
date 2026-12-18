use super::auto_accept::accept_audit;
use super::auto_links::{MOJANG_POLARBLUNK, link};
use super::bans::{ban, banned_kick_audit, steve};
use super::join_requests::{JOINED, polarblunk_request};
use super::members_page::four_members;
use super::moderation::KICKED;
use super::panel::click;
use super::purge::{LONG_AGO, listed_without_key, seen, stay};
use super::purge_kicks::{ALEX_KICKED, kick_audit};
use super::*;

const POLARBLUNK_JOINED: &str = "[MVP+] PolarBlunk joined the guild!";

// A purge kick of Alex, the kick of Steve, who is banned and joined, and the auto-accept of
// PolarBlunk go out one after another.
fn three_in_flight() -> (Core, Instant) {
    let (mut core, now) = listed_without_key(
        (
            Settings {
                stay: stay(Some(30), None),
                auto_accept: true,
                ..settings()
            },
            Kept {
                last_seen: vec![seen("a1", "Alex", LONG_AGO)],
                bans: vec![ban("griefing", None)],
                links: vec![link(9, "PolarBlunk")],
                ..Kept::default()
            },
        ),
        four_members(),
    );
    core.handle(click("purge:review", &[], "b1"), now);
    let mut actions = core.handle(click("purge:kick", &[], "b2"), now);
    core.handle(line(JOINED), now);
    actions.extend(core.handle(steve(), now));
    core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK);
    actions.extend(core.handle(mojang, now));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            Action::SendInGame("g kick Alex Did not meet the stay conditions".into()),
            Action::SendInGame("g kick Steve griefing".into()),
            Action::SendInGame("g accept PolarBlunk".into()),
        ]
    );
    (core, now + Duration::from_secs(5))
}

#[test]
fn each_answer_goes_to_its_command_in_the_order_they_went_out() {
    let unknown = "Can't find a player by the name of 'NoSuchPlayer123'";
    // A rejection names no command, so it answers the oldest one.
    let cases = [
        ("the kick", ALEX_KICKED, GREEN),
        ("captured: unknown player", unknown, RED),
    ];
    for (label, first, color) in cases {
        let (mut core, now) = three_in_flight();
        let accepted = accept_audit(
            "PolarBlunk",
            "Linked to <@9>, and not banned.",
            POLARBLUNK_JOINED,
            GREEN,
        );
        let answers = [
            (first, kick_audit("Alex", first, color)),
            (KICKED, banned_kick_audit(KICKED, GREEN)),
            (POLARBLUNK_JOINED, accepted),
        ];
        for (answer, audit) in answers {
            let actions = core.handle(line(answer), now);
            assert!(actions.contains(&audit), "{label}, {answer}: {actions:?}");
        }
    }
}

#[test]
fn each_command_without_an_answer_hears_so_once_its_ten_seconds_end() {
    let (mut core, now) = three_in_flight();
    let no_answer = "Hypixel did not answer.";
    let actions = core.handle(Event::Tick, now + Duration::from_secs(10));
    for audit in [
        kick_audit("Alex", no_answer, YELLOW),
        banned_kick_audit(no_answer, YELLOW),
        accept_audit(
            "PolarBlunk",
            "Linked to <@9>, and not banned.",
            no_answer,
            YELLOW,
        ),
    ] {
        assert!(actions.contains(&audit), "{audit:?}: {actions:?}");
    }
}

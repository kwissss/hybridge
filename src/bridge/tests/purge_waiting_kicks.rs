// What takes back a kick of the purge that waits in the send queue.

use super::account_leaves::KICKED;
use super::chat_uuids::line_from;
use super::members_page::{feed, list_of, listed};
use super::motd::after;
use super::panel::{panel_of, panel_press, text};
use super::purge::{LONG_AGO, admin_opens, buttons, listed_without_key, stay};
use super::purge_kicks::{ALEX_KICKED, kick_audit};
use super::purge_rechecks::summary;
use super::purge_spare::kicks;
use super::*;

const BOB_KICK: &str = "g kick b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0 Did not meet the stay conditions";
const CARL_KICK: &str = "g kick ca410000ca410000ca410000ca410000 Did not meet the stay conditions";
const BOB_JOINED: &str = "Guild > Bob joined.";

pub(super) const DISCONNECTED: &str = "Stopped, because the bridge disconnected from Hypixel.";

// Bob's dot tells whether he is online.
fn member_list(bob: bool) -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  Carl ●  ", &[false, bob, false]),
    ])
}

// Hypixel confirmed Alex's kick, so Bob's kick is in the queue and goes out with the next tick.
// Carl's kick is next, unless the admin spared him. Officers are protected.
fn bob_waits(carl_too: bool) -> (Core, Instant) {
    let settings = stay(Some(30), None).with_protected_ranks(vec!["Officer".into()]);
    let seen = seen_members(&[
        (ALEX, "Alex", LONG_AGO),
        (BOB, "Bob", LONG_AGO),
        (CARL, "Carl", LONG_AGO),
    ]);
    let (mut core, now) = listed_without_key((settings, seen), member_list(false));
    core.handle(panel_press("purge:review", &[], "b1"), now);
    if !carl_too {
        core.handle(panel_press("purge:spare:1", &[CARL.as_str()], "b2"), now);
    }
    let count = if carl_too { "3" } else { "2" };
    core.handle(panel_press("purge:kick_count", &[count], "b3"), now);
    let kicked = core.handle(line(ALEX_KICKED), now);
    assert_eq!(kicks(&kicked), Vec::<&str>::new());
    (core, now)
}

// The actions of the events and of the ticks in the 5 seconds after them.
fn all_after(core: &mut Core, events: Vec<Event>, now: Instant) -> Vec<Action> {
    let mut actions = feed(core, events, now);
    for second in 1..=5 {
        actions.extend(core.handle(Event::Tick, after(now, second)));
    }
    actions
}

// Neither the kick nor an audit entry about it. A save of the departures holds Alex's kick.
fn assert_no_bob(actions: Vec<Action>, label: &str) {
    let of_bobs_kick = |action: &&Action| {
        let text = format!("{action:?}");
        text.contains("Did not meet the stay conditions")
            && (text.contains("Bob") || text.contains(BOB.as_str()))
    };
    let actions = without_saves(actions);
    assert_eq!(actions.iter().find(of_bobs_kick), None, "{label}");
}

#[test]
fn a_waiting_kick_goes_out_when_nothing_changes() {
    let (mut core, now) = bob_waits(true);
    let sent = all_after(&mut core, vec![], now);
    assert_eq!(kicks(&sent), [BOB_KICK]);
}

#[test]
fn a_member_who_would_not_be_listed_now_loses_their_waiting_kick() {
    for carl_too in [true, false] {
        for (label, events) in [
            ("logged in", vec![line(BOB_JOINED)]),
            (
                "logged in and out",
                vec![line(BOB_JOINED), line("Guild > Bob left.")],
            ),
            (
                "wrote in guild chat",
                vec![line_from(BOB, "Guild > Bob: hi")],
            ),
            (
                "protected rank",
                vec![line("Bob was promoted from Member to Officer")],
            ),
            ("left", vec![line("Bob left the guild!")]),
            (
                "kicked by an officer",
                vec![line("Bob was kicked from the guild by [VIP] Steve!")],
            ),
        ] {
            let (mut core, now) = bob_waits(carl_too);
            let actions = all_after(&mut core, events, now);
            let mut end = after(now, 6);
            if carl_too {
                assert_eq!(kicks(&actions), [CARL_KICK], "{label}");
                core.handle(
                    line("Carl was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!"),
                    end,
                );
                end = after(now, 7);
            } else {
                assert_eq!(kicks(&actions), Vec::<&str>::new(), "{label}");
            }
            assert_no_bob(actions, label);
            let count = if carl_too { "2 of 3" } else { "1 of 2" };
            assert_eq!(
                summary(&mut core, end),
                format!("Kicked {count} members.\n-# No longer on the list: Bob."),
                "{label}"
            );
        }
    }
}

// Hypixel refuses the kick for speed, so it waits for its second try.
#[test]
fn a_kick_refused_for_speed_is_taken_back_before_its_second_try() {
    let expected = "Kicked 1 of 2 members.\n-# No longer on the list: Bob.";
    for (label, events, end) in [
        (
            "login after the refusal",
            vec![line(TOO_FAST), line(BOB_JOINED)],
            expected,
        ),
        (
            "login before the refusal",
            vec![line(BOB_JOINED), line(TOO_FAST)],
            expected,
        ),
        (
            "stop after the refusal",
            vec![line(TOO_FAST), panel_press("purge:stop", &[], "b4")],
            "Stopped. Kicked 1 of 2 members.",
        ),
        (
            "stop before the refusal",
            vec![panel_press("purge:stop", &[], "b4"), line(TOO_FAST)],
            "Stopped. Kicked 1 of 2 members.",
        ),
    ] {
        let (mut core, now) = bob_waits(false);
        let sent = after(now, 1);
        assert_eq!(kicks(&core.handle(Event::Tick, sent)), [BOB_KICK]);
        let actions = all_after(&mut core, events, sent);
        assert_no_bob(actions, label);
        assert_eq!(summary(&mut core, after(now, 7)), end, "{label}");
    }
    let (mut core, now) = bob_waits(false);
    let sent = after(now, 1);
    core.handle(Event::Tick, sent);
    let again = all_after(&mut core, vec![line(TOO_FAST)], sent);
    assert_eq!(kicks(&again), [BOB_KICK]);
}

#[test]
fn a_disconnect_while_a_kick_waits_stops_the_run() {
    for carl_too in [true, false] {
        for bob_online in [true, false] {
            let label = format!("Carl too: {carl_too}, Bob online: {bob_online}");
            let (mut core, now) = bob_waits(carl_too);
            let mut actions = core.handle(Event::Disconnected(Side::Minecraft), now);
            let back = after(now, 3);
            actions.extend(core.handle(Event::Connected(Side::Minecraft), back));
            actions.extend(core.handle(Event::Tick, after(back, 1)));
            actions.extend(core.handle(Event::Tick, after(back, 2)));
            assert!(
                actions.contains(&Action::SendInGame("g members".into())),
                "{label}"
            );
            let list = after(back, 3);
            actions.extend(all_after(&mut core, member_list(bob_online), list));
            assert_eq!(kicks(&actions), Vec::<&str>::new(), "{label}");
            assert_no_bob(actions, &label);
            let count = if carl_too { 3 } else { 2 };
            assert_eq!(
                summary(&mut core, after(list, 6)),
                format!("{DISCONNECTED} Kicked 1 of {count} members."),
                "{label}"
            );
        }
    }
}

#[test]
fn a_waiting_kick_stops_the_run_when_the_bridge_can_not_judge_its_member() {
    let off = || panel_press("text:purge.last_seen_days", &["off"], "b5");
    let unchecked = "Stopped, because the stay conditions can't be checked now.";
    for carl_too in [true, false] {
        for (label, event, why) in [
            ("conditions off", off(), unchecked),
            ("account kicked", line(KICKED), unchecked),
        ] {
            let (mut core, now) = bob_waits(carl_too);
            let actions = all_after(&mut core, vec![event], now);
            assert_eq!(kicks(&actions), Vec::<&str>::new(), "{label}");
            assert_no_bob(actions, label);
            let count = if carl_too { 3 } else { 2 };
            assert_eq!(
                summary(&mut core, after(now, 6)),
                format!("{why} Kicked 1 of {count} members."),
                "{label}"
            );
        }
    }
}

#[test]
fn stop_takes_back_the_kick_that_waits() {
    for carl_too in [true, false] {
        let (mut core, now) = bob_waits(carl_too);
        let stopped = core.handle(panel_press("purge:stop", &[], "b4"), now);
        let count = if carl_too { 3 } else { 2 };
        assert!(
            text(panel_of(&stopped)).ends_with(&format!("\nStopped. Kicked 1 of {count} members.")),
            "{stopped:?}"
        );
        assert_eq!(
            buttons(panel_of(&stopped)),
            [("Back", "cfg:900:purge:done", Style::Secondary)]
        );
        let actions = all_after(&mut core, vec![], now);
        assert_eq!(kicks(&actions), Vec::<&str>::new());
        assert_no_bob(actions, "stop");
    }
}

#[test]
fn a_login_after_the_kick_went_out_changes_nothing() {
    let (mut core, now) = bob_waits(false);
    let sent = after(now, 1);
    assert_eq!(kicks(&core.handle(Event::Tick, sent)), [BOB_KICK]);
    core.handle(line(BOB_JOINED), sent);
    assert_eq!(summary(&mut core, sent), "Kicking **Bob**… 1 of 2 done.");
    let kicked = "Bob was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!";
    let answered = core.handle(line(kicked), sent);
    assert!(
        answered.contains(&kick_audit("Bob", kicked, GREEN, 11)),
        "{answered:?}"
    );
    assert_eq!(summary(&mut core, sent), "Kicked 2 of 2 members.");
}

// The kick can have run, so no text says that Bob is still in the guild.
#[test]
fn a_disconnect_after_the_kick_went_out_ends_it_without_an_answer() {
    let (mut core, now) = bob_waits(false);
    let sent = after(now, 1);
    assert_eq!(kicks(&core.handle(Event::Tick, sent)), [BOB_KICK]);
    let lost = core.handle(Event::Disconnected(Side::Minecraft), sent);
    let audit = kick_audit("Bob", "Hypixel did not answer.", YELLOW, 11);
    assert!(lost.contains(&audit), "{lost:?}");
    assert_eq!(
        summary(&mut core, sent),
        "Kicked 1 of 2 members.\n-# Hypixel didn't confirm the kick of Bob."
    );
}

// An idle panel closes, and its purge ends after the kick that waits.
#[test]
fn a_kick_that_waits_when_the_panel_closes_is_still_judged_again() {
    for (events, sent, end) in [
        (vec![], vec![BOB_KICK], None),
        (
            vec![line(BOB_JOINED)],
            vec![],
            Some(
                "Stopped, because the panel closed. Kicked 0 of 3 members.\n\
                 -# Hypixel didn't confirm the kick of Alex.\n-# No longer on the list: Bob.",
            ),
        ),
    ] {
        let settings = stay(Some(30), None);
        let seen = seen_members(&[
            (ALEX, "Alex", LONG_AGO),
            (BOB, "Bob", LONG_AGO),
            (CARL, "Carl", LONG_AGO),
        ]);
        let (mut core, now) = listed_without_key((settings, seen), member_list(false));
        core.handle(panel_press("purge:review", &[], "b1"), now);
        core.handle(panel_press("purge:kick_count", &["3"], "b2"), now);
        // The first tick after 10 minutes gives up on Alex's kick, sends another line, and closes
        // the panel, so Bob's kick waits.
        let closed = after(now, 600);
        core.handle(discord("Alice", "hi"), closed);
        let actions = all_after(&mut core, events, closed);
        assert_eq!(kicks(&actions), sent);
        if let Some(end) = end {
            let opened = admin_opens(&mut core, after(closed, 6));
            assert!(text(panel_of(&opened)).ends_with(end), "{opened:?}");
        }
    }
}

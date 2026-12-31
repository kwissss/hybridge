// The purge judges each member again right before their kick.

use super::members_page::{BRIDGE_ACCOUNT, feed, four_members, list_of, listed};
use super::panel::{panel_of, panel_press, text};
use super::player_directory::{MOJANG_BOB, guild_with};
use super::purge::{LONG_AGO, admin_opens, listed_without_key, stay};
use super::purge_kicks::{ALEX_KICKED, reviewed};
use super::purge_spare::kicks;
use super::*;

pub(super) fn summary(core: &mut Core, now: Instant) -> String {
    let page = core.handle(panel_press("area:purge", &[], "b9"), now);
    let shown = text(panel_of(&page));
    let (_, summary) = shown.split_once("3 more days.\n").expect("a summary");
    summary.into()
}

// The admin starts the kicks of Alex and Bob, and the events come before the start or while Alex's
// kick runs. The result is what the bridge sent after Alex's kick, and the summary.
fn alex_is_kicked(
    (mut core, now): (Core, Instant),
    events: Vec<Event>,
    before_the_start: bool,
) -> (Vec<Action>, String) {
    let (early, late) = match before_the_start {
        true => (events, vec![]),
        false => (vec![], events),
    };
    feed(&mut core, early, now);
    let started = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    let sent = sends_over_time(&mut core, started, now);
    let alex = format!("g kick {ALEX} Did not meet the stay conditions");
    assert_eq!(kicks(&sent), [alex]);
    let later = now + Duration::from_secs(6);
    feed(&mut core, late, later);
    let kicked = core.handle(line(ALEX_KICKED), later);
    let sent = sends_over_time(&mut core, kicked, later);
    (sent, summary(&mut core, later))
}

#[test]
fn a_member_who_would_not_be_listed_now_is_not_kicked() {
    let officers_are_safe = || {
        let settings = stay(Some(30), None).with_protected_ranks(vec!["Officer".into()]);
        let seen = seen_members(&[(ALEX, "Alex", LONG_AGO), (BOB, "Bob", LONG_AGO)]);
        let (mut core, now) = listed_without_key((settings, seen), four_members());
        core.handle(panel_press("purge:review", &[], "b1"), now);
        (core, now)
    };
    for (label, lines) in [
        ("logged in", vec!["Guild > Bob joined."]),
        (
            "logged in and out",
            vec!["Guild > Bob joined.", "Guild > Bob left."],
        ),
        (
            "protected rank",
            vec!["Bob was promoted from Member to Officer"],
        ),
        ("left", vec!["Bob left the guild!"]),
        (
            "no known rank",
            vec!["Bob left the guild!", "Bob joined the guild!"],
        ),
    ] {
        for before_the_start in [true, false] {
            let events = lines.iter().map(|text| line(text)).collect();
            let (sent, summary) = alex_is_kicked(officers_are_safe(), events, before_the_start);
            assert_eq!(kicks(&sent), Vec::<&str>::new(), "{label}");
            assert_eq!(
                summary, "Kicked 1 of 2 members.\n-# No longer on the list: Bob.",
                "{label}"
            );
        }
    }
}

const GUILD_UNKNOWN: &str =
    "Stopped, because Hybridge doesn't know which guild the bridge account is in.";

// Bob could have logged in during the disconnect, which only a new member list shows.
#[test]
fn no_kick_starts_between_a_reconnect_and_the_member_list() {
    let (mut core, now) = reviewed();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let back = now + Duration::from_secs(120);
    let mut actions = core.handle(Event::Connected(Side::Minecraft), back);
    actions.extend(core.handle(panel_press("purge:kick_count", &["2"], "b2"), back));
    let sent = sends_over_time(&mut core, actions, back);
    assert_eq!(kicks(&sent), Vec::<&str>::new());
    let expected = format!("{GUILD_UNKNOWN} Kicked 0 of 2 members.");
    assert_eq!(summary(&mut core, back), expected);
}

// The bridge is connected again when it gives up on the answer to Alex's kick.
#[test]
fn a_purge_does_not_go_on_after_a_short_disconnect() {
    let (mut core, now) = reviewed();
    let after = |seconds| now + Duration::from_secs(seconds);
    let started = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    sends_over_time(&mut core, started, now);
    core.handle(Event::Disconnected(Side::Minecraft), after(6));
    let mut sent = core.handle(Event::Connected(Side::Minecraft), after(7));
    for second in 8..=30 {
        sent.extend(core.handle(Event::Tick, after(second)));
    }
    assert_eq!(kicks(&sends(sent)), Vec::<&str>::new());
    let shown = summary(&mut core, after(30));
    assert!(shown.starts_with(GUILD_UNKNOWN), "{shown}");
}

#[test]
fn a_purge_whose_only_member_logged_in_ends_at_once() {
    let (mut core, now) = reviewed();
    core.handle(panel_press("purge:spare:1", &[ALEX.as_str()], "b2"), now);
    core.handle(line("Guild > Bob joined."), now);
    let started = core.handle(panel_press("purge:kick_count", &["1"], "b3"), now);
    assert!(
        text(panel_of(&started)).ends_with("Kicked 0 of 1 member.\n-# No longer on the list: Bob."),
        "{started:?}"
    );
    let sent = sends_over_time(&mut core, started, now);
    assert_eq!(kicks(&sent), Vec::<&str>::new());
}

// The settings at the time of the kick count, not those of the review.
#[test]
fn a_changed_condition_counts_for_the_kicks_that_wait() {
    let changes = [
        (
            "5000",
            "Kicked 1 of 2 members.\n-# No longer on the list: Bob.",
        ),
        (
            "off",
            "Stopped, because the stay conditions can't be checked now. Kicked 1 of 2 members.",
        ),
    ];
    for (days, expected) in changes {
        let change = panel_press("text:purge.last_seen_days", &[days], "b5");
        let (sent, summary) = alex_is_kicked(reviewed(), vec![change], false);
        assert_eq!(kicks(&sent), Vec::<&str>::new(), "{days}");
        assert_eq!(summary, expected, "{days}");
    }
}

// Alex has 400 guild experience and Bob 500, and the condition asks for 20,000.
fn reviewed_by_experience() -> (Core, Instant) {
    let seen = seen_members(&[(ALEX, "Alex", LONG_AGO)]);
    let (mut core, now) = ready_core_with((stay(None, Some(20_000)), seen));
    let opened = admin_opens(&mut core, now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    feed(&mut core, list, later);
    core.handle(fetched(Fetch::UuidOfName("bob".into()), MOJANG_BOB), later);
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (ALEX, 400), (BOB, 500)]);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    all_permissions(&mut core, later);
    let settled = guild_info_answered(&mut core, later);
    core.handle(panel_press("purge:review", &[], "b1"), settled);
    (core, settled)
}

#[test]
fn a_login_does_not_spare_a_member_with_too_little_guild_experience() {
    for before_the_start in [true, false] {
        let login = vec![line("Guild > Bob joined.")];
        let (sent, _) = alex_is_kicked(reviewed_by_experience(), login, before_the_start);
        let bob = format!("g kick {BOB} Did not meet the stay conditions");
        assert_eq!(kicks(&sent), [bob]);
    }
}

// Another page read the guild again an hour after the review, and the Hypixel API did not answer.
#[test]
fn the_kicks_stop_when_the_guild_data_is_old() {
    let (mut core, now) = reviewed_by_experience();
    let later = now + Duration::from_secs(3_601);
    admin_opens(&mut core, later);
    core.handle(panel_press("purge:review", &[], "b1"), later);
    let failed = fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None);
    let (sent, summary) = alex_is_kicked((core, later), vec![failed], false);
    assert_eq!(kicks(&sent), Vec::<&str>::new());
    assert_eq!(
        summary,
        "Stopped, because the stay conditions can't be checked now. Kicked 1 of 2 members."
    );
}

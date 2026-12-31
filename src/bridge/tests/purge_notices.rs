use super::inactivity::member_slash;
use super::members_page::four_members;
use super::panel::{panel_of, panel_press, text};
use super::player_links::link;
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::purge_kicks::ALEX_KICKED;
use super::*;

// The admin reviews the list of Alex and Bob, and Bob has a linked account.
fn reviewed() -> (Core, Instant) {
    let kept = Kept {
        links: vec![link(8, "Bob")],
        ..seen_members(&[(ALEX, "Alex", LONG_AGO), (BOB, "Bob", LONG_AGO)])
    };
    let (mut core, now) = listed_without_key((stay(Some(30), None), kept), four_members());
    core.handle(panel_press("purge:review", &[], "b1"), now);
    (core, now)
}

fn bob_types(core: &mut Core, command: &str, arguments: &[&str], now: Instant) -> Vec<Action> {
    let Event::SlashCommand(slash) = member_slash(command, arguments) else {
        panic!("a slash command");
    };
    let user = NonZeroU64::new(8).unwrap();
    core.handle(Event::SlashCommand(SlashCommand { user, ..slash }), now)
}

fn sets_a_notice(core: &mut Core, now: Instant) {
    let set = bob_types(core, "inactivity", &["2 weeks", ""], now);
    let saved = |action: &Action| matches!(action, Action::Save(Part::InactivityNotices(n)) if n.len() == 1);
    assert!(set.iter().any(saved), "{set:?}");
}

fn comes_back(core: &mut Core, now: Instant) {
    sets_a_notice(core, now);
    let back = bob_types(core, "back", &[""], now);
    let saved =
        |action: &Action| matches!(action, Action::Save(Part::InactivityGraces(g)) if g.len() == 1);
    assert!(back.iter().any(saved), "{back:?}");
}

fn kicks(actions: &[Action]) -> Vec<&Action> {
    let kick =
        |action: &&Action| matches!(action, Action::SendInGame(line) if line.starts_with("g kick"));
    actions.iter().filter(kick).collect()
}

const ALEX_KICK: &str = "g kick a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0 Did not meet the stay conditions";

type Change = fn(&mut Core, Instant);

// The form still takes the number that the button showed.
#[test]
fn a_member_who_got_a_notice_or_a_grace_after_the_review_is_not_kicked() {
    let changes: [(&str, Change); 2] = [("notice", sets_a_notice), ("grace", comes_back)];
    for (label, change) in changes {
        for before_the_form in [true, false] {
            let (mut core, now) = reviewed();
            if before_the_form {
                change(&mut core, now);
            }
            let started = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
            assert!(
                text(panel_of(&started)).ends_with("Kicking **Alex**… 0 of 2 done."),
                "{label}: {started:?}"
            );
            let sent = sends_over_time(&mut core, started, now);
            assert_eq!(kicks(&sent), [&Action::SendInGame(ALEX_KICK.into())]);
            let later = now + Duration::from_secs(6);
            if !before_the_form {
                change(&mut core, later);
            }
            let ended = core.handle(line(ALEX_KICKED), later);
            let sent = sends_over_time(&mut core, ended, later);
            assert_eq!(kicks(&sent), Vec::<&Action>::new(), "{label}");
            let page = core.handle(panel_press("area:purge", &[], "b3"), later);
            let page = text(panel_of(&page));
            assert!(
                page.ends_with(
                    "Kicked 1 of 2 members.\n-# Spared because of an inactivity notice: Bob."
                ),
                "{label}: {page}"
            );
        }
    }
}

#[test]
fn a_purge_whose_only_member_got_a_notice_ends_at_once() {
    let (mut core, now) = reviewed();
    core.handle(panel_press("purge:spare:1", &[ALEX.as_str()], "b2"), now);
    sets_a_notice(&mut core, now);
    let started = core.handle(panel_press("purge:kick_count", &["1"], "b3"), now);
    let page = text(panel_of(&started));
    assert!(
        page.ends_with("Kicked 0 of 1 member.\n-# Spared because of an inactivity notice: Bob."),
        "{page}"
    );
    assert_eq!(
        kicks(&sends_over_time(&mut core, started, now)),
        Vec::<&Action>::new()
    );
}

// Alex's kick is confirmed, and Bob's kick waits in the send queue.
#[test]
fn a_member_who_gets_a_notice_or_a_grace_loses_their_waiting_kick() {
    let changes: [(&str, Change); 2] = [("notice", sets_a_notice), ("grace", comes_back)];
    for (label, change) in changes {
        let (mut core, now) = reviewed();
        core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
        core.handle(line(ALEX_KICKED), now);
        change(&mut core, now);
        let sent = sends_over_time(&mut core, vec![], now);
        assert_eq!(kicks(&sent), Vec::<&Action>::new(), "{label}");
        let later = now + Duration::from_secs(6);
        let page = core.handle(panel_press("area:purge", &[], "b3"), later);
        let page = text(panel_of(&page));
        assert!(
            page.ends_with(
                "Kicked 1 of 2 members.\n-# Spared because of an inactivity notice: Bob."
            ),
            "{label}: {page}"
        );
    }
}

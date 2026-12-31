use super::members_page::{edited, feed, four_members, list_of, listed, officer_opens};
use super::panel::{member_press, panel_of, text};
use super::*;

// The login's read of the member list and of the guild info answered: Steve is online, and Alex\n// is not.
fn listed_after_login() -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        seen_members(&[
            (STEVE, "Steve", 1_690_000_000),
            (ALEX, "Alex", 1_690_000_000),
        ]),
    ));
    sends_over_time(&mut core, vec![], now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    let settled = guild_info_answered(&mut core, later);
    (core, settled)
}

fn member_list_reads(actions: &[Action]) -> usize {
    actions
        .iter()
        .filter(|action| **action == Action::SendInGame("g members".into()))
        .count()
}

#[test]
fn the_page_shows_the_last_read_list_at_once() {
    let (mut core, listed) = listed_after_login();
    let shown = text(panel_of(&officer_opens(
        &mut core,
        listed + Duration::from_secs(30),
    )));
    assert!(
        shown.starts_with(
            "## Member list\n**Sort by**\n4 members · 2 online now\n\
             **Guild Master**\n\
             🟢 TIDEWATERRRRRRRR\n\
             **Officer**\n\
             🟢 Steve\n"
        ),
        "{shown}"
    );
}

#[test]
fn a_list_read_in_the_last_minute_is_not_read_again() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(50);
    let opened = officer_opens(&mut core, at);
    let sent = sends_over_time(&mut core, opened, at);
    assert_eq!(member_list_reads(&sent), 0, "{sent:?}");
}

// Steve went offline and Alex came online since the login's read.
fn alex_online() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[false]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  Bob ●  ", &[true, false]),
    ])
}

#[test]
fn an_old_list_shows_at_once_and_the_panel_redraws_with_the_new_read() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(61);
    let opened = officer_opens(&mut core, at);
    assert!(text(panel_of(&opened)).contains("🟢 Steve\n"), "{opened:?}");
    let sent = sends_over_time(&mut core, opened, at);
    assert_eq!(member_list_reads(&sent), 1, "{sent:?}");
    let shown = edited(&feed(&mut core, alex_online(), at + Duration::from_secs(6)));
    assert!(
        shown.contains("⚫ Steve · seen") && shown.contains("🟢 Alex\n"),
        "{shown}"
    );
}

#[test]
fn a_burst_of_page_opens_sends_one_member_list_read() {
    let (mut core, listed) = listed_after_login();
    let at = listed + Duration::from_secs(61);
    let mut sent = Vec::new();
    for second in 0..3 {
        let now = at + Duration::from_secs(second);
        let topic = core.handle(
            member_press("open:members_topic", &[], &[OFFICER_ROLE], false, "t1"),
            now,
        );
        sent.extend(sends_over_time(&mut core, topic, now));
        let opened = officer_opens(&mut core, now);
        sent.extend(sends_over_time(&mut core, opened, now));
    }
    assert_eq!(member_list_reads(&sent), 1, "{sent:?}");
}

#[test]
fn opening_the_members_topic_reads_an_old_list() {
    for (age, reads) in [(30, 0), (61, 1)] {
        let (mut core, listed) = listed_after_login();
        let at = listed + Duration::from_secs(age);
        let topic = core.handle(
            member_press("open:members_topic", &[], &[OFFICER_ROLE], false, "t1"),
            at,
        );
        let sent = sends_over_time(&mut core, topic, at);
        assert_eq!(member_list_reads(&sent), reads, "{age}s: {sent:?}");
    }
}

use super::member_card::{facts, selects};
use super::members_page::{
    BRIDGE_ACCOUNT, edited, feed, fetches, list_of, listed, officer_opens, officer_presses,
};
use super::panel::{PANEL, member_press, panel_of, text};
use super::panel_lists::members_list;
use super::*;

const CARL_JOINED: u64 = 1_650_000_000;

fn picks(core: &mut Core, control: &str, value: &str, now: Instant) -> Vec<Action> {
    core.handle(
        member_press(
            &format!("cfg:{PANEL}:members:{control}"),
            &[value],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    )
}

// Steve is online, Alex was seen after Carl, the bridge never saw Bob, and Mojang has not
// answered for Dora yet. Carl is away and has a join date.
fn mixed_list() -> (Core, Instant, String) {
    let carl = NonZeroU64::new(8).unwrap();
    let mut kept = seen_members(&[
        (ALEX, "Alex", 1_690_000_000),
        (CARL, "Carl", 1_680_000_000),
        (STEVE, "Steve", 1_670_000_000),
    ]);
    kept.player_names.push(PlayerName {
        uuid: BOB,
        name: "Bob".into(),
        at: wall(0),
    });
    kept.links = vec![Link {
        discord: carl,
        uuid: CARL,
    }];
    kept.inactivity_notices = vec![InactivityNotice {
        member: carl,
        reason: "vacation".into(),
        until: unix_time(1_701_209_600),
    }];
    kept.join_dates = vec![JoinDate {
        uuid: CARL,
        joined: unix_time(CARL_JOINED),
        celebrated: None,
    }];
    let (mut core, now) = ready_core_with(kept);
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Officer --"),
        listed("[MVP+] Alex ●  [VIP] Steve ●  ", &[false, true]),
        line("                             -- Member --"),
        listed("Bob ●  Carl ●  Dora ●  ", &[false, false, false]),
    ]);
    let later = now + Duration::from_secs(6);
    let shown = edited(&feed(&mut core, list, later));
    (core, later, shown)
}

const BY_RANK: &str = "## Member list\n**Sort by**\n6 members · 2 online now\n\
     **Guild Master**\n\
     🟢 TIDEWATERRRRRRRR\n\
     **Officer**\n\
     ⚫ Alex · seen <t:1690000000:R>\n\
     🟢 Steve\n\
     **Member**\n\
     ⚫ Bob\n\
     ⚫ Carl · seen <t:1680000000:R> · <@8> · away until <t:1701209600:f> · joined <t:1650000000:D>\n\
     ⚫ Dora";

const BY_LAST_SEEN: &str = "## Member list\n**Sort by**\n6 members · 2 online now\n\
     ⚫ Carl · Member · seen <t:1680000000:R> · <@8> · away until <t:1701209600:f> · \
     joined <t:1650000000:D>\n\
     ⚫ Alex · Officer · seen <t:1690000000:R>\n\
     ⚫ Bob · Member · not seen yet\n\
     ⚫ Dora · Member · not seen yet\n\
     🟢 TIDEWATERRRRRRRR · Guild Master\n\
     🟢 Steve · Officer";

fn order_menu(selected: &str) -> Select {
    Select::Choice {
        id: format!("cfg:{PANEL}:members:order"),
        placeholder: "Sort by".into(),
        options: vec![
            ("Rank".into(), "rank".into()),
            ("Last seen".into(), "last_seen".into()),
        ],
        selected: selected.into(),
    }
}

#[test]
fn the_menu_sorts_the_list_by_rank_or_by_last_seen() {
    let (mut core, now, first) = mixed_list();
    assert_eq!(first, BY_RANK);
    let sorted = picks(&mut core, "order", "last_seen", now);
    assert_eq!(text(panel_of(&sorted)), BY_LAST_SEEN);
    assert_eq!(selects(panel_of(&sorted))[0], &order_menu("last_seen"));
    let back = picks(&mut core, "order", "rank", now);
    assert_eq!(text(panel_of(&back)), BY_RANK);
    assert_eq!(selects(panel_of(&back))[0], &order_menu("rank"));
}

#[test]
fn a_member_who_joined_after_the_list_shows_that_their_rank_is_not_known() {
    let (mut core, now, _) = mixed_list();
    core.handle(line("[VIP] Emma joined the guild!"), now);
    core.handle(
        fetched(
            Fetch::UuidOfName("emma".into()),
            r#"{"id":"e00ae00ae00ae00ae00ae00ae00ae00a","name":"Emma"}"#,
        ),
        now,
    );
    let sorted = picks(&mut core, "order", "last_seen", now);
    let shown = text(panel_of(&sorted));
    assert!(
        shown.contains("⚫ Emma · rank not known yet · not seen yet"),
        "{shown}"
    );
}

#[test]
fn a_change_of_the_order_goes_back_to_the_first_page() {
    let (mut core, now, _) = members_list(30);
    for order in ["last_seen", "rank"] {
        let next = text(panel_of(&officer_presses(&mut core, "members:next", now)));
        assert!(next.ends_with("-# Page 2 of 2"), "{order}: {next}");
        let sorted = text(panel_of(&picks(&mut core, "order", order, now)));
        assert!(sorted.ends_with("-# Page 1 of 2"), "{order}: {sorted}");
    }
}

#[test]
fn a_new_panel_starts_with_the_order_by_rank() {
    let (mut core, now, _) = mixed_list();
    picks(&mut core, "order", "last_seen", now);
    let opened = officer_opens(&mut core, now);
    assert_eq!(text(panel_of(&opened)), BY_RANK);
}

#[test]
fn both_ways_to_a_member_card_work_in_both_orders() {
    for (order, page, members) in [
        (
            "rank",
            BY_RANK,
            ["TIDEWATERRRRRRRR", "Alex", "Steve", "Bob", "Carl", "Dora"],
        ),
        (
            "last_seen",
            BY_LAST_SEEN,
            ["Carl", "Alex", "Bob", "Dora", "TIDEWATERRRRRRRR", "Steve"],
        ),
    ] {
        let (mut core, now, _) = mixed_list();
        let sorted = picks(&mut core, "order", order, now);
        let Select::Choice { options, .. } = selects(panel_of(&sorted))[1] else {
            panic!("{sorted:?}");
        };
        let names: Vec<&str> = options.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, members, "{order}");
        for (control, value) in [("card", ALEX.as_str()), ("found", "ale")] {
            let card = picks(&mut core, control, value, now);
            assert!(facts(&card).starts_with("## Alex\n"), "{order}: {card:?}");
            let back = officer_presses(&mut core, "members:back", now);
            assert_eq!(text(panel_of(&back)), page, "{order} {control}");
        }
    }
}

// The list shows no guild data, and the card shows the member's guild experience.
#[test]
fn the_first_member_card_reads_the_guild_data_and_the_list_does_not() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    let opened = officer_opens(&mut core, now);
    assert_eq!(fetches(&opened), [&Fetch::KeyCheck]);
    let card = picks(&mut core, "card", STEVE.as_str(), now);
    assert_eq!(fetches(&card), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
}

#[test]
fn a_member_card_soon_after_a_failed_read_sends_no_new_one() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
    officer_opens(&mut core, now);
    picks(&mut core, "card", STEVE.as_str(), now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    core.handle(
        fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 502, "", None),
        now,
    );
    for (seconds, reads) in [(299, vec![]), (300, vec![&Fetch::Guild(BRIDGE_ACCOUNT)])] {
        let at = now + Duration::from_secs(seconds);
        let card = picks(&mut core, "card", STEVE.as_str(), at);
        assert_eq!(fetches(&card), reads, "{seconds}s");
    }
}

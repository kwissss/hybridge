use super::auto_links::MOJANG_STEVE;
use super::members_page::{
    BRIDGE_ACCOUNT, HYPIXEL_GUILD, feed, list_of, listed, officer_opens, opened_with_key,
    steve_offline,
};
use super::own_permissions::read_sent;
use super::player_directory::guild_with;
use super::*;

// 2023-11-14 22:13:20 UTC, as the guild data of the test guild shows for Steve.
const STEVE_JOINED: u64 = 1_700_000_000;
// 2024-11-14 01:00 UTC.
const FIRST_ANNIVERSARY: u64 = 1_731_546_000;
const DAY: u64 = 86_400;

fn joined(joined: u64, celebrated: Option<u64>) -> JoinDate {
    JoinDate {
        uuid: STEVE,
        joined: unix_time(joined),
        celebrated: celebrated.map(unix_time),
    }
}

// The bridge starts at the wall time, Discord connects 2 seconds later, and the login's member
// list shows Steve.
fn start_on(wall: u64, join_dates: Vec<JoinDate>, filtered_words: Vec<String>) -> Started {
    let (mut core, now) = connected_core_with((
        settings()
            .with_wall_start(unix_time(wall))
            .with_filtered_words(filtered_words),
        Kept {
            join_dates,
            ..seen_members(&[(STEVE, "Steve", STEVE_JOINED)])
        },
    ));
    let mut actions = core.handle(Event::Connected(Side::Discord), now);
    actions.extend(feed(&mut core, steve_offline(), now));
    Started { core, now, actions }
}

struct Started {
    core: Core,
    now: Instant,
    actions: Vec<Action>,
}

fn cards(actions: &[Action]) -> Vec<&Card> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::PostCard { card, .. } if card.sections[0].starts_with("### 🎉") => Some(card),
            _ => None,
        })
        .collect()
}

fn anniversary_card(text: &str) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: vec![format!("### 🎉 {text}")],
            buttons: Vec::new(),
        },
    }
}

#[test]
fn a_full_year_posts_a_card_and_a_line_in_guild_chat() {
    let Started {
        mut core,
        now,
        actions,
    } = start_on(FIRST_ANNIVERSARY, vec![joined(STEVE_JOINED, None)], vec![]);
    let text = "Steve joined the guild 1 year ago today.";
    assert!(actions.contains(&anniversary_card(text)), "{actions:?}");
    assert!(
        actions.contains(&Action::Save(Part::JoinDates(vec![joined(
            STEVE_JOINED,
            Some(FIRST_ANNIVERSARY + 2)
        )]))),
        "{actions:?}"
    );
    let sent = sends_over_time(&mut core, actions, now);
    assert!(sent.contains(&gc(text)), "{sent:?}");
}

#[test]
fn the_line_in_guild_chat_passes_the_filtered_words() {
    let Started {
        mut core,
        now,
        actions,
    } = start_on(
        FIRST_ANNIVERSARY,
        vec![joined(STEVE_JOINED, None)],
        vec!["steve".into()],
    );
    let sent = sends_over_time(&mut core, actions, now);
    assert!(
        sent.contains(&gc("[censored] joined the guild 1 year ago today.")),
        "{sent:?}"
    );
}

#[test]
fn each_member_gets_one_post_a_day_and_one_each_year() {
    let Started {
        mut core,
        now,
        actions,
    } = start_on(FIRST_ANNIVERSARY, vec![joined(STEVE_JOINED, None)], vec![]);
    assert_eq!(cards(&actions).len(), 1, "{actions:?}");
    let later = now + Duration::from_secs(20 * 3600);
    let ticked = core.handle(Event::Tick, later);
    assert_eq!(cards(&ticked), Vec::<&Card>::new());
    // 2025-11-14 is 365 days after 2024-11-14.
    let next_year = core.handle(Event::Tick, now + Duration::from_secs(365 * DAY));
    assert!(
        next_year.contains(&anniversary_card(
            "Steve joined the guild 2 years ago today."
        )),
        "{next_year:?}"
    );
}

#[test]
fn a_restart_on_the_same_day_posts_nothing_again() {
    let celebrated = FIRST_ANNIVERSARY - 1800;
    let Started { actions, .. } = start_on(
        FIRST_ANNIVERSARY,
        vec![joined(STEVE_JOINED, Some(celebrated))],
        vec![],
    );
    assert_eq!(cards(&actions), Vec::<&Card>::new());
    assert_eq!(sends(actions), [read_sent()]);
}

#[test]
fn a_member_with_an_unknown_join_date_gets_nothing() {
    let Started { actions, .. } = start_on(FIRST_ANNIVERSARY, vec![], vec![]);
    assert_eq!(cards(&actions), Vec::<&Card>::new());
    assert_eq!(sends(actions), [read_sent()]);
}

#[test]
fn downtime_on_the_day_does_not_post_it_later() {
    // 2024-11-15 01:00 UTC.
    let Started { actions, .. } = start_on(
        FIRST_ANNIVERSARY + DAY,
        vec![joined(STEVE_JOINED, None)],
        vec![],
    );
    assert_eq!(cards(&actions), Vec::<&Card>::new());
}

#[test]
fn a_member_who_joined_on_29_february_celebrates_on_28_february_in_other_years() {
    // 2024-02-29 10:00 UTC.
    let leap_day = 1_709_200_800;
    let cases = [
        ("the join day itself", 1_709_247_600, None),
        ("2025-02-28 12:00", 1_740_744_000, Some("1 year")),
        ("2025-03-01 12:00", 1_740_830_400, None),
        ("2028-02-28 12:00", 1_835_352_000, None),
        ("2028-02-29 12:00", 1_835_438_400, Some("4 years")),
    ];
    for (label, wall, years) in cases {
        let Started { actions, .. } = start_on(wall, vec![joined(leap_day, None)], vec![]);
        let expected = years
            .map(|years| anniversary_card(&format!("Steve joined the guild {years} ago today.")));
        let posted: Vec<Action> = actions
            .into_iter()
            .filter(|action| matches!(action, Action::PostCard { card, .. } if card.sections[0].starts_with("### 🎉")))
            .collect();
        assert_eq!(posted, Vec::from_iter(expected), "{label}");
    }
}

// Steve left while the bridge was offline, so the first member list after the start does not
// show him, though his last seen row is still there.
#[test]
fn the_check_waits_for_the_first_member_list_and_counts_only_its_members() {
    let (mut core, now) = connected_core_with((
        settings().with_wall_start(unix_time(FIRST_ANNIVERSARY)),
        Kept {
            join_dates: vec![joined(STEVE_JOINED, None)],
            ..seen_members(&[(STEVE, "Steve", STEVE_JOINED)])
        },
    ));
    let mut actions = core.handle(Event::Connected(Side::Discord), now);
    actions.extend(feed_online_list(&mut core, now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    assert_eq!(cards(&actions), Vec::<&Card>::new());
}

#[test]
fn a_join_line_stores_the_join_date_by_uuid() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let found = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now + Duration::from_secs(1),
    );
    // The settings start the wall clock at 1,700,000,000, 2 seconds before the line.
    assert!(
        found.contains(&Action::Save(Part::JoinDates(vec![joined(
            1_700_000_002,
            None
        )]))),
        "{found:?}"
    );
}

#[test]
fn the_guild_data_stores_each_join_date_by_uuid() {
    let (mut core, later) = opened_with_key();
    let answer = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), later);
    assert!(
        answer.iter().any(|action| matches!(
            action,
            Action::Save(Part::JoinDates(dates)) if dates.contains(&joined(STEVE_JOINED, None))
        )),
        "{answer:?}"
    );
}

// 2024-03-28 12:00 UTC, a year after 2023-03-28 10:40 UTC, when the guild data shows Bob joined.
const BOB_ANNIVERSARY: u64 = 1_711_627_200;

// The login's member list, with the bridge account and Bob.
fn bob_listed() -> Vec<Event> {
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Bob ●  ", &[false]),
    ])
}

#[test]
fn a_member_whom_the_bridge_never_saw_gets_a_post_once_the_guild_data_shows_them() {
    let (mut core, now) = ready_core_with((
        settings().with_wall_start(unix_time(BOB_ANNIVERSARY)),
        Kept {
            player_names: vec![PlayerName {
                uuid: BOB,
                name: "Bob".into(),
                at: unix_time(BOB_ANNIVERSARY),
            }],
            ..Kept::default()
        },
    ));
    let opened = officer_opens(&mut core, now);
    assert_eq!(cards(&opened), Vec::<&Card>::new());
    feed(&mut core, bob_listed(), now);
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (BOB, 500)]);
    let actions = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), now);
    assert_eq!(
        cards(&actions),
        [&Card {
            footnote: None,
            spaced: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: vec!["### 🎉 Bob joined the guild 1 year ago today.".into()],
            buttons: Vec::new(),
        }]
    );
}

#[test]
fn the_guild_data_stores_no_join_date_for_text_that_is_not_a_uuid() {
    let (mut core, later) = opened_with_key();
    let guild = format!(
        r#"{{"success":true,"guild":{{"members":[{{"uuid":"{BRIDGE_ACCOUNT}","joined":1680000000000}},{{"uuid":"Steve","joined":1680000000000}}]}}}}"#
    );
    let answer = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    let saved = answer.iter().rev().find_map(|action| match action {
        Action::Save(Part::JoinDates(dates)) => Some(dates),
        _ => None,
    });
    let uuids: Vec<PlayerUuid> = saved.into_iter().flatten().map(|date| date.uuid).collect();
    assert_eq!(uuids, [BRIDGE_ACCOUNT]);
}

#[test]
fn a_member_who_left_after_the_guild_data_was_read_gets_no_post() {
    let cases = [
        ("stayed", None, 1),
        ("left", Some("[VIP] Bob left the guild!"), 0),
        (
            "kicked",
            Some("[VIP] Bob was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!"),
            0,
        ),
    ];
    for (label, departure, posts) in cases {
        let day_before = BOB_ANNIVERSARY - DAY;
        let (mut core, now) = ready_core_with((
            settings().with_wall_start(unix_time(day_before)),
            Kept {
                player_names: vec![PlayerName {
                    uuid: BOB,
                    name: "Bob".into(),
                    at: unix_time(day_before),
                }],
                ..Kept::default()
            },
        ));
        officer_opens(&mut core, now);
        feed(&mut core, bob_listed(), now);
        core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
        let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (BOB, 500)]);
        core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), now);
        if let Some(departure) = departure {
            core.handle(line(departure), now);
        }
        let actions = core.handle(Event::Tick, now + Duration::from_secs(DAY));
        assert_eq!(cards(&actions).len(), posts, "{label}: {actions:?}");
    }
}

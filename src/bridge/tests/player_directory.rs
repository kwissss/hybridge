use super::auto_links::MOJANG_STEVE;
use super::members_page::{BRIDGE_ACCOUNT, edited, fetches, opened_with_key};
use super::moderation::officer_slash;
use super::rank_limits::slash_as;
use super::*;

pub(super) const MOJANG_BOB: &str = r#"{"id":"b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0","name":"Bob"}"#;
const DAY: u64 = 86_400;

fn steve_named(at: SystemTime) -> PlayerName {
    PlayerName {
        uuid: STEVE,
        name: "Steve".into(),
        at,
    }
}

// An admin's ban, which waits for no member list.
fn ban_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    let admin = &[ADMIN_ROLE];
    core.handle(slash_as("ban", &["steve", "griefing"], admin), now)
}

// The guild endpoint's shape: each member joined at 1680000000 with the experience on one day.
pub(super) fn guild_with(members: &[(PlayerUuid, u64)]) -> String {
    let members: Vec<String> = members
        .iter()
        .map(|(uuid, experience)| {
            format!(
                r#"{{"uuid":"{uuid}","joined":1680000000000,"expHistory":{{"2026-12-17":{experience}}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"success":true,"guild":{{"members":[{}]}}}}"#,
        members.join(",")
    )
}

#[test]
fn mojangs_answer_is_stored_and_a_restart_asks_mojang_no_more() {
    let (mut core, now) = ready_core();
    assert!(fetches(&ban_steve(&mut core, now)).contains(&&Fetch::UuidOfName("steve".into())));
    let answered = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    assert!(
        answered.contains(&Action::Save(Part::PlayerNames(vec![steve_named(wall(2))]))),
        "{answered:?}"
    );
    let (mut core, now) = ready_core_with(Kept {
        player_names: vec![steve_named(wall(2))],
        ..Kept::default()
    });
    let actions = ban_steve(&mut core, now);
    assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
    assert!(
        actions.iter().any(
            |action| matches!(action, Action::Respond { response: Response::PrivateCard(card), .. } if !card.buttons.is_empty())
        ),
        "{actions:?}"
    );
}

// The member list shows a new name, so a guild member's name needs no fresh answer.
#[test]
fn a_guild_members_name_needs_no_mojang_request_however_old() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_600_000_000)]));
    assert_eq!(fetches(&ban_steve(&mut core, now)), Vec::<&Fetch>::new());
}

#[test]
fn a_stored_answer_older_than_14_days_asks_mojang_again() {
    let start = wall(0);
    let rows = [(13 * DAY, false), (15 * DAY, true)];
    for (age, asks) in rows {
        let (mut core, now) = ready_core_with(Kept {
            player_names: vec![steve_named(start - Duration::from_secs(age))],
            ..Kept::default()
        });
        let asked =
            fetches(&ban_steve(&mut core, now)).contains(&&Fetch::UuidOfName("steve".into()));
        assert_eq!(asked, asks, "{age}");
    }
}

#[test]
fn mojang_names_a_member_from_the_guild_data_whom_the_bridge_never_saw() {
    let (mut core, later) = opened_with_key();
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 12_345), (BOB, 500)]);
    // Each answer comes after the 2 seconds between edits of the page.
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild),
        later + Duration::from_secs(2),
    );
    // The bridge account's UUID came from Mojang before, and Steve's from his last seen row.
    assert_eq!(fetches(&answer), [&Fetch::NameOfUuid(BOB)]);
    assert!(edited(&answer).contains("⚫ **Bob** · not seen yet\n"));
    let named = core.handle(
        fetched(Fetch::NameOfUuid(BOB), MOJANG_BOB),
        later + Duration::from_secs(4),
    );
    assert!(
        named.iter().any(|action| matches!(
            action,
            Action::Save(Part::PlayerNames(answers)) if answers.contains(&PlayerName {
                uuid: BOB,
                name: "Bob".into(),
                at: wall(12),
            })
        )),
        "{named:?}"
    );
    let shown = edited(&named);
    assert!(
        shown.contains(
            "⚫ **Bob** · not seen yet · 500 guild experience in 7 days · joined <t:1680000000:D>"
        ),
        "{shown}"
    );
}

#[test]
fn a_stored_name_needs_no_mojang_request() {
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 12_345), (BOB, 500)]);
    let bob = PlayerName {
        uuid: BOB,
        name: "Bob".into(),
        at: wall(0),
    };
    let (mut core, now) = ready_core_with(Kept {
        player_names: vec![bob],
        ..Kept::default()
    });
    let opened = core.handle(
        super::panel::input("open:members", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    super::members_page::feed(&mut core, bob_listed(), later);
    // The member list edited the page, and the next edit can come 2 seconds later.
    let answer = core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild),
        later + Duration::from_secs(2),
    );
    assert_eq!(fetches(&answer), [&Fetch::NameOfUuid(STEVE)]);
    assert!(
        edited(&answer).contains("⚫ **Bob** · not seen yet · 500 guild experience in 7 days"),
        "{answer:?}"
    );
}

fn bob_listed() -> Vec<Event> {
    use super::members_page::{list_of, listed};
    list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("Bob ●  ", &[false]),
    ])
}

#[test]
fn mojang_requests_go_out_five_at_a_time_and_a_waiting_member_goes_first() {
    let (mut core, later) = opened_with_key();
    let uuids: Vec<PlayerUuid> = (1..=7).map(|n| player_uuid(&format!("{n:032x}"))).collect();
    let mut members: Vec<(PlayerUuid, u64)> = uuids.iter().map(|uuid| (*uuid, 1)).collect();
    members.push((BRIDGE_ACCOUNT, 0));
    let guild = guild_with(&members);
    let answer = core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild), later);
    let names = |range: std::ops::Range<usize>| -> Vec<Fetch> {
        uuids[range]
            .iter()
            .map(|uuid| Fetch::NameOfUuid(*uuid))
            .collect()
    };
    let owned =
        |actions: &[Action]| -> Vec<Fetch> { fetches(actions).into_iter().cloned().collect() };
    // Bob's lookup from the member list took the first of the 5.
    let first = owned(&answer);
    assert_eq!(first.len(), 4, "{first:?}");
    let ban = officer_slash("ban", &["alex", "griefing"], "t1");
    assert_eq!(fetches(&core.handle(ban, later)), Vec::<&Fetch>::new());
    let soon = core.handle(Event::Tick, later + Duration::from_secs(4));
    assert_eq!(fetches(&soon), Vec::<&Fetch>::new());
    let next = owned(&core.handle(Event::Tick, later + Duration::from_secs(5)));
    assert_eq!(next[0], Fetch::UuidOfName("alex".into()));
    let mut all: Vec<Fetch> = first.into_iter().chain(next.into_iter().skip(1)).collect();
    all.sort_by_key(|fetch| format!("{fetch:?}"));
    assert_eq!(all, names(0..7));
}

#[test]
fn a_card_carries_the_uuid_that_the_bridge_knows() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_700_000_000)]));
    let actions = core.handle(
        super::panel::input("open:members", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    sends_over_time(&mut core, actions, now);
    let picked = core.handle(
        super::panel::input(
            "cfg:900:members:card",
            &[STEVE.as_str()],
            &[OFFICER_ROLE],
            false,
            "b1",
        ),
        now + Duration::from_secs(6),
    );
    let card = picked.iter().find_map(|action| match action {
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        } => Some(card),
        _ => None,
    });
    assert_eq!(
        card.and_then(|card| card.head.as_ref()),
        Some(&CardHead::Thumbnail(STEVE)),
        "{picked:?}"
    );
}

#[test]
fn two_features_waiting_on_one_name_cause_one_mojang_request() {
    let (mut core, now) = ready_core_with(Kept {
        player_names: super::auto_links::directory_knows(&["Alex"]),
        ..Kept::default()
    });
    let steve = Fetch::UuidOfName("steve".into());
    assert_eq!(fetches(&ban_steve(&mut core, now)), [&steve]);
    let lookup = core.handle(line("Guild > [VIP] Alex [Member]: !level Steve"), now);
    assert!(!fetches(&lookup).contains(&&steve), "{lookup:?}");
    let answered = core.handle(fetched(steve, MOJANG_STEVE), now);
    assert!(
        fetches(&answered).contains(&&Fetch::Profiles(STEVE)),
        "{answered:?}"
    );
    assert!(
        answered.iter().any(
            |action| matches!(action, Action::EditResponse { card, .. } if !card.buttons.is_empty())
        ),
        "{answered:?}"
    );
}

fn ban_of(uuid: PlayerUuid) -> Ban {
    Ban {
        uuid,
        reason: "griefing".into(),
        officer: NonZeroU64::new(8).unwrap(),
        at: wall(0),
        until: None,
    }
}

// Without the Hypixel key, opening a page sends no key check.
fn without_key(kept: Kept) -> (Settings, Kept) {
    (settings().with_lookups(false), kept)
}

fn bans_page(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        super::panel::input("open:bans", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    )
}

// The name only finds no UUID after 14 days. It still shows.
#[test]
fn a_name_older_than_14_days_still_shows() {
    let (mut core, now) = ready_core_with(without_key(Kept {
        bans: vec![ban_of(BOB)],
        player_names: vec![PlayerName {
            uuid: BOB,
            name: "Bob".into(),
            at: wall(0) - Duration::from_secs(100 * DAY),
        }],
        ..Kept::default()
    }));
    let page = bans_page(&mut core, now);
    assert!(fetches(&page).is_empty(), "{page:?}");
    let shown = super::panel::text(super::panel::panel_of(&page));
    assert!(shown.contains("**Bob** · no end"), "{shown}");
}

#[test]
fn a_ban_without_a_known_name_shows_the_uuid_until_mojang_names_it() {
    let (mut core, now) = ready_core_with(without_key(Kept {
        bans: vec![ban_of(BOB)],
        ..Kept::default()
    }));
    let page = bans_page(&mut core, now);
    let shown = super::panel::text(super::panel::panel_of(&page));
    assert!(shown.contains(&format!("**{BOB}** · no end")), "{shown}");
    assert_eq!(fetches(&page), [&Fetch::NameOfUuid(BOB)]);
    let named = core.handle(fetched(Fetch::NameOfUuid(BOB), MOJANG_BOB), now);
    assert!(edited(&named).contains("**Bob** · no end"), "{named:?}");
}

// At the start, a stale name goes unless a link, a ban, a kick, or a last seen time shows it.
#[test]
fn a_stale_name_that_nothing_shows_goes_at_the_start() {
    let old = wall(0) - Duration::from_secs(100 * DAY);
    let named = |uuid: PlayerUuid, name: &str| PlayerName {
        uuid,
        name: name.into(),
        at: old,
    };
    let banned = player_uuid("ba11ba11ba11ba11ba11ba11ba11ba11");
    let kicker = player_uuid("b0551111111111111111111111111111");
    let kick = Departure {
        uuid: BOB,
        at: old,
        kick: Some(Kick::Game { by: Some(kicker) }),
    };
    let (mut core, now) = ready_core_with(without_key(Kept {
        bans: vec![ban_of(banned)],
        departures: vec![kick],
        player_names: vec![
            named(BOB, "Bob"),
            named(banned, "Banned"),
            named(kicker, "Boss"),
        ],
        ..Kept::default()
    }));
    ban_steve(&mut core, now);
    let answered = core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    let saved = Action::Save(Part::PlayerNames(vec![
        steve_named(wall(2)),
        named(kicker, "Boss"),
        named(banned, "Banned"),
    ]));
    assert!(answered.contains(&saved), "{answered:?}");
}

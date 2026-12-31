use super::auto_ranks::rule;
use super::marks::list_long_marks;
use super::members_page::{BRIDGE_ACCOUNT, feed, list_of, listed, officer_opens};
use super::panel::{member_press, panel_of, panel_press, text};
use super::player_directory::guild_with;
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::*;
use crate::bridge::bans::Ban;
use crate::bridge::components::{COMPONENTS, component_count};
use crate::bridge::inactivity::InactivityNotice;
use crate::bridge::waitlist::WaitlistState;

fn names(count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("Player_{n:02}")).collect()
}

fn uuids(count: usize) -> Vec<PlayerUuid> {
    (1..=count)
        .map(|n| player_uuid(&format!("{n:032x}")))
        .collect()
}

// The Member section of `count` players comes after the given rows.
fn rows(above: Vec<Event>, count: usize) -> Vec<Event> {
    let mut rows = above;
    rows.push(line("                             -- Member --"));
    rows.extend(
        names(count)
            .iter()
            .map(|name| listed(&format!("[VIP] {name} ●  "), &[false])),
    );
    list_of(rows)
}

fn guild_master() -> Vec<Event> {
    vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
    ]
}

// Each of `count` players, and Carl, last seen long ago.
fn seen(count: usize) -> Kept {
    let names = names(count);
    let mut seen: Vec<(PlayerUuid, &str, u64)> = uuids(count)
        .into_iter()
        .zip(&names)
        .map(|(uuid, name)| (uuid, name.as_str(), LONG_AGO))
        .collect();
    seen.push((CARL, "Carl", LONG_AGO));
    seen_members(&seen)
}

fn panel_in(actions: &[Action]) -> Panel {
    actions
        .iter()
        .find_map(|action| match action {
            Action::PanelRespond {
                response: PanelResponse::Open(panel) | PanelResponse::Update(panel),
                ..
            }
            | Action::EditPanel { panel, .. } => Some(panel.clone()),
            _ => None,
        })
        .expect("a panel")
}

// Each paging button with its ID and whether it is disabled.
fn turns(panel: &Panel) -> Vec<(&str, &str, bool)> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Buttons(buttons) => Some(buttons),
            _ => None,
        })
        .flatten()
        .filter(|button| matches!(button.label.as_str(), "Previous" | "Next"))
        .map(|button| (button.label.as_str(), button.id.as_str(), button.disabled))
        .collect()
}

// The ID of the panel's Previous or Next button.
fn id_of<'a>(panel: &'a Panel, label: &str) -> &'a str {
    turns(panel)
        .into_iter()
        .find(|(shown, _, _)| *shown == label)
        .map(|(_, id, _)| id)
        .expect("a paging button")
}

fn press(core: &mut Core, id: &str, now: Instant, token: &str) -> Panel {
    panel_in(&core.handle(member_press(id, &[], &[ADMIN_ROLE], false, token), now))
}

// A list of `count` rows on its first page, and the time to press on.
type List = fn(usize) -> (Core, Instant, Panel);

pub(super) fn members_list(count: usize) -> (Core, Instant, Panel) {
    let (mut core, now) = ready_core_with(seen(count));
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let first = panel_in(&feed(&mut core, rows(vec![], count), later));
    (core, later, first)
}

pub(super) fn purge_list(count: usize) -> (Core, Instant, Panel) {
    let (mut core, later) = listed_without_key(
        (stay(Some(30), None), seen(count)),
        rows(guild_master(), count),
    );
    let first = panel_in(&core.handle(panel_press("purge:review", &[], "b1"), later));
    (core, later, first)
}

// Every player has the days in the guild that Elite asks for, so each would move up.
fn auto_ranks_list(count: usize) -> (Core, Instant, Panel) {
    let kept = Kept {
        rank_rules: vec![
            rule("Member", None, None, None),
            rule("Elite", None, Some(200), None),
        ],
        ..seen(count)
    };
    let (mut core, now) = ready_core_with((settings(), kept));
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let mut above = guild_master();
    above.push(line("                             -- Elite --"));
    above.push(listed("[MVP] Carl ●  ", &[false]));
    feed(&mut core, rows(above, count), later);
    let mut experience = vec![(BRIDGE_ACCOUNT, 0), (CARL, 90_000)];
    experience.extend(uuids(count).into_iter().map(|uuid| (uuid, 60_000)));
    core.handle(
        fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild_with(&experience)),
        later,
    );
    let first = panel_in(&core.handle(panel_press("auto_ranks:save", &[], "b1"), later));
    (core, later, first)
}

const LISTS: [(&str, List); 3] = [
    ("members", members_list),
    ("purge", purge_list),
    ("auto_ranks", auto_ranks_list),
];

#[test]
fn a_long_list_shows_20_rows_on_each_page() {
    for (page, list) in LISTS {
        let (mut core, now, first) = list(30);
        let shown = text(&first);
        assert!(shown.contains("Player\\_20"), "{page}: {shown}");
        assert!(!shown.contains("Player\\_21"), "{page}: {shown}");
        assert!(!shown.contains("**Player"), "{page}: {shown}");
        assert!(shown.ends_with("-# Page 1 of 2"), "{page}: {shown}");
        let second = press(&mut core, id_of(&first, "Next"), now, "b2");
        let shown = text(&second);
        assert!(shown.contains("Player\\_21"), "{page}: {shown}");
        assert!(!shown.contains("Player\\_20"), "{page}: {shown}");
        assert!(shown.ends_with("-# Page 2 of 2"), "{page}: {shown}");
    }
}

// A second press can come from the view before the first one turned the page, so the buttons
// keep their IDs and only their disabled state changes.
#[test]
fn the_paging_buttons_keep_their_ids_on_every_page() {
    for (page, list) in LISTS {
        let (mut core, now, first) = list(60);
        let previous = format!("cfg:900:{page}:prev");
        let next = format!("cfg:900:{page}:next");
        let second = press(&mut core, &next, now, "b2");
        let third = press(&mut core, &next, now, "b3");
        for (panel, at_start, at_end) in [
            (&first, true, false),
            (&second, false, false),
            (&third, false, true),
        ] {
            assert_eq!(
                turns(panel),
                [
                    ("Previous", previous.as_str(), at_start),
                    ("Next", next.as_str(), at_end)
                ],
                "{page}"
            );
        }
    }
}

#[test]
fn two_quick_presses_of_next_on_the_first_page_turn_two_pages() {
    for (page, list) in LISTS {
        let (mut core, now, first) = list(60);
        assert!(text(&first).ends_with("-# Page 1 of 3"), "{page}");
        let next = id_of(&first, "Next");
        press(&mut core, next, now, "b2");
        let shown = text(&press(&mut core, next, now, "b3"));
        assert!(shown.contains("Player\\_51"), "{page}: {shown}");
        assert!(shown.ends_with("-# Page 3 of 3"), "{page}: {shown}");
    }
}

#[test]
fn next_on_the_last_page_and_previous_on_the_first_stay() {
    for (page, list) in LISTS {
        let (mut core, now, first) = list(60);
        let next = id_of(&first, "Next");
        let previous = id_of(&first, "Previous");
        let shown = text(&press(&mut core, previous, now, "b2"));
        assert!(shown.ends_with("-# Page 1 of 3"), "{page}: {shown}");
        for token in ["b3", "b4", "b5"] {
            press(&mut core, next, now, token);
        }
        let shown = text(&press(&mut core, next, now, "b6"));
        assert!(shown.ends_with("-# Page 3 of 3"), "{page}: {shown}");
        let shown = text(&press(&mut core, previous, now, "b7"));
        assert!(shown.ends_with("-# Page 2 of 3"), "{page}: {shown}");
    }
}

// The page shown before a leave made the list shorter is past its end, so Previous leads from
// the last page that is left.
#[test]
fn a_page_past_the_end_of_a_shorter_list_turns_from_its_last_page() {
    let (mut core, now, _) = members_list(41);
    let next = "cfg:900:members:next";
    press(&mut core, next, now, "b2");
    let shown = text(&press(&mut core, next, now, "b3"));
    assert!(shown.ends_with("-# Page 3 of 3"), "{shown}");
    core.handle(line("[VIP] Player_41 left the guild!"), now);
    let shown = text(&press(&mut core, "cfg:900:members:prev", now, "b4"));
    assert!(shown.ends_with("-# Page 1 of 2"), "{shown}");
}

fn sections(panel: &Panel) -> usize {
    panel
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::Section { button, .. } if button.label == "Remove"))
        .count()
}

// The rows that fit in Discord's 40 components beside the page and the question of a pressed Reset
// to defaults, which takes 4: 9 bans beside 11 others, and 10 queued members beside 9 others.
#[test]
fn a_list_of_sections_names_the_rest_that_does_not_fit() {
    let bans = (1..=12)
        .map(|n| Ban {
            uuid: player_uuid(&format!("{n:032x}")),
            reason: "griefing".into(),
            officer: NonZeroU64::new(7).unwrap(),
            at: wall(0),
            until: None,
            left_to_officer: false,
            accounts: [].into(),
        })
        .collect();
    let player_names = (1..=12)
        .map(|n| PlayerName {
            uuid: player_uuid(&format!("{n:032x}")),
            name: format!("Player{n}"),
            at: wall(0),
        })
        .collect();
    let (mut core, now) = ready_core_with(Kept {
        bans,
        player_names,
        ..Kept::default()
    });
    let page = panel_of(&core.handle(
        member_press("open:bans", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    ))
    .clone();
    assert_eq!(sections(&page), 9);
    assert!(
        text(&page)
            .contains("-# Also banned: Player10, Player11, Player12. Use /unban to lift these."),
        "{}",
        text(&page)
    );
    let (mut core, now) = ready_core_with((
        settings().with_waitlist_channel(NonZeroU64::new(50)),
        Kept {
            waitlist: WaitlistState {
                queue: (1..=12)
                    .map(|n| NonZeroU64::new(100 + n).unwrap())
                    .collect(),
                ..WaitlistState::default()
            },
            ..Kept::default()
        },
    ));
    let page = panel_of(&core.handle(
        member_press("open:joining", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    ))
    .clone();
    assert_eq!(sections(&page), 10);
    assert!(text(&page).contains("-# And 2 more."), "{}", text(&page));
}

// Discord's limit for the text of a message with layout components.
const TEXT: usize = 4000;

// Every fact of a row filled in at its longest: a name that escapes each underscore, a link and
// an uploaded mark with 19-digit IDs, a last seen time, an inactivity notice, and a join date.
fn full_rows(count: usize) -> (Core, Instant, Panel, Vec<String>) {
    let names: Vec<String> = (1..=count)
        .map(|n| format!("A_B_C_D_E_F_G_{n:02}"))
        .collect();
    let uuids = uuids(count);
    let discord = |n: usize| NonZeroU64::new(1_100_000_000_000_000_000 + n as u64).unwrap();
    let seen: Vec<(PlayerUuid, &str, u64)> = uuids
        .iter()
        .zip(&names)
        .map(|(uuid, name)| (*uuid, name.as_str(), LONG_AGO))
        .collect();
    let kept = Kept {
        links: uuids
            .iter()
            .enumerate()
            .map(|(n, uuid)| Link {
                discord: discord(n),
                uuid: *uuid,
            })
            .collect(),
        inactivity_notices: (0..count)
            .map(|n| InactivityNotice {
                member: discord(n),
                reason: String::new(),
                until: unix_time(4_000_000_000),
            })
            .collect(),
        join_dates: uuids
            .iter()
            .map(|uuid| JoinDate {
                uuid: *uuid,
                joined: unix_time(1_680_000_000),
                celebrated: None,
            })
            .collect(),
        ..seen_members(&seen)
    };
    let (mut core, now) = ready_core_with(kept);
    list_long_marks(&mut core, now);
    let opened = core.handle(
        member_press("open:members", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    core.handle(fetched(Fetch::KeyCheck, r#"{"success":true}"#), now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let mut rows = guild_master();
    for (rank, names) in ["Veteran", "Member"].iter().zip(names.chunks(count / 2)) {
        rows.push(line(&format!("                             -- {rank} --")));
        rows.extend(
            names
                .iter()
                .map(|name| listed(&format!("[VIP] {name} ●  "), &[false])),
        );
    }
    let first = panel_in(&feed(&mut core, list_of(rows), later));
    (core, later, first, names)
}

#[test]
fn each_page_of_full_member_rows_with_uploaded_marks_fits_in_discords_limits() {
    for (order, rank) in [("rank", ""), ("last_seen", " · Veteran")] {
        let (mut core, now, _, names) = full_rows(60);
        let sort = member_press(
            "cfg:900:members:order",
            &[order],
            &[ADMIN_ROLE],
            false,
            "b0",
        );
        let first = panel_in(&core.handle(sort, now));
        let row = format!(
            "<:offline:1200000000000000004> A\\_B\\_C\\_D\\_E\\_F\\_G\\_01{rank} · \
             seen <t:1690000000:R> · <@1100000000000000000> · away until <t:4000000000:f> · \
             joined <t:1680000000:D>"
        );
        assert!(text(&first).contains(&row), "{}", text(&first));
        let mut pages = vec![first];
        while turns(pages.last().unwrap())
            .last()
            .is_some_and(|(_, _, end)| !end)
        {
            let token = format!("b{}", pages.len());
            pages.push(press(&mut core, "cfg:900:members:next", now, &token));
        }
        // An admin's page with more matches than a menu holds is the largest form.
        let find = member_press("cfg:900:members:found", &["a"], &[ADMIN_ROLE], false, "b9");
        pages.push(panel_in(&core.handle(find, now)));
        let shown: String = pages.iter().map(text).collect();
        for name in &names {
            assert!(shown.contains(&name.replace('_', "\\_")), "{name}");
        }
        for page in &pages {
            let length = text(page).chars().count();
            assert!(length <= TEXT, "{length}: {}", text(page));
            assert!(component_count(page) <= COMPONENTS, "{order}: {page:?}");
        }
    }
}

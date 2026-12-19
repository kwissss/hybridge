use super::members_page::{feed, list_of, listed, officer_opens};
use super::panel::{click, input, panel_of, text};
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::*;
use crate::bridge::bans::Ban;
use crate::bridge::waitlist::WaitlistState;

fn names() -> Vec<String> {
    (1..=30).map(|n| format!("Player_{n:02}")).collect()
}

// The Member section comes after the given rows.
fn rows(above: Vec<Event>) -> Vec<Event> {
    let mut rows = above;
    rows.push(line("                             -- Member --"));
    rows.extend(
        names()
            .iter()
            .map(|name| listed(&format!("[VIP] {name} ●  "), &[false])),
    );
    list_of(rows)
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

// A long list on its first page, and the time to click on.
type List = fn() -> (Core, Instant, Panel);

fn members_list() -> (Core, Instant, Panel) {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let first = panel_in(&feed(&mut core, rows(vec![]), later));
    (core, later, first)
}

fn purge_list() -> (Core, Instant, Panel) {
    let names = names();
    let seen: Vec<(PlayerUuid, &str, u64)> = (1..=names.len())
        .map(|n| player_uuid(&format!("{n:032x}")))
        .zip(&names)
        .map(|(uuid, name)| (uuid, name.as_str(), LONG_AGO))
        .collect();
    let kept = seen_members(&seen);
    let master = vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
    ];
    let (mut core, later) = listed_without_key((stay(Some(30), None), kept), rows(master));
    let first = panel_in(&core.handle(click("purge:review", &[], "b1"), later));
    (core, later, first)
}

#[test]
fn a_long_list_shows_25_rows_on_each_page() {
    let pages: [(&str, List); 2] = [("members", members_list), ("purge", purge_list)];
    for (page, list) in pages {
        let (mut core, now, first) = list();
        let shown = text(&first);
        assert!(shown.contains("Player\\_25"), "{page}: {shown}");
        assert!(!shown.contains("Player\\_26"), "{page}: {shown}");
        assert!(!shown.contains("**Player"), "{page}: {shown}");
        assert!(shown.ends_with("-# Page 1 of 2"), "{page}: {shown}");
        let first_page = format!("cfg:900:{page}:page:0");
        let next = format!("cfg:900:{page}:page:1");
        assert_eq!(
            turns(&first),
            [
                ("Previous", first_page.as_str(), true),
                ("Next", next.as_str(), false)
            ],
            "{page}"
        );
        let second = panel_in(&core.handle(input(&next, &[], &[ADMIN_ROLE], false, "b2"), now));
        let shown = text(&second);
        assert!(shown.contains("Player\\_26"), "{page}: {shown}");
        assert!(!shown.contains("Player\\_25"), "{page}: {shown}");
        assert!(shown.ends_with("-# Page 2 of 2"), "{page}: {shown}");
        assert_eq!(
            turns(&second),
            [
                ("Previous", first_page.as_str(), false),
                ("Next", next.as_str(), true)
            ],
            "{page}"
        );
    }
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
    let page =
        panel_of(&core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "t1"), now)).clone();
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
        input("open:joining", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    ))
    .clone();
    assert_eq!(sections(&page), 10);
    assert!(text(&page).contains("-# And 2 more."), "{}", text(&page));
}

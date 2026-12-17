use super::members_page::{feed, four_members, list_of, listed, officer_clicks, officer_opens};
use super::panel::panel_of;
use super::*;

// The Members page lists four members. Steve is linked to <@7>, Alex was seen, and Bob is banned.
fn page_open() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(Settings {
        links: vec![super::auto_links::link(7, "Steve")],
        last_seen: vec![Seen {
            uuid: "0123456789abcdef0123456789abcdef".into(),
            name: "Alex".into(),
            at: std::time::UNIX_EPOCH + Duration::from_secs(1_690_000_000),
        }],
        bans: vec![Ban {
            uuid: "fedcba9876543210fedcba9876543210".into(),
            player: "Bob".into(),
            reason: "griefing".into(),
            officer: NonZeroU64::new(8).unwrap(),
            at: std::time::UNIX_EPOCH + Duration::from_secs(1_690_000_000),
            until: Some(std::time::UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
        }],
        lookups: false,
        ..settings()
    });
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    (core, later)
}

fn selects(panel: &Panel) -> Vec<&Select> {
    panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Select(select) => Some(select),
            _ => None,
        })
        .collect()
}

#[test]
fn each_members_page_has_a_select_menu_of_its_members() {
    let (mut core, later) = page_open();
    let page = officer_clicks(&mut core, "members:0", later);
    let options = |names: &[&str]| -> Vec<(String, String)> {
        names
            .iter()
            .map(|name| (name.to_string(), name.to_string()))
            .collect()
    };
    assert_eq!(
        selects(panel_of(&page)),
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            options: options(&["KRISTIAAAAAAAAAN", "Steve", "Alex", "Bob"]),
            selected: String::new(),
        }]
    );
}

#[test]
fn the_select_menu_of_the_second_page_holds_only_its_members() {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let mut list = vec![line("                             -- Member --")];
    list.extend((1..=27).map(|n| listed(&format!("[VIP] Player_{n:02} ●  "), &[false])));
    let later = now + Duration::from_secs(6);
    feed(&mut core, list_of(list), later);
    let page = officer_clicks(&mut core, "members:1", later);
    assert_eq!(
        selects(panel_of(&page)),
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            options: vec![
                ("Player_26".into(), "Player_26".into()),
                ("Player_27".into(), "Player_27".into()),
            ],
            selected: String::new(),
        }]
    );
}

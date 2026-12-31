use super::members_page::{
    BRIDGE_ACCOUNT, feed, four_members, list_of, listed, officer_opens, officer_presses,
};
use super::panel::panel_of;
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};

// The Members page lists four members, and its select menu picks a known member by UUID. Steve is linked to <@7>, Alex was seen, and Bob is banned.
pub(super) fn page_open() -> (Core, Instant) {
    page_open_with(Vec::new(), Vec::new())
}

pub(super) fn page_open_with(
    inactivity_notices: Vec<InactivityNotice>,
    role_permissions: Vec<RolePermissions>,
) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            inactivity_notices,
            role_permissions,
            links: vec![super::player_links::link(7, "Steve")],
            player_names: vec![
                PlayerName {
                    uuid: STEVE,
                    name: "Steve".into(),
                    at: wall(0),
                },
                PlayerName {
                    uuid: BOB,
                    name: "Bob".into(),
                    at: wall(0),
                },
                PlayerName {
                    uuid: ALEX,
                    name: "Alex".into(),
                    at: wall(0),
                },
            ],
            last_seen: vec![Seen {
                uuid: ALEX,
                at: std::time::UNIX_EPOCH + Duration::from_secs(1_690_000_000),
            }],
            bans: vec![Ban {
                uuid: BOB,
                reason: "griefing".into(),
                officer: NonZeroU64::new(8).unwrap(),
                at: std::time::UNIX_EPOCH + Duration::from_secs(1_690_000_000),
                until: Some(std::time::UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
                left_to_officer: false,
                accounts: [].into(),
            }],
            ..Kept::default()
        },
    ));
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    (core, later)
}

pub(super) fn selects(panel: &Panel) -> Vec<&Select> {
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
    let page = officer_presses(&mut core, "members:prev", later);
    let options = |members: &[(&str, PlayerUuid)]| -> Vec<(String, String)> {
        members
            .iter()
            .map(|(name, uuid)| (name.to_string(), uuid.to_string()))
            .collect()
    };
    assert_eq!(
        selects(panel_of(&page))[1..],
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            placeholder: "Pick a member on this page".into(),
            options: options(&[
                ("TIDEWATERRRRRRRR", BRIDGE_ACCOUNT),
                ("Steve", STEVE),
                ("Alex", ALEX),
                ("Bob", BOB),
            ]),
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
    list.extend((1..=22).map(|n| listed(&format!("[VIP] Player_{n:02} ●  "), &[false])));
    let later = now + Duration::from_secs(6);
    feed(&mut core, list_of(list), later);
    let page = officer_presses(&mut core, "members:next", later);
    assert_eq!(
        selects(panel_of(&page))[1..],
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            placeholder: "Pick a member on this page".into(),
            options: vec![
                ("Player_21".into(), "Player_21".into()),
                ("Player_22".into(), "Player_22".into()),
            ],
            selected: String::new(),
        }]
    );
}

pub(super) fn picks(core: &mut Core, value: &str, now: Instant) -> Vec<Action> {
    core.handle(
        super::panel::member_press(
            &format!("cfg:{}:members:card", super::panel::PANEL),
            &[value],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    )
}

fn card_button(command: &str, label: &str, danger: bool) -> PanelButton {
    PanelButton {
        id: format!("cfg:900:members:act:{command}:901"),
        label: label.into(),
        style: if danger {
            Style::Danger
        } else {
            Style::Secondary
        },
        disabled: false,
    }
}

// The card's buttons in their two rows, for the card that the pick with ID 901 opened.
pub(super) fn card_buttons() -> [Block; 2] {
    [
        Block::Buttons(vec![
            card_button("promote", "⬆️ Promote", false),
            card_button("demote", "⬇️ Demote", false),
            card_button("setrank", "🎖️ Set rank", false),
            card_button("mute", "🔇 Mute", false),
            card_button("unmute", "🔊 Unmute", false),
        ]),
        Block::Buttons(vec![
            card_button("kick", "👢 Kick", true),
            card_button("ban", "🔨 Ban", true),
        ]),
    ]
}

// The whole card in the panel, with the Back button that leads to the member list.
pub(super) fn card_panel(facts: &str, head: Option<PlayerUuid>, ban: &str) -> Vec<Block> {
    let mut blocks = vec![
        Block::Header {
            text: facts.into(),
            avatar: head.map(|uuid| format!("https://nmsr.nickac.dev/face/{uuid}?width=128")),
        },
        Block::Divider { big: false },
        Block::Text(ban.into()),
        Block::Divider { big: false },
    ];
    blocks.extend(card_buttons());
    blocks.extend([
        Block::Divider { big: true },
        Block::Buttons(vec![PanelButton {
            id: "cfg:900:members:back".into(),
            label: "Back".into(),
            style: Style::Secondary,
            disabled: false,
        }]),
    ]);
    blocks
}

// The text of the card's first block, with the member's facts.
pub(super) fn facts(actions: &[Action]) -> &str {
    match panel_of(actions).blocks.first() {
        Some(Block::Header { text, .. }) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn picking_a_member_turns_the_page_into_their_card() {
    let (mut core, later) = page_open();
    let picked = picks(&mut core, STEVE.as_str(), later);
    assert_eq!(
        panel_of(&picked).blocks,
        card_panel(
            "## Steve\nRank **Officer**\n🟢 Online now\nLinked to <@7>",
            Some(STEVE),
            "Not banned"
        )
    );
    assert!(component_count(panel_of(&picked)) <= COMPONENTS);
    let picked = picks(&mut core, ALEX.as_str(), later);
    assert_eq!(
        facts(&picked),
        "## Alex\nRank **Member**\n⚫ Seen <t:1690000000:R>\nNot linked"
    );
}

#[test]
fn back_returns_to_the_member_list() {
    let (mut core, later) = page_open();
    picks(&mut core, STEVE.as_str(), later);
    let list = officer_presses(&mut core, "members:back", later);
    let shown = super::panel::text(panel_of(&list));
    assert!(
        shown.starts_with("## Member list\n**Sort by**\n4 members"),
        "{shown}"
    );
    assert_eq!(selects(panel_of(&list)).len(), 2);
}

#[test]
fn the_card_of_a_member_who_is_away_shows_the_inactivity_notice() {
    let (mut core, later) = page_open_with(
        vec![InactivityNotice {
            member: NonZeroU64::new(7).unwrap(),
            reason: "vacation".into(),
            until: unix_time(1_701_000_000),
        }],
        Vec::new(),
    );
    let picked = picks(&mut core, STEVE.as_str(), later);
    assert_eq!(
        facts(&picked),
        "## Steve\nRank **Officer**\n🟢 Online now\nLinked to <@7>\n\
         Away until <t:1701000000:f>\n-# vacation"
    );
}

// Bob was never seen online, so his card shows no last seen text.
#[test]
fn the_card_of_a_banned_member_shows_the_ban() {
    let (mut core, later) = page_open();
    let picked = picks(&mut core, BOB.as_str(), later);
    assert_eq!(
        panel_of(&picked).blocks,
        card_panel(
            "## Bob\nRank **Member**\nNot linked",
            Some(BOB),
            "🚫 **Banned**, ends <t:1800000000:R>\n-# griefing · by <@8>"
        )
    );
}

// The card follows the UUID, so a member whom the directory has not named yet gets no card. The
// pick is a name that the directory never heard.
#[test]
fn picking_a_member_whom_the_directory_does_not_know_opens_no_card() {
    let (mut core, later) = page_open();
    let picked = picks(&mut core, "Notch", later);
    assert_eq!(
        super::joining_page::private_text(&picked),
        "Hybridge is still looking up Notch. Pick them again in a minute."
    );
    let page = officer_presses(&mut core, "members:prev", later);
    assert!(
        !matches!(panel_of(&page).blocks.first(), Some(Block::Header { .. })),
        "{page:?}"
    );
}

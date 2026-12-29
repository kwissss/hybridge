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

pub(super) fn card_picked(core: &mut Core, value: &str, roles: &[u64], now: Instant) -> Panel {
    let pick = super::panel::member_press(
        &format!("cfg:{}:members:card", super::panel::PANEL),
        &[value],
        roles,
        true,
        "s1",
    );
    panel_of(&core.handle(pick, now)).clone()
}

// The labels of the grey buttons without their emojis, and the line under the buttons.
pub(super) fn grey(card: &Panel) -> (Vec<&str>, Option<&str>) {
    let mut labels = Vec::new();
    let mut footnote = None;
    for block in &card.blocks {
        match block {
            Block::Buttons(buttons) => labels.extend(
                buttons
                    .iter()
                    .filter(|button| button.disabled)
                    .filter_map(|button| button.label.split_once(' '))
                    .map(|(_, label)| label),
            ),
            Block::Text(text) | Block::Section { text, .. } if text.starts_with("-# ") => {
                footnote = Some(text.as_str())
            }
            _ => {}
        }
    }
    (labels, footnote)
}

const GAME_BUTTONS: [&str; 6] = ["Promote", "Demote", "Set rank", "Mute", "Unmute", "Kick"];
const ALL_BUTTONS: [&str; 7] = [
    "Promote", "Demote", "Set rank", "Mute", "Unmute", "Kick", "Ban",
];
const NEEDS_A_ROLE: &str = "-# You need an officer role for the grey buttons.";
const TOO_HIGH: &str = "-# Their rank is too high for the bridge account.";

// Manage Server opens the panel, but only the roles give the level of the card's commands.
#[test]
fn a_viewer_without_an_officer_role_sees_every_button_grey() {
    let (mut core, later) = page_open();
    let card = card_picked(&mut core, ALEX.as_str(), &[], later);
    assert_eq!(grey(&card), (ALL_BUTTONS.to_vec(), Some(NEEDS_A_ROLE)));
    let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
    assert_eq!(grey(&card), (vec![], None));
}

pub(super) const KICKER_ROLE: u64 = 55;

#[test]
fn a_role_with_a_command_permission_turns_on_that_button() {
    let (mut core, later) = page_open_with(
        Vec::new(),
        vec![RolePermissions {
            role: NonZeroU64::new(KICKER_ROLE).unwrap(),
            commands: vec!["kick".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
    );
    let card = card_picked(&mut core, ALEX.as_str(), &[KICKER_ROLE], later);
    assert_eq!(
        grey(&card),
        (
            vec!["Promote", "Demote", "Set rank", "Mute", "Unmute", "Ban"],
            Some(NEEDS_A_ROLE)
        )
    );
}

// The bridge account reads its rank's permissions once the member list shows it in a guild.
fn permissions_read(core: &mut Core, permissions: &[&str], now: Instant) {
    let lines = [
        "-----------------------------------------------------",
        "Recruit Rank Permissions",
    ]
    .into_iter()
    .map(String::from)
    .chain(permissions.iter().map(|name| format!(" - {name}")))
    .chain(["-----------------------------------------------------".to_string()]);
    for text in lines {
        core.handle(line(&text), now);
    }
}

// Each row is a read of the bridge account's rank with these permissions.
#[test]
fn a_button_that_needs_a_guild_permission_of_the_bridge_account_is_grey_without_it() {
    let rows: [(&[&str], Vec<&str>, Option<&str>); 3] = [
        (
            &[
                "Change ranks",
                "Invite members",
                "Kick Members",
                "Mute Members",
            ],
            vec![],
            None,
        ),
        (
            &["Change ranks", "Invite members", "Kick Members"],
            vec!["Mute", "Unmute"],
            Some(
                "-# Mute and Unmute are off until the bridge account's rank has Mute Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
            ),
        ),
        (
            &["Modify Guild MOTD"],
            GAME_BUTTONS.to_vec(),
            Some(
                "-# Promote, Demote, Set rank, Mute, Unmute, and Kick are off until the bridge account's rank has Change ranks, Mute Members, and Kick Members. The Guild Master can add them to that rank, or a member with Change ranks can move the bridge account to a rank that has them.",
            ),
        ),
    ];
    for (permissions, buttons, footnote) in rows {
        let (mut core, later) = page_open();
        permissions_read(&mut core, permissions, later);
        let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
        assert_eq!(grey(&card), (buttons, footnote), "{permissions:?}");
    }
}

// Like a page with a game permission notice, the card tries again at once every permission that
// its grey buttons need, and reads the permissions.
#[test]
fn check_again_under_the_buttons_turns_them_back_on_and_reads_the_permissions() {
    let rows: [(&[&str], &str); 2] = [
        (
            &["Change ranks", "Invite members", "Kick Members"],
            "-# Mute and Unmute are off until the bridge account's rank has Mute Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
        ),
        (
            &["Invite members"],
            "-# Promote, Demote, Set rank, Mute, Unmute, and Kick are off until the bridge account's rank has Change ranks, Mute Members, and Kick Members. The Guild Master can add them to that rank, or a member with Change ranks can move the bridge account to a rank that has them.",
        ),
    ];
    for (permissions, footnote) in rows {
        let (mut core, later) = page_open();
        permissions_read(&mut core, permissions, later);
        let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
        let check_again = format!("cfg:{}:check_again:members", super::panel::PANEL);
        let footnote = Block::Section {
            text: footnote.into(),
            button: PanelButton {
                id: check_again.clone(),
                label: "Check again".into(),
                style: Style::Secondary,
                disabled: false,
            },
        };
        assert!(card.blocks.contains(&footnote), "{card:#?}");
        let pressed = super::panel::member_press(&check_again, &[], &[OFFICER_ROLE], false, "b1");
        let checked = core.handle(pressed, later);
        assert_eq!(grey(panel_of(&checked)), (vec![], None), "{permissions:?}");
        assert!(
            sends_over_time(&mut core, checked, later)
                .contains(&Action::SendInGame("g mypermissions".into()))
        );
    }
}

// Hypixel lists every permission of the bridge account's rank and answers the guild info, and
// the page opens again a minute later and reads this member list.
fn relisted(core: &mut Core, rows: Vec<Event>, now: Instant) -> Instant {
    all_permissions(core, now);
    guild_info_answered(core, now);
    let now = now + Duration::from_secs(60);
    let opened = officer_opens(core, now);
    sends_over_time(core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(core, list_of(rows), later);
    later
}

// The bridge account is an Officer under Bob, the Guild Master.
pub(super) fn account_an_officer(core: &mut Core, now: Instant) -> Instant {
    let rows = vec![
        line("                             -- Guild Master --"),
        listed("[MVP+] Bob ●  ", &[false]),
        line(""),
        line("                             -- Officer --"),
        listed(&format!("{}Steve ●  ", ONLINE_LIST[4]), &[true, true]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  ", &[false]),
    ];
    relisted(core, rows, now)
}

#[test]
fn a_game_button_for_a_member_at_or_above_the_bridge_account_is_grey() {
    let (mut core, now) = page_open();
    let later = account_an_officer(&mut core, now);
    for player in [BOB, STEVE] {
        let card = card_picked(&mut core, player.as_str(), &[OFFICER_ROLE], later);
        assert_eq!(
            grey(&card),
            (GAME_BUTTONS.to_vec(), Some(TOO_HIGH)),
            "{player}"
        );
    }
    let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
    assert_eq!(grey(&card), (vec![], None));
}

// Without the bridge account in the member list, its rank is not known, but nobody acts on the
// Guild Master.
#[test]
fn a_game_button_for_the_guild_master_is_grey_while_the_bridge_accounts_rank_is_not_known() {
    let (mut core, now) = page_open();
    let rows = vec![
        line("                             -- Guild Master --"),
        listed("[MVP+] Bob ●  ", &[false]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  ", &[false]),
    ];
    let later = relisted(&mut core, rows, now);
    let card = card_picked(&mut core, BOB.as_str(), &[OFFICER_ROLE], later);
    assert_eq!(grey(&card), (GAME_BUTTONS.to_vec(), Some(TOO_HIGH)));
    let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
    assert_eq!(grey(&card), (vec![], None));
}

// Each grey button gives its first reason: the viewer's level, then the member's rank.
#[test]
fn the_line_under_the_buttons_gives_each_reason_once() {
    let (mut core, later) = page_open_with(
        Vec::new(),
        vec![RolePermissions {
            role: NonZeroU64::new(KICKER_ROLE).unwrap(),
            commands: vec!["kick".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
    );
    let later = account_an_officer(&mut core, later);
    let card = card_picked(&mut core, BOB.as_str(), &[KICKER_ROLE], later);
    assert_eq!(
        grey(&card),
        (
            ALL_BUTTONS.to_vec(),
            Some(
                "-# You need an officer role for the grey buttons. Their rank is too high for the bridge account."
            )
        )
    );
}

#[test]
fn an_officer_role_with_a_command_turned_off_greys_out_that_button() {
    let (mut core, later) = page_open_with(
        Vec::new(),
        vec![RolePermissions {
            role: NonZeroU64::new(OFFICER_ROLE).unwrap(),
            commands: Vec::new(),
            turned_off: vec!["kick".into()],
            rank_ceiling: None,
        }],
    );
    let card = card_picked(&mut core, ALEX.as_str(), &[OFFICER_ROLE], later);
    assert_eq!(
        grey(&card),
        (
            vec!["Kick"],
            Some("-# Your roles can't use the grey buttons.")
        )
    );
}

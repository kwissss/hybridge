use super::members_page::{
    BRIDGE_ACCOUNT, feed, four_members, list_of, listed, officer_clicks, officer_opens,
};
use super::panel::panel_of;
use super::*;

// The Members page lists four members, and its select menu picks a known member by UUID. Steve is linked to <@7>, Alex was seen, and Bob is banned.
pub(super) fn page_open() -> (Core, Instant) {
    page_open_with(Vec::new(), Vec::new())
}

fn page_open_with(
    inactivity_notices: Vec<InactivityNotice>,
    role_permissions: Vec<RolePermissions>,
) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            inactivity_notices,
            role_permissions,
            links: vec![super::auto_links::link(7, "Steve")],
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
    let page = officer_clicks(&mut core, "members:page:0", later);
    let options = |members: &[(&str, PlayerUuid)]| -> Vec<(String, String)> {
        members
            .iter()
            .map(|(name, uuid)| (name.to_string(), uuid.to_string()))
            .collect()
    };
    assert_eq!(
        selects(panel_of(&page)),
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            placeholder: "Pick a member on this page".into(),
            options: options(&[
                ("KRISTIAAAAAAAAAN", BRIDGE_ACCOUNT),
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
    list.extend((1..=27).map(|n| listed(&format!("[VIP] Player_{n:02} ●  "), &[false])));
    let later = now + Duration::from_secs(6);
    feed(&mut core, list_of(list), later);
    let page = officer_clicks(&mut core, "members:page:1", later);
    assert_eq!(
        selects(panel_of(&page)),
        [&Select::Choice {
            id: "cfg:900:members:card".into(),
            placeholder: "Pick a member on this page".into(),
            options: vec![
                ("Player_26".into(), "Player_26".into()),
                ("Player_27".into(), "Player_27".into()),
            ],
            selected: String::new(),
        }]
    );
}

fn picks(core: &mut Core, value: &str, now: Instant) -> Vec<Action> {
    core.handle(
        super::panel::input(
            &format!("cfg:{}:members:card", super::panel::PANEL),
            &[value],
            &[OFFICER_ROLE],
            false,
            "s1",
        ),
        now,
    )
}

fn card_button(command: &str, player: &str, label: &'static str, emoji: &'static str) -> Button {
    Button {
        id: format!("member:{command}:{player}"),
        label,
        danger: matches!(command, "kick" | "ban"),
        emoji: Some(emoji),
        disabled: false,
    }
}

pub(super) fn card_buttons(player: &str) -> Vec<Button> {
    vec![
        card_button("promote", player, "Promote", "⬆️"),
        card_button("demote", player, "Demote", "⬇️"),
        card_button("setrank", player, "Set rank", "🎖️"),
        card_button("mute", player, "Mute", "🔇"),
        card_button("unmute", player, "Unmute", "🔊"),
        card_button("kick", player, "Kick", "👢"),
        card_button("ban", player, "Ban", "🔨"),
    ]
}

pub(super) fn private_card(card: Card) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(901).unwrap(),
            token: "s1".into(),
        },
        response: Response::PrivateCard(card),
    }
}

#[test]
fn picking_a_member_opens_a_private_card() {
    let (mut core, later) = page_open();
    assert_eq!(
        picks(&mut core, STEVE.as_str(), later),
        [private_card(Card {
            color: 0x5865F2,
            head: Some(CardHead::Thumbnail(STEVE)),
            sections: vec![
                "## Steve\nRank **Officer**\n🟢 Online now\nLinked to <@7>".into(),
                "Not banned".into(),
            ],
            buttons: card_buttons("Steve"),
            footnote: None,
            spaced: false,
        })]
    );
    assert_eq!(
        picks(&mut core, ALEX.as_str(), later),
        [private_card(Card {
            color: 0x5865F2,
            head: Some(CardHead::Thumbnail(ALEX)),
            sections: vec![
                "## Alex\nRank **Member**\n⚫ Seen <t:1690000000:R>\nNot linked".into(),
                "Not banned".into(),
            ],
            buttons: card_buttons("Alex"),
            footnote: None,
            spaced: false,
        })]
    );
}

// A pick names the member, and the rank is found only by UUID, so the card of a member whose
// UUID the directory does not know yet shows no rank.
#[test]
fn the_card_of_a_member_whom_the_directory_does_not_know_yet_shows_no_rank() {
    let (mut core, now) = ready_core();
    let opened = officer_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = vec![
        line("                             -- Member --"),
        listed("[VIP] Alex ●  ", &[false]),
    ];
    feed(&mut core, list_of(list), later);
    let actions = picks(&mut core, "Alex", later);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card.sections[0],
        "## Alex\nRank **not known yet**\n⚫ Not seen yet\nNot linked"
    );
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
    let actions = picks(&mut core, STEVE.as_str(), later);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card.sections[0],
        "## Steve\nRank **Officer**\n🟢 Online now\nLinked to <@7>\n\
         Away until <t:1701000000:f>\n-# vacation"
    );
}

#[test]
fn the_card_of_a_banned_member_shows_the_ban() {
    let (mut core, later) = page_open();
    assert_eq!(
        picks(&mut core, BOB.as_str(), later),
        [private_card(Card {
            color: RED,
            head: Some(CardHead::Thumbnail(BOB)),
            sections: vec![
                "## Bob\nRank **Member**\n⚫ Not seen yet\nNot linked".into(),
                "🚫 **Banned**, ends <t:1800000000:R>\n-# griefing · by <@8>".into(),
            ],
            buttons: card_buttons("Bob"),
            footnote: None,
            spaced: false,
        })]
    );
}

// A ban follows the UUID, so a name alone cannot show whether the player is banned. The login
// names the bridge account, so the pick is a name that the directory never heard.
#[test]
fn the_card_of_a_member_whom_the_directory_does_not_know_says_so() {
    let (mut core, later) = page_open();
    let actions = picks(&mut core, "Notch", later);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    assert_eq!(
        card.sections[1],
        "Can't show bans yet, because Hybridge is still looking up this player. Pick them again in a minute."
    );
}

fn card_picked(core: &mut Core, value: &str, roles: &[u64], now: Instant) -> Card {
    let pick = super::panel::input(
        &format!("cfg:{}:members:card", super::panel::PANEL),
        &[value],
        roles,
        true,
        "s1",
    );
    let mut actions = core.handle(pick, now);
    match actions.pop() {
        Some(Action::Respond {
            response: Response::PrivateCard(card),
            ..
        }) if actions.is_empty() => card,
        other => panic!("{other:?}"),
    }
}

// The labels of the grey buttons, and the line under the buttons.
fn grey(card: &Card) -> (Vec<&str>, Option<&str>) {
    let labels = card.buttons.iter().filter(|button| button.disabled);
    let labels = labels.map(|button| button.label).collect();
    (labels, card.footnote.as_deref())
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

const KICKER_ROLE: u64 = 55;

#[test]
fn a_role_with_a_command_permission_turns_on_that_button() {
    let (mut core, later) = page_open_with(
        Vec::new(),
        vec![RolePermissions {
            role: NonZeroU64::new(KICKER_ROLE).unwrap(),
            commands: vec!["kick".into()],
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

// The bridge account reads its rank's permissions after the login, once it shows in a guild.
fn permissions_read(core: &mut Core, permissions: &[&str], now: Instant) {
    let back = core.handle(line(super::own_permissions::ONLINE_LINE_BACK), now);
    sends_over_time(core, back, now);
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
                "-# Mute and Unmute are off until the bridge account's rank has the Mute Members permission.",
            ),
        ),
        (
            &["Modify Guild MOTD"],
            GAME_BUTTONS.to_vec(),
            Some(
                "-# Promote, Demote, Set rank, Mute, Unmute, and Kick are off until the bridge account's rank has the Change ranks, Mute Members, and Kick Members permissions.",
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

// The page opens again and reads this member list.
fn relisted(core: &mut Core, rows: Vec<Event>, now: Instant) -> Instant {
    let opened = officer_opens(core, now);
    sends_over_time(core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(core, list_of(rows), later);
    later
}

// The bridge account is an Officer under Bob, the Guild Master.
fn account_an_officer(core: &mut Core, now: Instant) -> Instant {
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

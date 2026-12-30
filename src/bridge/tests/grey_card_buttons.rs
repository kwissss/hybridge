use super::member_card::{page_open, page_open_with};
use super::members_page::{feed, list_of, listed, officer_opens};
use super::panel::panel_of;
use super::*;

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

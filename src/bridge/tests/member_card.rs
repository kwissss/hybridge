use super::members_page::{
    BRIDGE_ACCOUNT, feed, four_members, list_of, listed, officer_clicks, officer_opens,
};
use super::panel::panel_of;
use super::*;

// The Members page lists four members, and its select menu picks a known member by UUID. Steve is linked to <@7>, Alex was seen, and Bob is banned.
pub(super) fn page_open() -> (Core, Instant) {
    page_open_with(Vec::new())
}

fn page_open_with(inactivity_notices: Vec<InactivityNotice>) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            inactivity_notices,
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

fn card_button(command: &str, player: &str, label: &'static str, danger: bool) -> Button {
    Button {
        id: format!("member:{command}:{player}"),
        label,
        danger,
    }
}

pub(super) fn card_buttons(player: &str) -> Vec<Button> {
    vec![
        card_button("promote", player, "Promote", false),
        card_button("demote", player, "Demote", false),
        card_button("setrank", player, "Set rank", false),
        card_button("mute", player, "Mute", false),
        card_button("unmute", player, "Unmute", false),
        card_button("kick", player, "Kick", true),
        card_button("ban", player, "Ban", true),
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
    let (mut core, later) = page_open_with(vec![InactivityNotice {
        member: NonZeroU64::new(7).unwrap(),
        reason: "vacation".into(),
        until: unix_time(1_701_000_000),
    }]);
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

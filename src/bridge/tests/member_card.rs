use super::daily_limits::counted;
use super::members_page::{
    BRIDGE_ACCOUNT, feed, four_members, list_of, listed, officer_clicks, officer_opens,
};
use super::moderation::{KICKED, OFFICER, audit, press, result};
use super::panel::panel_of;
use super::*;

// The Members page lists four members, and its select menu picks a known member by UUID. Steve is linked to <@7>, Alex was seen, and Bob is banned.
fn page_open() -> (Core, Instant) {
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
            placeholder: "Pick a member".into(),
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
            placeholder: "Pick a member".into(),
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

fn card_buttons(player: &str) -> Vec<Button> {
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

fn private_card(card: Card) -> Action {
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

fn press_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: "b1".into(),
    }
}

fn submit_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(800).unwrap(),
        token: "m1".into(),
    }
}

// The form of a card button, sent by a member with these roles.
fn card_submit(modal: &str, values: &[&str], roles: &[u64]) -> Event {
    Event::ModalSubmit(ModalSubmit {
        interaction: submit_interaction(),
        modal: modal.into(),
        values: values.iter().map(|&value| value.into()).collect(),
        user: OFFICER,
        author: user("Alice"),
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
    })
}

fn deferred(interaction: Interaction) -> Action {
    Action::Respond {
        interaction,
        response: Response::Deferred { ephemeral: true },
    }
}

#[test]
fn a_button_without_more_arguments_runs_its_command_at_once() {
    let rows = [
        (
            "member:promote:Steve",
            "g promote Steve",
            "Promote",
            "Member promoted",
            "[VIP] Steve was promoted from Member to Officer",
        ),
        (
            "member:demote:Steve",
            "g demote Steve",
            "Demote",
            "Member demoted",
            "[VIP] Steve was demoted from Officer to Member",
        ),
        (
            "member:unmute:Steve",
            "g unmute Steve",
            "Unmute",
            "Member unmuted",
            "[MVP+] KRISTIAAAAAAAAAN has unmuted [VIP] Steve",
        ),
    ];
    for (button, game_line, title, done, reply) in rows {
        let (mut core, now) = ranked_core_with(ranked_kept());
        assert_eq!(
            core.handle(press(button, "b1"), now),
            [
                deferred(press_interaction()),
                Action::SendInGame(game_line.into())
            ],
            "{button}"
        );
        let answered = core.handle(line(reply), now);
        assert_eq!(
            answered[..2],
            [
                result("b1", title, reply, GREEN),
                entry_at(
                    done,
                    reply,
                    GREEN,
                    Some(STEVE),
                    &[("Player", "Steve"), ("By", "<@7>")],
                    3
                )
            ],
            "{button}"
        );
    }
}

fn form(id: &str, title: &str, fields: &[(&str, u16, bool)]) -> Action {
    Action::PanelRespond {
        interaction: press_interaction(),
        response: PanelResponse::Form {
            id: id.into(),
            title: title.into(),
            fields: fields
                .iter()
                .map(|&(label, max_length, required)| FormField {
                    label: label.into(),
                    value: String::new(),
                    long: false,
                    max_length,
                    required,
                })
                .collect(),
        },
    }
}

#[test]
fn a_button_with_more_arguments_asks_for_them_in_a_form() {
    let (mut core, now) = ready_core();
    let rows = [
        (
            "member:setrank:Steve",
            form(
                "member:setrank:Steve",
                "Set rank: Steve",
                &[("Rank", 32, true)],
            ),
        ),
        (
            "member:mute:Steve",
            form(
                "member:mute:Steve",
                "Mute: Steve",
                &[("Duration, such as 30m or 2 weeks", 32, true)],
            ),
        ),
        (
            "member:kick:Steve",
            form("member:kick:Steve", "Kick: Steve", &[("Reason", 100, true)]),
        ),
        (
            "member:ban:Steve",
            form(
                "member:ban:Steve",
                "Ban: Steve",
                &[
                    ("Reason", 100, true),
                    ("Duration, such as 30d. Empty for forever", 32, false),
                ],
            ),
        ),
    ];
    for (button, expected) in rows {
        assert_eq!(
            core.handle(press(button, "b1"), now),
            [expected],
            "{button}"
        );
    }
}

#[test]
fn a_submitted_form_runs_the_command_with_its_answers() {
    let officer = [OFFICER_ROLE];
    let (mut core, now) = ranked_core_with(ranked_kept());
    assert_eq!(
        core.handle(
            card_submit("member:setrank:Steve", &["Officer"], &officer),
            now
        ),
        [
            deferred(submit_interaction()),
            Action::SendInGame("g setrank Steve Officer".into())
        ]
    );
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(card_submit("member:mute:Steve", &["1h"], &officer), now),
        [
            deferred(submit_interaction()),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 2)])),
            Action::SendInGame("g mute Steve 1h".into())
        ]
    );
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(
            card_submit("member:ban:Steve", &["griefing", ""], &officer),
            now
        ),
        [
            deferred(submit_interaction()),
            Action::Fetch(Fetch::UuidOfName("steve".into()))
        ]
    );
}

#[test]
fn a_kick_from_the_card_asks_for_the_confirmation_and_the_name() {
    let (mut core, now) = ready_core();
    let asked = core.handle(
        card_submit("member:kick:Steve", &["spam"], &[OFFICER_ROLE]),
        now,
    );
    assert_eq!(
        asked,
        [Action::Respond {
            interaction: submit_interaction(),
            response: Response::PrivateCard(Card {
                buttons: vec![
                    Button {
                        id: "confirm:800".into(),
                        label: "Confirm",
                        danger: true,
                    },
                    Button {
                        id: "cancel:800".into(),
                        label: "Cancel",
                        danger: false,
                    },
                ],
                ..answer("Kick", "Kick Steve? Reason: spam", YELLOW)
            }),
        }]
    );
    let checked = core.handle(press("confirm:800", "b1"), now);
    assert!(
        matches!(&checked[..], [Action::Respond { response: Response::Modal { id, .. }, .. }] if id == "check:800"),
        "{checked:?}"
    );
    let kicked = core.handle(card_submit("check:800", &["Steve"], &[OFFICER_ROLE]), now);
    assert!(
        kicked.contains(&Action::SendInGame("g kick Steve spam".into())),
        "{kicked:?}"
    );
    assert_eq!(
        core.handle(line(KICKED), now)[..2],
        [
            result("m1", "Kick", KICKED, GREEN),
            entry(
                "Member kicked",
                KICKED,
                GREEN,
                None,
                &[("Player", "Steve"), ("By", "<@7>"), ("Reason", "spam")]
            )
        ]
    );
}

fn refusal(interaction: Interaction, text: &str) -> Action {
    Action::Respond {
        interaction,
        response: Response::PrivateCard(answer("Not allowed", text, RED)),
    }
}

#[test]
fn a_member_without_the_right_gets_the_refusal_of_the_command() {
    let (mut core, now) = ready_core();
    let press = Event::ButtonPress(ButtonPress {
        roles: Vec::new(),
        ..match press("member:kick:Steve", "b1") {
            Event::ButtonPress(press) => press,
            _ => unreachable!(),
        }
    });
    let text = "Only officers can use /kick.";
    assert_eq!(
        core.handle(press, now),
        [
            refusal(press_interaction(), text),
            audit("Kick", "/kick Steve", text, RED)
        ]
    );
    let text = "Only officers can use /mute.";
    assert_eq!(
        core.handle(card_submit("member:mute:Steve", &["1h"], &[]), now),
        [
            refusal(submit_interaction(), text),
            audit("Mute", "/mute Steve 1h", text, RED)
        ]
    );
}

#[test]
fn a_form_answer_that_the_command_refuses_gets_its_refusal() {
    let (mut core, now) = ready_core();
    let text = "Hypixel mutes for 30 days at most. Write a shorter duration.";
    assert_eq!(
        core.handle(
            card_submit("member:mute:Steve", &["45 days"], &[OFFICER_ROLE]),
            now
        ),
        [
            Action::Respond {
                interaction: submit_interaction(),
                response: Response::PrivateCard(answer("Mute", text, RED)),
            },
            audit("Mute", "/mute Steve 45 days", text, RED)
        ]
    );
}

#[test]
fn a_kick_from_the_card_over_the_daily_limit_is_refused() {
    let (mut core, now) = ready_core_with((
        settings().with_kick_limit(Some(1)),
        Kept {
            limit_uses: vec![counted(DailyLimit::Kick, 0)],
            ..Kept::default()
        },
    ));
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086400:R>.";
    assert_eq!(
        core.handle(
            card_submit("member:kick:Steve", &["spam"], &[OFFICER_ROLE]),
            now
        ),
        [
            Action::Respond {
                interaction: submit_interaction(),
                response: Response::PrivateCard(answer("Kick", text, RED)),
            },
            audit("Kick", "/kick Steve spam", text, RED),
            alert(
                "<@7> reached the daily limit of 1 kick, so /kick Steve spam did not run.",
                RED
            ),
        ]
    );
}

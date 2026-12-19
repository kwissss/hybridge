use super::daily_limits::counted;
use super::moderation::{KICKED, OFFICER, audit, press, result};
use super::*;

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
    let (mut core, now) = ranked_core_with(ranked_kept());
    assert_eq!(
        core.handle(card_submit("member:mute:Steve", &["1h"], &officer), now),
        [
            deferred(submit_interaction()),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 3)])),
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
    let (mut core, now) = ranked_core_with(ranked_kept());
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
                        emoji: None,
                        disabled: false,
                    },
                    Button {
                        id: "cancel:800".into(),
                        label: "Cancel",
                        danger: false,
                        emoji: None,
                        disabled: false,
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
            entry_at(
                "Member kicked",
                KICKED,
                GREEN,
                Some(STEVE),
                &[("Player", "Steve"), ("By", "<@7>"), ("Reason", "spam")],
                3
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
        manager: false,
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

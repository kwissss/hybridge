use super::invitations::{OUTSIDE_GUILD, admin_press, was_in_a_guild};
use super::moderation::result;
use super::*;

// Shaped like an invitation captured on 2026-12-19, with made-up names. Its "/guild accept"
// hint named the guild's Guild Master, not the inviter, and Hypixel refused the inviter's name.
const OTHER_NAME: &str = "-----------------------------------------------------\n[VIP] Alex has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

// Captured on 2026-12-19, with a made-up name.
const NOT_INVITED: &str =
    "You haven't been invited to a guild by Steve, or the invitation has expired!";

#[test]
fn an_invitation_shows_the_inviter_and_its_button_accepts_the_hinted_name() {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    assert_eq!(
        core.handle(line(OTHER_NAME), now),
        [Action::Alert {
            channel: Some(LOG_CHANNEL),
            card: Card {
                buttons: vec![Button {
                    id: "invitation-accept:Steve".into(),
                    label: "Accept",
                    danger: false,
                    emoji: None,
                    disabled: false,
                }],
                ..answer(
                    "Invitation",
                    "**Alex** invited the bridge account to join **MyGuild**. Accept only if it's your guild.",
                    YELLOW,
                )
            },
        }]
    );
}

#[test]
fn the_first_invitation_is_accepted_with_the_hinted_name() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line(OTHER_NAME), now);
    assert!(
        actions.contains(&alert(
            "The bridge account accepts Alex's invitation to join MyGuild.",
            YELLOW
        )),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now).first(),
        Some(&Action::SendInGame("g accept Steve".into()))
    );
}

#[test]
fn an_expired_invitation_answers_the_button_and_the_next_refusal_does_not() {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    core.handle(line(OUTSIDE_GUILD), now);
    core.handle(line(OTHER_NAME), now);
    let pressed = core.handle(admin_press(), now);
    sends_over_time(&mut core, pressed, now);
    let answered = core.handle(line(NOT_INVITED), now);
    assert!(
        answered.contains(&result("b1", "Accept invitation", NOT_INVITED, RED)),
        "{answered:?}"
    );
    let later = core.handle(line(OUTSIDE_GUILD), now);
    assert!(
        !later
            .iter()
            .any(|action| matches!(action, Action::EditResponse { .. })),
        "{later:?}"
    );
}

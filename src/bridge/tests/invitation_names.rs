use super::invitations::{OUTSIDE_GUILD, admin_press, was_in_a_guild};
use super::moderation::{button_interaction, result};
use super::player_links::directory_knows;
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
            kind: AlertKind::Invitation,
            card: Card {
                buttons: vec![Button {
                    id: "invitation-accept:Steve:Alex:MyGuild".into(),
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
            AlertKind::InvitationAccepted,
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
        answered.contains(&result(
            button_interaction("b1"),
            "Accept invitation",
            NOT_INVITED,
            RED
        )),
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

// The hinted name can be the Guild Master's, whom the directory knows. The entry names who
// invited the account and to which guild, and shows no player.
#[test]
fn the_accepted_invitations_entry_names_the_inviter_and_the_guild() {
    let (mut core, now) = ready_core_with(Kept {
        player_names: directory_knows(&["Steve"]),
        ..was_in_a_guild()
    });
    core.handle(line(OUTSIDE_GUILD), now);
    core.handle(line(OTHER_NAME), now);
    let pressed = core.handle(other_name_press(), now);
    sends_over_time(&mut core, pressed, now);
    let answered = core.handle(line(ACCOUNT_JOINED), now);
    assert!(
        answered.contains(&entry_at(
            "Invitation accepted",
            ACCOUNT_JOINED,
            GREEN,
            None,
            &[("Inviter", "Alex"), ("Guild", "MyGuild"), ("By", "<@7>")],
            2
        )),
        "{answered:?}"
    );
}

fn other_name_press() -> Event {
    Event::Press(Press {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        kind: PressKind::Control,
        control: "invitation-accept:Steve:Alex:MyGuild".into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: NonZeroU64::new(7).unwrap(),
        name: "Alice".into(),
        avatar: String::new(),
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        manager: false,
        server: Some(SERVER),
    })
}

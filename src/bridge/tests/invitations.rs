use super::moderation::{
    OFFICER, audit, audit_at, button_interaction, officer_slash, press, result, slash_interaction,
};
use super::*;

// Shaped like a guild invitation captured on 2026-12-19, with made-up names.
pub(super) const INVITATION: &str = "-----------------------------------------------------\n[MVP++] Steve has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

#[test]
fn an_account_never_in_a_guild_accepts_an_invitation_at_once() {
    let (mut core, now) = ready_core();
    let (sent, rest): (Vec<Action>, Vec<Action>) = core
        .handle(line(INVITATION), now)
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        rest,
        [alert(
            AlertKind::InvitationAccepted,
            "The bridge account accepts Steve's invitation to join MyGuild.",
            YELLOW
        )]
    );
    assert_eq!(
        sends_over_time(&mut core, sent, now),
        [Action::SendInGame("g accept Steve".into())]
    );
}

#[test]
fn an_account_in_a_guild_ignores_invitations() {
    let (mut core, now) = settled_core();
    let actions = core.handle(line(INVITATION), now);
    assert_eq!(actions, []);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

pub(super) const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

pub(super) fn was_in_a_guild() -> Kept {
    Kept {
        been_in_guild: true,
        ..Kept::default()
    }
}

fn invitation_alert() -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        kind: AlertKind::Invitation,
        card: Card {
            buttons: vec![Button {
                id: "invitation-accept:Steve:Steve:MyGuild".into(),
                label: "Accept",
                danger: false,
                emoji: None,
                disabled: false,
            }],
            ..answer(
                "Invitation",
                "**Steve** invited the bridge account to join **MyGuild**. Accept only if it's your guild.",
                YELLOW,
            )
        },
    }
}

#[test]
fn an_account_that_was_in_a_guild_asks_admins_about_an_invitation() {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    let actions = core.handle(line(INVITATION), now);
    assert_eq!(actions, [invitation_alert()]);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

#[test]
fn the_bridge_keeps_that_the_account_was_in_a_guild() {
    let (mut core, now) = ready_core();
    let saved = Action::Save(Part::BeenInGuild(true));
    assert!(feed_online_list(&mut core, now).contains(&saved));
    core.handle(line(super::account_leaves::LEFT), now);
    let joined = core.handle(line(ACCOUNT_JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(6);
    let again = feed_online_list(&mut core, later);
    assert!(!again.contains(&saved), "{again:?}");
}

#[test]
fn a_kicked_account_asks_admins_about_an_invitation() {
    let (mut core, now) = settled_core();
    core.handle(line(super::account_leaves::KICKED), now);
    let actions = core.handle(line(INVITATION), now);
    assert_eq!(actions, [invitation_alert()]);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.

fn invitation_press(roles: Vec<NonZeroU64>, manager: bool) -> Event {
    Event::Press(Press {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        kind: PressKind::Control,
        control: "invitation-accept:Steve:Steve:MyGuild".into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: OFFICER,
        name: "Alice".into(),
        avatar: String::new(),
        roles,
        manager,
        server: Some(SERVER),
    })
}

pub(super) fn admin_press() -> Event {
    invitation_press(vec![NonZeroU64::new(ADMIN_ROLE).unwrap()], false)
}

fn press_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: "b1".into(),
    }
}

// The bridge account was kicked, so Hypixel's invitation waits for an admin.
fn kicked_core() -> (Core, Instant) {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    core.handle(line(OUTSIDE_GUILD), now);
    core.handle(line(INVITATION), now);
    (core, now)
}

fn refusal(text: &str) -> Vec<Action> {
    vec![
        Action::Respond {
            interaction: press_interaction(),
            response: Response::PrivateCard(answer("Accept invitation", text, RED)),
        },
        audit_at("Accept invitation", "/g accept Steve", text, RED, 2),
    ]
}

#[test]
fn an_admin_accepts_an_invitation_with_the_button() {
    let (mut core, now) = kicked_core();
    let pressed = core.handle(admin_press(), now);
    assert_eq!(
        pressed,
        [
            Action::Respond {
                interaction: press_interaction(),
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g accept Steve".into()),
        ]
    );
    assert_eq!(
        sends_over_time(&mut core, pressed, now),
        [Action::SendInGame("g accept Steve".into())]
    );
    let answered = core.handle(line(ACCOUNT_JOINED), now);
    assert!(
        answered.contains(&result(
            button_interaction("b1"),
            "Accept invitation",
            ACCOUNT_JOINED,
            GREEN
        )),
        "{answered:?}"
    );
    assert!(
        answered.contains(&entry_at(
            "Invitation accepted",
            ACCOUNT_JOINED,
            GREEN,
            None,
            &[("Inviter", "Steve"), ("Guild", "MyGuild"), ("By", "<@7>")],
            2
        )),
        "{answered:?}"
    );
}

#[test]
fn the_accounts_own_join_line_answers_the_accept_button() {
    let (mut core, now) = kicked_core();
    let pressed = core.handle(admin_press(), now);
    sends_over_time(&mut core, pressed, now);
    let answered = core.handle(you_joined(), now);
    assert!(
        answered.contains(&result(
            button_interaction("b1"),
            "Accept invitation",
            "You joined MyGuild!",
            GREEN
        )),
        "{answered:?}"
    );
    let again = core.handle(line(ACCOUNT_JOINED), now);
    assert!(
        !again
            .iter()
            .any(|action| matches!(action, Action::EditResponse { .. })),
        "{again:?}"
    );
}

#[test]
fn manage_server_is_enough_to_accept_an_invitation() {
    let (mut core, now) = kicked_core();
    assert!(
        core.handle(invitation_press(Vec::new(), true), now)
            .contains(&Action::SendInGame("g accept Steve".into()))
    );
}

#[test]
fn only_admins_can_accept_an_invitation() {
    let (mut core, now) = kicked_core();
    let officer = invitation_press(vec![NonZeroU64::new(OFFICER_ROLE).unwrap()], false);
    assert_eq!(
        core.handle(officer, now),
        refusal("Only admins can accept an invitation.")
    );
}

#[test]
fn an_invitation_is_not_accepted_once_the_account_is_in_a_guild() {
    let (mut core, now) = kicked_core();
    core.handle(line(ACCOUNT_JOINED), now);
    feed_online_list(&mut core, now);
    let pressed = core.handle(admin_press(), now);
    assert_eq!(
        pressed,
        refusal("The bridge account is already in a guild. Run /leave first.")
    );
    let sent = sends_over_time(&mut core, pressed, now);
    assert!(
        !sent.contains(&Action::SendInGame("g accept Steve".into())),
        "{sent:?}"
    );
}

#[test]
fn an_invitation_waits_until_the_bridge_knows_where_the_account_stands() {
    // After a restart, the bridge does not yet know whether the account joined a guild.
    let (mut core, now) = ready_core_with(was_in_a_guild());
    let pressed = core.handle(admin_press(), now);
    assert_eq!(
        pressed,
        refusal(
            "Hybridge doesn't know yet if the bridge account is in a guild. Try again in a minute."
        )
    );
    assert_eq!(sends_over_time(&mut core, pressed, now), []);
}

#[test]
fn an_old_invitation_shows_that_hypixel_did_not_answer() {
    let (mut core, now) = kicked_core();
    core.handle(admin_press(), now);
    let later = now + Duration::from_secs(10);
    let answered = core.handle(Event::Tick, later);
    assert!(
        answered.contains(&result(
            button_interaction("b1"),
            "Accept invitation",
            "Hypixel did not answer.",
            YELLOW
        )),
        "{answered:?}"
    );
}

#[test]
fn officers_accept_no_join_request_while_the_account_is_outside_a_guild() {
    let text = "The bridge account isn't in a guild, so there's no join request to accept.";
    let (mut core, now) = ready_core();
    core.handle(line(OUTSIDE_GUILD), now);
    let actions = core.handle(press("join-accept:Steve", "b1"), now);
    assert_eq!(
        actions,
        [
            Action::Respond {
                interaction: press_interaction(),
                response: Response::PrivateCard(answer("Accept", text, RED)),
            },
            audit("Accept", "/accept Steve", text, RED),
        ]
    );
    let actions = core.handle(officer_slash("accept", &["Steve"], "t1"), now);
    assert_eq!(
        actions,
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(answer("Accept", text, RED)),
            },
            audit("Accept", "/accept Steve", text, RED),
        ]
    );
}

#[test]
fn the_auto_accept_alert_shows_underscores_in_names_as_typed() {
    let (mut core, now) = ready_core();
    let invitation = INVITATION
        .replace("Steve", "Big_Steve")
        .replace("MyGuild", "My_Guild");
    let actions = without_sends(core.handle(line(&invitation), now));
    assert_eq!(
        actions,
        [alert(
            AlertKind::InvitationAccepted,
            "The bridge account accepts Big\\_Steve's invitation to join My\\_Guild.",
            YELLOW
        )]
    );
}

// The invitation comes in one packet with dashed lines, as a query's output does.
#[test]
fn an_invitation_during_a_query_is_still_an_invitation() {
    let (mut core, now) = ready_core();
    let asked = core.handle(slash("guildinfo", 7, "t1"), now);
    assert!(asked.contains(&Action::SendInGame("g info".into())));
    let actions = without_sends(core.handle(line(INVITATION), now));
    assert_eq!(
        actions,
        [alert(
            AlertKind::InvitationAccepted,
            "The bridge account accepts Steve's invitation to join MyGuild.",
            YELLOW
        )]
    );
}

// Reported, not captured: what Hypixel shows at login for invitations that came while the
// account was offline.
pub(super) const OFFLINE_INVITATIONS: &str = "You have been invited to these guilds while offline: MyGuild (/guild accept Steve), Other Guild (/guild accept Alex_2)";

#[test]
fn invitations_from_while_offline_ask_admins_one_by_one() {
    let (mut core, now) = ready_core_with(was_in_a_guild());
    let actions = core.handle(line(OFFLINE_INVITATIONS), now);
    assert_eq!(actions, [invitation_alert(), other_invitation_alert()]);
}

fn other_invitation_alert() -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        kind: AlertKind::Invitation,
        card: Card {
            buttons: vec![Button {
                id: "invitation-accept:Alex_2:Alex_2:Other Guild".into(),
                label: "Accept",
                danger: false,
                emoji: None,
                disabled: false,
            }],
            ..answer(
                "Invitation",
                "**Alex\\_2** invited the bridge account to join **Other Guild**. Accept only if it's your guild.",
                YELLOW,
            )
        },
    }
}

// After the first accept, Hypixel could read another accept as accepting a join request.
#[test]
fn an_account_never_in_a_guild_accepts_only_the_first_invitation_from_while_offline() {
    let (mut core, now) = ready_core();
    let (sent, rest): (Vec<Action>, Vec<Action>) = core
        .handle(line(OFFLINE_INVITATIONS), now)
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        rest,
        [
            alert(
                AlertKind::InvitationAccepted,
                "The bridge account accepts Steve's invitation to join MyGuild.",
                YELLOW
            ),
            other_invitation_alert(),
        ]
    );
    assert_eq!(
        sends_over_time(&mut core, sent, now),
        [Action::SendInGame("g accept Steve".into())]
    );
}

#[test]
fn an_invitation_during_the_accounts_first_join_asks_admins() {
    let other = INVITATION
        .replace("Steve", "Alex_2")
        .replace("MyGuild", "Other Guild");
    let (mut core, now) = ready_core();
    core.handle(line(INVITATION), now);
    assert_eq!(core.handle(line(&other), now), [other_invitation_alert()]);
}

#[test]
fn an_account_never_in_a_guild_accepts_an_invitation_from_while_offline() {
    let (mut core, now) = ready_core();
    let (sent, rest): (Vec<Action>, Vec<Action>) = core
        .handle(
            line("You have been invited to these guilds while offline: MyGuild (/guild accept Steve)"),
            now,
        )
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        rest,
        [alert(
            AlertKind::InvitationAccepted,
            "The bridge account accepts Steve's invitation to join MyGuild.",
            YELLOW
        )]
    );
    assert_eq!(
        sends_over_time(&mut core, sent, now),
        [Action::SendInGame("g accept Steve".into())]
    );
}

// Hypixel glued its divider to the end of a line in the captured "…rank!-----".
#[test]
fn an_invitation_reads_the_same_with_a_glued_divider_or_empty_lines() {
    let shapes = [
        "[MVP++] Steve has invited you to join their guild, MyGuild!-----------------------------------------------------\nClick here to accept or type /guild accept Steve!",
        "\n[MVP++] Steve has invited you to join their guild, MyGuild!\n\nClick here to accept or type /guild accept Steve!\n  \n-----------------------------------------------------",
    ];
    for shape in shapes {
        let (mut core, now) = ready_core();
        let actions = core.handle(line(shape), now);
        assert!(
            actions.contains(&alert(
                AlertKind::InvitationAccepted,
                "The bridge account accepts Steve's invitation to join MyGuild.",
                YELLOW
            )),
            "{shape}: {actions:?}"
        );
    }
}

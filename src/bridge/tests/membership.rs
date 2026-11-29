use super::moderation::{audit, officer_slash, press, slash_interaction};
use super::*;

// From research of Hypixel's guild invitation, not captured.
const INVITATION: &str = "-----------------------------------------------------\n[MVP++] Steve has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

fn operator_slash(name: &str, arguments: &[&str]) -> Event {
    let mut event = officer_slash(name, arguments, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.roles = vec![NonZeroU64::new(OPERATOR_ROLE).unwrap()];
    }
    event
}

#[test]
fn an_account_in_no_guild_accepts_an_invitation_at_once() {
    let (mut core, now) = ready_core();
    let (sent, rest): (Vec<Action>, Vec<Action>) = core
        .handle(line(INVITATION), now)
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        rest,
        [alert(
            "The bridge account accepts Steve's invitation to join MyGuild.",
            YELLOW
        )]
    );
    // The online line right after shows whether the account joined.
    assert_eq!(
        sends_over_time(&mut core, sent, now),
        [Action::SendInGame("g accept Steve".into()), online_line(),]
    );
}

#[test]
fn an_account_in_a_guild_ignores_invitations() {
    let (mut core, now) = ready_core();
    core.handle(
        line("Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online."),
        now,
    );
    let actions = core.handle(line(INVITATION), now);
    assert_eq!(actions, []);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

#[test]
fn leave_asks_the_operator_to_confirm() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(operator_slash("leave", &[]), now),
        [Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::Buttons {
                embed: answer(
                    "Leave",
                    "Leave the guild? Nothing is relayed until the bridge account joins a guild again.",
                    YELLOW
                ),
                buttons: vec![
                    Button {
                        id: "confirm:600".into(),
                        label: "Confirm",
                        danger: true,
                    },
                    Button {
                        id: "cancel:600".into(),
                        label: "Cancel",
                        danger: false,
                    },
                ],
            },
        }]
    );
    let actions = core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        actions,
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(700).unwrap(),
                    token: "b1".into(),
                },
                response: Response::Update {
                    embed: answer("Leave", "Leaving the guild…", YELLOW),
                },
            },
            Action::SendInGame("g leave".into()),
        ]
    );
}

#[test]
fn only_operators_can_leave_or_join() {
    for (command, arguments, written) in [
        ("leave", vec![], "/leave"),
        ("join", vec!["MyGuild"], "/join MyGuild"),
    ] {
        let (mut core, now) = ready_core();
        let text = format!("Only operators can use /{command}.");
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        assert_eq!(
            actions.last(),
            Some(&audit(&title(command), written, &text, RED)),
            "{command}"
        );
    }
}

#[test]
fn join_sends_a_request_to_the_guild() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(operator_slash("join", &["My Guild"]), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g join My Guild".into()),
        ]
    );
    let (mut core, now) = ready_core();
    let actions = core.handle(operator_slash("join", &["My;Guild"]), now);
    assert_eq!(
        actions.first(),
        Some(&Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::Embed {
                embed: answer("Join", "That is not a valid guild name.", RED),
                ephemeral: true,
            },
        })
    );
}

fn title(command: &str) -> String {
    let mut title = command.to_string();
    title[..1].make_ascii_uppercase();
    title
}

#[test]
fn hypixels_refusals_of_join_and_leave_come_back() {
    // Captured from Hypixel, with the bridge account as Guild Master.
    let already = "You're already in a guild!";
    let (mut core, now) = ready_core();
    core.handle(operator_slash("join", &["SomeGuild"]), now);
    assert_eq!(
        core.handle(line(already), now),
        [
            Action::EditResponse {
                token: "t1".into(),
                embed: answer("Join", already, RED),
            },
            audit("Join", "/join SomeGuild", already, RED),
        ]
    );
    let master =
        "You are the Guild Master! You cannot leave until you /guild disband or /guild transfer!";
    let (mut core, now) = ready_core();
    core.handle(operator_slash("leave", &[]), now);
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        core.handle(line(master), now),
        [
            Action::EditResponse {
                token: "b1".into(),
                embed: answer("Leave", master, RED),
            },
            audit("Leave", "/leave", master, RED),
        ]
    );
}

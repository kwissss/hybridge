use super::daily_limits::counted;
use super::moderation::{
    KICKED, audit, modal_interaction, officer_slash, press, result, slash_interaction, submit,
    updated,
};
use super::*;

#[test]
fn a_kick_runs_only_after_the_officer_confirms() {
    let (mut core, now) = ready_core();
    let asked = core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(
        asked,
        [Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::Buttons {
                embed: answer("Kick", "Kick Steve? Reason: spam", YELLOW),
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
    assert_eq!(
        core.handle(press("confirm:600", "b1"), now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(700).unwrap(),
                token: "b1".into(),
            },
            response: Response::Modal {
                id: "check:600".into(),
                title: "Kick the player".into(),
                label: "Player name".into(),
                description: "Type Steve to kick them.".into(),
            },
        }]
    );
    assert_eq!(
        core.handle(submit("Alex"), now),
        [Action::Respond {
            interaction: modal_interaction(),
            response: Response::Embed {
                embed: answer(
                    "Kick",
                    "That is not the player's name. Type **Steve** to kick them.",
                    RED
                ),
                ephemeral: true,
            },
        }]
    );
    assert_eq!(
        core.handle(submit("steve"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::Update {
                    embed: answer("Kick", "Kicking **Steve**…", YELLOW),
                },
            },
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Kick, 2)])),
            Action::SendInGame("g kick Steve spam".into()),
        ]
    );
    assert_eq!(
        without_last_seen(core.handle(line(KICKED), now)),
        [
            result("m1", "Kick", KICKED, GREEN),
            audit("Kick", "/kick Steve spam", KICKED, GREEN),
            embeds_to(
                GUILD_CHANNEL,
                vec![notification(
                    "[VIP] Steve was kicked from the guild by Alice (Discord)!",
                    "Steve",
                    RED
                )]
            ),
        ]
    );
}

#[test]
fn a_cancelled_or_expired_kick_sends_nothing_but_leaves_an_audit_entry() {
    let expired = "Nobody confirmed it within a minute.";
    let (mut core, now) = ready_core();
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(
        core.handle(press("cancel:600", "b1"), now),
        [
            updated(answer("Kick", "Cancelled.", YELLOW)),
            audit(
                "Kick",
                "/kick Steve spam",
                "Cancelled before it ran.",
                YELLOW
            ),
        ]
    );
    let gone = updated(answer(
        "Expired",
        "This confirmation expired. Run the command again.",
        RED,
    ));
    assert_eq!(core.handle(press("confirm:600", "b1"), now), [gone]);

    // A press at the expiry, before the expiry check runs.
    let (mut core, now) = ready_core();
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    let later = now + Duration::from_secs(60);
    assert_eq!(
        core.handle(press("confirm:600", "b1"), later),
        [
            updated(answer(
                "Kick",
                "This confirmation expired. Run /kick again.",
                RED
            )),
            audit("Kick", "/kick Steve spam", expired, YELLOW),
        ]
    );

    // Nobody presses a button.
    let (mut core, now) = ready_core();
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(core.handle(Event::Tick, now + Duration::from_secs(59)), []);
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(60)),
        [audit("Kick", "/kick Steve spam", expired, YELLOW)]
    );
}

#[test]
fn a_kick_reason_passes_the_filtered_words() {
    let (mut core, now) = connected_core_with(Settings {
        filtered_words: vec!["badword".into()],
        ..settings()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(officer_slash("kick", &["Steve", "badword spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        sends(core.handle(submit("Steve"), now)),
        [Action::SendInGame("g kick Steve [censored] spam".into())]
    );
}

#[test]
fn a_confirmed_kick_of_the_bridge_account_is_refused() {
    let (mut core, now) = ready_core();
    core.handle(
        officer_slash("kick", &["KRISTIAAAAAAAAAN", "test"], "t1"),
        now,
    );
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("KRISTIAAAAAAAAAN"), now);
    // Captured from Hypixel.
    let refusal = "You cannot kick yourself from the guild!";
    assert_eq!(
        core.handle(line(refusal), now),
        [
            result("m1", "Kick", refusal, RED),
            audit("Kick", "/kick KRISTIAAAAAAAAAN test", refusal, RED),
        ]
    );
}

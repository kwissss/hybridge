use super::daily_limits::counted;
use super::moderation::{
    KICKED, modal_interaction, officer_slash, press, result, slash_interaction, submit, updated,
};
use super::rank_limits::slash_as;
use super::*;

// The audit entry of the kick of Steve for spam.
fn steve_kick(title: &str, reply: &str, color: u32, at: u64) -> Action {
    let facts = [("Player", "Steve"), ("By", "<@7>"), ("Reason", "spam")];
    entry_at(title, reply, color, Some(STEVE), &facts, at)
}

#[test]
fn a_kick_runs_only_after_the_officer_confirms() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let asked = core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(
        asked,
        [Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::PrivateCard(Card {
                buttons: vec![
                    Button {
                        id: "confirm:600".into(),
                        label: "Confirm",
                        danger: true,
                        emoji: None,
                        disabled: false,
                    },
                    Button {
                        id: "cancel:600".into(),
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
            response: Response::PrivateCard(answer(
                "Kick",
                "That is not the player's name. Type **Steve** to kick them.",
                RED
            )),
        }]
    );
    assert_eq!(
        core.handle(submit("steve"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::UpdateCard(answer("Kick", "Kicking **Steve**…", YELLOW)),
            },
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Kick, 3)])),
            Action::SendInGame("g kick Steve spam".into()),
        ]
    );
    assert_eq!(
        without_ends(without_last_seen(after_the_wait(
            &mut core,
            line(KICKED),
            now
        ))),
        [
            result(modal_interaction(), "Kick", KICKED, GREEN),
            steve_kick("Member kicked", KICKED, GREEN, 3),
            card_to(
                GUILD_CHANNEL,
                notification(
                    "[VIP] Steve was kicked from the guild by Alice (Discord)!",
                    RED
                )
            ),
        ]
    );
}

#[test]
fn a_cancelled_or_expired_kick_sends_nothing_but_leaves_an_audit_entry() {
    let expired = "Nobody confirmed it within a minute.";
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(
        core.handle(press("cancel:600", "b1"), now),
        [
            updated(answer("Kick", "Cancelled.", YELLOW)),
            steve_kick("Kick", "Cancelled before it ran.", YELLOW, 3),
        ]
    );
    let gone = updated(answer(
        "Expired",
        "This confirmation expired. Run the command again.",
        RED,
    ));
    assert_eq!(core.handle(press("confirm:600", "b1"), now), [gone]);

    // A press at the expiry, before the expiry check runs.
    let (mut core, now) = ranked_core_with(ranked_kept());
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
            steve_kick("Kick", expired, YELLOW, 63),
        ]
    );

    // Nobody presses a button.
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(core.handle(Event::Tick, now + Duration::from_secs(59)), []);
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(60)),
        [steve_kick("Kick", expired, YELLOW, 63)]
    );
}

#[test]
fn a_kick_reason_passes_the_filtered_words() {
    let filtered = settings().with_filtered_words(vec!["badword".into()]);
    let (mut core, now) = ranked_core_with((filtered, ranked_kept()));
    core.handle(officer_slash("kick", &["Steve", "badword spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        sends(core.handle(submit("Steve"), now)),
        [Action::SendInGame("g kick Steve [censored] spam".into())]
    );
}

#[test]
fn a_confirmed_kick_of_the_bridge_account_is_refused() {
    let (mut core, now) = settled_core();
    let admin = &[ADMIN_ROLE];
    core.handle(slash_as("kick", &["KRISTIAAAAAAAAAN", "test"], admin), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("KRISTIAAAAAAAAAN"), now);
    // Captured from Hypixel.
    let refusal = "You cannot kick yourself from the guild!";
    assert_eq!(
        without_ends(core.handle(line(refusal), now)),
        [
            result(modal_interaction(), "Kick", refusal, RED),
            entry_at(
                "Kick",
                refusal,
                RED,
                Some(members_page::BRIDGE_ACCOUNT),
                &[
                    ("Player", "KRISTIAAAAAAAAAN"),
                    ("By", "<@7>"),
                    ("Reason", "test")
                ],
                3
            ),
        ]
    );
}

use super::bans::steve;
use super::daily_limits::counted;
use super::moderation::{
    KICKED, modal_interaction, officer_slash, press, result, slash_interaction, submit, updated,
};
use super::panel::{member_press, panel_press};
use super::player_links::steve_stored;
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
            Action::SendInGame(format!("g kick {STEVE} spam")),
        ]
    );
    assert_eq!(
        without_last_seen(after_the_wait(&mut core, line(KICKED), now)),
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
            Action::LogPlayer(PlayerLog::Kicked(player_logs::steve())),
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
        [Action::SendInGame(format!(
            "g kick {STEVE} [censored] spam"
        ))]
    );
}

#[test]
fn a_kick_is_refused_when_the_filter_grows_its_reason_while_it_waits_for_the_player() {
    let (mut core, now) = ready_core();
    let reason = ["x"; 50].join(" ");
    core.handle(officer_slash("kick", &["steve", &reason], "t1"), now);
    core.handle(
        member_press("open:messages", &[], &[ADMIN_ROLE], false, "p1"),
        now,
    );
    core.handle(panel_press("text:relay.filtered_words", &["x"], "p2"), now);
    let text = "The reason is too long.";
    let facts = [("Player", "Steve"), ("By", "<@7>"), ("Reason", &reason)];
    assert_eq!(
        core.handle(steve(), now),
        [
            steve_stored(),
            result(slash_interaction("t1"), "Kick", text, RED),
            entry("Kick", text, RED, Some(STEVE), &facts),
        ]
    );
}

#[test]
fn a_confirmed_kick_of_the_bridge_account_is_refused() {
    let (mut core, now) = settled_core();
    let admin = &[ADMIN_ROLE];
    core.handle(slash_as("kick", &["TIDEWATERRRRRRRR", "test"], admin), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("TIDEWATERRRRRRRR"), now);
    // Captured from Hypixel.
    let refusal = "You cannot kick yourself from the guild!";
    assert_eq!(
        core.handle(line(refusal), now),
        [
            result(modal_interaction(), "Kick", refusal, RED),
            entry_at(
                "Kick",
                refusal,
                RED,
                Some(members_page::BRIDGE_ACCOUNT),
                &[
                    ("Player", "TIDEWATERRRRRRRR"),
                    ("By", "<@7>"),
                    ("Reason", "test")
                ],
                3
            ),
        ]
    );
}

const STOPPED: &str = "The bridge stopped before Hypixel answered.";
const NOT_CONNECTED: &str = "The bridge is not connected to Hypixel.";
const TOOK_TOO_LONG: &str = "The bridge took too long to send it. Try again.";

// A confirmed kick of Steve that goes out at once, or that waits behind a chat line that went
// out at the same time.
fn confirmed_kick(queued: bool) -> (Core, Instant) {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    if queued {
        core.handle(discord_with_id(1, "one"), now);
    }
    let sent = sends(core.handle(submit("Steve"), now));
    assert_eq!(sent.is_empty(), queued, "{sent:?}");
    (core, now)
}

fn failed_kick(reply: &str, at: u64) -> [Action; 2] {
    [
        result(modal_interaction(), "Kick", reply, RED),
        steve_kick("Kick", reply, RED, at),
    ]
}

#[test]
fn a_stop_answers_a_kick_that_went_out_or_waits() {
    for (label, queued) in [("in flight", false), ("queued", true)] {
        let (mut core, now) = confirmed_kick(queued);
        let actions = core.handle(Event::ShuttingDown(StopReason::Sigterm), now);
        for expected in failed_kick(STOPPED, 3) {
            assert!(actions.contains(&expected), "{label}: {actions:?}");
        }
    }
}

#[test]
fn a_queued_kick_fails_after_15_seconds_in_an_outage() {
    let (mut core, now) = confirmed_kick(true);
    let at = |seconds| now + Duration::from_secs(seconds);
    let mut early = core.handle(Event::Disconnected(Side::Minecraft), now);
    early.extend(core.handle(Event::Tick, at(14)));
    let [answer, _] = failed_kick(NOT_CONNECTED, 17);
    assert!(!early.contains(&answer), "{early:?}");
    let actions = core.handle(Event::Tick, at(15));
    for expected in failed_kick(NOT_CONNECTED, 18) {
        assert!(actions.contains(&expected), "{actions:?}");
    }
    let back = core.handle(Event::Connected(Side::Minecraft), at(16));
    let sent = sends_over_time(&mut core, back, at(16));
    let kick = Action::SendInGame(format!("g kick {STEVE} spam"));
    assert!(!sent.contains(&kick), "{sent:?}");
}

// Hypixel answers none of the lines ahead of the kick, so each holds the next for 4 seconds.
#[test]
fn a_queued_kick_that_waits_15_seconds_while_connected_fails() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    for id in 1..=6 {
        core.handle(discord_with_id(id, "chat"), now);
    }
    core.handle(submit("Steve"), now);
    let mut early = Vec::new();
    for second in 1..=14 {
        early.extend(core.handle(Event::Tick, at(second)));
    }
    let [answer, _] = failed_kick(TOOK_TOO_LONG, 17);
    assert!(!early.contains(&answer), "{early:?}");
    let actions = core.handle(Event::Tick, at(15));
    for expected in failed_kick(TOOK_TOO_LONG, 18) {
        assert!(actions.contains(&expected), "{actions:?}");
    }
    let sent = sends_over_time(&mut core, actions, at(15));
    let kick = Action::SendInGame(format!("g kick {STEVE} spam"));
    assert!(!sent.contains(&kick), "{sent:?}");
}

#[test]
fn a_queued_kick_goes_out_after_a_quick_reconnect() {
    let (mut core, now) = confirmed_kick(true);
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let mut sent = sends(core.handle(Event::Connected(Side::Minecraft), at(5)));
    for second in 6..=20 {
        if second == 8 {
            read_ranks(&mut core, at(second));
        }
        sent.extend(sends(core.handle(Event::Tick, at(second))));
    }
    let kick = Action::SendInGame(format!("g kick {STEVE} spam"));
    assert!(sent.contains(&kick), "{sent:?}");
    let later = core.handle(Event::Tick, at(120));
    let [answer, _] = failed_kick(NOT_CONNECTED, 123);
    assert!(!later.contains(&answer), "{later:?}");
}

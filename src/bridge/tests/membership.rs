use super::moderation::{modal_interaction, officer_slash, press, slash_interaction, submit};
use super::*;

fn admin_slash(name: &str, arguments: &[&str]) -> Event {
    let mut event = officer_slash(name, arguments, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    event
}

// The captured online list, as the login's member list, names the guild.
fn core_in_guild() -> (Core, Instant) {
    settled_core()
}

#[test]
fn leave_asks_for_the_guild_name_before_it_runs() {
    let (mut core, now) = core_in_guild();
    let asked = core.handle(admin_slash("leave", &[]), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = asked.as_slice()
    else {
        panic!("{asked:?}");
    };
    assert_eq!(
        card_text(card),
        "Leave **Quiet Harbor Lanterns**? Guild chat stops until the bridge account joins a guild again."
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
                title: "Leave the guild".into(),
                label: "Guild name".into(),
                description: "Type Quiet Harbor Lanterns to leave it.".into(),
            },
        }]
    );
    assert_eq!(
        core.handle(submit("TEST Guild"), now),
        [Action::Respond {
            interaction: modal_interaction(),
            response: Response::PrivateCard(answer(
                "Leave",
                "That is not the guild's name. Type **Quiet Harbor Lanterns** to leave it.",
                RED
            )),
        }]
    );
    assert_eq!(
        core.handle(submit(" quiet harbor lanterns "), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::UpdateCard(answer(
                    "Leave",
                    "Leaving **Quiet Harbor Lanterns**…",
                    YELLOW
                )),
            },
            Action::SendInGame("g leave".into()),
        ]
    );
}

// Reported, not captured: what Hypixel shows the bridge account after /g leave.
const LEFT: &str = "You left the guild!";

#[test]
fn leave_answers_with_the_accounts_own_leave() {
    let (mut core, now) = core_in_guild();
    core.handle(admin_slash("leave", &[]), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Quiet Harbor Lanterns"), now);
    let left = core.handle(line(LEFT), now);
    assert!(
        left.contains(&super::moderation::result(
            modal_interaction(),
            "Leave",
            LEFT,
            GREEN
        )),
        "{left:?}"
    );
    assert!(
        left.contains(&log_entry(
            "⌨️",
            "Command run",
            YELLOW,
            None,
            &[("Command", "/leave"), ("By", "<@7>"), ("Answer", LEFT)],
            3
        )),
        "{left:?}"
    );
    assert!(
        left.contains(&Action::SetAccountState(AccountState::OutsideGuild)),
        "{left:?}"
    );
}

// The login's member list got no answer, so the guild's name is not known.
#[test]
fn leave_looks_up_an_unknown_guild_name_first() {
    let (mut core, now) = ready_core();
    let now = now + Duration::from_secs(10);
    assert_eq!(
        core.handle(admin_slash("leave", &[]), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g info".into()),
        ]
    );
    let actions: Vec<Action> = super::queries::INFO
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    let [Action::EditResponse { interaction, card }] = actions.as_slice() else {
        panic!("{actions:?}");
    };
    assert_eq!(interaction.token, "t1");
    assert!(card_text(card).starts_with("Leave **Quiet Harbor Lanterns**?"));
    assert_eq!(card.buttons[0].id, "confirm:600");
    // The confirmation then asks for the name, as with a known name.
    let modal = core.handle(press("confirm:600", "b1"), now);
    assert!(
        matches!(
            modal.as_slice(),
            [Action::Respond {
                response: Response::Modal { .. },
                ..
            }]
        ),
        "{modal:?}"
    );
}

#[test]
fn leave_without_an_answer_says_so_and_audits_it() {
    let (mut core, now) = ready_core();
    core.handle(admin_slash("leave", &[]), now);
    let text = "Hypixel didn't send the guild's name. Run /leave again.";
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(10)),
        [
            Action::EditResponse {
                interaction: slash_interaction("t1"),
                card: answer("Leave", text, RED)
            },
            refusal_at("/leave", text, None, 12),
        ]
    );
}

// The bridge reads the guild's name for /leave only while connected, so the read waits behind a
// chat line when Hypixel goes down.
#[test]
fn leave_waiting_through_an_outage_says_the_bridge_is_not_connected() {
    let (mut core, now) = ready_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(discord_with_id(1, "one"), at(10));
    core.handle(admin_slash("leave", &[]), at(10));
    core.handle(Event::Disconnected(Side::Minecraft), at(10));
    let text = "The bridge is not connected to Hypixel.";
    let early = core.handle(Event::Tick, at(24));
    assert!(sends(early).is_empty());
    let actions = core.handle(Event::Tick, at(25));
    for expected in [
        Action::EditResponse {
            interaction: slash_interaction("t1"),
            card: answer("Leave", text, RED),
        },
        refusal_at("/leave", text, None, 27),
    ] {
        assert!(actions.contains(&expected), "{actions:?}");
    }
}

#[test]
fn only_admins_can_leave_or_join() {
    for (command, arguments, written) in [
        ("leave", vec![], "/leave"),
        ("join", vec!["MyGuild"], "/join MyGuild"),
    ] {
        let (mut core, now) = ready_core();
        let text = format!("Only admins can use /{command}.");
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        assert_eq!(
            actions.last(),
            Some(&refusal_at(written, &text, None, 2)),
            "{command}"
        );
    }
}

#[test]
fn join_sends_a_request_to_the_guild() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(admin_slash("join", &["My Guild"]), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g join My Guild".into()),
        ]
    );
    let (mut core, now) = ready_core();
    let actions = core.handle(admin_slash("join", &["My;Guild"]), now);
    assert_eq!(
        actions.first(),
        Some(&Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::PrivateCard(answer("Join", "That is not a valid guild name.", RED)),
        })
    );
}

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.

#[test]
fn join_answers_with_the_accounts_own_join() {
    let (mut core, now) = ready_core();
    core.handle(line("You must be in a guild to use this command!"), now);
    let asked = core.handle(admin_slash("join", &["MyGuild"]), now);
    sends_over_time(&mut core, asked, now);
    let later = now + Duration::from_secs(5);
    let joined = core.handle(line(ACCOUNT_JOINED), later);
    assert!(
        joined.contains(&super::moderation::result(
            slash_interaction("t1"),
            "Join",
            ACCOUNT_JOINED,
            GREEN
        )),
        "{joined:?}"
    );
    assert!(
        joined.contains(&log_entry(
            "⌨️",
            "Command run",
            YELLOW,
            None,
            &[
                ("Command", "/join MyGuild"),
                ("By", "<@7>"),
                ("Answer", ACCOUNT_JOINED)
            ],
            7
        )),
        "{joined:?}"
    );
}

// The join line counts by the player's UUID, so another player's rank that spells the
// bridge account's name does not answer.
#[test]
fn join_answers_only_with_the_join_line_of_the_bridge_accounts_uuid() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("VIP"), now);
    core.handle(line("You must be in a guild to use this command!"), now);
    let asked = core.handle(admin_slash("join", &["MyGuild"]), now);
    sends_over_time(&mut core, asked, now);
    let later = now + Duration::from_secs(5);
    let answered = |actions: &[Action]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::EditResponse { .. }))
    };
    let other = core.handle(line("[VIP] Steve joined the guild!"), later);
    assert!(!answered(&other), "{other:?}");
    let own = "[MVP+] VIP joined the guild!";
    let joined = core.handle(line(own), later);
    assert!(
        joined.contains(&super::moderation::result(
            slash_interaction("t1"),
            "Join",
            own,
            GREEN
        )),
        "{joined:?}"
    );
}

// Hypixel shows the join to the guild and to the account, in either order.
#[test]
fn join_answers_once_with_the_first_of_the_two_join_lines() {
    for (lines, reply) in [
        ([you_joined(), line(ACCOUNT_JOINED)], "You joined MyGuild!"),
        ([line(ACCOUNT_JOINED), you_joined()], ACCOUNT_JOINED),
    ] {
        let (mut core, now) = ready_core();
        core.handle(line("You must be in a guild to use this command!"), now);
        let asked = core.handle(admin_slash("join", &["MyGuild"]), now);
        sends_over_time(&mut core, asked, now);
        let later = now + Duration::from_secs(5);
        let answers: Vec<Action> = lines
            .into_iter()
            .flat_map(|event| core.handle(event, later))
            .filter(|action| matches!(action, Action::EditResponse { .. }))
            .collect();
        assert_eq!(
            answers,
            [super::moderation::result(
                slash_interaction("t1"),
                "Join",
                reply,
                GREEN
            )],
            "{reply}"
        );
    }
}

#[test]
fn hypixels_refusals_of_join_and_leave_come_back() {
    // Captured from Hypixel, with the bridge account as Guild Master.
    let already = "You're already in a guild!";
    let (mut core, now) = settled_core();
    core.handle(admin_slash("join", &["SomeGuild"]), now);
    assert_eq!(
        core.handle(line(already), now),
        [
            Action::EditResponse {
                interaction: slash_interaction("t1"),
                card: answer("Join", already, RED)
            },
            refusal_at("/join SomeGuild", already, None, 3),
        ]
    );
    let master =
        "You are the Guild Master! You cannot leave until you /guild disband or /guild transfer!";
    let (mut core, now) = core_in_guild();
    core.handle(admin_slash("leave", &[]), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Quiet Harbor Lanterns"), now);
    assert_eq!(
        core.handle(line(master), now),
        [
            Action::EditResponse {
                interaction: modal_interaction(),
                card: answer("Leave", master, RED)
            },
            refusal_at("/leave", master, None, 3),
        ]
    );
}

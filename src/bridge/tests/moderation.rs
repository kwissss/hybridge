use super::daily_limits::counted;
use super::other_guild::guild_saved;
use super::*;

// The reply texts come from research of Hypixel's guild commands, not yet captured,
// because the test guild has no second member.
pub(super) const MUTED: &str = "[MVP+] TIDEWATERRRRRRRR has muted [VIP] Steve for 1h";
pub(super) const KICKED: &str = "[VIP] Steve was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!";
const PROMOTED: &str = "[VIP] Steve was promoted from Member to Officer";
pub(super) const HIGHER_RANK: &str = "You cannot mute a guild member with a higher guild rank!";

pub(super) const OFFICER: NonZeroU64 = NonZeroU64::new(7).unwrap();

pub(super) fn officer_slash(name: &str, arguments: &[&str], token: &str) -> Event {
    Event::SlashCommand(SlashCommand {
        interaction: slash_interaction(token),
        name: name.into(),
        arguments: arguments.iter().map(|&argument| argument.into()).collect(),
        channel: OTHER_CHANNEL,
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
        manager: false,
        server: Some(SERVER),
    })
}

pub(super) fn slash_interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(600).unwrap(),
        token: token.into(),
    }
}

pub(super) fn button_interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: token.into(),
    }
}

pub(super) fn press(button: &str, token: &str) -> Event {
    Event::Press(Press {
        user: OFFICER,
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
        ..control_press(button_interaction(token), button)
    })
}

pub(super) fn submit(value: &str) -> Event {
    Event::Press(Press {
        kind: PressKind::Form,
        values: vec![value.into()],
        user: OFFICER,
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
        ..control_press(
            Interaction {
                id: NonZeroU64::new(800).unwrap(),
                token: "m1".into(),
            },
            "check:600",
        )
    })
}

pub(super) fn modal_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(800).unwrap(),
        token: "m1".into(),
    }
}

pub(super) fn deferred_privately(token: &str) -> Action {
    Action::Respond {
        interaction: slash_interaction(token),
        response: Response::Deferred { ephemeral: true },
    }
}

pub(super) fn refused(title: &str, text: &str) -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::PrivateCard(answer(title, text, RED)),
    }
}

// A refusal as the answer shows it, with the player's name in bold.
pub(super) fn bold(text: &str, name: &str) -> String {
    text.replacen(name, &format!("**{name}**"), 1)
}

// The question before an action, with its red button and Cancel.
pub(super) fn question(id: u64, command: &str, label: &'static str, text: &str) -> Card {
    let button = |verb: &str, label, danger| Button {
        id: format!("{verb}:{id}:{command}"),
        label,
        danger,
        emoji: None,
        disabled: false,
    };
    Card {
        buttons: vec![
            button("confirm", label, true),
            button("cancel", "Cancel", false),
        ],
        undivided_buttons: true,
        ..said(text, YELLOW)
    }
}

pub(super) fn updated(card: Card) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        response: Response::UpdateCard(card),
    }
}

// The answer to an officer's action. Only a refusal is red with the error icon.
pub(super) fn said(text: &str, color: u32) -> Card {
    Card::new(color, None, vec![text.into()], Vec::new())
}

pub(super) fn refusal_card(text: &str) -> Card {
    said(&format!("❌ {text}"), RED)
}

pub(super) fn refused_officer(text: &str) -> Action {
    Action::Respond {
        interaction: slash_interaction("t1"),
        response: Response::PrivateCard(refusal_card(text)),
    }
}

pub(super) fn result(interaction: Interaction, reply: &str, color: u32) -> Action {
    Action::EditResponse {
        interaction,
        card: said(reply, color),
    }
}

pub(super) fn result_refused(interaction: Interaction, reply: &str) -> Action {
    Action::EditResponse {
        interaction,
        card: refusal_card(reply),
    }
}

// The audit entry of a command that stopped before it found its player.
pub(super) fn audit(title: &str, command: &str, reply: &str, color: u32) -> Action {
    audit_at(title, command, reply, color, 2)
}

pub(super) fn audit_at(title: &str, command: &str, reply: &str, color: u32, at: u64) -> Action {
    let facts = [("By", "<@7>"), ("Command", command)];
    entry_at(title, reply, color, None, &facts, at)
}

#[test]
fn mute_runs_in_game_and_answers_with_hypixels_reply() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let actions = core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
    assert_eq!(
        actions,
        [
            deferred_privately("t1"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 3)])),
            Action::SendInGame(format!("g mute {STEVE} 1h"))
        ]
    );
    assert_eq!(
        without_saves(after_the_wait(&mut core, line(MUTED), now)),
        [
            result(
                slash_interaction("t1"),
                "Hybridge muted **[VIP] Steve** for 1 hour.",
                RED
            ),
            entry_at(
                "Member muted",
                MUTED,
                GREEN,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("By", "<@7>"),
                    ("Until", "<t:1700003603:f>")
                ],
                3
            ),
            card_to(
                GUILD_CHANNEL,
                guild_notifications::notification_text(
                    "Alice (Discord) muted **[VIP] Steve** for 1h",
                    RED
                )
            ),
        ]
    );
}

#[test]
fn promotions_name_the_officer_at_the_end() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("promote", &["Steve"], "t1"), now);
    let actions = core.handle(line(PROMOTED), now);
    assert_eq!(
        actions.last(),
        Some(&card_to(
            GUILD_CHANNEL,
            notification(
                "[VIP] Steve was promoted from Member to Officer by Alice (Discord)",
                GREEN
            )
        ))
    );
}

#[test]
fn moderation_commands_check_their_input() {
    let cases = [
        ("valid", "mute", vec!["Steve", "30m"], None),
        (
            "space in the name",
            "unmute",
            vec!["Steve 30d"],
            Some(("Unmute", "That is not a valid player name.")),
        ),
        (
            "duration without a unit",
            "mute",
            vec!["Steve", "30"],
            Some((
                "Mute",
                "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month.",
            )),
        ),
    ];
    for (label, command, arguments, refusal) in cases {
        let (mut core, now) = ranked_core_with(ranked_kept());
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        match refusal {
            Some((title, text)) => {
                let command = format!("/{command} {}", arguments.join(" "));
                assert_eq!(
                    actions,
                    [
                        refused_officer(text),
                        audit_at(title, &command, text, RED, 3)
                    ],
                    "{label}"
                );
            }
            None => assert_eq!(
                sends(actions),
                [Action::SendInGame(format!("g mute {STEVE} 30m"))],
                "{label}"
            ),
        }
    }
}

#[test]
fn members_cannot_moderate_and_nothing_runs_without_hypixel() {
    let (mut core, now) = ready_core();
    let mut attempt = officer_slash("mute", &["Steve", "1h"], "t1");
    if let Event::SlashCommand(slash) = &mut attempt {
        slash.roles.clear();
    }
    assert_eq!(
        core.handle(attempt, now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(refusal_card("Only officers can use /mute.")),
            },
            audit(
                "Mute",
                "/mute Steve 1h",
                "Only officers can use /mute.",
                RED
            ),
        ]
    );
    let (mut core, now) = ready_core();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(
        core.handle(officer_slash("invite", &["Steve"], "t1"), now),
        [
            refused_officer("The bridge is not connected to Hypixel."),
            audit(
                "Invite",
                "/invite Steve",
                "The bridge is not connected to Hypixel.",
                RED
            ),
        ]
    );
}

pub(super) fn title(command: &str) -> String {
    if command == "setrank" {
        return "Set Rank".into();
    }
    let mut title = command.to_string();
    title[..1].make_ascii_uppercase();
    title
}

#[test]
fn setrank_runs_and_names_the_officer() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let actions = core.handle(officer_slash("setrank", &["Steve", "Officer"], "t1"), now);
    assert_eq!(
        sends(actions),
        [Action::SendInGame(format!("g setrank {STEVE} Officer"))]
    );
    assert_eq!(
        core.handle(line(PROMOTED), now),
        [
            result(
                slash_interaction("t1"),
                "Hybridge promoted **[VIP] Steve** from Member to Officer.",
                GREEN
            ),
            entry_at(
                "Rank changed",
                PROMOTED,
                GREEN,
                Some(STEVE),
                &[("Player", "Steve"), ("By", "<@7>")],
                3
            ),
            guild_saved(&[
                (super::members_page::BRIDGE_ACCOUNT, Some("Guild Master")),
                (STEVE, Some("Officer")),
            ]),
            card_to(
                GUILD_CHANNEL,
                notification(
                    "[VIP] Steve was promoted from Member to Officer by Alice (Discord)",
                    GREEN
                )
            ),
        ]
    );
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(officer_slash("setrank", &["Steve", "Off;cer"], "t1"), now)[0],
        refused_officer("That is not a valid rank name.")
    );
}

#[test]
fn everyone_mutes_and_unmutes_the_whole_guild_chat() {
    // Captured from Hypixel.
    let cases = [
        (
            "mute",
            vec!["everyone", "1h"],
            "g mute everyone 1h",
            "[MVP+] TIDEWATERRRRRRRR has muted the guild chat for 1h",
            "Hybridge muted the guild chat for 1 hour.",
            "Alice (Discord) has muted the guild chat for 1h",
            RED,
        ),
        (
            "unmute",
            vec!["everyone"],
            "g unmute everyone",
            "[MVP+] TIDEWATERRRRRRRR has unmuted the guild chat!",
            "Hybridge unmuted the guild chat.",
            "Alice (Discord) has unmuted the guild chat!",
            GREEN,
        ),
    ];
    for (command, arguments, sent, reply, shown, notice, color) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        assert_eq!(
            sends(actions),
            [Action::SendInGame(sent.into())],
            "{command}"
        );
        let actions = core.handle(line(reply), now);
        assert_eq!(
            actions[0],
            result(slash_interaction("t1"), shown, color),
            "{command}"
        );
        assert_eq!(
            actions.last(),
            Some(&card_to(GUILD_CHANNEL, notification(notice, color))),
            "{command}"
        );
    }
}

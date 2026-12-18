use super::daily_limits::counted;
use super::*;

// The reply texts come from research of Hypixel's guild commands, not yet captured,
// because the test guild has no second member.
const MUTED: &str = "[MVP+] KRISTIAAAAAAAAAN has muted [VIP] Steve for 1h";
pub(super) const KICKED: &str = "[VIP] Steve was kicked from the guild by [MVP+] KRISTIAAAAAAAAAN!";
const PROMOTED: &str = "[VIP] Steve was promoted from Member to Officer";
const HIGHER_RANK: &str = "You cannot mute a guild member with a higher guild rank!";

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
    })
}

pub(super) fn slash_interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(600).unwrap(),
        token: token.into(),
    }
}

pub(super) fn press(button: &str, token: &str) -> Event {
    Event::ButtonPress(ButtonPress {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: token.into(),
        },
        button: button.into(),
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
    })
}

pub(super) fn submit(value: &str) -> Event {
    Event::ModalSubmit(ModalSubmit {
        interaction: Interaction {
            id: NonZeroU64::new(800).unwrap(),
            token: "m1".into(),
        },
        modal: "check:600".into(),
        values: vec![value.into()],
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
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
        response: Response::Embed {
            embed: answer(title, text, RED),
            ephemeral: true,
        },
    }
}

pub(super) fn updated(embed: Embed) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        response: Response::Update { embed },
    }
}

pub(super) fn result(token: &str, title: &str, reply: &str, color: u32) -> Action {
    Action::EditResponse {
        token: token.into(),
        embed: answer(title, reply, color),
    }
}

pub(super) fn audit(title: &str, command: &str, reply: &str, color: u32) -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        embed: Embed {
            fields: vec![
                ("Member".into(), "<@7>".into()),
                ("Command".into(), command.into()),
                ("Reply".into(), reply.into()),
            ],
            ..answer(title, "", color)
        },
    }
}

#[test]
fn mute_runs_in_game_and_answers_with_hypixels_reply() {
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
    assert_eq!(
        actions,
        [
            deferred_privately("t1"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 2)])),
            Action::SendInGame("g mute Steve 1h".into())
        ]
    );
    assert_eq!(
        core.handle(line(MUTED), now),
        [
            result("t1", "Mute", MUTED, GREEN),
            audit("Mute", "/mute Steve 1h", MUTED, GREEN),
            // The mute goes by UUID, so it waits for the player directory.
            Action::Fetch(Fetch::UuidOfName("steve".into())),
            embeds_to(
                GUILD_CHANNEL,
                vec![notification(
                    "Alice (Discord) has muted [VIP] Steve for 1h",
                    "Steve",
                    RED
                )]
            ),
        ]
    );
}

#[test]
fn a_refusal_comes_back_to_the_officer_and_the_audit() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("mute", &["Boss", "1h"], "t1"), now);
    assert_eq!(
        core.handle(line(HIGHER_RANK), now),
        [
            result("t1", "Mute", HIGHER_RANK, RED),
            audit("Mute", "/mute Boss 1h", HIGHER_RANK, RED),
        ]
    );
}

#[test]
fn a_late_refusal_answers_the_command_sent_before_a_query() {
    let (mut core, now) = ready_core();
    let later = now + Duration::from_secs(1);
    core.handle(officer_slash("mute", &["Boss", "1h"], "t1"), now);
    core.handle(slash("guildinfo", 7, "t2"), now);
    assert!(
        core.handle(Event::Tick, later)
            .contains(&Action::SendInGame("g info".into()))
    );
    assert_eq!(
        core.handle(line(HIGHER_RANK), later),
        [
            result("t1", "Mute", HIGHER_RANK, RED),
            audit("Mute", "/mute Boss 1h", HIGHER_RANK, RED),
        ]
    );
}

#[test]
fn promotions_name_the_officer_at_the_end() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("promote", &["Steve"], "t1"), now);
    let actions = core.handle(line(PROMOTED), now);
    assert_eq!(
        actions.last(),
        Some(&embeds_to(
            GUILD_CHANNEL,
            vec![notification(
                "[VIP] Steve was promoted from Member to Officer by Alice (Discord)",
                "Steve",
                GREEN
            )]
        ))
    );
}

#[test]
fn only_a_reply_about_the_player_answers() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
    let cases = [
        "[MVP+] KRISTIAAAAAAAAAN has muted [VIP] Alex for 1h",
        "[MVP++] Boss has muted [VIP] Steve for 1h",
        "Guild > [VIP] Alex [Member]: You cannot kick this player!",
    ];
    for text in cases {
        let actions = core.handle(line(text), now);
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::Audit { .. })),
            "{text}"
        );
    }
    assert!(
        core.handle(line(MUTED), now)
            .iter()
            .any(|action| matches!(action, Action::Audit { .. }))
    );
}

#[test]
fn hypixel_has_ten_seconds_after_the_send() {
    let (mut core, now) = ready_core();
    // A Discord message goes out first, so both commands wait in the send queue.
    core.handle(discord("Bob", "hi"), now);
    core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    core.handle(officer_slash("unmute", &["Alex"], "t2"), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    core.handle(Event::Tick, now + Duration::from_secs(2));
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(11)),
        [
            result("t1", "Unmute", "Hypixel did not answer.", YELLOW),
            audit("Unmute", "/unmute Steve", "Hypixel did not answer.", YELLOW),
        ]
    );
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(12)),
        [
            result("t2", "Unmute", "Hypixel did not answer.", YELLOW),
            audit("Unmute", "/unmute Alex", "Hypixel did not answer.", YELLOW),
        ]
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
        let (mut core, now) = ready_core();
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        match refusal {
            Some((title, text)) => {
                let command = format!("/{command} {}", arguments.join(" "));
                assert_eq!(
                    actions,
                    [refused(title, text), audit(title, &command, text, RED)],
                    "{label}"
                );
            }
            None => assert_eq!(
                sends(actions),
                [Action::SendInGame("g mute Steve 30m".into())],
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
                response: Response::Embed {
                    embed: answer("Not allowed", "Only officers can use /mute.", RED),
                    ephemeral: true,
                },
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
            refused("Invite", "The bridge is not connected to Hypixel."),
            audit(
                "Invite",
                "/invite Steve",
                "The bridge is not connected to Hypixel.",
                RED
            ),
        ]
    );
}

#[test]
fn hypixels_refusals_come_back_to_the_officer() {
    let dashes = "-----------------------------------------------------";
    let cases = [
        (
            "captured: mute yourself",
            "mute",
            vec!["KRISTIAAAAAAAAAN", "1h"],
            "You cannot mute yourself from the guild!",
        ),
        (
            "captured: unknown player",
            "unmute",
            vec!["NoSuchPlayer123"],
            "Can't find a player by the name of 'NoSuchPlayer123'",
        ),
        (
            "captured: promote the guild master",
            "promote",
            vec!["KRISTIAAAAAAAAAN"],
            "[VIP+] KRISTIAAAAAAAAAN is the guild master so can't be promoted anymore!",
        ),
        (
            "captured: demote the guild master",
            "demote",
            vec!["KRISTIAAAAAAAAAN"],
            "[VIP+] KRISTIAAAAAAAAAN is the guild master so can't be demoted!",
        ),
        (
            "rank limit on a demotion",
            "demote",
            vec!["Boss"],
            "You can only demote up to your own rank!",
        ),
        ("full guild", "invite", vec!["Steve"], "Your guild is full!"),
        (
            "rank already held",
            "setrank",
            vec!["Steve", "Member"],
            "They already have that rank!",
        ),
        (
            "captured: own rank, with the dashes glued on",
            "setrank",
            vec!["KRISTIAAAAAAAAAN", "Member"],
            "You can only demote up to your own rank!----------------------------------------------------",
        ),
        (
            "captured: invite a member",
            "invite",
            vec!["KRISTIAAAAAAAAAN"],
            "[VIP+] KRISTIAAAAAAAAAN is already in your guild!",
        ),
    ];
    for (label, command, arguments, refusal) in cases {
        let (mut core, now) = ready_core();
        core.handle(officer_slash(command, &arguments, "t1"), now);
        // Hypixel frames most refusals with dashed lines, each its own chat line.
        assert_eq!(core.handle(line(dashes), now), [], "{label}");
        let actions = core.handle(line(refusal), now);
        assert_eq!(
            actions.first(),
            Some(&Action::EditResponse {
                token: "t1".into(),
                embed: answer(&title(command), refusal.trim_end_matches('-'), RED),
            }),
            "{label}"
        );
    }
}

fn title(command: &str) -> String {
    if command == "setrank" {
        return "Set Rank".into();
    }
    let mut title = command.to_string();
    title[..1].make_ascii_uppercase();
    title
}

#[test]
fn a_line_that_rejects_any_send_also_rejects_the_command() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    let rejection = "You are sending commands too fast!";
    assert_eq!(
        core.handle(line(rejection), now)[..2],
        [
            result("t1", "Unmute", rejection, RED),
            audit("Unmute", "/unmute Steve", rejection, RED),
        ]
    );
}

#[test]
fn setrank_runs_and_names_the_officer() {
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("setrank", &["Steve", "Officer"], "t1"), now);
    assert_eq!(
        sends(actions),
        [Action::SendInGame("g setrank Steve Officer".into())]
    );
    assert_eq!(
        core.handle(line(PROMOTED), now),
        [
            result("t1", "Set Rank", PROMOTED, GREEN),
            audit("Set Rank", "/setrank Steve Officer", PROMOTED, GREEN),
            embeds_to(
                GUILD_CHANNEL,
                vec![notification(
                    "[VIP] Steve was promoted from Member to Officer by Alice (Discord)",
                    "Steve",
                    GREEN
                )]
            ),
        ]
    );
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(officer_slash("setrank", &["Steve", "Off;cer"], "t1"), now)[0],
        refused("Set Rank", "That is not a valid rank name.")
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
            "[MVP+] KRISTIAAAAAAAAAN has muted the guild chat for 1h",
            "Alice (Discord) has muted the guild chat for 1h",
            RED,
        ),
        (
            "unmute",
            vec!["everyone"],
            "g unmute everyone",
            "[MVP+] KRISTIAAAAAAAAAN has unmuted the guild chat!",
            "Alice (Discord) has unmuted the guild chat!",
            GREEN,
        ),
    ];
    for (command, arguments, sent, reply, notice, color) in cases {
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
            result("t1", &title(command), reply, GREEN),
            "{command}"
        );
        assert_eq!(
            actions.last(),
            Some(&embeds_to(
                GUILD_CHANNEL,
                vec![Embed {
                    icon_url: None,
                    ..notification(notice, "", color)
                }]
            )),
            "{command}"
        );
    }
}

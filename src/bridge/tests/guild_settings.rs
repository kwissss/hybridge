use super::moderation::{officer_slash, press, refused};
use super::*;

#[test]
fn motd_and_slow_chat_run_as_guild_commands() {
    let cases = [
        (
            "motd add",
            vec!["Welcome badword"],
            "g motd add Welcome [censored]",
        ),
        ("motd set", vec!["2", "Be nice"], "g motd set 2 Be nice"),
        ("slow", vec![], "g slow"),
    ];
    for (command, arguments, sent) in cases {
        let (mut core, now) = connected_core_with(Settings {
            filtered_words: vec!["badword".into()],
            ..settings()
        });
        core.handle(Event::Connected(Side::Discord), now);
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        assert_eq!(
            sends(actions),
            [Action::SendInGame(sent.into())],
            "{command}"
        );
    }
}

#[test]
fn motd_set_needs_a_line_number() {
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("motd set", &["two", "Be nice"], "t1"), now);
    assert_eq!(
        actions[0],
        refused(
            "MOTD",
            "Write the line as a number, as /motd list shows it."
        )
    );
}

#[test]
fn clearing_the_motd_asks_first() {
    let (mut core, now) = ready_core();
    let asked = core.handle(officer_slash("motd clear", &[], "t1"), now);
    assert!(
        matches!(asked.as_slice(), [Action::Respond { response: Response::Buttons { embed, .. }, .. }] if embed.description == "Clear the MOTD? All its lines go away."),
        "{asked:?}"
    );
    assert_eq!(
        core.handle(press("confirm:600", "b1"), now),
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(700).unwrap(),
                    token: "b1".into(),
                },
                response: Response::Update {
                    embed: answer("MOTD", "Clearing the MOTD…", YELLOW),
                },
            },
            Action::SendInGame("g motd list".into()),
        ]
    );
}

#[test]
fn motd_add_answers_with_hypixels_reply() {
    let (mut core, now) = ready_core();
    core.handle(
        officer_slash("motd add", &["Hello from Discord"], "t1"),
        now,
    );
    // Captured from Hypixel, which frames the reply with dashed lines.
    let reply = "Set line #1 to 'Hello from Discord'!";
    let dashes = "-----------------------------------------------------";
    assert_eq!(core.handle(line(dashes), now), []);
    assert_eq!(
        core.handle(line(reply), now)[0],
        Action::EditResponse {
            token: "t1".into(),
            embed: answer("MOTD", reply, GREEN),
        }
    );
}

#[test]
fn slow_chat_answers_and_names_the_officer_in_the_notice() {
    // Captured from Hypixel.
    let cases = [
        (
            "Guild > [VIP+] KRISTIAAAAAAAAAN enabled the chat throttle! You can only send messages every 10 seconds",
            "Alice (Discord) enabled the chat throttle! You can only send messages every 10 seconds",
            RED,
        ),
        (
            "Guild > [VIP+] KRISTIAAAAAAAAAN disabled the chat throttle!",
            "Alice (Discord) disabled the chat throttle!",
            GREEN,
        ),
    ];
    for (reply, notice, color) in cases {
        let (mut core, now) = ready_core();
        core.handle(officer_slash("slow", &[], "t1"), now);
        let actions = core.handle(line(reply), now);
        assert_eq!(
            actions[0],
            Action::EditResponse {
                token: "t1".into(),
                embed: answer(
                    "Slow Chat",
                    reply.strip_prefix("Guild > ").unwrap_or(reply),
                    GREEN
                ),
            },
            "{reply}"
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
            "{reply}"
        );
    }
}

#[test]
fn a_missing_motd_line_points_to_the_discord_commands() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("motd set", &["2", "Hello again"], "t1"), now);
    // Captured from Hypixel.
    assert_eq!(
        core.handle(line("There is no line #2! Try /guild motd add"), now)[0],
        Action::EditResponse {
            token: "t1".into(),
            embed: answer(
                "MOTD",
                "There is no line 2. Add lines with /motd add, and see their numbers with /motd list.",
                RED
            ),
        }
    );
}

#[test]
fn clearing_the_motd_keeps_the_old_one_in_the_audit_entry() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("motd clear", &[], "t1"), now);
    assert_eq!(
        sends(core.handle(press("confirm:600", "b1"), now)),
        [Action::SendInGame("g motd list".into())]
    );
    // Captured from Hypixel's /g motd list.
    for text in [
        "----------  Guild: Message Of The Day (Preview)  ----------",
        "| 1. Hello from Discord",
        "-----------------------------------------------------",
    ] {
        assert_eq!(core.handle(line(text), now), [], "{text}");
    }
    assert_eq!(
        sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
        [Action::SendInGame("g motd clear".into())]
    );
    let actions = core.handle(line("Cleared Guild MOTD"), now + Duration::from_secs(1));
    assert_eq!(
        actions.last(),
        Some(&Action::Audit {
            channel: Some(LOG_CHANNEL),
            embed: Embed {
                fields: vec![
                    ("Member".into(), "<@7>".into()),
                    ("Command".into(), "/motd clear".into()),
                    ("Reply".into(), "Cleared Guild MOTD".into()),
                    (
                        "Before".into(),
                        "```\nGuild: Message Of The Day (Preview)\n| 1. Hello from Discord\n```"
                            .into()
                    ),
                ],
                ..answer("MOTD", "", GREEN)
            },
        })
    );
}

use super::*;

#[test]
fn operator_commands_need_the_operator_role() {
    let cases = [
        ("no role", vec![]),
        ("officer", vec![OFFICER_ROLE]),
        ("unknown role", vec![99]),
    ];
    for (name, roles) in cases {
        for command in ["settings", "reconnect"] {
            let (mut core, now) = ready_core();
            assert_eq!(
                core.handle(slash_with_roles(command, 7, "t1", &roles), now),
                [reply(
                    "t1",
                    answer(
                        "Not allowed",
                        &format!("Only operators can use /{command}."),
                        RED
                    ),
                    true
                )],
                "{name}: {command}"
            );
        }
    }
}

#[test]
fn settings_show_values_and_sources_to_operators() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(
            slash_with_roles("settings", 7, "t1", &[OFFICER_ROLE, OPERATOR_ROLE]),
            now
        ),
        [reply(
            "t1",
            Embed {
                fields: vec![
                    (
                        "discord.token".into(),
                        "`[hidden]`\n`HYBRIDGE__DISCORD__TOKEN`".into()
                    ),
                    ("metrics.port".into(), "`9090`\n`default`".into()),
                ],
                ..answer("Settings", "", GREEN)
            },
            true
        )]
    );
}

#[test]
fn status_adds_operator_details_privately() {
    let (mut core, now) = ready_core();
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    assert_eq!(
        core.handle(slash_with_roles("status", 7, "t1", &[OPERATOR_ROLE]), now),
        [
            reply(
                "t1",
                answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
                false
            ),
            Action::FollowUp {
                token: "t1".into(),
                embed: answer("Operator details", "Uptime: 0h 0m 2s\nSend queue: 1", GREEN),
            },
        ]
    );
}

#[test]
fn slash_status_answers_at_once() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash("status", 7, "t1"), now),
        [reply(
            "t1",
            answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
            false
        )]
    );
}

#[test]
fn slash_online_waits_for_the_guild_list() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash("online", 7, "t1"), now),
        [
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred,
            },
            Action::SendInGame("g online".into()),
        ]
    );
    assert_eq!(
        feed_online_list(&mut core, now),
        [Action::EditResponse {
            token: "t1".into(),
            embed: answer(
                "Online Members: 1 of 1",
                "**Guild Master**: `[VIP+] KRISTIAAAAAAAAAN`",
                GREEN
            ),
        }]
    );
}

#[test]
fn slash_online_without_an_answer() {
    let (mut core, now) = ready_core();
    core.handle(slash("online", 7, "t1"), now);
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_millis(9999)),
        []
    );
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(10)),
        [Action::EditResponse {
            token: "t1".into(),
            embed: answer("Online Members", "Hypixel did not answer.", RED),
        }]
    );
}

#[test]
fn slash_online_while_hypixel_is_down() {
    let mut core = Core::new(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        core.handle(slash("online", 7, "t1"), now),
        [reply(
            "t1",
            answer(
                "Online Members",
                "The bridge is not connected to Hypixel.",
                RED
            ),
            false
        )]
    );
}

#[test]
fn slash_cooldown_answers_only_the_user() {
    let (mut core, now) = ready_core();
    core.handle(slash("status", 7, "t1"), now);
    let refused = reply(
        "t2",
        answer(
            "Status",
            "Wait a few seconds before you use /status again.",
            RED,
        ),
        true,
    );
    assert_eq!(
        core.handle(slash("status", 7, "t2"), now + Duration::from_secs(9)),
        [refused]
    );
    let other = core.handle(slash("status", 8, "t3"), now + Duration::from_secs(9));
    assert!(
        matches!(other.as_slice(), [Action::Respond { .. }]),
        "{other:?}"
    );
    let later = core.handle(slash("status", 7, "t4"), now + Duration::from_secs(10));
    assert_eq!(
        later,
        [reply(
            "t4",
            answer("Status", "Hypixel: connected\nDiscord: connected", GREEN),
            false
        )]
    );
}

#[test]
fn game_commands_reply_in_the_same_chat_and_on_discord() {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(line("Officer > [VIP] Steve [Officer]: !status"), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let (sent, posted): (Vec<Action>, Vec<Action>) = actions
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        sent,
        [Action::SendInGame(
            "oc Hypixel connected, Discord connected".into()
        )]
    );
    assert_eq!(
        posted,
        [
            embeds_to(
                OFFICER_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["!status"])]
            ),
            embeds_to(
                OFFICER_CHANNEL,
                vec![embed(
                    None,
                    "KRISTIAAAAAAAAAN",
                    GRAY,
                    &["Hypixel connected, Discord connected"]
                )]
            ),
        ]
    );
}

#[test]
fn game_online_lists_names_in_one_line() {
    let (mut core, now) = ready_core();
    let sent = sends(core.handle(line("Guild > [VIP] Steve [Member]: !online"), now));
    assert_eq!(sent, [Action::SendInGame("g online".into())]);
    feed_online_list(&mut core, now);
    assert_eq!(
        sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
        [Action::SendInGame("gc Online 1/1: KRISTIAAAAAAAAAN".into())]
    );
}

#[test]
fn online_timeout_starts_when_the_query_is_sent() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    core.handle(slash("online", 7, "t1"), now);
    let mut sent = Vec::new();
    for second in 1..=2 {
        sent.extend(sends(core.handle(Event::Tick, at(second))));
    }
    assert_eq!(
        sent,
        [gc("Alice: two"), Action::SendInGame("g online".into())]
    );
    assert_eq!(core.handle(Event::Tick, at(11)), []);
    let answered = core.handle(Event::Tick, at(12));
    assert!(
        matches!(answered.as_slice(), [Action::EditResponse { .. }]),
        "{answered:?}"
    );
}

#[test]
fn unknown_slash_commands_get_a_private_error() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash("dance", 7, "t1"), now),
        [reply(
            "t1",
            answer("Unknown command", "Hybridge has no /dance command.", RED),
            true
        )]
    );
}

#[test]
fn game_commands_get_no_reply_while_the_bridge_account_cannot_speak() {
    let (mut core, now) = ready_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    let actions = core.handle(
        line("Guild > [VIP] Steve [Member]: !status"),
        now + Duration::from_secs(2),
    );
    assert_eq!(sends(actions), []);
    let actions = core.handle(Event::Tick, now + Duration::from_secs(3));
    assert_eq!(
        actions
            .iter()
            .filter(|action| matches!(action, Action::PostEmbeds { .. }))
            .count(),
        1,
        "only Steve's line reaches Discord: {actions:?}"
    );
}

#[test]
fn refused_or_unknown_game_commands_get_no_reply() {
    let (mut core, now) = ready_core();
    core.handle(line("Guild > [VIP] Steve [Member]: !status"), now);
    let again = core.handle(
        line("Guild > [VIP] Steve [Member]: !status"),
        now + Duration::from_secs(2),
    );
    assert_eq!(sends(again), []);
    let unknown = core.handle(
        line("Guild > [VIP] Steve [Member]: !dance"),
        now + Duration::from_secs(4),
    );
    assert_eq!(sends(unknown), []);
    let spaced = core.handle(
        line("Guild > [VIP] Alex [Member]: ! status"),
        now + Duration::from_secs(6),
    );
    assert_eq!(sends(spaced), []);
}

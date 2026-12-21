use super::*;

#[test]
fn admin_commands_need_the_admin_role() {
    let cases = [
        ("no role", vec![]),
        ("officer", vec![OFFICER_ROLE]),
        ("unknown role", vec![99]),
    ];
    for (name, roles) in cases {
        let (mut core, now) = settled_core();
        assert_eq!(
            core.handle(slash_with_roles("reconnect", 7, "t1", &roles), now),
            [reply(
                "t1",
                answer("Not allowed", "Only admins can use /reconnect.", RED),
                true
            )],
            "{name}"
        );
    }
}

// The first message goes out at once, and the second waits in the send queue.
#[test]
fn status_counts_the_discord_messages_that_wait_on_the_card_and_in_the_game() {
    let (mut core, now) = settled_core();
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    core.handle(echo("Alice: one"), now);
    let at = now + Duration::from_secs(3725);
    let actions = core.handle(slash_in(GUILD_CHANNEL, "status", None), at);
    assert_eq!(
        actions[0],
        reply(
            "t1",
            answer(
                "Status",
                &format!(
                    "Hypixel: connected\nDiscord: connected\nUptime: 1h 2m\nVersion: {VERSION}\n1 line waiting to send"
                ),
                GREEN
            ),
            false
        )
    );
    let actions = echoed(&mut core, actions, at);
    let sent = sends_over_time(&mut core, actions, at);
    let expected = gc(&format!(
        "Hypixel connected, Discord connected, up 1h 2m, version {VERSION}, 1 line waiting to send."
    ));
    assert!(sent.contains(&expected), "{sent:?}");
}

#[test]
fn slash_status_answers_at_once() {
    let (mut core, now) = settled_core();
    assert_eq!(
        core.handle(slash("status", 7, "t1"), now),
        [reply(
            "t1",
            answer(
                "Status",
                &format!("Hypixel: connected\nDiscord: connected\nUptime: 5s\nVersion: {VERSION}"),
                GREEN
            ),
            false
        )]
    );
}

// The core started five seconds before `now`.
#[test]
fn status_shows_the_two_largest_parts_of_the_uptime() {
    let cases = [
        (0, "5s"),
        (55, "1m"),
        (3 * 60, "3m 5s"),
        (3600 + 5, "1h"),
        (2 * 3600 + 15 * 60 + 40, "2h 15m"),
        (3 * 86_400 + 4 * 3600 + 5 * 60, "3d 4h"),
        (2 * 86_400 + 30 * 60, "2d"),
    ];
    for (seconds, uptime) in cases {
        let (mut core, now) = settled_core();
        let at = now + Duration::from_secs(seconds);
        let actions = core.handle(slash_in(GUILD_CHANNEL, "status", None), at);
        let sent = sends_over_time(&mut core, actions, at);
        let expected = gc(&format!(
            "Hypixel connected, Discord connected, up {uptime}, version {VERSION}."
        ));
        assert!(sent.contains(&expected), "{seconds}: {sent:?}");
    }
}

#[test]
fn slash_online_waits_for_the_guild_list() {
    let (mut core, now) = settled_core();
    assert_eq!(
        core.handle(slash("online", 7, "t1"), now),
        [
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred { ephemeral: false },
            },
            Action::SendInGame("g online".into()),
        ]
    );
    assert_eq!(
        feed_online_list(&mut core, now),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer(
                "Online Members: 1 of 1",
                "**Guild Master**\n`[VIP+] TIDEWATERRRRRRRR`",
                GREEN
            )
        }]
    );
}

#[test]
fn slash_online_without_an_answer() {
    let (mut core, now) = settled_core();
    core.handle(slash("online", 7, "t1"), now);
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_millis(9999)),
        []
    );
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(10)),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Online Members", "Hypixel did not answer.", RED)
        }]
    );
}

#[test]
fn slash_online_while_hypixel_is_down() {
    let mut core = core_from(settings());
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
    let (mut core, now) = settled_core();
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
            answer(
                "Status",
                &format!("Hypixel: connected\nDiscord: connected\nUptime: 15s\nVersion: {VERSION}"),
                GREEN
            ),
            false
        )]
    );
}

#[test]
fn online_timeout_starts_when_the_query_is_sent() {
    let (mut core, now) = settled_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    core.handle(slash("online", 7, "t1"), now);
    core.handle(echo("Alice: one"), now);
    let mut sent = sends(core.handle(Event::Tick, at(1)));
    core.handle(echo("Alice: two"), at(1));
    sent.extend(sends(core.handle(Event::Tick, at(2))));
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
    let (mut core, now) = settled_core();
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
fn slash_commands_in_a_bridge_channel_also_answer_in_game() {
    for (channel, prefix) in [(GUILD_CHANNEL, "gc"), (OFFICER_CHANNEL, "oc")] {
        let (mut core, now) = settled_core();
        let actions = core.handle(slash_in(channel, "status", None), now);
        assert_eq!(
            actions[0],
            reply(
                "t1",
                answer(
                    "Status",
                    &format!(
                        "Hypixel: connected\nDiscord: connected\nUptime: 5s\nVersion: {VERSION}"
                    ),
                    GREEN
                ),
                false
            )
        );
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [
                Action::SendInGame(format!("{prefix} Alice: /status")),
                Action::SendInGame(format!(
                    "{prefix} Hypixel connected, Discord connected, up 5s, version {VERSION}."
                )),
            ]
        );
    }
}

#[test]
fn slash_online_in_a_bridge_channel_also_answers_in_game() {
    let (mut core, now) = settled_core();
    let actions = core.handle(slash_in(GUILD_CHANNEL, "online", None), now);
    let mut actions = echoed(&mut core, actions, now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    actions.extend(feed_online_list(&mut core, now + Duration::from_secs(1)));
    assert_eq!(
        sends_over_time(&mut core, actions, now + Duration::from_secs(1)),
        [
            gc("Alice: /online"),
            Action::SendInGame(ONLINE_QUERY.into()),
            gc("1 of 1 online. List sent to Discord."),
        ]
    );
}

#[test]
fn slash_commands_show_in_game_only_from_bridge_channels_and_for_members() {
    let cases = [
        (
            GUILD_CHANNEL,
            "status",
            vec![
                gc("Alice: /status"),
                gc(&format!(
                    "Hypixel connected, Discord connected, up 5s, version {VERSION}."
                )),
            ],
        ),
        (OTHER_CHANNEL, "status", vec![]),
        (GUILD_CHANNEL, "reconnect", vec![]),
    ];
    for (channel, command, expected) in cases {
        let (mut core, now) = settled_core();
        let actions = core.handle(slash_in(channel, command, None), now);
        let sent: Vec<Action> = sends_over_time(&mut core, actions, now)
            .into_iter()
            .filter(|action| *action != limbo())
            .collect();
        assert_eq!(sent, expected, "{command}");
    }
}

#[test]
fn refused_or_muted_slash_commands_send_nothing_in_game() {
    let (mut core, now) = settled_core();
    let first = core.handle(slash_in(GUILD_CHANNEL, "status", None), now);
    assert_eq!(sends_over_time(&mut core, first, now).len(), 2);
    let later = now + Duration::from_secs(6);
    let again = core.handle(slash_in(GUILD_CHANNEL, "status", None), later);
    assert_eq!(sends_over_time(&mut core, again, later), []);

    let (mut core, now) = settled_core();
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    let muted = core.handle(slash_in(GUILD_CHANNEL, "status", None), now);
    assert_eq!(sends_over_time(&mut core, muted, now), []);
}

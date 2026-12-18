use super::*;

#[test]
fn admin_commands_need_the_admin_role() {
    let cases = [
        ("no role", vec![]),
        ("officer", vec![OFFICER_ROLE]),
        ("unknown role", vec![99]),
    ];
    for (name, roles) in cases {
        let (mut core, now) = ready_core();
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
fn status_counts_the_discord_messages_that_wait() {
    let (mut core, now) = ready_core();
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    assert_eq!(
        core.handle(slash("status", 7, "t1"), now + Duration::from_secs(3725))[0],
        reply(
            "t1",
            answer(
                "Status",
                "Hypixel: connected\nDiscord: connected\nUptime: 1h 2m\nSend queue: 1",
                GREEN
            ),
            false
        )
    );
}

#[test]
fn slash_status_answers_at_once() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash("status", 7, "t1"), now),
        [reply(
            "t1",
            answer(
                "Status",
                "Hypixel: connected\nDiscord: connected\nUptime: 2s",
                GREEN
            ),
            false
        )]
    );
}

// The core started two seconds before `now`.
#[test]
fn status_shows_the_two_largest_parts_of_the_uptime() {
    let cases = [
        (0, "2s"),
        (58, "1m"),
        (3 * 60 + 3, "3m 5s"),
        (3600 + 5, "1h"),
        (2 * 3600 + 15 * 60 + 40, "2h 15m"),
        (3 * 86_400 + 4 * 3600 + 5 * 60, "3d 4h"),
        (2 * 86_400 + 30 * 60, "2d"),
    ];
    for (seconds, uptime) in cases {
        let (mut core, now) = ready_core();
        let at = now + Duration::from_secs(seconds);
        let actions = core.handle(slash_in(GUILD_CHANNEL, "status", None), at);
        let sent = sends_over_time(&mut core, actions, at);
        let expected = gc(&format!(
            "Hypixel connected, Discord connected, up {uptime}."
        ));
        assert!(sent.contains(&expected), "{seconds}: {sent:?}");
    }
}

#[test]
fn slash_online_waits_for_the_guild_list() {
    let (mut core, now) = ready_core();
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
            token: "t1".into(),
            card: answer(
                "Online Members: 1 of 1",
                "**Guild Master**\n`[VIP+] KRISTIAAAAAAAAAN`",
                GREEN
            )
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
            answer(
                "Status",
                "Hypixel: connected\nDiscord: connected\nUptime: 12s",
                GREEN
            ),
            false
        )]
    );
}

#[test]
fn game_commands_reply_in_the_same_chat_and_on_discord() {
    let (mut core, now) = ready_core();
    let mut actions =
        without_last_seen(core.handle(line("Officer > [VIP] Steve [Officer]: !status"), now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let (sent, posted): (Vec<Action>, Vec<Action>) = actions
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        sent,
        [Action::SendInGame(
            "oc Hypixel connected, Discord connected, up 2s.".into()
        )]
    );
    assert_eq!(
        posted,
        [
            chat_post(
                OFFICER_CHANNEL,
                vec![embed(Some("VIP"), "Steve", GRAY, &["!status"])],
                Chat::Officer,
                1
            ),
            embeds_to(
                OFFICER_CHANNEL,
                vec![embed(
                    None,
                    "KRISTIAAAAAAAAAN",
                    GRAY,
                    &["Hypixel connected, Discord connected, up 2s."]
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
        [Action::SendInGame(
            "gc 1 of 1 online, KRISTIAAAAAAAAAN.".into()
        )]
    );
}

#[test]
fn help_in_the_game_lists_the_game_commands_in_one_line() {
    let (mut core, now) = ready_core();
    assert_eq!(
        sends(core.handle(line("Guild > [VIP] Steve [Member]: !help"), now)),
        [Action::SendInGame(
            "gc The commands are !level, !skills, !catacombs, !slayer, !online, !boop, !status, !help, !link, !unlink, !inactivity and !back.".into()
        )]
    );
}

// Pridge shows a line with ": " from the bridge account as a Discord message.
#[test]
fn game_answers_hold_no_colon_with_a_space() {
    let commands = [
        "!online",
        "!status",
        "!help",
        "!link",
        "!link ABC123",
        "!unlink",
        "!inactivity 2 weeks off to the sea",
        "!back",
    ];
    for command in commands {
        // The player directory knows Steve, so !unlink answers at once.
        let (mut core, now) = ready_core_with(Kept {
            player_names: super::auto_links::directory_knows(&["Steve"]),
            ..Kept::default()
        });
        let mut actions = core.handle(
            line(&format!("Guild > [VIP] Steve [Member]: {command}")),
            now,
        );
        actions.extend(feed_online_list(&mut core, now));
        let answers: Vec<Action> = sends_over_time(&mut core, actions, now)
            .into_iter()
            .filter(|action| *action != Action::SendInGame(ONLINE_QUERY.into()))
            .collect();
        let [Action::SendInGame(answer)] = answers.as_slice() else {
            panic!("{command}: {answers:?}");
        };
        assert!(!answer.contains(": "), "{command}: {answer}");
    }
}

#[test]
fn help_on_discord_lists_every_command_by_level_privately() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash("help", 7, "t1"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(embed),
            ..
        },
    ] = actions.as_slice()
    else {
        panic!("{actions:?}");
    };
    let text = &card_text(embed);
    assert!(
        text.starts_with(
            "**For members**\n\
             `/level <player>` · Show a player's SkyBlock level\n\
             `/skills <player> [skill]` · Show a player's skill average, or one skill\n\
             `/catacombs <player> [class]` · Show a player's Catacombs level, or one class level\n\
             `/slayer <player> [slayer]` · Show a player's slayer levels, or one slayer\n\
             `/online [rank] [count]` · List the guild members who are online\n\
             `/list` · List every guild member by rank\n\
             `/boop <player>` · Make the bridge account boop a player\n\
             `/status` · Show whether the bridge is connected to Hypixel and Discord\n\
             `/help` · List the commands\n"
        ),
        "{text}"
    );
    let officers = text.find("**For officers**").expect(text);
    let admins = text.find("**For admins**").expect(text);
    assert!(officers < admins, "{text}");
    assert!(
        text[officers..admins].contains(
            "`/invite <player> [rank]` or `!invite <player> [rank]` · Invite a player to the guild"
        ),
        "{text}"
    );
    assert!(
        text[admins..]
            .contains("`/logout` · Log the bridge account out and start a new Microsoft login"),
        "{text}"
    ); // Discord allows 4000 characters of text in a card.
    assert!(embed.sections.concat().chars().count() <= 4000, "{text}");
}

#[test]
fn a_reply_that_hypixel_calls_a_repeat_goes_again_once_with_a_mark() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    let repeat = "You cannot say the same message twice!";
    core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    feed_online_list(&mut core, now);
    let reply = "gc 1 of 1 online, KRISTIAAAAAAAAAN.";
    assert_eq!(
        sends(core.handle(Event::Tick, at(1))),
        [Action::SendInGame(reply.into())]
    );
    core.handle(line(repeat), at(1));
    assert_eq!(
        sends(core.handle(Event::Tick, at(2))),
        [Action::SendInGame(format!("{reply} - 1"))]
    );
    core.handle(line(repeat), at(2));
    assert_eq!(sends(core.handle(Event::Tick, at(3))), []);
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

#[test]
fn slash_commands_in_a_bridge_channel_also_answer_in_game() {
    for (channel, prefix) in [(GUILD_CHANNEL, "gc"), (OFFICER_CHANNEL, "oc")] {
        let (mut core, now) = ready_core();
        let actions = core.handle(slash_in(channel, "status", None), now);
        assert_eq!(
            actions[0],
            reply(
                "t1",
                answer(
                    "Status",
                    "Hypixel: connected\nDiscord: connected\nUptime: 2s",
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
                    "{prefix} Hypixel connected, Discord connected, up 2s."
                )),
            ]
        );
    }
}

#[test]
fn slash_online_in_a_bridge_channel_also_answers_in_game() {
    let (mut core, now) = ready_core();
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "online", None), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    actions.extend(feed_online_list(&mut core, now + Duration::from_secs(1)));
    assert_eq!(
        sends_over_time(&mut core, actions, now + Duration::from_secs(1)),
        [
            gc("Alice: /online"),
            Action::SendInGame(ONLINE_QUERY.into()),
            gc("1 of 1 online, KRISTIAAAAAAAAAN."),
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
                gc("Hypixel connected, Discord connected, up 2s."),
            ],
        ),
        (OTHER_CHANNEL, "status", vec![]),
        (GUILD_CHANNEL, "reconnect", vec![]),
    ];
    for (channel, command, expected) in cases {
        let (mut core, now) = ready_core();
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
    let (mut core, now) = ready_core();
    let first = core.handle(slash_in(GUILD_CHANNEL, "status", None), now);
    assert_eq!(sends_over_time(&mut core, first, now).len(), 2);
    let later = now + Duration::from_secs(6);
    let again = core.handle(slash_in(GUILD_CHANNEL, "status", None), later);
    assert_eq!(sends_over_time(&mut core, again, later), []);

    let (mut core, now) = ready_core();
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    let muted = core.handle(slash_in(GUILD_CHANNEL, "status", None), now);
    assert_eq!(sends_over_time(&mut core, muted, now), []);
}

#[test]
fn prefix_commands_from_discord_run_after_the_relayed_message() {
    let (mut core, now) = ready_core();
    let actions = core.handle(discord("Alice", "!status"), now);
    let mut posted = Vec::new();
    let mut sent = sends(actions);
    for second in 1..=5 {
        let actions = core.handle(Event::Tick, now + Duration::from_secs(second));
        posted.extend(
            actions
                .iter()
                .filter(|action| matches!(action, Action::PostEmbeds { .. }))
                .map(|action| format!("{action:?}")),
        );
        sent.extend(sends(actions));
    }
    let answer = "Hypixel connected, Discord connected, up 2s.";
    assert_eq!(sent, [gc("Alice: !status"), gc(answer)]);
    assert_eq!(
        posted,
        [format!(
            "{:?}",
            embeds_to(
                GUILD_CHANNEL,
                vec![embed(None, "KRISTIAAAAAAAAAN", GRAY, &[answer])]
            )
        )]
    );
}

#[test]
fn prefix_level_from_discord_needs_a_player_name() {
    let (mut core, now) = ready_core();
    let actions = core.handle(discord("Alice", "!level"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !level"),
            gc("Name a player, for example !level PolarBlunk."),
        ]
    );
}

#[test]
fn prefix_commands_from_discord_respect_the_cooldown_and_a_mute() {
    let (mut core, now) = ready_core();
    let first = core.handle(discord("Alice", "!status"), now);
    assert_eq!(sends_over_time(&mut core, first, now).len(), 2);
    let later = now + Duration::from_secs(6);
    let again = core.handle(discord_with_id(2, "!status"), later);
    assert_eq!(
        sends_over_time(&mut core, again, later),
        [gc("Alice: !status")]
    );

    let (mut core, now) = ready_core();
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    let muted = core.handle(discord("Alice", "!status"), now);
    assert!(
        !sends_over_time(&mut core, muted, now)
            .iter()
            .any(|action| matches!(action, Action::SendInGame(text) if text.contains("connected"))),
    );
}

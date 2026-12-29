use super::*;

#[test]
fn game_commands_reply_in_the_same_chat_and_on_discord() {
    let (mut core, now) = settled_core_with(knows_steve());
    let mut actions =
        without_last_seen(core.handle(line("Officer > [VIP] Steve [Officer]: !status"), now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let actions = shown_back(&mut core, actions, now + Duration::from_secs(1));
    let (sent, posted): (Vec<Action>, Vec<Action>) = actions
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        sent,
        [Action::SendInGame(format!(
            "oc Hypixel connected, Discord connected, up 5s, version {VERSION}"
        ))]
    );
    assert_eq!(
        untagged(posted),
        [
            chat_post(
                OFFICER_CHANNEL,
                said_card("Steve", GRAY, &["!status"]),
                Chat::Officer,
                1
            ),
            line_card_to(
                OFFICER_CHANNEL,
                said_card(
                    "TIDEWATERRRRRRRR",
                    GRAY,
                    &[&format!(
                        "Hypixel connected, Discord connected, up 5s, version {VERSION}"
                    )]
                )
            ),
        ]
    );
}

#[test]
fn game_online_answers_with_the_count() {
    let (mut core, now) = settled_core_with(knows_steve());
    let sent = sends(core.handle(line("Guild > [VIP] Steve [Member]: !online"), now));
    assert_eq!(sent, [Action::SendInGame("g online".into())]);
    feed_online_list(&mut core, now);
    assert_eq!(
        sends(core.handle(Event::Tick, now + Duration::from_secs(1))),
        [Action::SendInGame(
            "gc 1 of 1 online. List sent to Discord.".into()
        )]
    );
}

// Pridge shows a line with ": " from the bridge account as a Discord message.
#[test]
fn game_answers_hold_no_colon_with_a_space() {
    let words = all_commands()
        .map(|definition| definition.name)
        .chain(["skyblock", "guild", "fun", "soopy", "config", "f7", "xyz"]);
    let help: Vec<String> = words.map(|word| format!("!help {word}")).collect();
    let commands = [
        "!online",
        "!status",
        "!help",
        "!link",
        "!link ABC123",
        "!unlink",
        "!inactivity 2 weeks off to the sea",
        "!back",
        "!invite Alex",
    ];
    for command in commands.into_iter().chain(help.iter().map(String::as_str)) {
        // The player directory knows Steve, so !unlink answers at once.
        let kept = Kept {
            player_names: super::player_links::directory_knows(&["Steve"]),
            ..Kept::default()
        };
        // While one of them is off, help only says so.
        let on = settings().with_soopy_commands(true).with_coleweight(true);
        let (mut core, now) = settled_core_with((on, kept));
        let mut actions = core.handle(
            line(&format!("Guild > [VIP] Steve [Member]: {command}")),
            now,
        );
        actions.extend(feed_online_list(&mut core, now));
        let answers: Vec<Action> = sends_over_time(&mut core, actions, now)
            .into_iter()
            .filter(|action| *action != Action::SendInGame(ONLINE_QUERY.into()))
            .collect();
        assert!(!answers.is_empty(), "{command}");
        for answer in answers {
            let Action::SendInGame(answer) = answer else {
                panic!("{command}: {answer:?}");
            };
            assert!(!answer.contains(": "), "{command}: {answer}");
        }
    }
}

#[test]
fn a_reply_that_hypixel_calls_a_repeat_goes_again_once_with_a_mark() {
    let (mut core, now) = settled_core_with(knows_steve());
    let at = |s| now + Duration::from_secs(s);
    core.handle(line("Guild > [VIP] Steve [Member]: !online"), now);
    feed_online_list(&mut core, now);
    let reply = "gc 1 of 1 online. List sent to Discord.";
    assert_eq!(
        sends(core.handle(Event::Tick, at(1))),
        [Action::SendInGame(reply.into())]
    );
    core.handle(line(REPEAT), at(1));
    assert_eq!(
        sends(core.handle(Event::Tick, at(2))),
        [Action::SendInGame(format!("{reply} ........"))]
    );
    core.handle(line(REPEAT), at(2));
    assert_eq!(sends(core.handle(Event::Tick, at(3))), []);
}

#[test]
fn game_commands_get_no_reply_while_the_bridge_account_cannot_speak() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    all_permissions(&mut core, now + Duration::from_secs(1));
    let actions = core.handle(
        line("Guild > [VIP] Steve [Member]: !status"),
        now + Duration::from_secs(2),
    );
    assert_eq!(
        actions
            .iter()
            .filter(|action| matches!(action, Action::PostChat(_) | Action::Post { .. }))
            .count(),
        1,
        "only Steve's line reaches Discord: {actions:?}"
    );
    assert_eq!(sends(actions), []);
}

#[test]
fn refused_or_unknown_game_commands_get_no_reply() {
    let (mut core, now) = settled_core_with(seen_members(&[(STEVE, "Steve", 1_690_000_000)]));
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
fn prefix_commands_from_discord_run_after_the_relayed_message() {
    let (mut core, now) = settled_core();
    let mut posted = Vec::new();
    let mut sent = Vec::new();
    for second in 0..=5 {
        let actions = match second {
            0 => core.handle(discord("Alice", "!status"), now),
            _ => core.handle(Event::Tick, now + Duration::from_secs(second)),
        };
        let actions = shown_back(&mut core, actions, now + Duration::from_secs(second));
        posted.extend(
            actions
                .iter()
                .filter(|action| matches!(action, Action::PostChat(_)))
                .map(|action| format!("{action:?}")),
        );
        sent.extend(sends(actions));
    }
    // The relayed command itself still waits when the command runs.
    let answer = &format!(
        "Hypixel connected, Discord connected, up 5s, version {VERSION}, 1 line waiting to send."
    );
    assert_eq!(sent, [gc("Alice: !status"), gc(answer)]);
    assert_eq!(
        posted,
        [format!(
            "{:?}",
            line_card_to(
                GUILD_CHANNEL,
                said_card("TIDEWATERRRRRRRR", GRAY, &[answer])
            )
        )]
    );
}

#[test]
fn prefix_level_from_discord_needs_a_player_name() {
    let (mut core, now) = settled_core();
    let actions = core.handle(discord("Alice", "!level"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !level"),
            gc(
                "Name a player, for example !level PolarBlunk, or link your Minecraft account with /link."
            ),
        ]
    );
}

// Other bots use the prefix too, so a name that the bridge does not know gets no answer.
#[test]
fn short_names_from_a_bridge_channel_run_their_commands() {
    let hint = |command: &str| {
        format!(
            "Name a player, for example !{command} PolarBlunk, or link your Minecraft account with /link."
        )
    };
    let cases = [
        ("!lvl", Some(hint("level"))),
        ("!skill", Some(hint("skills"))),
        ("!sa", Some(hint("skills"))),
        ("!CATA", Some(hint("catacombs"))),
        ("!dungeons", Some(hint("catacombs"))),
        ("!slayers", Some(hint("slayer"))),
        (
            "!bp",
            Some("Name a player, for example !boop PolarBlunk.".into()),
        ),
        ("!slayerz", None),
    ];
    for (command, answer) in cases {
        let (mut core, now) = settled_core();
        let actions = core.handle(discord("Alice", command), now);
        let mut expected = vec![gc(&format!("Alice: {command}"))];
        if let Some(answer) = answer {
            expected.push(gc(&answer));
        }
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            expected,
            "{command}"
        );
    }
}

#[test]
fn a_forwarded_command_is_only_text() {
    for (content, expected) in [
        ("!status", "Alice: [forwarded] !status"),
        ("!kick Steve", "Alice: [forwarded] !kick Steve"),
    ] {
        let (mut core, now) = settled_core();
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            forwarded: true,
            roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
            ..message(content)
        }));
        let actions = core.handle(event, now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(expected)],
            "{content}"
        );
    }
}

#[test]
fn prefix_commands_from_discord_respect_the_cooldown_and_a_mute() {
    let (mut core, now) = settled_core();
    let first = core.handle(discord("Alice", "!status"), now);
    assert_eq!(sends_over_time(&mut core, first, now).len(), 2);
    let later = now + Duration::from_secs(6);
    let again = core.handle(discord_with_id(2, "!status"), later);
    assert_eq!(
        sends_over_time(&mut core, again, later),
        [gc("Alice: !status")]
    );

    let (mut core, now) = settled_core();
    core.handle(line("Your mute will expire in 6d 23h 59m"), now);
    let muted = core.handle(discord("Alice", "!status"), now);
    assert!(
        !sends_over_time(&mut core, muted, now)
            .iter()
            .any(|action| matches!(action, Action::SendInGame(text) if text.contains("connected"))),
    );
}

#[test]
fn a_name_change_keeps_the_in_game_cooldown() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "OldSteve", 1_690_000_000)]));
    let first = core.handle(line("Guild > [VIP] OldSteve [Member]: !status"), now);
    assert_ne!(sends_over_time(&mut core, first, now), []);
    let later = now + Duration::from_secs(6);
    core.handle(line("Guild > [VIP] Steve [Member]: hi"), later);
    core.handle(super::player_links::mojang("Steve"), later);
    let again = core.handle(line("Guild > [VIP] Steve [Member]: !status"), later);
    assert_eq!(sends_over_time(&mut core, again, later), []);
}

#[test]
fn prefix_commands_in_the_game_get_no_answer_while_their_switch_is_off() {
    let cases = [
        (
            "Guild > [VIP] Steve [Member]: !boop",
            "gc Name a player, for example !boop PolarBlunk.",
        ),
        (
            "Officer > [VIP] Steve [Officer]: !boop",
            "oc Name a player, for example !boop PolarBlunk.",
        ),
        (
            "Guild > [VIP] Steve [Member]: !invite Alex",
            "gc Use !invite in Discord.",
        ),
        (
            "Officer > [VIP] Steve [Officer]: !invite Alex",
            "oc Use !invite in Discord.",
        ),
    ];
    for (command, answer) in cases {
        for (on, expected) in [
            (true, vec![Action::SendInGame(answer.into())]),
            (false, vec![]),
        ] {
            let kept = knows_steve();
            let (mut core, now) = settled_core_with((settings().with_game_commands(on), kept));
            let actions = core.handle(line(command), now);
            assert_eq!(
                sends_over_time(&mut core, actions, now),
                expected,
                "{command}, switch on: {on}"
            );
        }
    }
}

#[test]
fn prefix_commands_in_the_bridge_channels_answer_while_the_switch_for_the_game_is_off() {
    let (mut core, now) = settled_core_with(settings().with_game_commands(false));
    let actions = core.handle(discord("Alice", "!boop"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !boop"),
            gc("Name a player, for example !boop PolarBlunk."),
        ]
    );
}

#[test]
fn commands_that_wait_for_the_same_player_answer_in_the_order_of_the_questions() {
    let dice = ("!dice stats Zork", "Zork has no dice rolls yet.");
    let next_rank = ("!nextrank Zork", "Zork isn't in the guild.");
    for [(first, its_answer), (second, other_answer)] in [[dice, next_rank], [next_rank, dice]] {
        let start = next_ranks::start(vec![next_ranks::member_start()]);
        let (mut core, now) = next_ranks::with_guild_data(start);
        for (player, command) in [("Steve", first), ("Alex", second)] {
            let typed = format!("Guild > [VIP] {player} [Member]: {command}");
            let sent = sends(core.handle(line(&typed), now));
            assert_eq!(sent, [], "{command}");
        }
        let actions = core.handle(player_links::mojang("Zork"), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(its_answer), gc(other_answer)],
            "{first}, then {second}"
        );
    }
}

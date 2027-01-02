use super::lost_replies::{DISCONNECTED, REFUSED, REPEATED, lost_reply};
use super::own_permissions::read_sent;
use super::*;

// The login's member list, which goes ahead of the waiting messages.
fn members() -> Action {
    Action::SendInGame("g members".into())
}

// Hypixel's answer to the member list in one packet, as it sends a framed answer at times.
fn member_list_packet() -> Event {
    line(&ONLINE_LIST.join("\n"))
}

#[test]
fn send_queue_keeps_half_a_second_between_lines() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let relayed = || vec![Action::RelayedToGame(Chat::Guild)];
    let steps = [
        (account_login("TIDEWATERRRRRRRR"), 0, vec![]),
        (Event::Connected(Side::Minecraft), 0, vec![]),
        (english_header(), 0, vec![limbo()]),
        (discord_with_id(1, "one"), 10, vec![]),
        (discord_with_id(2, "two"), 20, vec![]),
        (Event::Tick, 499, vec![]),
        (Event::Tick, 500, vec![members()]),
        (Event::Tick, 1999, vec![]),
        (Event::Tick, 2000, vec![online_line()]),
        (echo("Bridge is online."), 2100, vec![]),
        (Event::Tick, 2499, vec![]),
        (Event::Tick, 2500, vec![gc("Alice: one")]),
        (echo("Alice: one"), 2600, relayed()),
        (Event::Tick, 2999, vec![]),
        (Event::Tick, 3000, vec![gc("Alice: two")]),
        (echo("Alice: two"), 3100, relayed()),
        (Event::Tick, 4000, vec![]),
        (discord_with_id(3, "three"), 4000, vec![gc("Alice: three")]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn send_queue_waits_for_minecraft() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let one = NonZeroU64::new(1).unwrap();
    let steps = [
        (discord_with_id(1, "one"), 0, vec![]),
        (Event::Tick, 2000, vec![]),
        (Event::Connected(Side::Minecraft), 3000, vec![]),
        (english_header(), 3000, vec![limbo()]),
        (Event::Tick, 5000, vec![online_line()]),
        (line(REPEAT), 5000, vec![]),
        (Event::Tick, 6000, vec![members()]),
        (Event::Tick, 7000, vec![gc("Alice: one")]),
        // Hypixel answers no line of a lost connection.
        (
            Event::Disconnected(Side::Minecraft),
            7100,
            vec![
                rejected(one),
                lost(one, LostReason::Disconnected),
                lost_reply(1, DISCONNECTED),
            ],
        ),
        (discord_with_id(2, "two"), 8000, vec![]),
        (Event::Tick, 9000, vec![]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(ms)))),
            expected,
            "step {step}"
        );
    }
}

// Each reaction is a Discord call in the post queue, so only a failure gets one.
#[test]
fn a_queued_message_gets_no_reaction_while_it_waits_or_when_it_goes_out() {
    let (mut core, now) = ready_core();
    let at = |ms| now + Duration::from_millis(ms);
    let a = "a".repeat(240);
    let b = "b".repeat(20);
    let steps = [
        (discord_with_id(1, "one"), 0, vec![gc("Alice: one")]),
        (discord_with_id(2, &format!("{a} {b}")), 10, vec![]),
        (
            echo("Alice: one"),
            300,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 500, vec![gc(&format!("Alice: {a} ➩"))]),
        (echo(&format!("Alice: {a} ➩")), 600, vec![]),
        (Event::Tick, 1000, vec![gc(&format!("➩{b}"))]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(core.handle(event, at(ms)), expected, "step {step}");
    }
}

#[test]
fn rejected_messages_get_a_cross() {
    for reply in REJECTIONS {
        let (mut core, now) = settled_core();
        core.handle(discord("Alice", "hi"), now);
        let mut now = now;
        if reply == REPEAT {
            core.handle(line(reply), now);
            now += Duration::from_secs(1);
            core.handle(Event::Tick, now);
        }
        let reactions: Vec<Action> = core
            .handle(line(reply), now)
            .into_iter()
            .filter(|action| matches!(action, Action::AddReaction { .. }))
            .collect();
        assert_eq!(reactions, [rejected(MESSAGE_ID)], "{reply}");
    }
}

#[test]
fn rejections_between_boundaries() {
    let dashes = "-----------------------------------------------------";
    let cases = [
        (
            "guild error",
            format!("{dashes}\nYou must be in a guild to use this command!\n{dashes}"),
            None,
        ),
        (
            "mute notice",
            format!(
                "{dashes}\nYou are currently muted for Inappropriate Content.\nYour mute will expire in 6d 23h 59m\n\nFind out more here: www.hypixel.net/mutes\nMute ID: #12345678\n{dashes}"
            ),
            Some(AccountState::Muted),
        ),
        (
            "guild mute",
            format!("{dashes}\nYou're currently guild muted for 59m 59s!\n{dashes}"),
            Some(AccountState::Muted),
        ),
    ];
    for (name, packet, state) in cases {
        let (mut core, now) = settled_core();
        core.handle(discord("Alice", "hi"), now);
        let actions = core.handle(line(&packet), now);
        assert_eq!(actions.first(), Some(&rejected(MESSAGE_ID)), "{name}");
        let set = actions.iter().find_map(|action| match action {
            Action::SetAccountState(state) => Some(*state),
            _ => None,
        });
        assert_eq!(set, state, "{name}");
    }
}

#[test]
fn the_alert_quotes_a_rejection_without_its_boundaries_and_empty_lines() {
    let dashes = "-----------------------------------------------------";
    let packet = format!(
        "{dashes}\nYou are currently muted for Inappropriate Content.\nYour mute will expire in 6d 23h 59m\n\nFind out more here: www.hypixel.net/mutes\nMute ID: #12345678\n{dashes}"
    );
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    let actions = core.handle(line(&packet), now);
    assert!(
        actions.contains(&alert(AlertKind::Muted,
            "The bridge account is muted, so Discord messages don't reach the game. Hypixel says: You are currently muted for Inappropriate Content.\nYour mute will expire in 6d 23h 59m\nFind out more here: www.hypixel.net/mutes\nMute ID: #12345678",
            RED
        )),
        "{actions:?}"
    );
}

#[test]
fn a_rejected_part_drops_the_rest_of_the_message() {
    let (mut core, now) = settled_core();
    let content = format!("{} {}", "a".repeat(240), "b".repeat(20));
    core.handle(discord("Alice", &content), now);
    assert_eq!(
        core.handle(line(REPEAT), now),
        [
            rejected(MESSAGE_ID),
            lost(MESSAGE_ID, LostReason::Repeat),
            lost_reply(1000, REPEATED)
        ]
    );
    assert_eq!(core.handle(Event::Tick, now + Duration::from_secs(1)), []);
}

#[test]
fn a_rejection_blames_only_the_last_undelivered_message() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let two = NonZeroU64::new(2).unwrap();
    let steps = [
        (account_login("TIDEWATERRRRRRRR"), 0, vec![]),
        (Event::Connected(Side::Minecraft), 0, vec![]),
        (english_header(), 0, vec![limbo()]),
        (
            line(REPEAT),
            0,
            vec![Action::LogUnhandled {
                line: REPEAT.into(),
                count: 1,
            }],
        ),
        (Event::Tick, 2, vec![online_line()]),
        (echo("Bridge is online."), 2, vec![]),
        (Event::Tick, 3, vec![members()]),
        (
            member_list_packet(),
            3,
            vec![Action::SetAccountState(AccountState::Speaking)],
        ),
        (Event::Tick, 4, vec![read_sent()]),
        (all_permissions_packet(), 4, vec![]),
        (Event::Tick, 5, vec![guild_info_read()]),
        (guild_info_packet(), 5, vec![]),
        (discord_with_id(1, "one"), 6, vec![gc("Alice: one")]),
        (
            line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: one"),
            6,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (line(REPEAT), 6, vec![]),
        (discord_with_id(2, "two"), 7, vec![gc("Alice: two")]),
        (line(REPEAT), 7, vec![]),
        (Event::Tick, 8, vec![gc("Alice: two ...")]),
        (
            line(REPEAT),
            8,
            vec![
                rejected(two),
                lost(two, LostReason::Repeat),
                lost_reply(2, REPEATED),
            ],
        ),
        (line(REPEAT), 8, vec![]),
        (Event::Tick, 9, vec![]),
    ];
    for (step, (event, s, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_saves(without_alerts(core.handle(event, at(s)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn censor_reactions_vary_by_message() {
    for (id, emoji) in [(9, "🫢"), (10, "🤐"), (13, "👀"), (17, "🪤")] {
        let (mut core, now) =
            connected_core_with(settings().with_filtered_words(vec!["bad".into()]));
        let actions = core.handle(discord_with_id(id, "bad"), now);
        assert_eq!(actions.first(), Some(&censored(id, emoji)), "{id}");
    }
}

#[test]
fn filtered_words_are_censored() {
    let cases = [
        (
            "word in any case",
            "Alice",
            "this is Bad!",
            Some("Alice: this is [censored]!"),
        ),
        (
            "phrase across spaces",
            "Alice",
            "it is VERY   bad ok",
            Some("Alice: it is [censored] ok"),
        ),
        (
            "every match",
            "Alice",
            "bad, bad",
            Some("Alice: [censored], [censored]"),
        ),
        (
            "word in the author name",
            "Bad Person",
            "hello",
            Some("censored Person: hello"),
        ),
        (
            "word hidden by separators",
            "b:a:d",
            "hello",
            Some("censored: hello"),
        ),
        ("part of a longer word", "Alice", "nice badge", None),
    ];
    for (name, author, content, censored_line) in cases {
        let (mut core, now) = connected_core_with(
            settings().with_filtered_words(vec!["bad".into(), "Very Bad".into()]),
        );
        let expected = match censored_line {
            Some(text) => vec![censored(1000, "🤐"), gc(text)],
            None => vec![gc(&format!("{author}: {content}"))],
        };
        assert_eq!(
            core.handle(discord(author, content), now),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_filtered_username_is_censored_when_it_stands_in_for_the_name() {
    let (mut core, now) = connected_core_with(settings().with_filtered_words(vec!["alice".into()]));
    assert_eq!(
        core.handle(discord("[]", "hi"), now),
        [censored(1000, "🤐"), gc("censored: hi")]
    );
}

#[test]
fn filtered_words_in_a_reply_target_are_censored() {
    for target in ["Bad Bob", "B:a:d Bob"] {
        let (mut core, now) =
            connected_core_with(settings().with_filtered_words(vec!["bad".into()]));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            reply_to: Some(Reply {
                author: user(target),
                user: NonZeroU64::new(8).unwrap(),
                bridge_post: None,
                message: MESSAGE_ID,
            }),
            ..message("hi")
        }));
        assert_eq!(
            core.handle(event, now),
            [censored(1000, "🤐"), gc("Alice [to] censored Bob: hi")],
            "{target}"
        );
    }
}

#[test]
fn a_muted_bridge_account_raises_one_alert() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let [one, two] = [1, 2].map(|id| NonZeroU64::new(id).unwrap());
    let mute = "Your mute will expire in 6d 23h 59m";
    let steps = [
        (account_login("TIDEWATERRRRRRRR"), 0, vec![]),
        (Event::Connected(Side::Minecraft), 0, vec![]),
        (english_header(), 0, vec![limbo()]),
        (Event::Tick, 2, vec![online_line()]),
        (echo("Bridge is online."), 2, vec![]),
        (Event::Tick, 3, vec![members()]),
        (
            member_list_packet(),
            3,
            vec![Action::SetAccountState(AccountState::Speaking)],
        ),
        (Event::Tick, 4, vec![read_sent()]),
        (all_permissions_packet(), 4, vec![]),
        (Event::Tick, 5, vec![guild_info_read()]),
        (guild_info_packet(), 5, vec![]),
        (discord_with_id(1, "one"), 6, vec![gc("Alice: one")]),
        (
            line(mute),
            6,
            vec![
                rejected(one),
                lost(one, LostReason::Refused),
                lost_reply(1, REFUSED),
                alert(
                    AlertKind::Muted,
                    &format!(
                        "The bridge account is muted, so Discord messages don't reach the game. Hypixel says: {mute}"
                    ),
                    RED,
                ),
                Action::SetAccountState(AccountState::Muted),
            ],
        ),
        (
            line("Guild > [MVP+] Steve [Officer]: still here"),
            6,
            vec![chat_post(
                GUILD_CHANNEL,
                said_card("Steve", GRAY, &["still here"]),
                Chat::Guild,
                1,
            )],
        ),
        (discord_with_id(2, "two"), 7, vec![gc("Alice: two")]),
        (
            line(mute),
            7,
            vec![rejected(two), lost(two, LostReason::Refused)],
        ),
        (discord_with_id(3, "three"), 8, vec![gc("Alice: three")]),
        (
            line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: three"),
            8,
            vec![
                Action::RelayedToGame(Chat::Guild),
                alert(
                    AlertKind::Speaking,
                    "The bridge account can speak again.",
                    GREEN,
                ),
                Action::SetAccountState(AccountState::Speaking),
            ],
        ),
    ];
    for (step, (event, s, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            untagged(without_last_seen(core.handle(event, at(s)))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_muted_bridge_account_checks_again_every_five_minutes() {
    let mut core = core_from(knows_steve());
    let start = Instant::now();
    let at = |s| start + Duration::from_secs(s);
    let mute = "Your mute will expire in 6d 23h 59m";
    core.handle(account_login("TIDEWATERRRRRRRR"), at(0));
    logs_in(&mut core, at(0));
    core.handle(Event::Tick, at(2));
    core.handle(line(mute), at(2));
    assert_eq!(sends(core.handle(Event::Tick, at(3))), [members()]);
    core.handle(member_list_packet(), at(3));
    assert_eq!(sends(core.handle(Event::Tick, at(4))), [read_sent()]);
    core.handle(all_permissions_packet(), at(4));
    assert_eq!(sends(core.handle(Event::Tick, at(5))), [guild_info_read()]);
    core.handle(guild_info_packet(), at(5));
    assert_eq!(sends(core.handle(Event::Tick, at(301))), []);
    assert_eq!(sends(core.handle(Event::Tick, at(302))), [online_line()]);
    core.handle(line(mute), at(302));
    assert_eq!(sends(core.handle(Event::Tick, at(601))), []);
    assert_eq!(sends(core.handle(Event::Tick, at(602))), [online_line()]);
    assert_eq!(
        core.handle(
            line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Bridge is online."),
            at(602)
        ),
        [
            alert(
                AlertKind::Speaking,
                "The bridge account can speak again.",
                GREEN
            ),
            Action::SetAccountState(AccountState::Speaking),
        ]
    );
    assert_eq!(sends(core.handle(Event::Tick, at(902))), []);
    let answer = sends(core.handle(line("Guild > [VIP] Steve [Member]: !status"), at(903)));
    assert_eq!(answer.len(), 1, "{answer:?}");
}

#[test]
fn a_repeat_of_a_discord_message_is_only_a_rejection() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    assert_eq!(core.handle(line(REPEAT), now), []);
    let later = now + Duration::from_secs(1);
    assert_eq!(core.handle(Event::Tick, later), [gc("Alice: hi ...")]);
    assert_eq!(
        core.handle(line(REPEAT), later),
        [
            rejected(MESSAGE_ID),
            lost(MESSAGE_ID, LostReason::Repeat),
            lost_reply(1000, REPEATED)
        ]
    );
}

// Only the member list shows whether the account is in a guild.
#[test]
fn a_delivered_message_counts_once_and_sets_no_state() {
    let (mut core, now) = ready_core();
    core.handle(discord("Alice", "hi"), now);
    assert_eq!(
        without_saves(core.handle(line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hi"), now)),
        [Action::RelayedToGame(Chat::Guild)]
    );
    assert_eq!(
        core.handle(line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hi"), now),
        []
    );
}

// A message refused outside a guild reads the member list, whose refusal shows the standing.
#[test]
fn a_bridge_account_outside_the_guild_raises_an_alert() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    let reply = "You must be in a guild to use this command!";
    let (sent, rest): (Vec<Action>, Vec<Action>) = core
        .handle(line(reply), now)
        .into_iter()
        .partition(|action| matches!(action, Action::SendInGame(_)));
    assert_eq!(
        rest,
        [
            rejected(MESSAGE_ID),
            lost(MESSAGE_ID, LostReason::Refused),
            lost_reply(1000, REFUSED)
        ]
    );
    let later = now + Duration::from_secs(1);
    assert_eq!(sends_over_time(&mut core, sent, later), [members()]);
    assert_eq!(
        core.handle(line(reply), later),
        [
            alert(
                AlertKind::OutsideGuild,
                &format!(
                    "The bridge account isn't in a guild, so Discord messages don't reach the game. Invite TIDEWATERRRRRRRR to your guild in the game, or run /join <guild>. Hypixel says: {reply}"
                ),
                RED,
            ),
            Action::SetAccountState(AccountState::OutsideGuild),
        ]
    );
}

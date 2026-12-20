use super::*;

#[test]
fn chat_lines() {
    let steve = |lines: &[&str]| embed("Steve", GRAY, lines);
    let cases = [
        (
            "captured: own guild chat line",
            "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: hybridge test 1795900973: guild chat at 10:30",
            vec![chat_post(
                GUILD_CHANNEL,
                vec![embed(
                    "TIDEWATERRRRRRRR",
                    GRAY,
                    &["hybridge test 1795900973: guild chat at 10:30"],
                )],
                Chat::Guild,
                1,
            )],
        ),
        (
            "captured: repeated message rejection",
            "You cannot say the same message twice!",
            vec![],
        ),
        (
            "captured: lobby join",
            "[MVP+] Lanternmoth joined the lobby!",
            vec![],
        ),
        ("captured: busy status", "You are currently BUSY", vec![]),
        (
            "captured: status reminder",
            "REMINDER: Your Online Status is currently set to Busy",
            vec![],
        ),
        (
            "rank and guild rank",
            "Guild > [MVP+] Steve [Officer]: hello there",
            vec![chat_post(
                GUILD_CHANNEL,
                vec![steve(&["hello there"])],
                Chat::Guild,
                1,
            )],
        ),
        (
            "no Hypixel rank",
            "Guild > Alex_99 [Member]: hi",
            vec![chat_post(
                GUILD_CHANNEL,
                vec![embed("Alex_99", GRAY, &["hi"])],
                Chat::Guild,
                1,
            )],
        ),
        (
            "no guild rank",
            "Guild > [VIP] Steve: hi",
            vec![chat_post(
                GUILD_CHANNEL,
                vec![steve(&["hi"])],
                Chat::Guild,
                1,
            )],
        ),
        (
            "colon in the message",
            "Guild > [MVP++] Steve [GM]: time: 10:30",
            vec![chat_post(
                GUILD_CHANNEL,
                vec![steve(&["time: 10:30"])],
                Chat::Guild,
                1,
            )],
        ),
        (
            "officer chat",
            "Officer > [VIP] Steve [Officer]: hi",
            vec![chat_post(
                OFFICER_CHANNEL,
                vec![steve(&["hi"])],
                Chat::Officer,
                1,
            )],
        ),
        ("party chat", "Party > [VIP] Steve: hi", vec![]),
        ("private message", "From [VIP] Steve: hi", vec![]),
        (
            "lobby line",
            "You are currently connected to server mini123A",
            vec![],
        ),
        ("empty message", "Guild > [VIP] Steve [Member]: ", vec![]),
    ];
    for (name, text, expected) in cases {
        let mut core = core_from(settings());
        let mut actions = relay(&mut core, line(text));
        actions.retain(|action| !matches!(action, Action::LogUnhandled { .. }));
        assert_eq!(actions, expected, "{name}");
    }
}

#[test]
fn embed_color_is_the_rank_color() {
    let captured = |text: &str, colors: &[(usize, u32)]| {
        Event::ChatLine(ChatText {
            text: text.into(),
            colors: colors.to_vec(),
        })
    };
    let cases = [
        (
            "captured: guild chat",
            captured(
                "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: kris: color test 0102",
                &[
                    (0, 43520),
                    (8, 5635925),
                    (12, 16755200),
                    (13, 5635925),
                    (32, 11184810),
                    (36, 16777215),
                ],
            ),
            GUILD_CHANNEL,
            Chat::Guild,
            "kris: color test 0102",
        ),
        (
            "captured: officer chat",
            captured(
                "Officer > [VIP+] TIDEWATERRRRRRRR [GM]: kris: officer color 0102",
                &[
                    (0, 43690),
                    (10, 5635925),
                    (14, 16755200),
                    (15, 5635925),
                    (34, 11184810),
                    (38, 16777215),
                ],
            ),
            OFFICER_CHANNEL,
            Chat::Officer,
            "kris: officer color 0102",
        ),
    ];
    for (name, event, channel, chat, text) in cases {
        let mut core = core_from(settings());
        assert_eq!(
            relay(&mut core, event),
            [chat_post(
                channel,
                vec![embed("TIDEWATERRRRRRRR", 0x55FF55, &[text])],
                chat,
                1
            )],
            "{name}"
        );
    }
}

#[test]
fn each_line_posts_at_once() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let post =
        |channel, name, text, chat| chat_post(channel, vec![embed(name, GRAY, &[text])], chat, 1);
    let steps = [
        (
            "Guild > [VIP] Steve: one",
            post(GUILD_CHANNEL, "Steve", "one", Chat::Guild),
        ),
        (
            "Guild > [VIP] Steve: two",
            post(GUILD_CHANNEL, "Steve", "two", Chat::Guild),
        ),
        (
            "Guild > Alex: three",
            post(GUILD_CHANNEL, "Alex", "three", Chat::Guild),
        ),
        (
            "Officer > Alex: secret",
            post(OFFICER_CHANNEL, "Alex", "secret", Chat::Officer),
        ),
    ];
    for (step, (text, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_last_seen(core.handle(line(text), now)),
            [expected],
            "step {step}"
        );
    }
}

#[test]
fn chat_with_a_list_dot_is_still_chat() {
    let mut core = core_from(settings());
    assert_eq!(
        relay(&mut core, line("Guild > [VIP] Steve [Member]: hi ● there")),
        [chat_post(
            GUILD_CHANNEL,
            vec![embed("Steve", GRAY, &["hi ● there"])],
            Chat::Guild,
            1
        )]
    );
}

#[test]
fn no_officer_relay_without_an_officer_channel() {
    let mut core = core_from(settings().with_officer_channel(None));
    let now = Instant::now();
    assert_eq!(
        without_last_seen(core.handle(line("Officer > [VIP] Steve [Officer]: hi"), now)),
        []
    );
}

#[test]
fn bridge_account_lines_stay_in_the_game() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let steps = [
        (account_login("TIDEWATERRRRRRRR"), vec![]),
        (
            line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hello"),
            vec![],
        ),
        (
            line("Officer > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hello"),
            vec![],
        ),
        (
            line("Guild > [MVP+] Steve [Officer]: hello"),
            vec![chat_post(
                GUILD_CHANNEL,
                vec![embed("Steve", GRAY, &["hello"])],
                Chat::Guild,
                1,
            )],
        ),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_last_seen(core.handle(event, now)),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_new_login_under_a_new_name_keeps_the_new_name_in_the_game() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let steps = [
        (
            Event::BridgeAccount {
                name: "Bridgy".into(),
                uuid: members_page::BRIDGE_ACCOUNT,
            },
            vec![],
        ),
        (line("Guild > [VIP+] Bridgy [GM]: Alice: hello"), vec![]),
        (
            line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: hi"),
            vec![chat_post(
                GUILD_CHANNEL,
                vec![embed("TIDEWATERRRRRRRR", GRAY, &["hi"])],
                Chat::Guild,
                1,
            )],
        ),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_last_seen(core.handle(event, now)),
            expected,
            "step {step}"
        );
    }
}

// Hypixel spaces its output with empty lines, alone or in the packet of a chat line. A player
// cannot type a line break, so dashes at the end of a message are the player's.
#[test]
fn empty_lines_in_a_burst_of_chat_lines_change_nothing() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let mut actions = Vec::new();
    for text in [
        "Guild > [VIP] Steve: one",
        "",
        "   ",
        "\nGuild > [VIP] Steve: two",
        "Guild > [VIP] Steve: three\n \n",
        "Guild > [VIP] Steve: four----------",
    ] {
        actions.extend(without_last_seen(core.handle(line(text), start)));
    }
    let steve = |text| {
        chat_post(
            GUILD_CHANNEL,
            vec![embed("Steve", GRAY, &[text])],
            Chat::Guild,
            1,
        )
    };
    assert_eq!(
        actions,
        [
            steve("one"),
            steve("two"),
            steve("three"),
            steve("four----------")
        ]
    );
}

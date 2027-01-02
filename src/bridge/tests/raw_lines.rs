use super::moderation::{officer_slash, result, slash_interaction};
use super::*;

const TITLE: &str = "Raw Command";

pub(super) fn raw_settings() -> Settings {
    settings().with_raw_commands(true)
}

fn raw(text: &str, token: &str, roles: &[u64]) -> Event {
    let mut event = slash_with_roles("raw", 7, token, roles);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![text.into()];
    }
    event
}

pub(super) fn admin_raw(text: &str) -> Event {
    raw(text, "t1", &[ADMIN_ROLE])
}

fn deferred() -> Action {
    Action::Respond {
        interaction: interaction("t1"),
        response: Response::Deferred { ephemeral: true },
    }
}

fn shown(text: &str, color: u32) -> Action {
    Action::EditResponse {
        interaction: interaction("t1"),
        card: answer(TITLE, text, color),
    }
}

// The entry 3 seconds after the start, when the settled core takes its first command.
fn used(command: &str) -> Action {
    let facts = [("By", "<@7>"), ("Command", command)];
    entry_at(TITLE, "", GREEN, None, &facts, 3)
}

fn after(now: Instant, millis: u64) -> Instant {
    now + Duration::from_millis(millis)
}

#[test]
fn a_raw_line_goes_into_the_game_and_shows_the_lines_of_the_next_two_seconds() {
    let (mut core, now) = settled_core_with(raw_settings());
    assert_eq!(
        core.handle(admin_raw("g online"), now),
        [
            deferred(),
            used("/raw g online"),
            Action::SendInGame("g online".into()),
        ]
    );
    for text in ONLINE_LIST {
        assert_eq!(core.handle(line(text), after(now, 100)), []);
    }
    assert_eq!(core.handle(Event::Tick, after(now, 1_999)), []);
    // The dividers, the empty line, and the spaces stay, so the answer can become a fixture.
    let expected = "```\n\
        -----------------------------------------------------\n\
        Guild Name: Quiet Harbor Lanterns\n\
        \n\
        \x20                            -- Guild Master --\n\
        [VIP+] TIDEWATERRRRRRRR ●  \n\
        \n\
        Total Members: 1\n\
        Online Members: 1\n\
        Offline Members: 0\n\
        -----------------------------------------------------\n\
        ```";
    assert_eq!(
        core.handle(Event::Tick, after(now, 2_000)),
        [shown(expected, GREEN)]
    );
}

#[test]
fn only_an_admin_can_send_a_raw_line() {
    for roles in [&[][..], &[OFFICER_ROLE]] {
        let (mut core, now) = settled_core_with(raw_settings());
        assert_eq!(
            core.handle(raw("g online", "t1", roles), now),
            [reply(
                "t1",
                answer("Not allowed", "Only admins can use /raw.", RED),
                true
            )]
        );
    }
}

#[test]
fn without_the_setting_there_is_no_raw_command() {
    for (settings, registered) in [(settings(), false), (raw_settings(), true)] {
        let mut core = core_from(settings);
        let placed = core.handle(bot_access(BotAccess::default()), Instant::now());
        assert!(
            placed.contains(&Action::SetCommands {
                server: SERVER,
                shown: true,
                raw: registered,
            }),
            "{placed:?}"
        );
    }
    let (mut core, now) = settled_core();
    assert_eq!(
        core.handle(admin_raw("g online"), now),
        [reply(
            "t1",
            answer("Unknown command", "Hybridge has no /raw command.", RED),
            true
        )]
    );
}

#[test]
fn a_leading_slash_does_not_go_into_the_game() {
    let (mut core, now) = settled_core_with(raw_settings());
    assert_eq!(
        core.handle(admin_raw(" /g online "), now)[2..],
        [Action::SendInGame("g online".into())]
    );
}

#[test]
fn a_raw_line_that_cannot_go_is_refused_and_audited() {
    // 200 characters, but 400 bytes. A longer line than 255 bytes disconnects the account.
    let long = "ä".repeat(200);
    for (connected, typed, reason) in [
        (false, "g online", "The bridge is not connected to Hypixel."),
        (true, "/", "Type a line, such as g online."),
        (
            true,
            &long,
            "The line is too long for the game. Shorten it.",
        ),
    ] {
        let (mut core, now) = settled_core_with(raw_settings());
        if !connected {
            core.handle(Event::Disconnected(Side::Minecraft), now);
        }
        let command = format!("/raw {typed}");
        let facts = [("By", "<@7>"), ("Command", command.as_str())];
        assert_eq!(
            core.handle(admin_raw(typed), now),
            [
                reply("t1", answer(TITLE, reason, RED), true),
                entry_at(TITLE, reason, RED, None, &facts, 3),
            ],
            "{typed}"
        );
    }
}

#[test]
fn the_two_seconds_start_when_the_line_goes_out() {
    let (mut core, now) = settled_core_with(raw_settings());
    core.handle(discord("Alice", "hi"), now);
    assert_eq!(
        core.handle(admin_raw("g online"), after(now, 100)),
        [deferred(), used("/raw g online")]
    );
    // The chat line's own answer, which is no line of the raw line.
    assert_eq!(
        sends(core.handle(echo("Alice: hi"), after(now, 1_100))),
        [Action::SendInGame("g online".into())]
    );
    assert_eq!(core.handle(Event::Tick, after(now, 3_000)), []);
    assert_eq!(
        core.handle(Event::Tick, after(now, 3_100)),
        [shown("No line came from the game in 2 seconds.", YELLOW)]
    );
}

// Otherwise the echo of the raw line counts as the echo of the message after it.
#[test]
fn the_next_line_waits_for_the_answer_of_a_raw_chat_line() {
    let (mut core, now) = settled_core_with(raw_settings());
    core.handle(admin_raw("gc test"), now);
    core.handle(discord("Alice", "hi"), after(now, 100));
    assert_eq!(core.handle(Event::Tick, after(now, 600)), []);
    assert_eq!(
        sends(core.handle(echo("test"), after(now, 700))),
        [gc("Alice: hi")]
    );
}

#[test]
fn the_reply_to_a_raw_line_does_not_answer_an_officer_whose_same_line_still_waits() {
    const UNMUTED: &str = "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve";
    let unmute = || Action::SendInGame("g unmute Steve".into());
    let (mut core, now) = settled_core_with(raw_settings());
    assert_eq!(
        sends(core.handle(discord("Alice", "hi"), now)),
        [gc("Alice: hi")]
    );
    for event in [
        admin_raw("g unmute Steve"),
        officer_slash("unmute", &["Steve"], "t2"),
    ] {
        assert_eq!(sends(core.handle(event, after(now, 100))), []);
    }
    assert_eq!(
        sends(core.handle(echo("Alice: hi"), after(now, 600))),
        [unmute()]
    );
    let answered = result(
        slash_interaction("t2"),
        "Hybridge unmuted **[VIP] Steve**.",
        GREEN,
    );
    let raw_reply = core.handle(line(UNMUTED), after(now, 700));
    assert!(!raw_reply.contains(&answered), "{raw_reply:?}");
    assert_eq!(core.handle(Event::Tick, after(now, 1_100)), [unmute()]);
    let own_reply = core.handle(line(UNMUTED), after(now, 1_200));
    assert!(own_reply.contains(&answered), "{own_reply:?}");
    let both = format!("```\n{UNMUTED}\n{UNMUTED}\n```");
    assert_eq!(
        core.handle(Event::Tick, after(now, 2_600)),
        [shown(&both, GREEN)]
    );
}

#[test]
fn a_raw_line_refused_for_speed_goes_again_with_two_new_seconds() {
    let (mut core, now) = settled_core_with(raw_settings());
    core.handle(admin_raw("g online"), now);
    core.handle(line(TOO_FAST), after(now, 100));
    assert_eq!(
        core.handle(Event::Tick, after(now, 500)),
        [Action::SendInGame("g online".into())]
    );
    core.handle(line("Online Members: 1"), after(now, 2_400));
    let expected = format!("```\n{TOO_FAST}\nOnline Members: 1\n```");
    assert_eq!(core.handle(Event::Tick, after(now, 2_499)), []);
    assert_eq!(
        core.handle(Event::Tick, after(now, 2_500)),
        [shown(&expected, GREEN)]
    );
}

#[test]
fn a_raw_line_that_got_its_card_never_goes_out_later() {
    let not_connected = "The bridge is not connected to Hypixel.";
    let refused = format!("```\n{TOO_FAST}\n```");
    // A line that Hypixel refused waits again, and one behind a chat line did not go out yet.
    for (was_sent, card_at, text, color) in [
        (true, 2_000, refused.as_str(), GREEN),
        (false, 15_000, not_connected, RED),
    ] {
        let (mut core, now) = settled_core_with(raw_settings());
        if !was_sent {
            core.handle(discord("Alice", "hi"), now);
        }
        core.handle(admin_raw("g online"), now);
        if was_sent {
            core.handle(line(TOO_FAST), after(now, 100));
        }
        core.handle(Event::Disconnected(Side::Minecraft), after(now, 200));
        let before = core.handle(Event::Tick, after(now, card_at - 1));
        assert!(!before.contains(&shown(text, color)), "{before:?}");
        let actions = core.handle(Event::Tick, after(now, card_at));
        assert!(actions.contains(&shown(text, color)), "{actions:?}");
        let back = after(now, 20_000);
        let connected = core.handle(Event::Connected(Side::Minecraft), back);
        let sent = sends_over_time(&mut core, connected, back);
        assert!(sent.contains(&limbo()), "{sent:?}");
        assert!(
            !sent.contains(&Action::SendInGame("g online".into())),
            "{sent:?}"
        );
    }
}

#[test]
fn a_stop_shows_what_came_so_far() {
    let stopped = "The bridge stopped before Hypixel answered.";
    for (came, text, color) in [
        (
            Some("Online Members: 1"),
            "```\nOnline Members: 1\n```",
            GREEN,
        ),
        (None, stopped, RED),
    ] {
        let (mut core, now) = settled_core_with(raw_settings());
        core.handle(admin_raw("g online"), now);
        if let Some(text) = came {
            core.handle(line(text), after(now, 100));
        }
        let stop = Event::ShuttingDown(StopReason::Sigterm);
        let actions = core.handle(stop, after(now, 200));
        assert!(actions.contains(&shown(text, color)), "{actions:?}");
    }
}

// A player's message must not end the code block, because Discord formats what follows it.
#[test]
fn a_code_fence_in_the_game_stays_in_the_code_block() {
    let (mut core, now) = settled_core_with(raw_settings());
    core.handle(admin_raw("gc test"), now);
    core.handle(line("Guild > Steve: ```hi````"), after(now, 100));
    let actions = core.handle(Event::Tick, after(now, 2_000));
    let expected = "```\nGuild > Steve: `\u{200b}`\u{200b}`\u{200b}hi`\u{200b}`\u{200b}`\u{200b}`\u{200b}\n```";
    assert!(actions.contains(&shown(expected, GREEN)), "{actions:?}");
}

#[test]
fn the_test_webhook_types_a_raw_line_while_raw_commands_are_on() {
    let webhook = message("").user;
    let other = NonZeroU64::new(8).unwrap();
    let relayed = "gc Alice: /raw g online";
    for (label, settings, typed, sent) in [
        (
            "both on",
            raw_settings().with_test_webhook(webhook),
            "/raw g online",
            "g online",
        ),
        (
            "a message of the test webhook",
            raw_settings().with_test_webhook(webhook),
            "g online",
            "gc Alice: g online",
        ),
        (
            "another member",
            raw_settings().with_test_webhook(other),
            "/raw g online",
            relayed,
        ),
        ("no test webhook", raw_settings(), "/raw g online", relayed),
        (
            "raw commands off",
            settings().with_test_webhook(webhook),
            "/raw g online",
            relayed,
        ),
    ] {
        let (mut core, now) = settled_core_with(settings);
        assert_eq!(
            sends(core.handle(discord("Alice", typed), now)),
            [Action::SendInGame(sent.into())],
            "{label}"
        );
    }
}

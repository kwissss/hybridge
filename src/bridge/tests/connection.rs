use super::*;

#[test]
fn reconnect_forces_a_new_session() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now),
        [
            reply(
                "t1",
                answer("Reconnect", "Reconnecting to Hypixel.", GREEN),
                false
            ),
            Action::ReconnectMinecraft,
        ]
    );
}

#[test]
fn a_forced_reconnect_tells_members() {
    let (mut core, now) = ready_core();
    core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now);
    assert_eq!(
        core.handle(Event::Disconnected(Side::Minecraft), now),
        [
            alert("Reconnecting to Hypixel after /reconnect.", YELLOW),
            Action::SetReadiness(false),
            notice("The bridge is reconnecting.", YELLOW),
        ]
    );
    assert_eq!(
        without_alerts(core.handle(Event::Connected(Side::Minecraft), now)),
        [
            Action::SetReadiness(true),
            notice("The bridge is online.", GREEN),
            limbo(),
        ]
    );
    assert_eq!(
        without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
        [
            Action::SetReadiness(false),
            notice("The bridge is offline.", RED),
        ]
    );
}

#[test]
fn a_reconnect_that_takes_too_long_becomes_an_outage() {
    let (mut core, now) = ready_core();
    let at = |s| now + Duration::from_secs(s);
    core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(Event::Disconnected(Side::Discord), at(10));
    core.handle(Event::Connected(Side::Discord), at(20));
    assert_eq!(without_alerts(core.handle(Event::Tick, at(59))), []);
    assert_eq!(
        without_alerts(core.handle(Event::Tick, at(60))),
        [notice("The bridge is offline.", RED)]
    );
    assert_eq!(without_alerts(core.handle(Event::Tick, at(61))), []);
}

#[test]
fn reconnect_while_hypixel_is_down() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        core.handle(slash_with_roles("reconnect", 7, "t1", &[ADMIN_ROLE]), now),
        [reply(
            "t1",
            answer(
                "Reconnect",
                "The bridge is already reconnecting to Hypixel.",
                GREEN
            ),
            false
        )]
    );
}

#[test]
fn notices_come_after_waiting_lines() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(line("Guild > [VIP] Steve: bye"), now);
    let steve = chat_post(
        GUILD_CHANNEL,
        vec![embed("Steve", GRAY, &["bye"])],
        Chat::Guild,
        1,
    );
    assert_eq!(
        without_alerts(core.handle(Event::Disconnected(Side::Minecraft), now)),
        [
            Action::SetReadiness(false),
            steve,
            notice("The bridge is offline.", RED),
        ]
    );
}

#[test]
fn shutdown_posts_waiting_lines_first() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(line("Guild > [VIP] Steve: last words"), now);
    assert_eq!(
        core.handle(Event::ShuttingDown, now),
        [
            alert("Hybridge is stopping.", YELLOW),
            chat_post(
                GUILD_CHANNEL,
                vec![embed("Steve", GRAY, &["last words"])],
                Chat::Guild,
                1
            ),
            notice("The bridge is offline.", RED),
        ]
    );
}

#[test]
fn bridge_account_goes_to_limbo_on_connect() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let steps = [
        (Event::Connected(Side::Minecraft), 0, vec![limbo()]),
        (Event::Connected(Side::Minecraft), 2000, vec![online_line()]),
        (Event::Disconnected(Side::Minecraft), 3000, vec![]),
        (Event::Connected(Side::Minecraft), 4000, vec![limbo()]),
    ];
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            without_alerts(core.handle(event, at(ms))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn each_login_sends_the_online_line_after_limbo() {
    let mut core = core_from(settings());
    let start = Instant::now();
    assert_eq!(
        sends(core.handle(Event::Connected(Side::Minecraft), start)),
        [limbo()]
    );
    assert_eq!(
        sends(core.handle(Event::Tick, start + Duration::from_secs(1))),
        [online_line()]
    );
}

#[test]
fn the_answer_to_the_online_line_shows_the_account_state() {
    let echo = "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";
    let cases = [
        ("echo", echo, AccountState::Speaking),
        (
            "repeat after a quick restart",
            "You cannot say the same message twice!",
            AccountState::Speaking,
        ),
        (
            "mute",
            "Your mute will expire in 6d 23h 59m",
            AccountState::Muted,
        ),
        (
            "outside a guild",
            "You must be in a guild to use this command!",
            AccountState::OutsideGuild,
        ),
    ];
    for (name, reply, state) in cases {
        let mut core = core_from(settings());
        let start = Instant::now();
        core.handle(account_login("KRISTIAAAAAAAAAN"), start);
        core.handle(Event::Connected(Side::Minecraft), start);
        core.handle(Event::Tick, start + Duration::from_secs(1));
        let actions = core.handle(line(reply), start + Duration::from_secs(1));
        assert!(
            actions.contains(&Action::SetAccountState(state)),
            "{name}: {actions:?}"
        );
    }
}

#[test]
fn shutdown_announces_offline_while_ready() {
    let (mut core, now) = connected_core();
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        core.handle(Event::ShuttingDown, now),
        [
            alert("Hybridge is stopping.", YELLOW),
            notice("The bridge is offline.", RED)
        ]
    );
    let (mut core, now) = connected_core();
    assert_eq!(
        core.handle(Event::ShuttingDown, now),
        [alert("Hybridge is stopping.", YELLOW)]
    );
}

fn back_online(text: &str) -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        card: titled("Back online", text, GREEN, &[]),
    }
}

#[test]
fn a_start_posts_one_back_online_alert_for_both_sides() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    assert_eq!(alerts(core.handle(account_login("Steve_1"), now)), []);
    assert_eq!(
        alerts(core.handle(Event::Connected(Side::Minecraft), now)),
        []
    );
    assert_eq!(
        alerts(core.handle(Event::Connected(Side::Discord), now)),
        [back_online("🟢 Discord\n🟢 Hypixel: Steve\\_1")]
    );
}

#[test]
fn connection_changes_raise_alerts() {
    let mut core = core_from(settings());
    let now = Instant::now();
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    let steps = [
        (Event::Connected(Side::Discord), vec![]),
        (Event::Connected(Side::Discord), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![back_online("🟢 Discord\n🟢 Hypixel")],
        ),
        (
            Event::Problem("Hypixel closed the connection: You were kicked for spam.".into()),
            vec![alert(
                "Hypixel closed the connection: You were kicked for spam.",
                RED,
            )],
        ),
        (
            Event::Disconnected(Side::Minecraft),
            vec![alert("Disconnected from Hypixel.", RED)],
        ),
        (Event::Disconnected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Minecraft),
            vec![alert("Connected to Hypixel.", GREEN)],
        ),
        // Discord resumes most closed sessions within a second, so its alert waits.
        (Event::Disconnected(Side::Discord), vec![]),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        assert_eq!(alerts(core.handle(event, now)), expected, "step {step}");
    }
}

#[test]
fn a_discord_session_that_resumes_quickly_posts_no_alerts() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    let alerts = |actions: Vec<Action>| -> Vec<Action> {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect()
    };
    let steps = [
        (Event::Connected(Side::Discord), 0, vec![]),
        (Event::Disconnected(Side::Discord), 10, vec![]),
        (Event::Tick, 39, vec![]),
        (Event::Connected(Side::Discord), 39, vec![]),
        (Event::Tick, 70, vec![]),
        (Event::Disconnected(Side::Discord), 100, vec![]),
        (Event::Tick, 129, vec![]),
        (
            Event::Tick,
            130,
            vec![alert("Disconnected from Discord.", RED)],
        ),
        (Event::Tick, 131, vec![]),
        (
            Event::Connected(Side::Discord),
            200,
            vec![alert("Connected to Discord.", GREEN)],
        ),
    ];
    for (step, (event, seconds, expected)) in steps.into_iter().enumerate() {
        assert_eq!(
            alerts(core.handle(event, at(seconds))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn the_login_prompt_goes_only_to_the_log_channel() {
    let mut core = core_from(settings());
    assert_eq!(
        core.handle(
            Event::LoginPrompt("https://www.microsoft.com/link?otc=ABCD1234".into()),
            Instant::now()
        ),
        [Action::Alert {
            channel: Some(LOG_CHANNEL),
            card: titled(
                "Microsoft login",
                "Log in the bridge account here: https://www.microsoft.com/link?otc=ABCD1234",
                YELLOW,
                &[]
            ),
        }]
    );
}

#[test]
fn shutdown_marks_queued_messages_as_not_sent() {
    let (mut core, now) = connected_core();
    let two = NonZeroU64::new(2).unwrap();
    core.handle(discord_with_id(1, "one"), now);
    core.handle(discord_with_id(2, "two"), now);
    assert_eq!(
        core.handle(Event::ShuttingDown, now),
        [
            alert("Hybridge is stopping.", YELLOW),
            rejected(two),
            not_waiting(two)
        ]
    );
}

#[test]
fn readiness_needs_both_connections() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let steps = [
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Discord),
            vec![
                Action::SetReadiness(true),
                notice("The bridge is online.", GREEN),
            ],
        ),
        (Event::Connected(Side::Discord), vec![]),
        (
            Event::Disconnected(Side::Minecraft),
            vec![
                Action::SetReadiness(false),
                notice("The bridge is offline.", RED),
            ],
        ),
        (Event::Disconnected(Side::Discord), vec![]),
        (Event::Connected(Side::Minecraft), vec![]),
        (
            Event::Connected(Side::Discord),
            vec![
                Action::SetReadiness(true),
                notice("The bridge is online.", GREEN),
            ],
        ),
        (
            Event::Disconnected(Side::Discord),
            vec![Action::SetReadiness(false)],
        ),
    ];
    for (step, (event, expected)) in steps.into_iter().enumerate() {
        let now = start + Duration::from_secs(step as u64);
        assert_eq!(
            without_sends(without_alerts(core.handle(event, now))),
            expected,
            "step {step}"
        );
    }
}

#[test]
fn a_quick_discord_resume_posts_no_notice_for_members() {
    let mut core = core_from(settings());
    let start = Instant::now();
    let at = |seconds: u64| start + Duration::from_secs(seconds);
    core.handle(Event::Connected(Side::Discord), at(0));
    core.handle(Event::Connected(Side::Minecraft), at(0));
    core.handle(Event::Disconnected(Side::Discord), at(10));
    assert_eq!(
        without_sends(without_alerts(
            core.handle(Event::Connected(Side::Discord), at(11))
        )),
        [Action::SetReadiness(true)]
    );
    core.handle(Event::Disconnected(Side::Discord), at(100));
    core.handle(Event::Tick, at(130));
    assert_eq!(
        without_sends(without_alerts(
            core.handle(Event::Connected(Side::Discord), at(140))
        )),
        [
            Action::SetReadiness(true),
            notice("The bridge is online.", GREEN),
        ]
    );
}

fn admin_slash(name: &str, token: &str) -> Event {
    let Event::SlashCommand(slash) = super::moderation::officer_slash(name, &[], token) else {
        unreachable!("officer_slash builds a slash command");
    };
    Event::SlashCommand(SlashCommand {
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        ..slash
    })
}

#[test]
fn logout_asks_for_the_account_name_then_starts_a_new_login() {
    use super::moderation::{audit, modal_interaction, press, slash_interaction, submit};
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    let refused = core.handle(super::moderation::officer_slash("logout", &[], "t0"), now);
    assert!(
        matches!(
            refused.as_slice(),
            [Action::Respond { .. }, Action::Audit { .. }]
        ),
        "{refused:?}"
    );
    assert_eq!(
        core.handle(admin_slash("logout", "t1"), now),
        [Action::Respond {
            interaction: slash_interaction("t1"),
            response: Response::PrivateCard(Card {
                buttons: vec![
                    Button {
                        id: "confirm:600".into(),
                        label: "Confirm",
                        danger: true,
                    },
                    Button {
                        id: "cancel:600".into(),
                        label: "Cancel",
                        danger: false,
                    },
                ],
                ..answer(
                    "Log out",
                    "Log out **Bridgy**? Guild chat stops until someone logs in with the new link.",
                    YELLOW
                )
            }),
        }]
    );
    assert_eq!(
        core.handle(press("confirm:600", "b1"), now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(700).unwrap(),
                token: "b1".into(),
            },
            response: Response::Modal {
                id: "check:600".into(),
                title: "Log out the bridge account".into(),
                label: "Account name".into(),
                description: "Type Bridgy to log it out.".into(),
            },
        }]
    );
    assert_eq!(
        core.handle(submit("Steve"), now),
        [Action::Respond {
            interaction: modal_interaction(),
            response: Response::PrivateCard(answer(
                "Log out",
                "That is not the bridge account's name. Type **Bridgy** to log it out.",
                RED
            )),
        }]
    );
    assert_eq!(
        core.handle(submit("bridgy"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::UpdateCard(answer(
                    "Log out",
                    "Logging out **Bridgy**. The login link follows here and in the log \
                         channel.",
                    YELLOW
                )),
            },
            audit(
                "Log out",
                "/logout",
                "Logged out. A new login starts.",
                GREEN
            ),
            Action::Logout,
        ]
    );
    let logged_out = core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(
        logged_out[0],
        alert("Logging out of Hypixel after /logout.", YELLOW)
    );
    let link = "https://www.microsoft.com/link?otc=ABCD1234";
    let prompted = core.handle(Event::LoginPrompt(link.into()), now);
    assert_eq!(
        prompted.last(),
        Some(&Action::EditResponse {
            token: "m1".into(),
            card: answer(
                "Log out",
                "Open https://www.microsoft.com/link?otc=ABCD1234 and log in with the bridge account.",
                YELLOW
            )
        })
    );
    assert_eq!(core.handle(Event::LoginPrompt(link.into()), now).len(), 1);
    // Until the new login names the account, there is nothing to log out.
    let again = core.handle(admin_slash("logout", "t2"), now);
    let [
        Action::Respond {
            response: Response::Card(embed) | Response::PrivateCard(embed),
            ..
        },
        Action::Audit { .. },
    ] = again.as_slice()
    else {
        panic!("{again:?}");
    };
    assert_eq!(
        card_text(embed),
        "No bridge account is logged in. The login link is in the log channel."
    );
}

#[test]
fn logout_works_while_hypixel_is_down() {
    use super::moderation::{press, submit};
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("Bridgy"), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let actions = core.handle(submit("Bridgy"), now);
    assert_eq!(actions.last(), Some(&Action::Logout), "{actions:?}");
}

#[test]
fn a_closed_connection_alerts_and_a_final_reason_says_that_hybridge_stops() {
    let cases = [
        ("You were kicked whilst connecting to lobby", None),
        (
            "You are temporarily banned for 29d from this server!",
            Some(
                "The bridge account is banned, so Hybridge stops reconnecting. Restart Hybridge after the ban ends.",
            ),
        ),
        (
            "You logged in from another location!",
            Some(
                "The bridge account logged in somewhere else, such as in another bridge, so Hybridge stops reconnecting. End the other login, then restart Hybridge.",
            ),
        ),
    ];
    for (reason, stop) in cases {
        let (mut core, now) = ready_core();
        let mut expected = vec![alert(
            &format!("Hypixel closed the connection: {reason}"),
            RED,
        )];
        expected.extend(stop.map(|text| alert(text, RED)));
        assert_eq!(
            core.handle(Event::Closed(reason.into()), now),
            expected,
            "{reason}"
        );
    }
}

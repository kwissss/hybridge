use super::*;

pub(super) fn admin_slash(name: &str, token: &str) -> Event {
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
    use super::moderation::{modal_interaction, press, slash_interaction, submit};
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
                        kind: ButtonKind::Red,
                        emoji: None,
                        disabled: false,
                    },
                    Button {
                        id: "cancel:600".into(),
                        label: "Cancel",
                        kind: ButtonKind::Grey,
                        emoji: None,
                        disabled: false,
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
            log_entry(
                "⌨️",
                "Command run",
                YELLOW,
                None,
                &[
                    ("Command", "/logout"),
                    ("By", "<@7>"),
                    ("Answer", "Logged out. A new login starts.")
                ],
                2
            ),
            Action::Logout(Logout::Account),
        ]
    );
    let logged_out = core.handle(Event::Disconnected(Side::Minecraft), now);
    assert_eq!(
        logged_out[0],
        bridge_alert(
            AlertKind::LoggingOut,
            "Logging out of Hypixel",
            YELLOW,
            &[("Reason", "Somebody ran `/logout`.")],
            2
        )
    );
    let link = "https://www.microsoft.com/link?otc=ABCD1234";
    let prompted = core.handle(Event::LoginPrompt(link.into()), now);
    assert_eq!(
        prompted.last(),
        Some(&Action::EditResponse {
            interaction: modal_interaction(),
            card: answer(
                "Log out",
                "Open https://www.microsoft.com/link?otc=ABCD1234 in a private browser window, and log in with the bridge account, not your own.",
                YELLOW
            )
        })
    );
    assert_eq!(core.handle(Event::LoginPrompt(link.into()), now).len(), 1);
    // Until the new login names the account, there is nothing to log out.
    let again = core.handle(admin_slash("logout", "t2"), now);
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
        Action::Audit { .. },
    ] = again.as_slice()
    else {
        panic!("{again:?}");
    };
    assert_eq!(
        card_text(card),
        "No bridge account is logged in. Press Log in on /config once it shows."
    );
}

// The bridge asks for a new login by itself once Microsoft no longer accepts the stored one. A
// logout then would throw the new login away.
#[test]
fn logout_after_a_login_prompt_that_came_by_itself_has_no_account_to_log_out() {
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let link = "https://www.microsoft.com/link?otc=ABCD1234";
    core.handle(Event::LoginPrompt(link.into()), now);
    let refused = core.handle(admin_slash("logout", "t1"), now);
    assert_eq!(
        refused[0],
        Action::Respond {
            interaction: super::moderation::slash_interaction("t1"),
            response: Response::PrivateCard(answer(
                "Log out",
                "No bridge account is logged in. Press Log in on /config once it shows.",
                RED
            )),
        }
    );
    core.handle(account_login("Bridgy"), now);
    let asked = core.handle(admin_slash("logout", "t2"), now);
    assert!(
        format!("{asked:?}").contains("Log out **Bridgy**?"),
        "{asked:?}"
    );
}

#[test]
fn the_logout_names_the_log_channel_only_while_the_link_goes_there() {
    use super::feature_permissions::channels;
    use super::moderation::{press, submit};
    let here = "Logging out **Bridgy**. The login link follows here.";
    let both = "Logging out **Bridgy**. The login link follows here and in the log channel.";
    for (log_channel, can_post, expected) in [
        (Some(LOG_CHANNEL), true, both),
        (Some(LOG_CHANNEL), false, here),
        (None, true, here),
    ] {
        let (mut core, now) = ready_core_with(settings().with_log_channel(log_channel));
        core.handle(channels(&[(LOG_CHANNEL.get(), can_post)]), now);
        core.handle(account_login("Bridgy"), now);
        core.handle(admin_slash("logout", "t1"), now);
        core.handle(press("confirm:600", "b1"), now);
        let confirmed = core.handle(submit("Bridgy"), now);
        let Action::Respond {
            response: Response::UpdateCard(card),
            ..
        } = &confirmed[0]
        else {
            panic!("{confirmed:?}");
        };
        assert_eq!(card_text(card), expected);
    }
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
    assert_eq!(
        actions.last(),
        Some(&Action::Logout(Logout::Account)),
        "{actions:?}"
    );
}

// The logout starts a session of its own, so a second one would interrupt its login.
#[test]
fn reconnect_after_a_logout_that_follows_a_stop_reason_starts_no_session() {
    use super::moderation::{press, submit};
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    let reason = "You logged in from another location!";
    core.handle(Event::Closed(reason.into()), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Bridgy"), now);
    assert_eq!(
        core.handle(slash_with_roles("reconnect", 7, "t2", &[ADMIN_ROLE]), now),
        [reply(
            "t2",
            answer(
                "Reconnect",
                "The bridge is already reconnecting to Hypixel.",
                GREEN
            ),
            false
        )]
    );
}

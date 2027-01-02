use super::logout::admin_slash;
use super::moderation::{button_interaction, press, said, slash_interaction, submit};
use super::*;

const LINK: &str = "https://www.microsoft.com/link?otc=ABCD1234";
const QUESTION: &str = "The saved login doesn't work. Remove it and get a new login link?";
const NO_ACCOUNT: &str =
    "❌\u{2002}No bridge account is logged in. Press Log in on /config once it shows.";
const REMOVING: &str =
    "⏳\u{2002}Removing the saved login. The login link follows here and in the log channel.";

fn login_failed(saved_login: bool) -> Event {
    Event::LoginFailed {
        problem: "The Minecraft login failed: the account does not own Minecraft".into(),
        saved_login,
    }
}

// No account logged in since the start.
fn started() -> (Core, Instant) {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    (core, now)
}

// The audit entry of a /logout right at the start.
fn refusal(reason: &str) -> Action {
    refusal_at("/logout", reason, None, 0)
}

// The answer to a /logout of an admin.
fn asked(core: &mut Core, now: Instant) -> String {
    let actions = core.handle(admin_slash("logout", "t1"), now);
    let Some(Action::Respond {
        response: Response::PrivateCard(card),
        ..
    }) = actions.first()
    else {
        panic!("{actions:?}");
    };
    card_text(card)
}

fn replaced(token: &str, text: &str, color: u32) -> Action {
    Action::Respond {
        interaction: button_interaction(token),
        response: Response::UpdateCard(said(text, color)),
    }
}

// The texts of the edits of the logout's reply.
fn edits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditResponse { interaction, card } => {
                assert_eq!(interaction, &button_interaction("b1"));
                Some(card_text(card))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn logout_after_a_failed_saved_login_asks_with_a_button_and_removes_it() {
    let (mut core, now) = started();
    core.handle(login_failed(true), now);
    let asked = core.handle(admin_slash("logout", "t1"), now);
    let [
        Action::Respond {
            interaction,
            response: Response::PrivateCard(card),
        },
    ] = asked.as_slice()
    else {
        panic!("{asked:?}");
    };
    assert_eq!(interaction, &slash_interaction("t1"));
    assert_eq!(card_text(card), QUESTION);
    let buttons: Vec<_> = card.buttons.iter().map(|button| &*button.id).collect();
    assert_eq!(buttons, ["confirm:600:logout", "cancel:600:logout"]);
    assert_eq!(
        core.handle(press("confirm:600", "b1"), now),
        [
            replaced("b1", REMOVING, YELLOW),
            log_entry(
                "⌨️",
                "Command run",
                YELLOW,
                None,
                &[
                    ("Command", "/logout"),
                    ("By", "<@7>"),
                    ("Answer", "Removed the saved login. A new login starts.")
                ],
                0
            ),
            Action::Logout(Logout::SavedLogin),
        ]
    );
    // The press ends the condition, also before the link comes.
    assert_eq!(self::asked(&mut core, now), NO_ACCOUNT);
    let prompted = core.handle(Event::LoginPrompt(LINK.into()), now);
    assert_eq!(
        edits(&prompted),
        [format!(
            "Open {LINK} in a private browser window, and log in with the bridge account, not your own."
        )]
    );
}

#[test]
fn the_removal_names_the_log_channel_only_when_there_is_one() {
    let mut core = core_from(settings().with_log_channel(None));
    let now = Instant::now();
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(login_failed(true), now);
    core.handle(admin_slash("logout", "t1"), now);
    let actions = core.handle(press("confirm:600", "b1"), now);
    let text = "⏳\u{2002}Removing the saved login. The login link follows here.";
    assert_eq!(actions[0], replaced("b1", text, YELLOW));
}

#[test]
fn a_cancelled_question_keeps_the_saved_login() {
    let (mut core, now) = started();
    core.handle(login_failed(true), now);
    core.handle(admin_slash("logout", "t1"), now);
    assert_eq!(
        core.handle(press("cancel:600", "b1"), now),
        [
            replaced(
                "b1",
                "You cancelled the removal of the saved login.",
                YELLOW
            ),
            log_entry(
                "⌨️",
                "Command cancelled",
                YELLOW,
                None,
                &[("Command", "/logout"), ("By", "<@7>")],
                0
            ),
        ]
    );
    assert_eq!(asked(&mut core, now), QUESTION);
}

#[test]
fn logout_offers_the_removal_only_while_the_next_try_uses_the_saved_login() {
    let prompt = || Event::LoginPrompt(LINK.into());
    let cases = [
        ("before the first failure", vec![], NO_ACCOUNT),
        ("a saved login failed", vec![login_failed(true)], QUESTION),
        (
            "a login link is open",
            vec![login_failed(true), prompt()],
            NO_ACCOUNT,
        ),
        (
            "the code expired",
            vec![login_failed(true), prompt(), Event::LoginExpired],
            NO_ACCOUNT,
        ),
        (
            "the next try brings a new code",
            vec![login_failed(false)],
            NO_ACCOUNT,
        ),
        (
            "a later failure replaces one with a saved login",
            vec![login_failed(true), login_failed(false)],
            NO_ACCOUNT,
        ),
        (
            "a later failure with a saved login replaces one without",
            vec![login_failed(false), login_failed(true)],
            QUESTION,
        ),
    ];
    for (case, events, expected) in cases {
        let (mut core, now) = started();
        for event in events {
            core.handle(event, now);
        }
        assert_eq!(asked(&mut core, now), expected, "{case}");
    }
}

#[test]
fn logout_asks_for_the_name_of_an_account_that_logged_in_earlier() {
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(login_failed(true), now);
    assert_eq!(
        asked(&mut core, now),
        "Log out **Bridgy**? Guild chat stops until someone logs in with the new link."
    );
    let pressed = core.handle(press("confirm:600", "b1"), now);
    assert!(
        matches!(
            pressed.as_slice(),
            [Action::Respond {
                response: Response::Modal { .. },
                ..
            }]
        ),
        "{pressed:?}"
    );
    let submitted = core.handle(submit("Bridgy"), now);
    assert_eq!(
        submitted.last(),
        Some(&Action::Logout(Logout::Account)),
        "{submitted:?}"
    );
}

#[test]
fn a_press_after_the_login_changed_says_why_and_sends_no_logout() {
    let cases = [
        (
            account_login("Snow_Fox_"),
            r"The bridge logged in as **Snow\_Fox\_**, so the saved login stays.",
        ),
        (
            Event::LoginPrompt(LINK.into()),
            "There is a new login link already. Press Log in on /config.",
        ),
        (
            login_failed(false),
            "The login changed in the meantime, so nothing was removed. Press Log in on /config once it shows.",
        ),
    ];
    for (event, why) in cases {
        let (mut core, now) = started();
        core.handle(login_failed(true), now);
        core.handle(admin_slash("logout", "t1"), now);
        core.handle(event, now);
        assert_eq!(
            core.handle(press("confirm:600", "b1"), now),
            [
                replaced("b1", &format!("❌\u{2002}{why}"), RED),
                refusal(why)
            ]
        );
    }
}

#[test]
fn a_press_after_another_admin_removed_the_saved_login_sends_no_logout() {
    let (mut core, now) = started();
    core.handle(login_failed(true), now);
    core.handle(admin_slash("logout", "t1"), now);
    let Event::SlashCommand(slash) = admin_slash("logout", "t2") else {
        unreachable!("admin_slash builds a slash command");
    };
    let interaction = Interaction {
        id: NonZeroU64::new(601).unwrap(),
        token: "t2".into(),
    };
    core.handle(
        Event::SlashCommand(SlashCommand {
            interaction,
            ..slash
        }),
        now,
    );
    let first = core.handle(press("confirm:601", "b1"), now);
    assert_eq!(first.last(), Some(&Action::Logout(Logout::SavedLogin)));
    let why = "The saved login is removed already. Press Log in on /config once it shows.";
    assert_eq!(
        core.handle(press("confirm:600", "b2"), now),
        [
            replaced("b2", &format!("❌\u{2002}{why}"), RED),
            refusal(why)
        ]
    );
    // The link still goes to the admin who removed it.
    let prompted = core.handle(Event::LoginPrompt(LINK.into()), now);
    assert_eq!(edits(&prompted).len(), 1, "{prompted:?}");
}

// The account can log in just before the press, and the core hears of it only after the press.
#[test]
fn a_login_right_after_the_press_says_that_the_saved_login_stays() {
    let (mut core, now) = started();
    core.handle(login_failed(true), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let logged_in = core.handle(account_login("Snow_Fox_"), now);
    assert_eq!(
        logged_in,
        [Action::EditResponse {
            interaction: button_interaction("b1"),
            card: said(
                r"The bridge logged in as **Snow\_Fox\_**, so the saved login stays.",
                GREEN
            ),
        }]
    );
    let prompted = core.handle(Event::LoginPrompt(LINK.into()), now);
    assert_eq!(edits(&prompted), [""; 0], "{prompted:?}");
}

// Another login that ends before the link comes does not end the wait of a normal logout.
#[test]
fn a_login_after_a_normal_logout_leaves_its_reply_waiting_for_the_link() {
    let (mut core, now) = ready_core();
    core.handle(account_login("Bridgy"), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Bridgy"), now);
    assert_eq!(core.handle(account_login("Bridgy"), now), []);
    let prompted = core.handle(Event::LoginPrompt(LINK.into()), now);
    assert!(
        matches!(prompted.last(), Some(Action::EditResponse { .. })),
        "{prompted:?}"
    );
}

use super::marks::list_marks;
use super::panel::{open, panel_press};
use super::*;

const LINK: &str = "https://www.microsoft.com/link?otc=ABCD1234";

// The private replies that the core edited, by their token.
fn edited(actions: &[Action]) -> Vec<(&str, &Card)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditResponse {
                interaction: Interaction { token, .. },
                card,
            } => Some((token.as_str(), card)),
            _ => None,
        })
        .collect()
}

fn pressed_log_in(core: &mut Core, tokens: &[(&str, Instant)]) {
    for (token, at) in tokens {
        core.handle(panel_press("login:account", &[], token), *at);
    }
}

#[test]
fn a_login_turns_the_reply_of_each_admin_who_pressed_log_in_green() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(&mut core, &[("b1", now), ("b2", now)]);
    let logged_in = core.handle(
        account_login("TIDEWATERRRRRRRR"),
        now + Duration::from_secs(60),
    );
    let card = answer(
        "Microsoft login",
        "✅ Logged in as **TIDEWATERRRRRRRR**",
        GREEN,
    );
    assert_eq!(
        edited(&logged_in),
        [("b1", &card), ("b2", &card)],
        "{logged_in:?}"
    );
    let again = core.handle(
        account_login("TIDEWATERRRRRRRR"),
        now + Duration::from_secs(120),
    );
    assert_eq!(edited(&again), [], "{again:?}");
}

#[test]
fn a_failed_login_tells_each_admin_to_press_log_in_again() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(&mut core, &[("b1", now)]);
    let problem = "The Minecraft login failed: the account does not own Minecraft";
    let failed = core.handle(
        Event::LoginFailed {
            problem: problem.into(),
            saved_login: false,
        },
        now + Duration::from_secs(890),
    );
    assert_eq!(
        edited(&failed),
        [(
            "b1",
            &answer(
                "Microsoft login",
                "The login failed. Press Log in again to get a new code.",
                RED,
            )
        )],
        "{failed:?}"
    );
    assert!(without_tries(failed).contains(&problem_alert(problem, 890)));
    // The old code is no use now, so the button comes back with the next one.
    let reopened = open(&mut core, now + Duration::from_secs(891));
    assert!(!format!("{reopened:?}").contains(":login:"), "{reopened:?}");
}

#[test]
fn a_failed_login_with_a_saved_token_names_logout_for_the_wrong_account() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(&mut core, &[("b1", now)]);
    let failed = core.handle(
        Event::LoginFailed {
            problem: "The Minecraft login failed: the account does not own Minecraft".into(),
            saved_login: true,
        },
        now + Duration::from_secs(60),
    );
    let card = answer(
        "Microsoft login",
        "The login failed. The bridge tries again by itself. If you used the wrong account, run `/logout` to get a new link.",
        RED,
    );
    assert_eq!(edited(&failed), [("b1", &card)], "{failed:?}");
    let facts = [
        (
            "Error",
            "The Minecraft login failed: the account does not own Minecraft",
        ),
        (
            "What to do",
            "If you used the wrong account, run `/logout` to get a new link.",
        ),
    ];
    let problem = bridge_alert(
        AlertKind::Problem,
        "Problem with the bridge",
        RED,
        &facts,
        60,
    );
    assert!(without_tries(failed).contains(&problem));
}

#[test]
fn a_saved_login_that_microsoft_refuses_says_how_to_log_in_now() {
    let mut core = core_from(settings());
    assert_eq!(
        without_saves(core.handle(Event::SavedLoginRefused, Instant::now())),
        [bridge_alert(
            AlertKind::Problem,
            "Problem with the bridge",
            RED,
            &[
                (
                    "Error",
                    "Microsoft no longer accepts the saved login, so the bridge asks for a new one when it next needs it.",
                ),
                (
                    "What to do",
                    "To log in now, use the login link in the log channel. If there is none, run `/logout`.",
                ),
            ],
            0,
        )]
    );
}

// Nobody used the code in time, which is no failure, so the log channel gets no red alert.
#[test]
fn an_expired_code_tells_each_admin_to_press_log_in_again_without_a_problem_alert() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(&mut core, &[("b1", now)]);
    let expired = core.handle(Event::LoginExpired, now + Duration::from_secs(890));
    let card = answer(
        "Microsoft login",
        "The code expired. Press Log in again to get a new code.",
        RED,
    );
    let notice = bridge_alert(
        AlertKind::LoginExpired,
        "Login code expired",
        YELLOW,
        &[("Effect", "A new code comes next.")],
        890,
    );
    assert_eq!(edited(&expired), [("b1", &card)], "{expired:?}");
    assert!(expired.contains(&notice), "{expired:?}");
    assert!(
        !expired.iter().any(|action| matches!(
            action,
            Action::Alert {
                kind: AlertKind::Problem,
                ..
            }
        )),
        "{expired:?}"
    );
    let reopened = open(&mut core, now + Duration::from_secs(891));
    assert!(!format!("{reopened:?}").contains(":login:"), "{reopened:?}");
}

// Discord refuses an edit with an interaction token older than 15 minutes.
#[test]
fn a_reply_older_than_15_minutes_stays_as_it_is() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(
        &mut core,
        &[("b1", now), ("b2", now + Duration::from_secs(300))],
    );
    let logged_in = core.handle(
        account_login("TIDEWATERRRRRRRR"),
        now + Duration::from_secs(901),
    );
    let tokens: Vec<&str> = edited(&logged_in)
        .into_iter()
        .map(|(token, _)| token)
        .collect();
    assert_eq!(tokens, ["b2"], "{logged_in:?}");
}

// The core keeps the replies only in memory, so after a restart nothing could edit them.
#[test]
fn a_stop_tells_each_admin_with_an_open_reply_that_the_code_no_longer_works() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(
        &mut core,
        &[("b1", now), ("b2", now + Duration::from_secs(300))],
    );
    let stopped = core.handle(
        Event::ShuttingDown(StopReason::Sigterm),
        now + Duration::from_secs(901),
    );
    let card = answer(
        "Microsoft login",
        "The bridge stopped, so this code no longer works. Press Log in again to get a new code.",
        RED,
    );
    assert_eq!(edited(&stopped), [("b2", &card)], "{stopped:?}");
}

#[test]
fn the_login_reply_shows_the_success_mark_once_the_app_has_it() {
    let mut core = core_from(settings());
    let now = Instant::now();
    list_marks(&mut core, now);
    core.handle(Event::LoginPrompt(LINK.into()), now);
    open(&mut core, now);
    pressed_log_in(&mut core, &[("b1", now)]);
    let logged_in = core.handle(account_login("Steve"), now + Duration::from_secs(60));
    let card = answer(
        "Microsoft login",
        "<:success:7000007> Logged in as **Steve**",
        GREEN,
    );
    assert_eq!(edited(&logged_in), [("b1", &card)], "{logged_in:?}");
}

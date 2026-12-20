use super::panel::{click, open};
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
        core.handle(click("login:account", &[], token), *at);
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
        account_login("KRISTIAAAAAAAAAN"),
        now + Duration::from_secs(60),
    );
    let card = answer(
        "Microsoft login",
        "✅ Logged in as **KRISTIAAAAAAAAAN**",
        GREEN,
    );
    assert_eq!(
        edited(&logged_in),
        [("b1", &card), ("b2", &card)],
        "{logged_in:?}"
    );
    let again = core.handle(
        account_login("KRISTIAAAAAAAAAN"),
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
    let problem = "The Microsoft login failed: Authentication timed out";
    let failed = core.handle(
        Event::LoginFailed(problem.into()),
        now + Duration::from_secs(890),
    );
    assert_eq!(
        edited(&failed),
        [(
            "b1",
            &answer(
                "Microsoft login",
                "The code expired or the login failed. Press Log in again for a new code.",
                RED,
            )
        )],
        "{failed:?}"
    );
    assert!(
        failed.contains(&alert(AlertKind::Problem, problem, RED)),
        "{failed:?}"
    );
    // The old code is no use now, so the button comes back with the next one.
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
        account_login("KRISTIAAAAAAAAAN"),
        now + Duration::from_secs(901),
    );
    let tokens: Vec<&str> = edited(&logged_in)
        .into_iter()
        .map(|(token, _)| token)
        .collect();
    assert_eq!(tokens, ["b2"], "{logged_in:?}");
}

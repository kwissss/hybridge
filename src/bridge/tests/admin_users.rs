use super::approvals::{SECOND_OFFICER, kick_with_name_check, press_by, with_approval};
use super::grey_card_buttons::{card_picked, grey};
use super::members_page::{feed, four_members, officer_opens};
use super::panel::{member_press, panel_of, panel_press, text};
use super::*;

// The Discord user of the slash commands and the presses, who has no role except in the kick tests.
const LISTED: u64 = 7;
const HELPER_ROLE: u64 = 30;

fn with_admin_user(settings: Settings, user: u64) -> Settings {
    settings.with_admin_users(vec![NonZeroU64::new(user).unwrap()])
}

fn refusal(text: &str) -> Response {
    Response::PrivateCard(answer("Not allowed", text, RED))
}

#[test]
fn an_admin_user_without_a_role_runs_an_admin_command() {
    let settings = with_admin_user(settings().with_raw_commands(true), LISTED);
    let (mut core, now) = settled_core_with(settings);
    let raw = |user| {
        let mut event = slash_with_roles("raw", user, "t1", &[]);
        if let Event::SlashCommand(slash) = &mut event {
            slash.arguments = vec!["g online".into()];
        }
        event
    };
    assert_eq!(
        core.handle(raw(8), now)[0],
        Action::Respond {
            interaction: interaction("t1"),
            response: refusal("Only admins can use /raw."),
        }
    );
    assert!(
        core.handle(raw(LISTED), now)
            .contains(&Action::SendInGame("g online".into()))
    );
}

#[test]
fn an_admin_user_without_a_role_changes_a_setting_on_the_panel() {
    for (user, opens) in [(LISTED, true), (8, false)] {
        let (mut core, now) = ready_core_with(with_admin_user(settings(), user));
        let opened = core.handle(member_press("open:commands", &[], &[], false, "t1"), now);
        let shows = matches!(opened[0], Action::PanelRespond { .. });
        assert_eq!(shows, opens, "{opened:?}");
        if opens {
            assert!(text(panel_of(&opened)).contains("Command prefix"));
            let press = match panel_press("toggle:commands.fun", &[], "t2") {
                Event::Press(press) => Event::Press(Press {
                    roles: Vec::new(),
                    ..press
                }),
                event => event,
            };
            let changed = core.handle(press, now);
            assert!(
                changed
                    .iter()
                    .any(|action| matches!(action, Action::SaveSetting { .. })),
                "{changed:?}"
            );
        }
    }
}

#[test]
fn an_admin_user_without_a_role_gets_the_buttons_of_the_member_card() {
    for (user, greys) in [(LISTED, 0), (8, 7)] {
        let settings = with_admin_user(settings().with_lookups(false), user);
        let (mut core, now) = ready_core_with(settings);
        let opened = officer_opens(&mut core, now);
        sends_over_time(&mut core, opened, now);
        let later = now + Duration::from_secs(6);
        feed(&mut core, four_members(), later);
        let card = card_picked(&mut core, ALEX.as_str(), &[], later);
        assert_eq!(grey(&card).0.len(), greys, "{card:?}");
    }
}

#[test]
fn an_admin_user_without_an_officer_role_approves_a_request() {
    for (user, approves) in [(SECOND_OFFICER, true), (8, false)] {
        let settings = with_admin_user(with_approval(), user);
        let (mut core, now) = ready_core_with((settings, ranked_kept()));
        read_ranks(&mut core, now);
        kick_with_name_check(&mut core, "Steve", 600, now);
        let now = guild_info_sent(&mut core, now);
        let press = press_by("approve:800", SECOND_OFFICER, HELPER_ROLE, "b9");
        let kick = Action::SendInGame(format!("g kick {STEVE} spam"));
        assert_eq!(core.handle(press, now).contains(&kick), approves);
    }
}

#[test]
fn an_admin_user_kicks_without_an_approval() {
    for (user, kicks) in [(LISTED, true), (8, false)] {
        let settings = with_admin_user(with_approval(), user);
        let (mut core, now) = ready_core_with((settings, ranked_kept()));
        read_ranks(&mut core, now);
        let actions = kick_with_name_check(&mut core, "Steve", 600, now);
        let kick = Action::SendInGame(format!("g kick {STEVE} spam"));
        assert_eq!(
            sends_over_time(&mut core, actions, now).contains(&kick),
            kicks
        );
    }
}

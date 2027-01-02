use super::daily_limits::counted;
use super::grey_card_buttons::{card_picked, grey};
use super::member_card::page_open;
use super::members_page::{BRIDGE_ACCOUNT, feed, list_of, listed, officer_opens};
use super::moderation::KICKED;
use super::panel::{PANEL, member_press, panel_of, text};
use super::panel_redraws::other;
use super::*;

// The officer opens the Members page and picks Steve, a Member, so the pick with ID 901 opens
// his card. The next line to the game can go out a second later.
pub(super) fn steve_picked(core: &mut Core, now: Instant) -> Instant {
    let opened = officer_opens(core, now);
    sends_over_time(core, opened, now);
    let later = now + Duration::from_secs(6);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  ", &[true]),
    ]);
    feed(core, list, later);
    core.handle(
        card_input("card", &[STEVE.as_str()], &[OFFICER_ROLE]),
        later,
    );
    later + Duration::from_secs(1)
}

fn card_input(control: &str, values: &[&str], roles: &[u64]) -> Event {
    member_press(
        &format!("cfg:{PANEL}:members:{control}"),
        values,
        roles,
        false,
        "b1",
    )
}

// Manage Server opens the panel, but only the roles give the level of the card's commands.
fn manager_input(control: &str, values: &[&str]) -> Event {
    member_press(
        &format!("cfg:{PANEL}:members:{control}"),
        values,
        &[],
        true,
        "b1",
    )
}

pub(super) fn officer_presses(core: &mut Core, action: &str, now: Instant) -> Vec<Action> {
    core.handle(
        card_input(&format!("act:{action}:901"), &[], &[OFFICER_ROLE]),
        now,
    )
}

pub(super) fn officer_submits(
    core: &mut Core,
    action: &str,
    values: &[&str],
    now: Instant,
) -> Vec<Action> {
    let control = format!("run:{action}:901");
    core.handle(card_input(&control, values, &[OFFICER_ROLE]), now)
}

fn panel_interaction() -> Interaction {
    Interaction {
        id: NonZeroU64::new(901).unwrap(),
        token: "b1".into(),
    }
}

// The line of the card's answer, the last text of the panel.
pub(super) fn card_line(panel: &Panel) -> String {
    text(panel).lines().last().unwrap_or_default().to_string()
}

fn edited_panel(actions: &[Action]) -> &Panel {
    let panels: Vec<&Panel> = actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .collect();
    match panels.as_slice() {
        [panel] => panel,
        _ => panic!("{actions:?}"),
    }
}

// The actions other than the panel's answer, which comes first.
fn after_panel(actions: &[Action]) -> &[Action] {
    assert!(
        matches!(
            actions.first(),
            Some(Action::PanelRespond {
                response: PanelResponse::Update(_),
                ..
            })
        ),
        "{actions:?}"
    );
    &actions[1..]
}

#[test]
fn a_button_without_more_arguments_runs_its_command_and_its_answer_shows_on_the_card() {
    let (steve, by) = (("Player", "Steve"), ("By", "<@7>"));
    let (member, officer) = (("Before", "Member"), ("After", "Officer"));
    let (was_officer, now_member) = (("Before", "Officer"), ("After", "Member"));
    let rows: [(_, _, _, _, u32, &[_], _); 3] = [
        (
            "promote",
            format!("g promote {STEVE}"),
            "Hybridge promoted **[VIP] Steve** from Member to Officer.",
            "Member promoted",
            GREEN,
            &[steve, member, officer, by],
            "[VIP] Steve was promoted from Member to Officer",
        ),
        (
            "demote",
            format!("g demote {STEVE}"),
            "Hybridge demoted **[VIP] Steve** from Officer to Member.",
            "Member demoted",
            RED,
            &[steve, was_officer, now_member, by],
            "[VIP] Steve was demoted from Officer to Member",
        ),
        (
            "unmute",
            format!("g unmute {STEVE}"),
            "Hybridge unmuted **[VIP] Steve**.",
            "Member unmuted",
            GREEN,
            &[steve, by],
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve",
        ),
    ];
    for (button, game_line, shown, done, color, facts, reply) in rows {
        let icon = if button == "unmute" {
            "🗨️"
        } else {
            "📈"
        };
        let (mut core, now) = ranked_core_with(ranked_kept());
        let later = steve_picked(&mut core, now);
        let pressed = officer_presses(&mut core, button, later);
        assert_eq!(
            after_panel(&pressed),
            [Action::SendInGame(game_line)],
            "{button}"
        );
        let answered = core.handle(line(reply), later + Duration::from_secs(2));
        assert_eq!(card_line(edited_panel(&answered)), shown, "{button}");
        assert!(
            answered.contains(&log_entry(icon, done, color, Some(STEVE), facts, 12)),
            "{button}: {answered:?}"
        );
    }
}

fn form(id: &str, title: &str, fields: &[(&str, u16, bool)]) -> Action {
    Action::PanelRespond {
        interaction: panel_interaction(),
        response: PanelResponse::Form {
            id: id.into(),
            title: title.into(),
            fields: fields
                .iter()
                .map(|&(label, max_length, required)| FormField {
                    label: label.into(),
                    value: String::new(),
                    long: false,
                    max_length,
                    required,
                })
                .collect(),
        },
    }
}

#[test]
fn a_button_with_more_arguments_asks_for_them_in_a_form() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let rows = [
        (
            "setrank",
            form(
                "cfg:900:members:run:setrank:901",
                "Set rank: Steve",
                &[("Rank", 32, true)],
            ),
        ),
        (
            "mute",
            form(
                "cfg:900:members:run:mute:901",
                "Mute: Steve",
                &[("Duration, such as 30m or 2 weeks", 32, true)],
            ),
        ),
        (
            "kick",
            form(
                "cfg:900:members:run:kick:901",
                "Kick: Steve",
                &[("Reason", 100, true)],
            ),
        ),
        (
            "ban",
            form(
                "cfg:900:members:run:ban:901",
                "Ban: Steve",
                &[
                    ("Reason", 100, true),
                    ("Duration, such as 30d. Empty for forever", 32, false),
                ],
            ),
        ),
    ];
    for (button, expected) in rows {
        assert_eq!(
            officer_presses(&mut core, button, later),
            [expected],
            "{button}"
        );
    }
}

#[test]
fn a_submitted_form_runs_the_command_with_its_answers() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    assert_eq!(
        after_panel(&officer_submits(&mut core, "setrank", &["Officer"], later)),
        [Action::SendInGame(format!("g setrank {STEVE} Officer"))]
    );
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    assert_eq!(
        after_panel(&officer_submits(&mut core, "mute", &["1h"], later)),
        [
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 10)])),
            Action::SendInGame(format!("g mute {STEVE} 1h"))
        ]
    );
}

// The kick asks on the card, and the Kick button opens the form for the player's name.
#[test]
fn a_kick_from_the_card_asks_on_the_card_for_the_confirmation_and_the_name() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let asked = officer_submits(&mut core, "kick", &["spam"], later);
    assert_eq!(after_panel(&asked), []);
    let panel = panel_of(&asked);
    assert!(
        text(panel).ends_with("Do you want to kick **Steve** from the guild?\n**Reason** · spam")
    );
    let question = &panel.blocks[panel.blocks.len() - 3];
    assert_eq!(
        *question,
        Block::Buttons(vec![
            PanelButton {
                id: "cfg:900:members:confirm:901".into(),
                label: "Kick".into(),
                style: Style::Danger,
                disabled: false,
            },
            PanelButton {
                id: "cfg:900:members:cancel:901".into(),
                label: "Cancel".into(),
                style: Style::Secondary,
                disabled: false,
            },
        ])
    );
    assert_eq!(
        core.handle(card_input("confirm:901", &[], &[OFFICER_ROLE]), later),
        [Action::Respond {
            interaction: panel_interaction(),
            response: Response::Modal {
                id: "cfg:900:members:check:901".into(),
                title: "Kick the player".into(),
                label: "Player name".into(),
                description: "Type Steve to kick them.".into(),
            },
        }]
    );
    let wrong = core.handle(card_input("check:901", &["Alex"], &[OFFICER_ROLE]), later);
    assert_eq!(
        card_line(panel_of(&wrong)),
        "❌\u{2002}That is not the player's name. Type **Steve** to kick them."
    );
    let kicked = core.handle(card_input("check:901", &["Steve"], &[OFFICER_ROLE]), later);
    assert_eq!(
        after_panel(&kicked),
        [
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Kick, 10)])),
            Action::SendInGame(format!("g kick {STEVE} spam"))
        ]
    );
    let answered = core.handle(line(KICKED), later + Duration::from_secs(2));
    assert_eq!(
        card_line(edited_panel(&answered)),
        "Hybridge kicked **[VIP] Steve** from the guild."
    );
    assert!(
        answered.contains(&log_entry(
            "👢",
            "Member kicked",
            RED,
            Some(STEVE),
            &[("Player", "Steve"), ("By", "<@7>"), ("Reason", "spam")],
            12
        )),
        "{answered:?}"
    );
}

#[test]
fn a_kick_cancelled_on_the_card_does_not_run() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    officer_submits(&mut core, "kick", &["spam"], later);
    let cancelled = core.handle(card_input("cancel:901", &[], &[OFFICER_ROLE]), later);
    assert_eq!(
        card_line(panel_of(&cancelled)),
        "You cancelled the kick of **Steve**."
    );
    assert_eq!(
        after_panel(&cancelled),
        [log_entry(
            "⌨️",
            "Command cancelled",
            YELLOW,
            Some(STEVE),
            &[("Command", "/kick Steve spam"), ("By", "<@7>")],
            10
        )]
    );
}

#[test]
fn a_kick_that_nobody_confirms_on_the_card_says_so() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    officer_submits(&mut core, "kick", &["spam"], later);
    let expired = core.handle(Event::Tick, later + Duration::from_secs(61));
    assert_eq!(
        card_line(edited_panel(&expired)),
        "❌\u{2002}This question expired. Run `/kick` again."
    );
}

fn refusal(text: &str) -> String {
    format!("❌\u{2002}{text}")
}

#[test]
fn a_member_without_the_right_gets_the_refusal_of_the_command() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let pressed = core.handle(manager_input("act:kick:901", &[]), later);
    let text = "Only officers can use /kick.";
    assert_eq!(
        card_line(panel_of(&pressed)),
        refusal("Only officers can use `/kick`.")
    );
    assert_eq!(
        after_panel(&pressed),
        [refusal_at("/kick Steve", text, Some(STEVE), 10)]
    );
    let submitted = core.handle(manager_input("run:mute:901", &["1h"]), later);
    let text = "Only officers can use /mute.";
    assert_eq!(
        card_line(panel_of(&submitted)),
        refusal("Only officers can use `/mute`.")
    );
    assert_eq!(
        after_panel(&submitted),
        [refusal_at("/mute Steve 1h", text, Some(STEVE), 10)]
    );
}

#[test]
fn a_form_answer_that_the_command_refuses_gets_its_refusal() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let text = "Hypixel mutes for 30 days at most. Write a shorter duration.";
    let submitted = officer_submits(&mut core, "mute", &["45 days"], later);
    assert_eq!(card_line(panel_of(&submitted)), refusal(text));
    assert_eq!(
        after_panel(&submitted),
        [refusal_at("/mute Steve 45 days", text, Some(STEVE), 10)]
    );
}

#[test]
fn a_kick_from_the_card_over_the_daily_limit_is_refused() {
    let (mut core, now) = ranked_core_with((
        settings().with_kick_limit(Some(1)),
        Kept {
            limit_uses: vec![counted(DailyLimit::Kick, 0)],
            ..ranked_kept()
        },
    ));
    let later = steve_picked(&mut core, now);
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086400:R>.";
    let submitted = officer_submits(&mut core, "kick", &["spam"], later);
    assert_eq!(card_line(panel_of(&submitted)), refusal(text));
    assert_eq!(
        after_panel(&submitted),
        [
            refusal_at("/kick Steve spam", text, Some(STEVE), 10),
            limit_alert("/kick Steve spam", "1 kick", Some(STEVE), 10),
        ]
    );
}

// An answer that comes after the viewer picked another member stays off the new card.
#[test]
fn an_answer_shows_only_on_the_card_that_asked() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    officer_presses(&mut core, "promote", later);
    let other = member_press(
        &format!("cfg:{PANEL}:members:card"),
        &[ALEX.as_str()],
        &[OFFICER_ROLE],
        false,
        "b2",
    );
    let Event::Press(mut other) = other else {
        unreachable!()
    };
    other.interaction.id = NonZeroU64::new(902).unwrap();
    core.handle(Event::Press(other), later);
    let answered = core.handle(
        line("[VIP] Steve was promoted from Member to Officer"),
        later + Duration::from_secs(2),
    );
    assert!(
        !answered
            .iter()
            .any(|action| matches!(action, Action::EditPanel { .. })),
        "{answered:?}"
    );
}

// Hypixel's refusal of an officer's command counts as the refusal of a feature: the buttons and
// the features that need the permission turn off. An officer can still run the command.
#[test]
fn a_refusal_for_a_permission_greys_the_buttons_and_features_that_need_it() {
    let start = (settings().with_auto_ranks(true), ranked_kept());
    let (mut core, now) = ranked_core_with(start);
    let later = steve_picked(&mut core, now);
    officer_presses(&mut core, "promote", later);
    let refusal = "Your guild rank does not have permission to use this!";
    let refused = core.handle(line(refusal), later + Duration::from_secs(2));
    let card = edited_panel(&refused);
    assert_eq!(card_line(card), format!("❌\u{2002}{refusal}"));
    assert_eq!(
        grey(card),
        (
            vec!["Promote", "Demote", "Set rank"],
            Some(
                "-# Promote, Demote, and Set rank are off until the bridge account's rank has Change ranks. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it."
            )
        )
    );
    let auto_ranks = core.handle(other("open:auto_ranks", "t9"), later);
    assert!(text(panel_of(&auto_ranks)).contains(
        "⚠️ **Automatic ranks are off** until the bridge account's rank has Change ranks."
    ));
    let again = later + Duration::from_secs(4);
    let pressed = officer_presses(&mut core, "promote", again);
    assert!(
        sends_over_time(&mut core, pressed, again)
            .contains(&Action::SendInGame(format!("g promote {STEVE}")))
    );
}

#[test]
fn every_button_is_grey_on_the_card_of_the_bridge_account() {
    let (mut core, later) = page_open();
    let card = card_picked(&mut core, BRIDGE_ACCOUNT.as_str(), &[OFFICER_ROLE], later);
    let (buttons, footnote) = grey(&card);
    assert!(
        buttons.ends_with(&["Kick", "Ban"]) && buttons.len() == 7,
        "{buttons:?}"
    );
    let why = "-# This is the bridge account, so the grey buttons don't work on it.";
    assert_eq!(footnote, Some(why));
}

// Steve's name is 15 days old, and Alex took it since.
#[test]
fn the_buttons_of_the_card_act_on_its_member_when_another_player_has_the_old_name() {
    let buttons: [(&str, &[&str], String); 7] = [
        ("promote", &[], format!("g promote {STEVE}")),
        ("demote", &[], format!("g demote {STEVE}")),
        (
            "setrank",
            &["Officer"],
            format!("g setrank {STEVE} Officer"),
        ),
        ("mute", &["1h"], format!("g mute {STEVE} 1h")),
        ("unmute", &[], format!("g unmute {STEVE}")),
        ("kick", &["spam"], format!("g kick {STEVE} spam")),
        ("ban", &["spam", ""], format!("g kick {STEVE} spam")),
    ];
    for (button, values, game_line) in buttons {
        let mut kept = ranked_kept();
        kept.last_seen = vec![Seen {
            uuid: STEVE,
            at: wall(0),
        }];
        let fifteen_days = Duration::from_secs(15 * 86_400);
        kept.player_names[0].at -= fifteen_days;
        let (mut core, now) = ranked_core_with(kept);
        let later = steve_picked(&mut core, now);
        let renamed = r#"{"id":"a1e0a1e0a1e0a1e0a1e0a1e0a1e0a1e0","name":"Steve"}"#;
        core.handle(fetched(Fetch::NameOfUuid(ALEX), renamed), later);
        let mut actions = match values {
            [] => officer_presses(&mut core, button, later),
            _ => officer_submits(&mut core, button, values, later),
        };
        if values.contains(&"spam") {
            core.handle(card_input("confirm:901", &[], &[OFFICER_ROLE]), later);
            actions = core.handle(card_input("check:901", &["Steve"], &[OFFICER_ROLE]), later);
        }
        assert_eq!(sends(actions), [Action::SendInGame(game_line)], "{button}");
    }
}

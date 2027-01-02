use super::moderation::{
    OFFICER, deferred_privately, modal_interaction, officer_slash, press, refused, submit,
};
use super::panel::{PANEL, labels, member_press, panel_of, panel_press, rows};
use super::*;

pub(super) fn counted(limit: DailyLimit, seconds: u64) -> LimitUse {
    LimitUse {
        officer: OFFICER,
        limit,
        at: wall(seconds),
    }
}

#[test]
fn a_mute_over_the_limit_is_refused_with_an_alert() {
    let (mut core, now) = ranked_core_with((settings().with_mute_limit(Some(2)), ranked_kept()));
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now),
        [
            deferred_privately("t1"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 3)])),
            Action::SendInGame(format!("g mute {STEVE} 1h")),
        ]
    );
    core.handle(officer_slash("mute", &["Steve", "2h"], "t1"), now);
    let text = "You reached your daily limit of 2 mutes. You can mute again <t:1700086403:R>.";
    assert_eq!(
        core.handle(officer_slash("mute", &["Bob", "1h"], "t1"), now),
        [
            refused("Mute", text),
            refusal_at("/mute Bob 1h", text, None, 3),
            limit_alert("/mute Bob 1h", "2 mutes", None, 3),
        ]
    );
}

fn with_id(event: Event, id: u64) -> Event {
    let Event::SlashCommand(command) = event else {
        unreachable!("only slash commands get an ID here")
    };
    Event::SlashCommand(SlashCommand {
        interaction: Interaction {
            id: NonZeroU64::new(id).unwrap(),
            ..command.interaction
        },
        ..command
    })
}

fn as_admin(event: Event) -> Event {
    let Event::SlashCommand(command) = event else {
        unreachable!("only slash commands get roles here")
    };
    Event::SlashCommand(SlashCommand {
        roles: vec![NonZeroU64::new(ADMIN_ROLE).unwrap()],
        ..command
    })
}

fn submit_for(id: u64, value: &str) -> Event {
    Event::Press(Press {
        kind: PressKind::Form,
        values: vec![value.into()],
        user: OFFICER,
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
        ..control_press(modal_interaction(), format!("check:{id}"))
    })
}

#[test]
fn a_kick_over_the_limit_is_refused_before_the_question_and_at_the_name_check() {
    let (mut core, now) = ranked_core_with((settings().with_kick_limit(Some(1)), ranked_kept()));
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(
        with_id(officer_slash("kick", &["Steve", "griefing"], "t2"), 601),
        now,
    );
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086403:R>.";
    let reached = |command: &str, player| limit_alert(command, "1 kick", player, 3);
    // The question came before the first kick ran.
    core.handle(press("confirm:601", "b2"), now);
    assert_eq!(
        core.handle(submit_for(601, "Steve"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::PrivateCard(answer("Kick", text, RED)),
            },
            refusal_at("/kick Steve griefing", text, Some(STEVE), 3),
            reached("/kick Steve griefing", Some(STEVE)),
        ]
    );
    assert_eq!(
        core.handle(officer_slash("kick", &["Alex", "spam"], "t1"), now),
        [
            refused("Kick", text),
            refusal_at("/kick Alex spam", text, None, 3),
            reached("/kick Alex spam", None),
        ]
    );
}

#[test]
fn a_ban_over_the_limit_is_refused_before_the_lookup() {
    let (mut core, now) = ranked_core_with((settings().with_ban_limit(Some(1)), ranked_kept()));
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    let text = "You reached your daily limit of 1 ban. You can ban again <t:1700086403:R>.";
    assert_eq!(
        core.handle(officer_slash("ban", &["alex", "griefing"], "t1"), now),
        [
            refused("Ban", text),
            refusal_at("/ban alex griefing", text, None, 3),
            limit_alert("/ban alex griefing", "1 ban", None, 3),
        ]
    );
}

// The kick that follows a ban belongs to the ban, so the kick limit neither stops nor
// counts it.
#[test]
fn the_kick_after_a_ban_is_outside_the_kick_limit() {
    let (mut core, now) = ranked_core_with((settings().with_kick_limit(Some(0)), ranked_kept()));
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let actions = core.handle(submit("Steve"), now);
    assert_eq!(
        actions[1..],
        [Action::SendInGame(format!("g kick {STEVE} griefing"))]
    );
}

#[test]
fn an_action_counts_for_24_hours_also_after_a_restart() {
    // The store kept two mutes from before the start.
    let (mut core, now) = ranked_core_with((
        settings().with_mute_limit(Some(2)),
        Kept {
            limit_uses: vec![counted(DailyLimit::Mute, 0), counted(DailyLimit::Mute, 1)],
            ..ranked_kept()
        },
    ));
    let text = "You reached your daily limit of 2 mutes. You can mute again <t:1700086400:R>.";
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now)[0],
        refused("Mute", text)
    );
    let before = now + Duration::from_secs(86_396);
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), before)[0],
        refused("Mute", text)
    );
    // The oldest mute is 24 hours old now.
    let after = now + Duration::from_secs(86_397);
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), after)[..2],
        [
            deferred_privately("t1"),
            Action::Save(Part::LimitUses(vec![
                counted(DailyLimit::Mute, 1),
                counted(DailyLimit::Mute, 86_400)
            ])),
        ]
    );
}

#[test]
fn admins_have_no_limit() {
    let (mut core, now) = ready_core_with(settings().with_mute_limit(Some(0)));
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now),
        [
            refused(
                "Mute",
                "You reached your daily limit of 0 mutes. Ask an admin to raise it."
            ),
            refusal_at(
                "/mute Steve 1h",
                "You reached your daily limit of 0 mutes. Ask an admin to raise it.",
                None,
                2
            ),
            limit_alert("/mute Steve 1h", "0 mutes", None, 2),
        ]
    );
    assert_eq!(
        core.handle(as_admin(officer_slash("mute", &["Steve", "1h"], "t1")), now),
        [
            deferred_privately("t1"),
            Action::SendInGame("g mute Steve 1h".into()),
        ]
    );
}

#[test]
fn a_limit_that_is_off_refuses_nothing() {
    let (mut core, now) = ready_core_with((
        settings().with_mute_limit(None),
        Kept {
            limit_uses: vec![counted(DailyLimit::Mute, 0); 30],
            ..Kept::default()
        },
    ));
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now)[0],
        deferred_privately("t1")
    );
}

#[test]
fn admins_change_and_turn_off_a_limit_on_the_limits_page() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        member_press("open:limits", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert_eq!(
        rows(panel_of(&opened))[..2],
        [
            ["Kicks: 10 a day", "Mutes: 20 a day", "Bans: 5 a day"],
            ["Kicks: off", "Bans: off", "Demotions: off"],
        ]
    );
    assert_eq!(
        core.handle(panel_press("form:limits.kicks", &[], "b1"), now),
        [Action::PanelRespond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b1".into(),
            },
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:text:limits.kicks"),
                title: "Kick limit".into(),
                fields: vec![FormField {
                    label: "Kicks a day for each officer, or off".into(),
                    value: "10".into(),
                    long: false,
                    max_length: 5,
                    required: true,
                }],
            },
        }]
    );
    let refused = core.handle(panel_press("text:limits.kicks", &["lots"], "b2"), now);
    assert_eq!(
        refused,
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b2".into(),
            },
            response: Response::PrivateCard(answer(
                "Settings",
                "Write the limit as a whole number, such as 10, or off.",
                RED
            )),
        }]
    );
    let actions = core.handle(panel_press("text:limits.kicks", &[" 3 "], "b3"), now);
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Kick limit · Staff › Limits\n**Before** · 10 a day\n**After** · 3 a day"]
    );
    let actions = core.handle(panel_press("text:limits.kicks", &["Off"], "b4"), now);
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Kick limit · Staff › Limits\n**Before** · 3 a day\n**After** · off"]
    );
    assert_eq!(labels(panel_of(&actions))[0], "Kicks: off");
}

use super::auto_links::MOJANG_STEVE;
use super::moderation::{
    OFFICER, audit, deferred_privately, modal_interaction, officer_slash, press, refused, submit,
};
use super::panel::{PANEL, click, input, panel_of, text};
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
    let (mut core, now) = ready_core_with(Settings {
        mute_limit: Some(2),
        ..settings()
    });
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now),
        [
            deferred_privately("t1"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Mute, 2)])),
            Action::SendInGame("g mute Steve 1h".into()),
        ]
    );
    core.handle(officer_slash("mute", &["Alex", "1h"], "t1"), now);
    let text = "You reached your daily limit of 2 mutes. You can mute again <t:1700086402:R>.";
    assert_eq!(
        core.handle(officer_slash("mute", &["Bob", "1h"], "t1"), now),
        [
            refused("Mute", text),
            audit("Mute", "/mute Bob 1h", text, RED),
            alert(
                "<@7> reached the daily limit of 2 mutes, so /mute Bob 1h did not run.",
                RED
            ),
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
    Event::ModalSubmit(ModalSubmit {
        interaction: modal_interaction(),
        modal: format!("check:{id}"),
        values: vec![value.into()],
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
    })
}

#[test]
fn a_kick_over_the_limit_is_refused_before_the_question_and_at_the_name_check() {
    let (mut core, now) = ready_core_with(Settings {
        kick_limit: Some(1),
        ..settings()
    });
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(
        with_id(officer_slash("kick", &["Alex", "spam"], "t2"), 601),
        now,
    );
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086402:R>.";
    let reached = || {
        alert(
            "<@7> reached the daily limit of 1 kick, so /kick Alex spam did not run.",
            RED,
        )
    };
    // The question came before the first kick ran.
    core.handle(press("confirm:601", "b2"), now);
    assert_eq!(
        core.handle(submit_for(601, "Alex"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::Embed {
                    embed: answer("Kick", text, RED),
                    ephemeral: true,
                },
            },
            audit("Kick", "/kick Alex spam", text, RED),
            reached(),
        ]
    );
    assert_eq!(
        core.handle(officer_slash("kick", &["Alex", "spam"], "t1"), now),
        [
            refused("Kick", text),
            audit("Kick", "/kick Alex spam", text, RED),
            reached(),
        ]
    );
}

#[test]
fn a_ban_over_the_limit_is_refused_before_the_lookup() {
    let (mut core, now) = ready_core_with(Settings {
        ban_limit: Some(1),
        ..settings()
    });
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    let text = "You reached your daily limit of 1 ban. You can ban again <t:1700086402:R>.";
    assert_eq!(
        core.handle(officer_slash("ban", &["alex", "griefing"], "t1"), now),
        [
            refused("Ban", text),
            audit("Ban", "/ban alex griefing", text, RED),
            alert(
                "<@7> reached the daily limit of 1 ban, so /ban alex griefing did not run.",
                RED
            ),
        ]
    );
}

// The kick that follows a ban belongs to the ban, so the kick limit neither stops nor
// counts it.
#[test]
fn the_kick_after_a_ban_is_outside_the_kick_limit() {
    let (mut core, now) = ready_core_with(Settings {
        kick_limit: Some(0),
        ..settings()
    });
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    core.handle(press("confirm:600", "b1"), now);
    let actions = core.handle(submit("Steve"), now);
    assert_eq!(
        actions[1..],
        [Action::SendInGame("g kick Steve griefing".into())]
    );
}

#[test]
fn an_action_counts_for_24_hours_also_after_a_restart() {
    // The store kept two mutes from before the start.
    let (mut core, now) = ready_core_with((
        Settings {
            mute_limit: Some(2),
            ..settings()
        },
        Kept {
            limit_uses: vec![counted(DailyLimit::Mute, 0), counted(DailyLimit::Mute, 1)],
            ..Kept::default()
        },
    ));
    let text = "You reached your daily limit of 2 mutes. You can mute again <t:1700086400:R>.";
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now)[0],
        refused("Mute", text)
    );
    let before = now + Duration::from_secs(86_397);
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), before)[0],
        refused("Mute", text)
    );
    // The oldest mute is 24 hours old now.
    let after = now + Duration::from_secs(86_398);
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
    let (mut core, now) = ready_core_with(Settings {
        mute_limit: Some(0),
        ..settings()
    });
    assert_eq!(
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now),
        [
            refused(
                "Mute",
                "You reached your daily limit of 0 mutes. Ask an admin to raise it."
            ),
            audit(
                "Mute",
                "/mute Steve 1h",
                "You reached your daily limit of 0 mutes. Ask an admin to raise it.",
                RED
            ),
            alert(
                "<@7> reached the daily limit of 0 mutes, so /mute Steve 1h did not run.",
                RED
            ),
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
        Settings {
            mute_limit: None,
            ..settings()
        },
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

fn audit_texts(actions: &[Action]) -> Vec<&str> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { embed, .. } => Some(embed.description.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn admins_change_and_turn_off_a_limit_on_the_access_page() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:access", &[], &[ADMIN_ROLE], false, "t1"), now);
    let shown = text(panel_of(&opened));
    assert!(shown.contains("**Kicks · 10 a day**"), "{shown}");
    assert!(shown.contains("**Mutes · 20 a day**"), "{shown}");
    assert!(shown.contains("**Bans · 5 a day**"), "{shown}");
    assert_eq!(
        core.handle(click("form:limits.kicks", &[], "b1"), now),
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
    let refused = core.handle(click("text:limits.kicks", &["lots"], "b2"), now);
    assert_eq!(
        refused,
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(901).unwrap(),
                token: "b2".into(),
            },
            response: Response::Embed {
                embed: answer(
                    "Settings",
                    "Write the limit as a whole number, such as 10, or off.",
                    RED
                ),
                ephemeral: true,
            },
        }]
    );
    let actions = core.handle(click("text:limits.kicks", &[" 3 "], "b3"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the kick limit from 10 a day to 3 a day."]
    );
    let actions = core.handle(click("text:limits.kicks", &["Off"], "b4"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the kick limit from 3 a day to off."]
    );
    assert!(text(panel_of(&actions)).contains("**Kicks · off**"));
}

use super::approvals::{SECOND_OFFICER, press_by, waits, with_approval};
use super::bans::steve;
use super::daily_limits::counted;
use super::moderation::{OFFICER, audit, officer_slash, press, submit};
use super::panel::{PANEL, input};
use super::*;

fn card_form(action: &str, values: &[&str]) -> Event {
    Event::ModalSubmit(ModalSubmit {
        interaction: Interaction {
            id: NonZeroU64::new(800).unwrap(),
            token: "m1".into(),
        },
        modal: format!("member:{action}:Steve"),
        values: values.iter().map(|&value| value.into()).collect(),
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
    })
}

fn bans_page_form(values: &[&str]) -> Event {
    let control = format!("cfg:{PANEL}:bans:save");
    input(&control, values, &[OFFICER_ROLE], false, "f1")
}

fn open_bans_page(core: &mut Core, now: Instant) {
    core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "p1"), now);
}

fn interaction(id: u64, token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(id).unwrap(),
        token: token.into(),
    }
}

// Each row is an entry point, the interaction that it answers, and the action as written.
fn entries() -> Vec<(&'static str, Event, Interaction, &'static str, &'static str)> {
    vec![
        (
            "slash kick",
            officer_slash("kick", &["Steve", "spam"], "t1"),
            interaction(600, "t1"),
            "Kick",
            "/kick Steve spam",
        ),
        (
            "member card kick",
            card_form("kick", &["spam"]),
            interaction(800, "m1"),
            "Kick",
            "/kick Steve spam",
        ),
        (
            "slash mute",
            officer_slash("mute", &["Steve", "1h"], "t1"),
            interaction(600, "t1"),
            "Mute",
            "/mute Steve 1h",
        ),
        (
            "member card mute",
            card_form("mute", &["1h"]),
            interaction(800, "m1"),
            "Mute",
            "/mute Steve 1h",
        ),
        (
            "slash ban",
            officer_slash("ban", &["Steve", "spam"], "t1"),
            interaction(600, "t1"),
            "Ban",
            "/ban Steve spam",
        ),
        (
            "member card ban",
            card_form("ban", &["spam"]),
            interaction(800, "m1"),
            "Ban",
            "/ban Steve spam",
        ),
        (
            "Bans page",
            bans_page_form(&["Steve", "spam"]),
            interaction(901, "f1"),
            "Ban",
            "/ban Steve spam",
        ),
    ]
}

#[test]
fn each_entry_point_gets_the_same_refusal_over_the_limit() {
    for (label, event, answered, title, command) in entries() {
        let (mut core, now) = ready_core_with(
            settings()
                .with_kick_limit(Some(0))
                .with_mute_limit(Some(0))
                .with_ban_limit(Some(0)),
        );
        open_bans_page(&mut core, now);
        let noun = match title {
            "Kick" => "kicks",
            "Mute" => "mutes",
            _ => "bans",
        };
        let text = format!("You reached your daily limit of 0 {noun}. Ask an admin to raise it.");
        assert_eq!(
            core.handle(event, now),
            [
                Action::Respond {
                    interaction: answered,
                    response: Response::Embed {
                        embed: answer(title, &text, RED),
                        ephemeral: true,
                    },
                },
                audit(title, command, &text, RED),
                alert(
                    &format!("<@7> reached the daily limit of 0 {noun}, so {command} did not run."),
                    RED
                ),
            ],
            "{label}"
        );
    }
}

#[test]
fn each_entry_point_posts_the_same_approval_request() {
    let rows = [
        (
            "slash demote",
            officer_slash("demote", &["Steve"], "t1"),
            600,
            "Demote",
            "/demote Steve",
        ),
        (
            "member card demote",
            press("member:demote:Steve", "b1"),
            700,
            "Demote",
            "/demote Steve",
        ),
        (
            "slash ban",
            officer_slash("ban", &["Steve", "spam"], "t1"),
            600,
            "Ban",
            "/ban Steve spam",
        ),
        (
            "member card ban",
            card_form("ban", &["spam"]),
            800,
            "Ban",
            "/ban Steve spam",
        ),
        (
            "Bans page",
            bans_page_form(&["Steve", "spam"]),
            901,
            "Ban",
            "/ban Steve spam",
        ),
    ];
    for (label, event, id, title, command) in rows {
        let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
        read_ranks(&mut core, now);
        open_bans_page(&mut core, now);
        let actions = untagged(core.handle(event, now));
        assert_eq!(actions[1..], [waits(id, title, command)], "{label}");
        let Action::Respond { response, .. } = &actions[0] else {
            panic!("{label}: {actions:?}");
        };
        assert_eq!(
            response,
            &Response::Embed {
                embed: answer(
                    title,
                    "Another officer must approve this. The request is in <#43>.",
                    YELLOW
                ),
                ephemeral: true,
            },
            "{label}"
        );
    }
}

// Other bans of the officer may run while the request waits, so the approval checks the limit
// before the lookup.
#[test]
fn a_ban_over_the_limit_is_refused_when_a_second_officer_approves_it() {
    let (mut core, now) = ready_core_with(with_approval().with_ban_limit(Some(1)));
    core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now);
    let mut second = officer_slash("ban", &["Alex", "spam"], "t2");
    if let Event::SlashCommand(slash) = &mut second {
        slash.interaction.id = NonZeroU64::new(601).unwrap();
    }
    core.handle(second, now);
    core.handle(
        press_by("approve:600", SECOND_OFFICER, ADMIN_ROLE, "b1"),
        now,
    );
    core.handle(steve(), now);
    let text = "You reached your daily limit of 1 ban. You can ban again <t:1700086402:R>.";
    let actions = core.handle(
        press_by("approve:601", SECOND_OFFICER, OFFICER_ROLE, "b2"),
        now,
    );
    assert_eq!(
        actions[..3],
        [
            Action::Respond {
                interaction: interaction(700, "b2"),
                response: Response::Update {
                    embed: answer("Ban", "<@7> reached their daily limit.", RED),
                },
            },
            audit("Ban", "/ban Alex spam", text, RED),
            alert(
                "<@7> reached the daily limit of 1 ban, so /ban Alex spam did not run.",
                RED
            ),
        ]
    );
}

// The kick that follows a ban belongs to the ban, so the next kick of the officer still runs
// and is the first to count against the kick limit.
#[test]
fn the_kick_after_a_ban_leaves_the_kick_limit_to_the_next_kick() {
    let (mut core, now) = ready_core_with(settings().with_kick_limit(Some(1)));
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(steve(), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    core.handle(officer_slash("kick", &["Alex", "spam"], "t2"), now);
    core.handle(press("confirm:600", "b2"), now);
    let actions = core.handle(submit("Alex"), now);
    assert_eq!(
        actions[1],
        Action::Save(Part::LimitUses(vec![
            counted(DailyLimit::Ban, 2),
            counted(DailyLimit::Kick, 2)
        ]))
    );
}

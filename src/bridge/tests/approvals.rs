use super::auto_links::{MOJANG_STEVE, steve_stored};
use super::daily_limits::counted;
use super::head_emojis::{head, listed};
use super::moderation::{
    KICKED, OFFICER, deferred_privately, officer_slash, press, refused, result,
};
use super::panel::{click, input, panel_of, text};
use super::*;

const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";

pub(super) const SECOND_OFFICER: u64 = 9;

pub(super) fn with_approval() -> Settings {
    settings()
        .with_kick_approval(true)
        .with_ban_approval(true)
        .with_demote_approval(true)
}

pub(super) fn press_by(button: &str, user: u64, role: u64, token: &str) -> Event {
    Event::ButtonPress(ButtonPress {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: token.into(),
        },
        button: button.into(),
        user: NonZeroU64::new(user).unwrap(),
        author: self::user("Bob"),
        roles: vec![NonZeroU64::new(role).unwrap()],
    })
}

fn pressed(token: &str, response: Response) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: token.into(),
        },
        response,
    }
}

pub(super) fn waits(id: u64, title: &str, command: &str) -> Action {
    untagged_post(Post::Card {
        channel: OFFICER_CHANNEL,
        card: Card {
            buttons: vec![
                Button {
                    id: format!("approve:{id}"),
                    label: "Approve",
                    danger: true,
                },
                Button {
                    id: format!("deny:{id}"),
                    label: "Deny",
                    danger: false,
                },
            ],
            ..answer(
                title,
                &format!(
                    "<@7> asks for {command}. Another officer can approve it until <t:1700086402:f>."
                ),
                YELLOW,
            )
        },
    })
}

fn told_to_wait(title: &str) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(600).unwrap(),
            token: "t1".into(),
        },
        response: Response::PrivateCard(answer(
            title,
            "Another officer must approve this. The request is in <#43>.",
            YELLOW,
        )),
    }
}

// The audit entry of an action on Steve that a second officer approved.
fn approved_entry(
    title: &str,
    reply: &str,
    player: Option<PlayerUuid>,
    reason: &str,
    at: u64,
) -> Action {
    let mut facts = vec![("Player", "Steve"), ("By", "<@7>")];
    if !reason.is_empty() {
        facts.push(("Reason", reason));
    }
    facts.push(("Approved by", "<@9>"));
    entry_at(title, reply, GREEN, player, &facts, at)
}

#[test]
fn an_officers_demote_waits_for_a_second_officer_who_approves_it() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    assert_eq!(
        untagged(core.handle(officer_slash("demote", &["Steve"], "t1"), now)),
        [
            told_to_wait("Demote"),
            waits(600, "Demote", "/demote Steve")
        ]
    );
    // The member list went out a second ago.
    let now = now + Duration::from_secs(1);
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer(
                    "Demote",
                    "<@9> approved it. Running /demote Steve…",
                    YELLOW
                ))
            ),
            Action::SendInGame("g demote Steve".into()),
        ]
    );
    assert_eq!(
        without_last_seen(core.handle(line(DEMOTED), now))[..2],
        [
            Action::EditResponse {
                token: "b9".into(),
                card: answer("Demote", DEMOTED, GREEN)
            },
            approved_entry("Member demoted", DEMOTED, Some(STEVE), "", 3),
        ]
    );
}

#[test]
fn the_officer_who_asked_cannot_answer_their_own_request() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let own = || {
        Response::PrivateCard(answer(
            "Approval",
            "Another officer or an admin must answer your request.",
            RED,
        ))
    };
    for button in ["approve:600", "deny:600"] {
        assert_eq!(
            core.handle(press_by(button, OFFICER.get(), OFFICER_ROLE, "b1"), now),
            [pressed("b1", own())]
        );
    }
    // A member without a staff role sees the officer channel only by mistake.
    assert_eq!(
        core.handle(press_by("approve:600", SECOND_OFFICER, 99, "b2"), now),
        [pressed(
            "b2",
            Response::PrivateCard(answer(
                "Approval",
                "Only officers and admins can answer this request.",
                RED
            ))
        )]
    );
    // An admin may answer it.
    assert_eq!(
        sends(core.handle(
            press_by("approve:600", SECOND_OFFICER, ADMIN_ROLE, "b3"),
            now + Duration::from_secs(1)
        )),
        [Action::SendInGame("g demote Steve".into())]
    );
}

pub(super) fn told(text: &str) -> Action {
    Action::DirectMessage {
        member: OFFICER,
        card: Card {
            color: RED,
            head: None,
            sections: vec![text.into()],
            buttons: Vec::new(),
        },
    }
}

pub(super) fn audit_of(title: &str, command: &str, reply: &str, color: u32) -> Action {
    entry(
        title,
        reply,
        color,
        None,
        &[("By", "<@7>"), ("Command", command)],
    )
}

fn steve_entry(title: &str, reply: &str, color: u32, at: u64) -> Action {
    let facts = [("Player", "Steve"), ("By", "<@7>")];
    entry_at(title, reply, color, Some(STEVE), &facts, at)
}

#[test]
fn a_denied_request_tells_the_officer_who_asked() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(
        core.handle(
            press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer("Demote", "<@9> denied /demote Steve.", RED))
            ),
            steve_entry("Demote", "Denied by <@9>.", RED, 2),
            told("<@9> denied your request for /demote Steve."),
        ]
    );
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b8"),
            now
        ),
        [pressed(
            "b8",
            Response::UpdateCard(answer("Approval", "This request ended.", RED))
        )]
    );
}

#[test]
fn the_denial_dm_shows_the_head_of_a_player_whom_the_directory_knew() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let denied = core.handle(
        press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now,
    );
    assert_eq!(
        denied.last(),
        Some(&told(&format!(
            "{}<@9> denied your request for /demote Steve.",
            head(STEVE, 77)
        )))
    );
}

#[test]
fn a_request_ends_unanswered_after_24_hours() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(86_399)),
        []
    );
    let end = now + Duration::from_secs(86_400);
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            end
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer("Approval", "This request ended.", RED))
            ),
            steve_entry(
                "Demote",
                "Nobody approved it within 24 hours.",
                YELLOW,
                86_402
            ),
            told("Nobody approved your request for /demote Steve within 24 hours."),
        ]
    );
    assert_eq!(core.handle(Event::Tick, end), []);
}

#[test]
fn admins_skip_the_approval() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let mut command = officer_slash("demote", &["Steve"], "t1");
    if let Event::SlashCommand(slash) = &mut command {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    assert_eq!(
        sends(core.handle(command, now + Duration::from_secs(1))),
        [Action::SendInGame("g demote Steve".into())]
    );
}

fn name_check(check: u64, id: u64, token: &str, value: &str) -> Event {
    Event::ModalSubmit(ModalSubmit {
        interaction: Interaction {
            id: NonZeroU64::new(id).unwrap(),
            token: token.into(),
        },
        modal: format!("check:{check}"),
        values: vec![value.into()],
        user: OFFICER,
        author: user("Alice"),
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
    })
}

pub(super) fn kick_with_name_check(
    core: &mut Core,
    player: &str,
    id: u64,
    now: Instant,
) -> Vec<Action> {
    let mut command = officer_slash("kick", &[player, "spam"], "t1");
    if let Event::SlashCommand(slash) = &mut command {
        slash.interaction.id = NonZeroU64::new(id).unwrap();
    }
    core.handle(command, now);
    core.handle(press(&format!("confirm:{id}"), "b1"), now);
    core.handle(name_check(id, id + 200, "m1", player), now)
}

#[test]
fn an_approved_kick_counts_against_the_officer_who_asked() {
    let (mut core, now) = ready_core_with(with_approval().with_kick_limit(Some(1)));
    // The officer confirms the kick first, as without approval.
    assert_eq!(
        untagged(kick_with_name_check(&mut core, "Steve", 600, now)),
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(800).unwrap(),
                    token: "m1".into(),
                },
                response: Response::UpdateCard(answer(
                    "Kick",
                    "Another officer must approve this. The request is in <#43>.",
                    YELLOW
                )),
            },
            waits(800, "Kick", "/kick Steve spam"),
        ]
    );
    kick_with_name_check(&mut core, "Alex", 601, now);
    assert_eq!(
        core.handle(
            press_by("approve:800", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer(
                    "Kick",
                    "<@9> approved it. Running /kick Steve spam…",
                    YELLOW
                ))
            ),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Kick, 2)])),
            Action::SendInGame("g kick Steve spam".into()),
        ]
    );
    assert_eq!(
        without_last_seen(core.handle(line(KICKED), now))[..2],
        [
            Action::EditResponse {
                token: "b9".into(),
                card: answer("Kick", KICKED, GREEN)
            },
            approved_entry("Member kicked", KICKED, None, "spam", 2),
        ]
    );
    // The second request waited while the first used up the limit.
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086402:R>.";
    assert_eq!(
        core.handle(
            press_by("approve:801", SECOND_OFFICER, OFFICER_ROLE, "b8"),
            now
        ),
        [
            pressed(
                "b8",
                Response::UpdateCard(answer("Kick", "<@7> reached their daily limit.", RED))
            ),
            audit_of("Kick", "/kick Alex spam", text, RED),
            alert(
                "<@7> reached the daily limit of 1 kick, so /kick Alex spam did not run.",
                RED
            ),
        ]
    );
}

#[test]
fn a_request_over_the_limit_is_refused_before_it_posts() {
    let (mut core, now) = ready_core_with(with_approval().with_ban_limit(Some(0)));
    let text = "You reached your daily limit of 0 bans. Ask an admin to raise it.";
    assert_eq!(
        core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now),
        [
            refused("Ban", text),
            audit_of("Ban", "/ban steve griefing", text, RED),
            alert(
                "<@7> reached the daily limit of 0 bans, so /ban steve griefing did not run.",
                RED
            ),
        ]
    );
}

#[test]
fn a_ban_of_an_unknown_player_is_refused_before_the_approval_request() {
    let (mut core, now) = ready_core_with(with_approval());
    core.handle(
        officer_slash("ban", &["NoSuchPlayer123", "spam"], "t1"),
        now,
    );
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let fetch = Fetch::UuidOfName("nosuchplayer123".into());
    let reply = "No player is named NoSuchPlayer123.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            result("t1", "Ban", reply, RED),
            entry(
                "Ban",
                reply,
                RED,
                None,
                &[
                    ("Player", "NoSuchPlayer123"),
                    ("By", "<@7>"),
                    ("Reason", "spam")
                ]
            ),
        ]
    );
}

fn kick_buttons(id: u64) -> Vec<Button> {
    vec![
        Button {
            id: format!("confirm:{id}"),
            label: "Confirm",
            danger: true,
        },
        Button {
            id: format!("cancel:{id}"),
            label: "Cancel",
            danger: false,
        },
    ]
}

#[test]
fn an_approved_ban_asks_to_kick_on_the_request_and_names_both_officers() {
    let (mut core, now) = ready_core_with(with_approval());
    assert_eq!(
        core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now),
        [
            deferred_privately("t1"),
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    let found = fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE);
    assert_eq!(
        untagged(core.handle(found, now)),
        [
            steve_stored(),
            result(
                "t1",
                "Ban",
                "Another officer must approve this. The request is in <#43>.",
                YELLOW
            ),
            waits(600, "Ban", "/ban Steve griefing")
        ]
    );
    let ban = Ban {
        uuid: STEVE,
        reason: "griefing".into(),
        officer: OFFICER,
        at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_002),
        until: None,
    };
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer(
                    "Ban",
                    "<@9> approved it. Running /ban Steve griefing…",
                    YELLOW
                ))
            ),
            Action::EditResponse {
                token: "b9".into(),
                card: Card {
                    buttons: kick_buttons(700),
                    ..answer(
                        "Kick",
                        "Banned **Steve**. Reason: griefing\nKick Steve now?",
                        YELLOW
                    )
                }
            },
            Action::Save(Part::Bans(vec![ban])),
            entry(
                "Player banned",
                "",
                GREEN,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("By", "<@7>"),
                    ("Reason", "griefing"),
                    ("Until", "No end"),
                    ("Approved by", "<@9>")
                ]
            ),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Ban, 2)])),
        ]
    );
    // The approved ban brings its kick along, which needs no second request.
    core.handle(
        press_by("confirm:700", SECOND_OFFICER, OFFICER_ROLE, "b8"),
        now,
    );
    let submitted = core.handle(name_check(700, 900, "m9", "Steve"), now);
    assert_eq!(
        sends(submitted),
        [Action::SendInGame("g kick Steve griefing".into())]
    );
    assert_eq!(
        core.handle(line(KICKED), now)[1],
        approved_entry("Member kicked", KICKED, Some(STEVE), "griefing", 2)
    );
}

#[test]
fn the_kick_after_a_ban_without_approval_needs_its_own() {
    let (mut core, now) = ready_core_with(with_approval().with_ban_approval(false));
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(
        fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
        now,
    );
    core.handle(press("confirm:600", "b1"), now);
    let submitted = core.handle(name_check(600, 800, "m1", "Steve"), now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick", "/kick Steve griefing")
    );
}

#[test]
fn admins_turn_approval_on_for_each_action_on_the_limits_page() {
    let (mut core, now) = ready_core();
    let opened = core.handle(input("open:limits", &[], &[ADMIN_ROLE], false, "t1"), now);
    let shown = text(panel_of(&opened));
    assert!(shown.contains("### Approval requests"), "{shown}");
    let actions = core.handle(click("toggle:approval.kick", &[], "b1"), now);
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Approval of kicks · Members › Staff › Limits\n**Before:** off\n**After:** on"]
    );
    let submitted = kick_with_name_check(&mut core, "Steve", 600, now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick", "/kick Steve spam")
    );
}

#[test]
fn a_demote_from_the_member_card_waits_for_approval_too() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    assert_eq!(
        untagged(core.handle(press("member:demote:Steve", "b1"), now)),
        [
            pressed(
                "b1",
                Response::PrivateCard(answer(
                    "Demote",
                    "Another officer must approve this. The request is in <#43>.",
                    YELLOW
                ))
            ),
            waits(700, "Demote", "/demote Steve"),
        ]
    );
}

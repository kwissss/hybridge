use super::approvals::{
    SECOND_OFFICER, approved_kick, kick_with_name_check, name_check, press_by, pressed,
    told_to_wait, waits, with_approval,
};
use super::daily_limits::counted;
use super::moderation::{
    KICKED, OFFICER, button_interaction, officer_slash, press, refused, result, slash_interaction,
};
use super::*;

#[test]
fn an_approved_kick_counts_against_the_officer_who_asked() {
    let (mut core, now) =
        ready_core_with((with_approval().with_kick_limit(Some(1)), ranked_kept()));
    read_ranks(&mut core, now);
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
    kick_with_name_check(&mut core, "Steve", 601, now);
    let now = guild_info_sent(&mut core, now);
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
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Kick, 4)])),
            Action::SendInGame(format!("g kick {STEVE} spam")),
        ]
    );
    assert_eq!(
        without_last_seen(core.handle(line(KICKED), now))[..2],
        [
            Action::EditResponse {
                interaction: button_interaction("b9"),
                card: answer("Kick", KICKED, GREEN)
            },
            approved_kick("spam", 4),
        ]
    );
    // The second request waited while the first used up the limit.
    let text = "You reached your daily limit of 1 kick. You can kick again <t:1700086404:R>.";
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
            refusal_at("/kick Steve spam", text, Some(STEVE), 4),
            limit_alert("/kick Steve spam", "1 kick", Some(STEVE), 4),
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
            refusal_at("/ban steve griefing", text, None, 2),
            limit_alert("/ban steve griefing", "0 bans", None, 2),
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
            result(slash_interaction("t1"), "Ban", reply, RED),
            refusal_at("/ban NoSuchPlayer123 spam", reply, None, 2),
        ]
    );
}

fn kick_buttons(id: u64) -> Vec<Button> {
    vec![
        Button {
            id: format!("confirm:{id}"),
            label: "Confirm",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("cancel:{id}"),
            label: "Cancel",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        },
    ]
}

#[test]
fn an_approved_ban_asks_to_kick_on_the_request_and_names_both_officers() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    assert_eq!(
        untagged(core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now)),
        [
            told_to_wait("Ban"),
            waits(600, "Ban", "/ban Steve griefing")
        ]
    );
    let ban = Ban {
        uuid: STEVE,
        reason: "griefing".into(),
        officer: OFFICER,
        at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_002),
        until: None,
        left_to_officer: true,
        accounts: [].into(),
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
                interaction: button_interaction("b9"),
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
            log_entry(
                "🚫",
                "Player banned",
                RED,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("By", "<@7>"),
                    ("Approved by", "<@9>"),
                    ("Until", "No end"),
                    ("Reason", "griefing")
                ],
                2
            ),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Ban, 2)])),
        ]
    );
    // The approved ban brings its kick along, which needs no second request.
    let now = guild_info_sent(&mut core, now);
    core.handle(
        press_by("confirm:700", SECOND_OFFICER, OFFICER_ROLE, "b8"),
        now,
    );
    let submitted = core.handle(name_check(700, 900, "m9", "Steve"), now);
    assert_eq!(
        sends(submitted),
        [Action::SendInGame(format!("g kick {STEVE} griefing"))]
    );
    assert_eq!(
        core.handle(line(KICKED), now)[1],
        approved_kick("griefing", 4)
    );
}

#[test]
fn the_kick_after_a_ban_without_approval_needs_its_own() {
    let (mut core, now) =
        ready_core_with((with_approval().with_ban_approval(false), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let submitted = core.handle(name_check(600, 800, "m1", "Steve"), now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick", "/kick Steve griefing")
    );
}

// The kept name of Steve is 15 days old, and Alex has it now.
#[test]
fn the_approved_kick_after_a_ban_keeps_the_banned_player() {
    let mut kept = ranked_kept();
    kept.player_names[0].at -= Duration::from_secs(15 * 86_400);
    kept.last_seen = vec![Seen {
        uuid: STEVE,
        at: wall(0),
    }];
    let (mut core, now) = ready_core_with((settings().with_kick_approval(true), kept));
    read_ranks(&mut core, now);
    let renamed = format!(r#"{{"id":"{ALEX}","name":"Steve"}}"#);
    core.handle(fetched(Fetch::NameOfUuid(ALEX), &renamed), now);
    let banning = officer_slash("ban", &[STEVE.as_str(), "griefing"], "t1");
    core.handle(banning, now);
    core.handle(press("confirm:600", "b1"), now);
    let submitted = core.handle(name_check(600, 800, "m1", "Steve"), now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick", "/kick Steve griefing")
    );
    let now = guild_info_sent(&mut core, now);
    let approved = press_by("approve:800", SECOND_OFFICER, OFFICER_ROLE, "b9");
    assert_eq!(
        sends(core.handle(approved, now)),
        [Action::SendInGame(format!("g kick {STEVE} griefing"))]
    );
    // Hypixel answers with the new name of the banned player.
    let reply = KICKED.replace("Steve", "OldSteve");
    assert_eq!(
        core.handle(line(&reply), now)[1],
        approved_kick("griefing", 4)
    );
}

use super::approvals::{SECOND_OFFICER, press_by, waits, with_approval};
use super::bans::ban;
use super::daily_limits::counted;
use super::invite_ranks::{linked_officer, listed_core};
use super::moderation::{audit, officer_slash, press, refused, result, slash_interaction, submit};
use super::next_rank_old_names::list_shows_old_steve;
use super::panel::{PANEL, member_press};
use super::player_links::uuid_for;
use super::*;

fn bans_page_form(values: &[&str]) -> Event {
    let control = format!("cfg:{PANEL}:bans:save");
    member_press(&control, values, &[OFFICER_ROLE], false, "f1")
}

fn open_bans_page(core: &mut Core, now: Instant) {
    core.handle(
        member_press("open:bans", &[], &[OFFICER_ROLE], false, "p1"),
        now,
    );
}

fn interaction(id: u64, token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(id).unwrap(),
        token: token.into(),
    }
}

// Each row is an entry point, the interaction that it answers, and the action as written. The
// member card answers on the panel, which its own tests check.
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
            "slash mute",
            officer_slash("mute", &["Steve", "1h"], "t1"),
            interaction(600, "t1"),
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
                    response: Response::PrivateCard(answer(title, &text, RED)),
                },
                audit(title, command, &text, RED),
                alert(
                    AlertKind::DailyLimit,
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
            "slash ban",
            officer_slash("ban", &["Steve", "spam"], "t1"),
            600,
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
            &Response::PrivateCard(answer(
                title,
                "Another officer must approve this. The request is in <#43>.",
                YELLOW
            )),
            "{label}"
        );
    }
}

// Other bans of the officer may run while the request waits, so the approval checks the limit
// again.
#[test]
fn a_ban_over_the_limit_is_refused_when_a_second_officer_approves_it() {
    let (mut core, now) = ready_core_with((with_approval().with_ban_limit(Some(1)), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now);
    let mut second = officer_slash("ban", &["Alex", "spam"], "t2");
    if let Event::SlashCommand(slash) = &mut second {
        slash.interaction.id = NonZeroU64::new(601).unwrap();
    }
    core.handle(second, now);
    let alex = format!(r#"{{"id":"{}","name":"Alex"}}"#, uuid_for("Alex"));
    core.handle(fetched(Fetch::UuidOfName("alex".into()), &alex), now);
    core.handle(
        press_by("approve:600", SECOND_OFFICER, ADMIN_ROLE, "b1"),
        now,
    );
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
                response: Response::UpdateCard(answer(
                    "Ban",
                    "<@7> reached their daily limit.",
                    RED
                )),
            },
            audit("Ban", "/ban Alex spam", text, RED),
            alert(
                AlertKind::DailyLimit,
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
    let (mut core, now) = ready_core_with((settings().with_kick_limit(Some(1)), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("Steve"), now);
    core.handle(officer_slash("kick", &["Steve", "spam"], "t2"), now);
    core.handle(press("confirm:600", "b2"), now);
    let actions = core.handle(submit("Steve"), now);
    assert_eq!(
        actions[1],
        Action::Save(Part::LimitUses(vec![
            counted(DailyLimit::Ban, 2),
            counted(DailyLimit::Kick, 2)
        ]))
    );
}

// Steve is banned and outside the guild, which the member list shows once Mojang has answered
// for each listed name, and the bridge account is a member. Each row is a
// command, Mojang's answer for a name that the directory does not know, the refusal, or none
// for the invite that goes out without its checks, and the command in the audit entry, which
// spells a found player as the directory does.
#[test]
fn ban_invite_and_promote_refuse_a_player_with_an_audit_entry() {
    let fetch = || Fetch::UuidOfName("nosuchplayer123".into());
    let mojang_unknown = include_str!("fixtures/mojang_unknown.json");
    let unknown = || fetched_with_limit(fetch(), 404, mojang_unknown, None);
    let down = || fetched_with_limit(fetch(), 503, "", None);
    let no_player = "No player is named NoSuchPlayer123.";
    let mojang_down = "The Mojang API is not available. Try again later.";
    let member = "TIDEWATERRRRRRRR is already in the guild.";
    // No player has the listed names, so each of them can be an old name of Steve.
    let maybe_renamed = "Hybridge can't tell yet whether Steve is in the guild. Try again after their next login to Hypixel.";
    type Row<'a> = (
        &'a str,
        &'a [&'a str],
        Option<Event>,
        Option<&'a str>,
        &'a str,
    );
    let rows: [Row; 10] = [
        (
            "ban",
            &["NoSuchPlayer123", "spam"],
            Some(unknown()),
            Some(no_player),
            "/ban NoSuchPlayer123 spam",
        ),
        (
            "invite",
            &["NoSuchPlayer123"],
            Some(unknown()),
            Some(no_player),
            "/invite NoSuchPlayer123",
        ),
        (
            "promote",
            &["NoSuchPlayer123"],
            Some(unknown()),
            Some(no_player),
            "/promote NoSuchPlayer123",
        ),
        (
            "ban",
            &["NoSuchPlayer123", "spam"],
            Some(down()),
            Some(mojang_down),
            "/ban NoSuchPlayer123 spam",
        ),
        (
            "invite",
            &["NoSuchPlayer123"],
            Some(down()),
            None,
            "/invite NoSuchPlayer123",
        ),
        (
            "promote",
            &["NoSuchPlayer123"],
            Some(down()),
            Some(mojang_down),
            "/promote NoSuchPlayer123",
        ),
        (
            "ban",
            &["steve", "spam"],
            None,
            Some("Steve is already banned."),
            "/ban Steve spam",
        ),
        (
            "ban",
            &["tidewaterrrrrrrr", "spam"],
            None,
            Some("TIDEWATERRRRRRRR is the bridge account, so you can't ban it."),
            "/ban TIDEWATERRRRRRRR spam",
        ),
        (
            "invite",
            &["tidewaterrrrrrrr"],
            None,
            Some(member),
            "/invite TIDEWATERRRRRRRR",
        ),
        (
            "promote",
            &["steve"],
            None,
            Some(maybe_renamed),
            "/promote Steve",
        ),
    ];
    for (name, arguments, answer, refusal, command) in rows {
        let (mut core, now) = listed_core(Kept {
            bans: vec![ban("griefing", None)],
            ..linked_officer()
        });
        for listed in ["notch", "bob", "dave", "carl"] {
            core.handle(super::no_player(listed), now);
        }
        let title = match name {
            "ban" => "Ban",
            "invite" => "Invite",
            _ => "Promote",
        };
        let mut actions = core.handle(officer_slash(name, arguments, "t1"), now);
        let waited = answer.is_some();
        if let Some(answer) = answer {
            actions = core.handle(answer, now);
        }
        let reply = |text: &str| match waited {
            true => result(slash_interaction("t1"), title, text, RED),
            false => refused(title, text),
        };
        match refusal {
            Some(text) => {
                let actions = without_saves(actions);
                assert_eq!(actions[..1], [reply(text)], "{command}");
                assert_eq!(
                    entry_refusals(&actions),
                    [(title.to_string(), text.to_string())],
                    "{command}"
                );
            }
            None => assert_eq!(
                sends_over_time(&mut core, actions, now),
                [Action::SendInGame("g invite NoSuchPlayer123".into())],
                "{command}"
            ),
        }
    }
}

// The list shows Steve as OldSteve, so it can't tell that a player with another name is outside.
#[test]
fn a_command_on_a_player_outside_the_member_list_says_when_they_may_have_a_new_name() {
    let cannot_tell = "Hybridge can't tell yet whether New\\_Steve is in the guild. Try again after their next login to Hypixel.";
    for (name_of_steve, player, text) in [
        ("New_Steve", "New_Steve", cannot_tell),
        ("OldSteve", "Bob", "Bob is not in the guild."),
    ] {
        for (name, title, second) in [
            ("kick", "Kick", "spam"),
            ("mute", "Mute", "1h"),
            ("setrank", "Set Rank", "Member"),
        ] {
            let (mut core, now) = list_shows_old_steve(name_of_steve);
            let actions = core.handle(officer_slash(name, &[player, second], "t1"), now);
            assert_eq!(actions[..1], [refused(title, text)], "/{name} {player}");
            assert_eq!(
                entry_refusals(&actions),
                [(title.to_string(), text.to_string())],
                "/{name} {player}"
            );
            assert_eq!(sends_over_time(&mut core, actions, now), []);
        }
    }
}

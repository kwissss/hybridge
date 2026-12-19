// An underscore in a Minecraft name starts italics on Discord, so each name in Discord text shows
// escaped. A webhook's username and a menu option's label are plain text and stay as they are.
use super::approvals::{SECOND_OFFICER, press_by, with_approval};
use super::bans::{ban, core_with_ban};
use super::members_page::{edited, feed, list_of, listed};
use super::moderation::{modal_interaction, officer_slash, press, refused, result, submit};
use super::panel::{click, input, panel_of, text};
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::*;
use crate::bridge::bans::Ban;

fn banned(names: &[&str]) -> Kept {
    let uuid = |n: usize| player_uuid(&format!("{:032x}", n + 1));
    Kept {
        bans: (0..names.len())
            .map(|n| Ban {
                uuid: uuid(n),
                reason: "griefing".into(),
                officer: NonZeroU64::new(7).unwrap(),
                at: wall(0),
                until: None,
            })
            .collect(),
        player_names: names
            .iter()
            .enumerate()
            .map(|(n, name)| PlayerName {
                uuid: uuid(n),
                name: (*name).into(),
                at: wall(0),
            })
            .collect(),
        ..Kept::default()
    }
}

// The page shows 9 bans and names the rest below them.
#[test]
fn the_bans_page_escapes_the_names() {
    let mut names = vec!["_Steve_K_"; 9];
    names.push("_Alex_");
    let (mut core, now) = ready_core_with(banned(&names));
    let page = core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "t1"), now);
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("**\\_Steve\\_K\\_** · no end\n-# griefing"),
        "{shown}"
    );
    assert!(
        shown.contains("-# Also banned: \\_Alex\\_. Use /unban to lift these."),
        "{shown}"
    );
}

#[test]
fn the_purge_escapes_the_names_of_its_kicks() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] _Alex_1_ ●  _Bob_2_ ●  ", &[false, false]),
    ]);
    let seen = seen_members(&[(ALEX, "_Alex_1_", LONG_AGO), (BOB, "_Bob_2_", LONG_AGO)]);
    let (mut core, now) = listed_without_key((stay(Some(30), None), seen), list);
    core.handle(click("purge:review", &[], "b1"), now);
    let actions = core.handle(click("purge:kick", &[], "b2"), now);
    let shown = text(panel_of(&actions));
    assert!(
        shown.ends_with("Kicking **\\_Alex\\_1\\_**… 0 of 2 done."),
        "{shown}"
    );
    sends_over_time(&mut core, actions, now);
    let stopped = core.handle(click("purge:stop", &[], "b3"), now);
    let shown = text(panel_of(&stopped));
    assert!(
        shown.ends_with("Stopping after the kick of **\\_Alex\\_1\\_**…"),
        "{shown}"
    );
    let actions = core.handle(Event::Tick, now + Duration::from_secs(11));
    let shown = edited(&actions);
    assert!(
        shown.ends_with("\n-# Hypixel did not kick \\_Alex\\_1\\_."),
        "{shown}"
    );
}

fn steve_named(name: &str) -> Kept {
    Kept {
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: name.into(),
            at: wall(0),
        }],
        ..Kept::default()
    }
}

// Hypixel's reply names the player, and the answer and the audit entry show it.
#[test]
fn an_officers_answer_and_audit_entry_escape_the_reply() {
    let (mut core, now) = ready_core_with(steve_named("_Steve_K_"));
    core.handle(officer_slash("invite", &["_Steve_K_"], "t1"), now);
    let answer = "You invited [VIP] _Steve_K_ to your guild. They have 5 minutes to accept.";
    let reply = "Invited \\_Steve\\_K\\_, who has 5m to accept.";
    let facts = [("Player", "\\_Steve\\_K\\_"), ("By", "<@7>")];
    assert_eq!(
        core.handle(line(answer), now)[..2],
        [
            result("t1", "Invite", reply, GREEN),
            entry("Player invited", reply, GREEN, Some(STEVE), &facts),
        ]
    );
}

#[test]
fn the_audit_entry_of_a_purge_kick_escapes_the_reply() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] _Alex_1_ ●  ", &[false]),
    ]);
    let seen = seen_members(&[(ALEX, "_Alex_1_", LONG_AGO)]);
    let (mut core, now) = listed_without_key((stay(Some(30), None), seen), list);
    core.handle(click("purge:review", &[], "b1"), now);
    let actions = core.handle(click("purge:kick", &[], "b2"), now);
    sends_over_time(&mut core, actions, now);
    let kicked = "[MVP+] _Alex_1_ was kicked from the guild by [VIP+] KRISTIAAAAAAAAAN!";
    let facts = [
        ("Player", "\\_Alex\\_1\\_"),
        ("By", "<@7>"),
        ("Reason", "Did not meet the stay conditions"),
    ];
    let reply = "[MVP+] \\_Alex\\_1\\_ was kicked from the guild by [VIP+] KRISTIAAAAAAAAAN!";
    let audit = entry_at("Member kicked", reply, GREEN, Some(ALEX), &facts, 14);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(kicked), later);
    assert!(actions.contains(&audit), "{actions:?}");
}

const MOJANG_STEVE_K: &str = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"_Steve_K_"}"#;

fn steve_k_found() -> Event {
    fetched(Fetch::UuidOfName("_steve_k_".into()), MOJANG_STEVE_K)
}

#[test]
fn the_kick_of_a_banned_player_who_joins_escapes_the_alert_and_the_audit_entry() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    let alert_text =
        "\\_Steve\\_K\\_ joined the guild but is banned, so Hybridge kicks them. Reason: griefing";
    let actions = core.handle(steve_k_found(), now);
    assert!(actions.contains(&alert(alert_text, RED)), "{actions:?}");
    let kicked = "[VIP] _Steve_K_ was kicked from the guild by [MVP+] KRISTIAAAAAAAAAN!";
    let reply = "[VIP] \\_Steve\\_K\\_ was kicked from the guild by [MVP+] KRISTIAAAAAAAAAN!";
    let facts = [
        ("Player", "\\_Steve\\_K\\_"),
        ("Reason", "Banned: griefing"),
    ];
    let audit = entry_at("Member kicked", reply, GREEN, Some(STEVE), &facts, 2);
    let actions = core.handle(line(kicked), now);
    assert!(actions.contains(&audit), "{actions:?}");
}

#[test]
fn a_banned_player_who_joins_while_kicks_are_off_escapes_the_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    core.handle(steve_k_found(), now);
    core.handle(
        line("You do not have permission to kick people from the guild!"),
        now,
    );
    let actions = core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    let text = "\\_Steve\\_K\\_ joined the guild but is banned. Hybridge can't kick them until the bridge account's rank has the Kick Members permission. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.";
    assert!(actions.contains(&alert(text, RED)), "{actions:?}");
}

#[test]
fn a_join_that_the_ban_check_cannot_check_escapes_the_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    let actions = core.handle(no_player("_steve_k_"), now);
    let text = "Hybridge could not check whether \\_Steve\\_K\\_ is banned. No player is named \\_Steve\\_K\\_.";
    assert!(actions.contains(&alert(text, YELLOW)), "{actions:?}");
}

#[test]
fn an_officers_refusal_escapes_the_name() {
    let banned = Kept {
        bans: vec![ban("griefing", None)],
        ..steve_named("_Steve_K_")
    };
    let member = Kept {
        last_seen: vec![Seen {
            uuid: STEVE,
            at: wall(0),
        }],
        ..steve_named("_Steve_K_")
    };
    let cases = [
        (
            banned,
            "ban",
            "_Steve_K_",
            "Ban",
            "\\_Steve\\_K\\_ is already banned.",
        ),
        (
            member,
            "invite",
            "_Steve_K_",
            "Invite",
            "\\_Steve\\_K\\_ is already in the guild.",
        ),
    ];
    for (kept, command, player, title, text) in cases {
        let (mut core, now) = ready_core_with(kept);
        let actions = core.handle(officer_slash(command, &[player, "spam"], "t1"), now);
        assert!(actions.contains(&refused(title, text)), "{actions:?}");
    }
    let (mut core, now) = ready_core();
    core.handle(officer_slash("ban", &["_Nobody_", "spam"], "t1"), now);
    let actions = core.handle(no_player("_nobody_"), now);
    let text = "No player is named \\_Nobody\\_.";
    assert!(
        actions.contains(&result("t1", "Ban", text, RED)),
        "{actions:?}"
    );
}

#[test]
fn a_ban_and_its_lift_escape_the_name() {
    let (mut core, now) = ready_core_with(steve_named("_Steve_K_"));
    // Admins have no rank limit, so the ban does not wait for the member list.
    let actions = core.handle(admin_slash("ban", &["_Steve_K_", "spam"], "t1"), now);
    let Action::Respond {
        response: Response::PrivateCard(question),
        ..
    } = &actions[0]
    else {
        panic!("no question: {actions:?}");
    };
    assert_eq!(
        question.sections,
        ["**Kick**\nBanned **\\_Steve\\_K\\_**. Reason: spam\nKick \\_Steve\\_K\\_ now?"]
    );
    let actions = core.handle(officer_slash("unban", &["_steve_k_"], "t2"), now);
    let text = "Lifted the ban of **\\_Steve\\_K\\_**.";
    assert_eq!(actions[1], result("t2", "Unban", text, GREEN));
    let actions = core.handle(officer_slash("unban", &["_steve_k_"], "t3"), now);
    let text = "\\_Steve\\_K\\_ is not banned.";
    assert_eq!(actions[1], result("t3", "Unban", text, RED));
    core.handle(officer_slash("unban", &["_Nobody_"], "t4"), now);
    let actions = core.handle(no_player("_nobody_"), now);
    let text = "No player is named \\_Nobody\\_.";
    assert_eq!(actions, [result("t4", "Unban", text, RED)]);
}

// Steve is a member under the name _Steve_K_, and officers may act up to Officer.
fn ranked_steve_k(settings: Settings) -> (Core, Instant) {
    let mut kept = ranked_kept();
    kept.player_names[0].name = "_Steve_K_".into();
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(slash("list", 9, "t0"), now);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] KRISTIAAAAAAAAAN ●  ", &[true]),
        line("                             -- Officer --"),
        line("                             -- Member --"),
        listed("[VIP] _Steve_K_ ●  ", &[true]),
    ]);
    feed(&mut core, list, now);
    (core, now + Duration::from_secs(1))
}

// The form's description is plain text, so the name in it stays as it is.
#[test]
fn a_kicks_question_and_name_check_escape_the_name() {
    let (mut core, now) = ranked_steve_k(settings());
    let asked = core.handle(officer_slash("kick", &["_Steve_K_", "spam"], "t1"), now);
    let Action::Respond {
        response: Response::PrivateCard(question),
        ..
    } = &asked[0]
    else {
        panic!("no question: {asked:?}");
    };
    assert_eq!(
        question.sections,
        ["**Kick**\nKick \\_Steve\\_K\\_? Reason: spam"]
    );
    let actions = core.handle(press("confirm:600", "b1"), now);
    let Action::Respond {
        response: Response::Modal { description, .. },
        ..
    } = &actions[0]
    else {
        panic!("no form: {actions:?}");
    };
    assert_eq!(description, "Type _Steve_K_ to kick them.");
    assert_eq!(
        core.handle(submit("Alex"), now),
        [Action::Respond {
            interaction: modal_interaction(),
            response: Response::PrivateCard(answer(
                "Kick",
                "That is not the player's name. Type **\\_Steve\\_K\\_** to kick them.",
                RED
            )),
        }]
    );
    assert_eq!(
        core.handle(submit("_steve_k_"), now)[0],
        Action::Respond {
            interaction: modal_interaction(),
            response: Response::UpdateCard(answer("Kick", "Kicking **\\_Steve\\_K\\_**…", YELLOW)),
        }
    );
}

fn admin_slash(name: &str, arguments: &[&str], token: &str) -> Event {
    let mut slash = officer_slash(name, arguments, token);
    if let Event::SlashCommand(slash) = &mut slash {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    slash
}

#[test]
fn a_logout_escapes_the_bridge_accounts_name() {
    let (mut core, now) = ready_core();
    core.handle(account_login("_Bridgy_"), now);
    let asked = core.handle(admin_slash("logout", &[], "t1"), now);
    let Action::Respond {
        response: Response::PrivateCard(question),
        ..
    } = &asked[0]
    else {
        panic!("no question: {asked:?}");
    };
    assert_eq!(
        question.sections,
        [
            "**Log out**\nLog out **\\_Bridgy\\_**? Guild chat stops until someone logs in with the new link."
        ]
    );
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        core.handle(submit("_bridgy_"), now)[0],
        Action::Respond {
            interaction: modal_interaction(),
            response: Response::UpdateCard(answer(
                "Log out",
                "Logging out **\\_Bridgy\\_**. The login link follows here and in the log channel.",
                YELLOW
            )),
        }
    );
}

#[test]
fn the_alert_of_a_reconnect_escapes_the_bridge_accounts_name() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(account_login("_Bridgy_"), now);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let actions = core.handle(Event::Connected(Side::Minecraft), now);
    let text = "Connected to Hypixel as \\_Bridgy\\_.";
    assert!(actions.contains(&alert(text, GREEN)), "{actions:?}");
}

fn card_text(action: &Action) -> &str {
    match action {
        Action::Respond {
            response: Response::UpdateCard(card) | Response::PrivateCard(card),
            ..
        }
        | Action::DirectMessage { card, .. }
        | Action::Post {
            post: Post::Card { card, .. },
            ..
        } => &card.sections[0],
        _ => panic!("no card: {action:?}"),
    }
}

#[test]
fn an_approval_request_escapes_the_command() {
    let (mut core, now) = ranked_steve_k(with_approval());
    let asked = core.handle(officer_slash("demote", &["_Steve_K_"], "t1"), now);
    assert_eq!(
        card_text(&asked[1]),
        "**Demote**\n<@7> asks for /demote \\_Steve\\_K\\_. Another officer can approve it until <t:1700086403:f>."
    );
    let approved = core.handle(
        press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now + Duration::from_secs(1),
    );
    assert_eq!(
        card_text(&approved[0]),
        "**Demote**\n<@9> approved it. Running /demote \\_Steve\\_K\\_…"
    );
}

#[test]
fn a_denied_or_unanswered_request_escapes_the_command() {
    let (mut core, now) = ranked_steve_k(with_approval());
    core.handle(officer_slash("demote", &["_Steve_K_"], "t1"), now);
    let denied = core.handle(
        press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now,
    );
    assert_eq!(
        card_text(&denied[0]),
        "**Demote**\n<@9> denied /demote \\_Steve\\_K\\_."
    );
    assert_eq!(
        card_text(&denied[2]),
        "<@9> denied your request for /demote \\_Steve\\_K\\_."
    );
    core.handle(officer_slash("demote", &["_Steve_K_"], "t2"), now);
    let ended = core.handle(Event::Tick, now + Duration::from_secs(86_400));
    let told = ended
        .iter()
        .find(|action| matches!(action, Action::DirectMessage { .. }))
        .expect("a DM");
    assert_eq!(
        card_text(told),
        "Nobody approved your request for /demote \\_Steve\\_K\\_ within 24 hours."
    );
}

// Without a UUID, the restart's entry shows the command.
#[test]
fn a_request_that_a_restart_ends_escapes_the_command() {
    let mut core = core_from((
        with_approval(),
        Kept {
            pending_approvals: vec![PendingApproval {
                post: MessageRef {
                    channel: OFFICER_CHANNEL,
                    message: NonZeroU64::new(5000).unwrap(),
                },
                officer: NonZeroU64::new(7).unwrap(),
                command: "/kick _Steve_K_ spam".into(),
                player_uuid: None,
            }],
            ..Kept::default()
        },
    ));
    let actions = core.handle(Event::Tick, Instant::now());
    let command = "/kick \\_Steve\\_K\\_ spam";
    let facts = [("By", "<@7>"), ("Command", command)];
    let ended = "The bridge restarted, so the request ended.";
    assert_eq!(actions[1], entry_at("Kick", ended, YELLOW, None, &facts, 0));
    assert_eq!(
        card_text(&actions[2]),
        format!(
            "The bridge restarted, so your request for {command} ended and did not run. \
             Run the command again if it is still needed."
        )
    );
}

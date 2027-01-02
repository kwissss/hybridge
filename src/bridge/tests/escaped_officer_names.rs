// An officer's command and its answers name the player in Discord markdown, so the name shows
// escaped there. A form's description is plain text and keeps the name as it is.
use super::account_standing::admin_press;
use super::approvals::{SECOND_OFFICER, press_by, with_approval};
use super::bans::ban;
use super::invite_ranks::{linked_officer, listed_core};
use super::members_page::{feed, list_of, listed};
use super::moderation::{
    audit, modal_interaction, officer_slash, press, refused, result, slash_interaction, submit,
};
use super::*;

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
            result(slash_interaction("t1"), "Invite", reply, GREEN),
            entry("Player invited", reply, GREEN, Some(STEVE), &facts),
        ]
    );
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
        actions.contains(&result(slash_interaction("t1"), "Ban", text, RED)),
        "{actions:?}"
    );
}

// A mention stays one, so that the entry shows whom the officer meant.
#[test]
fn the_audit_entry_of_a_refused_command_shows_its_text_as_typed() {
    let invalid = "That is not a valid player name.";
    let unlinked = "<@8> has no linked Minecraft account. Type their Minecraft name instead.";
    for (command, arguments, title, text, written) in [
        (
            "kick",
            ["bad-name", "*text*"],
            "Kick",
            invalid,
            "/kick bad-name \\*text\\*",
        ),
        (
            "kick",
            ["[a", "](https://example.com)"],
            "Kick",
            invalid,
            "/kick \\[a ](https://example.com)",
        ),
        (
            "kick",
            ["<@8>", "*text*"],
            "Kick",
            invalid,
            "/kick <@8> \\*text\\*",
        ),
        (
            "invite",
            ["<@8>", "*text*"],
            "Invite",
            unlinked,
            "/invite <@8> \\*text\\*",
        ),
    ] {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(officer_slash(command, &arguments, "t1"), now),
            [refused(title, text), audit(title, written, text, RED)]
        );
    }
}

#[test]
fn the_audit_entry_of_a_refused_accept_escapes_the_name() {
    for button in [
        "join-accept:_Steve_K_",
        "invitation-accept:_Steve_K_:_Steve_K_:MyGuild",
    ] {
        let (mut core, now) = ready_core();
        let actions = core.handle(admin_press(button), now);
        let Some(Action::Audit { card, .. }) = actions.get(1) else {
            panic!("no audit entry: {actions:?}");
        };
        let shown = card.sections.join("\n");
        assert!(shown.contains("accept \\_Steve\\_K\\_\n"), "{shown}");
    }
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
    assert_eq!(
        actions[1],
        result(slash_interaction("t2"), "Unban", text, GREEN)
    );
    let actions = core.handle(officer_slash("unban", &["_steve_k_"], "t3"), now);
    let text = "\\_Steve\\_K\\_ is not banned.";
    assert_eq!(
        actions[1],
        result(slash_interaction("t3"), "Unban", text, RED)
    );
    core.handle(officer_slash("unban", &["_Nobody_"], "t4"), now);
    let actions = core.handle(no_player("_nobody_"), now);
    let text = "No player is named \\_Nobody\\_.";
    assert_eq!(
        actions,
        [result(slash_interaction("t4"), "Unban", text, RED)]
    );
}

// Steve is a member under the name _Steve_K_, and officers may act up to Officer.
fn ranked_steve_k(settings: Settings) -> (Core, Instant) {
    let mut kept = ranked_kept();
    kept.player_names[0].name = "_Steve_K_".into();
    let (mut core, now) = ready_core_with((settings, kept));
    core.handle(slash("list", 9, "t0"), now);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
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

pub(super) fn admin_slash(name: &str, arguments: &[&str], token: &str) -> Event {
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
        "### Your request in Quiet Harbor Lanterns was denied\n<@9> denied `/demote _Steve_K_`, so it didn't run."
    );
    core.handle(officer_slash("demote", &["_Steve_K_"], "t2"), now);
    let ended = core.handle(Event::Tick, now + Duration::from_secs(86_400));
    let told = ended
        .iter()
        .find(|action| matches!(action, Action::DirectMessage { .. }))
        .expect("a DM");
    assert_eq!(
        card_text(told),
        "### Your request in Quiet Harbor Lanterns expired\nNobody approved `/demote _Steve_K_` within 24 hours, so it didn't run."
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
        "### Your request in the guild ended\nThe bridge restarted, so `/kick _Steve_K_ spam` didn't run. If it's still needed, run it again."
    );
}

#[test]
fn the_audit_entry_of_an_invites_rank_escapes_the_name() {
    let mut kept = linked_officer();
    kept.player_names[0].name = "_Steve_K_".into();
    let (mut core, now) = listed_core(kept);
    core.handle(
        officer_slash("invite", &["_Steve_K_", "veteran"], "t1"),
        now,
    );
    sends_over_time(&mut core, vec![], now);
    let invited = "You invited [VIP] _Steve_K_ to your guild. They have 5 minutes to accept.";
    core.handle(line(invited), now + Duration::from_secs(6));
    let joined = now + Duration::from_secs(60);
    let actions = core.handle(line("[VIP] _Steve_K_ joined the guild!"), joined);
    assert_eq!(
        sends_over_time(&mut core, actions, joined),
        [Action::SendInGame(format!("g setrank {STEVE} Veteran"))]
    );
    let later = joined + Duration::from_secs(1);
    let refused = "Your guild rank does not have permission to use this!";
    let reply = "Your guild rank does not have permission to use this! \\_Steve\\_K\\_ keeps the \
                 guild's default rank. Give Veteran with /setrank.";
    let facts = [
        ("Player", "\\_Steve\\_K\\_"),
        ("Invited by", "<@7>"),
        ("Rank", "Veteran"),
    ];
    let audit = entry_at("Set Rank", reply, RED, Some(STEVE), &facts, 74);
    let actions = core.handle(line(refused), later);
    assert!(actions.contains(&audit), "{actions:?}");
}

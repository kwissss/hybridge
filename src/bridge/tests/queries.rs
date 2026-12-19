use super::moderation::officer_slash;
use super::*;

// Captured from Hypixel's /g info in the test guild, one chat line each.
pub(super) const INFO: [&str; 15] = [
    "-----------------------------------------------------",
    "                           TEST Guild Pls Ignore",
    "Created: 2026-11-28 20:37 GMT",
    "Members: 1/125",
    "Description: not set",
    "MOTD last edited: unknown",
    "Guild Exp: 0",
    "Guild Level: 0 (0% to Level 1)",
    "    Today:           0 Guild Experience",
    "    Nov 28 2026:   0 Guild Experience",
    "    Nov 27 2026:   0 Guild Experience",
    "    Nov 26 2026:   0 Guild Experience",
    "    Nov 25 2026:   0 Guild Experience",
    "    Nov 24 2026:   0 Guild Experience",
    "-----------------------------------------------------",
];

// Captured from Hypixel's /g log, which comes as one chat packet.
const LOG: &str = "-----------------------------------------------------\n                            Guild Log (Page 1 of 1) \n\nNov 29 2026 20:02 GMT: KRISTIAAAAAAAAAN unmuted the guild chat\nNov 28 2026 20:37 GMT: KRISTIAAAAAAAAAN created the guild\n-----------------------------------------------------\n";

fn deferred(ephemeral: bool) -> Action {
    Action::Respond {
        interaction: interaction("t1"),
        response: Response::Deferred { ephemeral },
    }
}

fn shown(title: &str, text: &str) -> Action {
    Action::EditResponse {
        token: "t1".into(),
        card: answer(title, text, GREEN),
    }
}

#[test]
fn guild_info_shows_hypixels_output_and_learns_the_guild_name() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(slash("guildinfo", 7, "t1"), now),
        [deferred(false), Action::SendInGame("g info".into())]
    );
    let mut actions = Vec::new();
    for text in INFO {
        actions.extend(core.handle(line(text), now));
    }
    assert_eq!(
        actions,
        [shown(
            "Guild Info",
            "```\nTEST Guild Pls Ignore\nCreated: 2026-11-28 20:37 GMT\nMembers: 1/125\nDescription: not set\nMOTD last edited: unknown\nGuild Exp: 0\nGuild Level: 0 (0% to Level 1)\nToday:           0 Guild Experience\nNov 28 2026:   0 Guild Experience\nNov 27 2026:   0 Guild Experience\nNov 26 2026:   0 Guild Experience\nNov 25 2026:   0 Guild Experience\nNov 24 2026:   0 Guild Experience\n```"
        )],
        "the lines of the output reach nothing else"
    );
    let mut leave = officer_slash("leave", &[], "t2");
    if let Event::SlashCommand(slash) = &mut leave {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    let asked = core.handle(leave, now + Duration::from_secs(1));
    assert!(
        matches!(asked.as_slice(), [Action::Respond { response: Response::PrivateCard(card), .. }] if card_text(card).contains("TEST Guild Pls Ignore")),
        "{asked:?}"
    );
}

#[test]
fn officer_queries_are_private_and_read_one_packet() {
    let (mut core, now) = ready_core();
    let actions = core.handle(slash_with_roles("log", 7, "t1", &[OFFICER_ROLE]), now);
    assert_eq!(actions[0], deferred(true));
    assert_eq!(
        core.handle(line(LOG), now),
        [shown(
            "Guild Log",
            "```\nGuild Log (Page 1 of 1)\nNov 29 2026 20:02 GMT: KRISTIAAAAAAAAAN unmuted the guild chat\nNov 28 2026 20:37 GMT: KRISTIAAAAAAAAAN created the guild\n```"
        )]
    );
}

#[test]
fn a_one_line_answer_or_no_answer_ends_a_query() {
    let cases = [
        (
            "captured: nobody earned experience",
            "top",
            "No one earned guild experience on the 11/29/2026.",
            "Top Members",
        ),
        (
            "captured: no history",
            "history",
            "There is no recent history to display.",
            "Guild History",
        ),
        (
            "captured: unknown player",
            "member",
            "Can't find a player by the name of 'NoSuchPlayer123'",
            "Guild Member",
        ),
    ];
    for (label, command, answer_line, title) in cases {
        let (mut core, now) = ready_core();
        let mut event = slash_with_roles(command, 7, "t1", &[OFFICER_ROLE]);
        if let Event::SlashCommand(slash) = &mut event
            && command == "member"
        {
            slash.arguments = vec!["NoSuchPlayer123".into()];
        }
        core.handle(event, now);
        assert_eq!(
            core.handle(line(answer_line), now),
            [shown(title, answer_line)],
            "{label}"
        );
    }
    let (mut core, now) = ready_core();
    core.handle(slash("quest", 7, "t1"), now);
    assert_eq!(
        core.handle(line("[WATCHDOG ANNOUNCEMENT]"), now),
        [Action::LogUnhandled {
            line: "[WATCHDOG ANNOUNCEMENT]".into(),
            count: 1
        }]
    );
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(10)),
        [Action::EditResponse {
            token: "t1".into(),
            card: answer("Guild Quest", "Hypixel did not answer.", YELLOW)
        }]
    );
}

#[test]
fn queries_run_only_as_slash_commands() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !quest"), now);
    assert!(
        !actions
            .iter()
            .any(|action| *action == Action::SendInGame("g quest".into())),
        "{actions:?}"
    );
    let mut member = slash("member", 7, "t1");
    if let Event::SlashCommand(slash) = &mut member {
        slash.arguments = vec!["Ste ve".into()];
    }
    assert_eq!(
        core.handle(member, now),
        [Action::Respond {
            interaction: interaction("t1"),
            response: Response::PrivateCard(answer(
                "Guild Member",
                "That is not a valid player name.",
                RED
            )),
        }]
    );
}

#[test]
fn chat_during_a_query_takes_its_usual_way() {
    let (mut core, now) = ready_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let mut actions = core.handle(line(INFO[0]), now);
    actions.extend(core.handle(
        line("Officer > [VIP] Steve [Officer]: the secret plan"),
        now,
    ));
    for text in &INFO[1..] {
        actions.extend(core.handle(line(text), now));
    }
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let answer = actions
        .iter()
        .find_map(|action| match action {
            Action::EditResponse { card, .. } => Some(card_text(card).clone()),
            _ => None,
        })
        .expect("the query answers");
    assert!(!answer.contains("secret"), "{answer}");
    assert!(
        actions.iter().any(
            |action| matches!(action, Action::PostChat(post) if post.channel == OFFICER_CHANNEL)
        ),
        "the officer chat line reaches its bridge channel: {actions:?}"
    );
}

#[test]
fn the_online_list_stays_with_online_when_a_query_went_out_after_it() {
    let (mut core, now) = ready_core();
    let later = now + Duration::from_secs(1);
    core.handle(slash("online", 7, "t1"), now);
    core.handle(slash("guildinfo", 7, "t2"), now);
    core.handle(Event::Tick, later);
    let tokens = |actions: Vec<Action>| -> Vec<String> {
        actions
            .into_iter()
            .filter_map(|action| match action {
                Action::EditResponse { token, .. } => Some(token),
                _ => None,
            })
            .collect()
    };
    assert_eq!(tokens(feed_online_list(&mut core, later)), ["t1"]);
    let mut info = Vec::new();
    for text in INFO {
        info.extend(core.handle(line(text), later));
    }
    assert_eq!(tokens(info), ["t2"]);
}

#[test]
fn private_messages_and_party_chat_never_count_as_query_output() {
    let (mut core, now) = ready_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let mut actions = core.handle(line("From [VIP] Mallory: Invalid usage!"), now);
    actions.extend(core.handle(line(INFO[0]), now));
    actions.extend(core.handle(line("Party > [MVP+] Mallory: fake output"), now));
    actions.extend(core.handle(line("From Mallory: ● Mallory ●"), now));
    for text in &INFO[1..] {
        actions.extend(core.handle(line(text), now));
    }
    let answer = actions
        .iter()
        .find_map(|action| match action {
            Action::EditResponse { card, .. } => Some(card_text(card).clone()),
            _ => None,
        })
        .expect("the query answers");
    assert!(answer.contains("TEST Guild Pls Ignore"), "{answer}");
    assert!(!answer.contains("Mallory"), "{answer}");
}

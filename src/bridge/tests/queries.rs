use super::account_leaves::{KICKED, LEFT};
use super::guild_notifications::LEVEL_UP;
use super::invitations::{INVITATION, OFFLINE_INVITATIONS};
use super::join_requests::REQUEST;
use super::members_page::{BRIDGE_ACCOUNT, HYPIXEL_GUILD, fetches};
use super::moderation::officer_slash;
use super::*;

// Captured from Hypixel's /g info in the test guild, one chat line each.
pub(super) const INFO: [&str; 15] = [
    "-----------------------------------------------------",
    "                           Quiet Harbor Lanterns",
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
const LOG: &str = "-----------------------------------------------------\n                            Guild Log (Page 1 of 1) \n\nNov 29 2026 20:02 GMT: TIDEWATERRRRRRRR unmuted the guild chat\nNov 28 2026 20:37 GMT: TIDEWATERRRRRRRR created the guild\n-----------------------------------------------------\n";

fn deferred(ephemeral: bool) -> Action {
    Action::Respond {
        interaction: interaction("t1"),
        response: Response::Deferred { ephemeral },
    }
}

fn shown(title: &str, text: &str) -> Action {
    Action::EditResponse {
        interaction: interaction("t1"),
        card: answer(title, text, GREEN),
    }
}

pub(super) fn info_shown() -> Action {
    shown(
        "Guild Info",
        "```\nQuiet Harbor Lanterns\nCreated: 2026-11-28 20:37 GMT\nMembers: 1/125\nDescription: not set\nMOTD last edited: unknown\nGuild Exp: 0\nGuild Level: 0 (0% to Level 1)\nToday:           0 Guild Experience\nNov 28 2026:   0 Guild Experience\nNov 27 2026:   0 Guild Experience\nNov 26 2026:   0 Guild Experience\nNov 25 2026:   0 Guild Experience\nNov 24 2026:   0 Guild Experience\n```",
    )
}

#[test]
fn guild_info_shows_hypixels_output_and_learns_the_guild_name() {
    let (mut core, now) = settled_core();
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
        [info_shown()],
        "the lines of the output reach nothing else"
    );
    let mut leave = officer_slash("leave", &[], "t2");
    if let Event::SlashCommand(slash) = &mut leave {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    let asked = core.handle(leave, now + Duration::from_secs(1));
    assert!(
        matches!(asked.as_slice(), [Action::Respond { response: Response::PrivateCard(card), .. }] if card_text(card).contains("Quiet Harbor Lanterns")),
        "{asked:?}"
    );
}

#[test]
fn officer_queries_are_private_and_read_one_packet() {
    let (mut core, now) = settled_core();
    let actions = core.handle(slash_with_roles("log", 7, "t1", &[OFFICER_ROLE]), now);
    assert_eq!(actions[0], deferred(true));
    assert_eq!(
        core.handle(line(LOG), now),
        [shown(
            "Guild Log",
            "```\nGuild Log (Page 1 of 1)\nNov 29 2026 20:02 GMT: TIDEWATERRRRRRRR unmuted the guild chat\nNov 28 2026 20:37 GMT: TIDEWATERRRRRRRR created the guild\n```"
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
        let (mut core, now) = settled_core();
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
    let (mut core, now) = settled_core();
    core.handle(slash("quest", 7, "t1"), now);
    assert_eq!(
        core.handle(line("[MVP+] Lanternmoth joined the lobby!"), now),
        [Action::LogUnhandled {
            line: "[MVP+] Lanternmoth joined the lobby!".into(),
            count: 1
        }]
    );
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(10)),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Guild Quest", "Hypixel did not answer.", YELLOW)
        }]
    );
}

// Hypixel glued its frame to a refusal in the captured "You can only demote up to your own
// rank!-----".
#[test]
fn a_one_line_answer_shows_without_the_frame_glued_to_it() {
    let (mut core, now) = settled_core();
    core.handle(slash_with_roles("history", 7, "t1", &[OFFICER_ROLE]), now);
    assert_eq!(
        core.handle(
            line(
                "There is no recent history to display.----------------------------------------------------"
            ),
            now
        ),
        [shown(
            "Guild History",
            "There is no recent history to display."
        )]
    );
}

#[test]
fn queries_run_only_as_slash_commands() {
    let (mut core, now) = settled_core();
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
    let (mut core, now) = settled_core();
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
            |action| matches!(action, Action::Post { post: Post::Chat(post), .. } if post.channel == OFFICER_CHANNEL)
        ),
        "the officer chat line reaches its bridge channel: {actions:?}"
    );
}

#[test]
fn the_online_list_stays_with_online_when_a_query_went_out_after_it() {
    let (mut core, now) = settled_core();
    let later = now + Duration::from_secs(1);
    core.handle(slash("online", 7, "t1"), now);
    core.handle(slash("guildinfo", 7, "t2"), now);
    core.handle(Event::Tick, later);
    let tokens = |actions: Vec<Action>| -> Vec<String> {
        actions
            .into_iter()
            .filter_map(|action| match action {
                Action::EditResponse { interaction, .. } => Some(interaction.token),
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
    let (mut core, now) = settled_core();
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
    assert!(answer.contains("Quiet Harbor Lanterns"), "{answer}");
    assert!(!answer.contains("Mallory"), "{answer}");
}

// Hypixel frames some of its news with dashed lines, as it frames a query's output.
fn between_boundaries(text: &str) -> Event {
    let boundary = "-----------------------------------------------------";
    line(&format!("{boundary}\n{text}\n{boundary}"))
}

// The non-send actions and the sends of a line over the 6 seconds after it, which the sends
// of a guild command in flight can delay.
fn heard(core: &mut Core, event: Event, now: Instant) -> (Vec<Action>, Vec<Action>) {
    let mut actions = core.handle(event, now);
    for second in 1..=6 {
        actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
    }
    actions
        .into_iter()
        .partition(|action| !matches!(action, Action::SendInGame(_)))
}

// Each case makes its line anew, because an event is used up.
type News = fn() -> Event;

// Hypixel never answered the member list of the login, so the standing is not known, and an
// invitation goes to the admins.
fn unknown_standing() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    let now = now + Duration::from_secs(10);
    core.handle(Event::Tick, now);
    (core, now)
}

#[test]
fn news_during_a_query_takes_its_usual_way_and_the_query_still_answers() {
    let cases: [(&str, News); 9] = [
        ("invitation", || line(INVITATION)),
        ("offline invitations", || {
            between_boundaries(OFFLINE_INVITATIONS)
        }),
        ("join request", || line(REQUEST)),
        ("the account's join", you_joined),
        ("the guild's line of the join", || line(ACCOUNT_JOINED)),
        ("the account's leave", || between_boundaries(LEFT)),
        ("the account's kick", || between_boundaries(KICKED)),
        ("guild level-up", || line(LEVEL_UP)),
        ("quest tier", || {
            between_boundaries("GUILD QUEST TIER 2 COMPLETED!")
        }),
    ];
    for (label, news) in cases {
        let (mut alone, now) = unknown_standing();
        let expected = heard(&mut alone, news(), now);
        assert_ne!(expected, (vec![], vec![]), "{label}");
        // The news comes before the output, or between its frames.
        for opened in [false, true] {
            let (mut core, now) = unknown_standing();
            core.handle(slash("guildinfo", 7, "t1"), now);
            let output = if opened { &INFO[1..] } else { &INFO[..] };
            if opened {
                core.handle(line(INFO[0]), now);
            }
            assert_eq!(
                heard(&mut core, news(), now),
                expected,
                "{label}, opened: {opened}"
            );
            let later = now + Duration::from_secs(6);
            let answered: Vec<Action> = output
                .iter()
                .flat_map(|text| core.handle(line(text), later))
                .collect();
            assert_eq!(answered, [info_shown()], "{label}, opened: {opened}");
        }
    }
}

// A query and /online that wait while Hypixel is down answer once their lines waited 15 seconds,
// and their lines never go out.
#[test]
fn queries_that_wait_through_an_outage_answer_that_the_bridge_is_not_connected() {
    let (mut core, now) = settled_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(discord_with_id(1, "one"), now);
    core.handle(slash("guildinfo", 7, "t1"), now);
    core.handle(slash("online", 7, "t2"), now);
    let edits = |actions: Vec<Action>| -> Vec<Action> {
        (actions.into_iter())
            .filter(|action| matches!(action, Action::EditResponse { .. }))
            .collect()
    };
    let mut early = core.handle(Event::Disconnected(Side::Minecraft), now);
    early.extend(core.handle(Event::Tick, at(14)));
    assert_eq!(edits(early), []);
    let not_connected = "The bridge is not connected to Hypixel.";
    assert_eq!(
        edits(core.handle(Event::Tick, at(15))),
        [
            Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Guild Info", not_connected, RED),
            },
            Action::EditResponse {
                interaction: interaction("t2"),
                card: answer("Online Members", not_connected, RED),
            },
        ]
    );
    let back = core.handle(Event::Connected(Side::Minecraft), at(16));
    let sent = sends_over_time(&mut core, back, at(16));
    for line in ["g info", "g online"] {
        assert!(!sent.contains(&Action::SendInGame(line.into())), "{sent:?}");
    }
}

// The guild info read of the overview and a member's /guildinfo send the same line. The query
// that fails after the outage takes its own line from the send queue, so the overview's read
// keeps its place ahead of a later read, which waits for the connection too.
#[test]
fn a_failed_query_leaves_the_same_line_of_another_read_in_its_place() {
    let (mut core, now) = ready_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    feed_online_list(&mut core, now);
    all_permissions(&mut core, now);
    // The bridge reads the member list after this refusal.
    core.handle(line("You must be in a guild to use this command!"), now);
    core.handle(slash("guildinfo", 7, "t1"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    core.handle(Event::Tick, at(15));
    let mut sent = sends(core.handle(Event::Connected(Side::Minecraft), at(16)));
    let online = core.handle(Event::Tick, at(17));
    let online = echoed(&mut core, online, at(17));
    sent.extend(sends(online));
    for second in 18..=30 {
        sent.extend(sends(core.handle(Event::Tick, at(second))));
    }
    let place = |line: &str| {
        sent.iter()
            .rposition(|sent| *sent == Action::SendInGame(line.into()))
    };
    assert!(place("g info") < place("g members"), "{sent:?}");
    assert!(place("g info").is_some(), "{sent:?}");
}

// The output is made up, in the frame of a captured answer.
#[test]
fn a_member_query_shows_the_guild_experience_of_the_last_guild_data_and_reads_none() {
    let output = "-----------------------------------------------------\nSteve\nRank: Member\n-----------------------------------------------------";
    let asks = |core: &mut Core, player: &str, reply: &str, now: Instant| {
        let mut member = slash("member", 7, "t1");
        if let Event::SlashCommand(slash) = &mut member {
            slash.arguments = vec![player.into()];
        }
        let mut actions = core.handle(member, now);
        actions.extend(core.handle(line(reply), now));
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
        actions.pop().expect("the query answers")
    };
    let (mut core, now) = settled_core_with(Kept {
        player_names: super::player_links::directory_knows(&["Steve", "Bob"]),
        ..Kept::default()
    });
    let without = shown("Guild Member", "```\nSteve\nRank: Member\n```");
    assert_eq!(asks(&mut core, "steve", output, now), without);
    let mut week = slash("top", 8, "t2");
    if let Event::SlashCommand(slash) = &mut week {
        slash.arguments = vec!["week".into()];
    }
    core.handle(week, now);
    core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), HYPIXEL_GUILD), now);
    let later = |seconds| now + Duration::from_secs(seconds);
    assert_eq!(
        asks(&mut core, "steve", output, later(20)),
        shown(
            "Guild Member",
            "```\nSteve\nRank: Member\n```\n12,345 guild experience in 7 days\n-# The guild data is from <t:1700000003:R>."
        )
    );
    // The guild data does not list Bob, and Hypixel's refusal shows alone.
    assert_eq!(asks(&mut core, "Bob", output, later(40)), without);
    let refusal = "Can't find a player by the name of 'Steve'";
    assert_eq!(
        asks(&mut core, "Steve", refusal, later(60)),
        shown("Guild Member", refusal)
    );
}

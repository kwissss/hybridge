// The commands that send the name of a mentioned member's player to Hypixel. Another player can have
// the kept name now, so Mojang confirms an old one first.
use super::bans::ban;
use super::boop::BOOPED;
use super::invite_ranks::{linked_officer, listed_core};
use super::invites::{INVITED, banned_refusal, in_channel};
use super::join_requests::JOINED;
use super::members_page::fetches;
use super::mentions::mentions;
use super::moderation::{
    OFFICER, audit, audit_at, deferred_privately, officer_slash, refusal_card, refused_officer,
    result, result_refused, said, slash_interaction,
};
use super::player_links::{MOJANG_STEVE, link};
use super::*;

const UNKNOWN_NAME: &str =
    "Hybridge doesn't know the current name of this player. Type their Minecraft name instead.";

const DAY: Duration = Duration::from_secs(86_400);

// Member 9 is linked to Steve, whose name Mojang gave this long ago, and member 8 has no link.
pub(super) fn linked(age: Duration) -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: "Steve".into(),
            at: wall(0) - age,
        }],
        ..Kept::default()
    }
}

pub(super) fn prefix(content: &str, names: &[(u64, &str)], roles: &[u64]) -> Event {
    let Event::DiscordMessage(mut asked) = mentions(content, names) else {
        unreachable!("a message")
    };
    asked.user = OFFICER;
    asked.roles = (roles.iter())
        .map(|&role| NonZeroU64::new(role).unwrap())
        .collect();
    Event::DiscordMessage(asked)
}

fn steves_name(status: u16, body: &str) -> Event {
    fetched_with_limit(Fetch::UuidOfName("steve".into()), status, body, None)
}

// What each command sends to Hypixel.
fn commands() -> [(Event, String); 4] {
    [
        (
            prefix("!invite <@9>", &[], &[OFFICER_ROLE]),
            format!("g invite {STEVE}"),
        ),
        (
            officer_slash("invite", &["<@9>"], "t1"),
            format!("g invite {STEVE}"),
        ),
        (
            officer_slash("accept", &["<@!9>"], "t1"),
            format!("g accept {STEVE}"),
        ),
        (prefix("!boop <@9>", &[], &[]), "boop Steve".into()),
    ]
}

// The lines of these commands and of the bridge's answers, without the relayed message.
fn sent(core: &mut Core, actions: Vec<Action>, now: Instant) -> Vec<String> {
    (sends_over_time(core, actions, now).into_iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) if !line.starts_with("gc Alice: ") => Some(line),
            _ => None,
        })
        .collect()
}

#[test]
fn a_name_of_the_last_14_days_goes_to_hypixel_without_a_request_to_mojang() {
    for (event, line) in commands() {
        let (mut core, now) = settled_core_with(linked(13 * DAY));
        let actions = core.handle(event, now);
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
        assert_eq!(sent(&mut core, actions, now), [line]);
    }
}

#[test]
fn an_older_name_goes_to_hypixel_once_mojang_confirms_it() {
    for (event, line) in commands() {
        let (mut core, now) = settled_core_with(linked(15 * DAY));
        let actions = core.handle(event, now);
        assert!(
            actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{actions:?}"
        );
        assert_eq!(sent(&mut core, actions, now), [""; 0], "{line}");
        let actions = core.handle(steves_name(200, MOJANG_STEVE), now);
        assert_eq!(sent(&mut core, actions, now), [line]);
    }
}

// Everything that the member or the officer sees, and the lines to the game.
fn refusal(
    (mut core, now): (Core, Instant),
    event: Event,
    answer: Option<Event>,
) -> (String, Vec<String>) {
    let mut actions = core.handle(event, now);
    if let Some(answer) = answer {
        assert!(
            actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{actions:?}"
        );
        actions.extend(core.handle(answer, now));
    }
    (format!("{actions:?}"), sent(&mut core, actions, now))
}

fn assert_refused((shown, lines): (String, Vec<String>), line: &str, label: &str) {
    if line == "boop Steve" {
        assert_eq!(lines, [format!("gc {UNKNOWN_NAME}")], "{label}");
    } else {
        assert!(shown.contains(UNKNOWN_NAME), "{label} {line}: {shown}");
        assert_eq!(lines, [""; 0], "{label} {line}");
    }
}

// Steve is in the member list, so his last seen time stays.
fn core_that_saw_steve(kept: Kept) -> (Core, Instant) {
    ranked_core_with(Kept {
        last_seen: vec![Seen {
            uuid: STEVE,
            at: wall(0),
        }],
        ..kept
    })
}

// A last seen time makes an old name count for a typed name, but it says nothing about who has the
// name now.
#[test]
fn an_older_name_that_mojang_does_not_confirm_sends_nothing() {
    let another_player = || steves_name(200, &format!(r#"{{"id":"{ALEX}","name":"Steve"}}"#));
    let no_answer = || {
        Event::Fetched(Fetched {
            fetch: Fetch::UuidOfName("steve".into()),
            result: Err("timed out".into()),
        })
    };
    let answers: [(&str, &dyn Fn() -> Event); 4] = [
        ("another player", &another_player),
        ("no player", &|| no_player("steve")),
        ("an error", &|| steves_name(503, "")),
        ("no answer", &no_answer),
    ];
    for (label, answer) in answers {
        for seen in [false, true] {
            for (event, line) in commands() {
                let core = if seen {
                    core_that_saw_steve(linked(15 * DAY))
                } else {
                    settled_core_with(linked(15 * DAY))
                };
                assert_refused(refusal(core, event, Some(answer())), &line, label);
            }
        }
    }
}

#[test]
fn a_link_without_a_kept_name_sends_nothing() {
    for (event, line) in commands() {
        let kept = Kept {
            player_names: Vec::new(),
            ..linked(DAY)
        };
        let core = settled_core_with(kept);
        assert_refused(refusal(core, event, None), &line, "no kept name");
    }
}

// Steve's last seen time makes his old name count for a chat line, so the lookup of its author ends
// at once.
#[test]
fn an_answer_from_the_kept_names_does_not_end_the_wait_for_mojang() {
    let (mut core, now) = core_that_saw_steve(linked(15 * DAY));
    let mut actions = core.handle(prefix("!boop <@9>", &[], &[]), now);
    let line = line("Guild > [VIP] Steve [Member]: hello");
    let from_chat = core.handle(line, now);
    assert_eq!(fetches(&from_chat), Vec::<&Fetch>::new());
    actions.extend(from_chat);
    assert_eq!(sent(&mut core, actions, now), [""; 0]);
    let actions = core.handle(steves_name(200, MOJANG_STEVE), now);
    assert_eq!(sent(&mut core, actions, now), ["boop Steve"]);
}

#[test]
fn a_boop_checks_the_gap_again_after_the_wait() {
    let (mut core, now) = settled_core_with(linked(15 * DAY));
    let mut actions = core.handle(mentions("!boop <@9>", &[]), now);
    actions.extend(core.handle(boop::slash_boop("Alex"), now));
    actions.extend(core.handle(steves_name(200, MOJANG_STEVE), now));
    assert_eq!(
        sent(&mut core, actions, now),
        ["boop Alex", "gc This command is on cooldown!",]
    );
}

#[test]
fn a_boop_by_mention_answers_with_the_name() {
    let (mut core, now) = settled_core_with(Kept {
        links: vec![link(9, "Alex")],
        player_names: player_links::directory_knows(&["Alex"]),
        ..Kept::default()
    });
    let actions = core.handle(prefix("!boop <@9>", &[(9, "Zed")], &[]), now);
    assert_eq!(sent(&mut core, actions, now), ["boop Alex"]);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(BOOPED), later);
    assert_eq!(sent(&mut core, actions, later), ["gc Booped Alex."]);
}

#[test]
fn an_invite_by_mention_gives_the_rank_and_answers_with_the_name() {
    let mut kept = linked_officer();
    kept.links.push(link(9, "Steve"));
    let (mut core, now) = listed_core(kept);
    let event = prefix("!invite <@9>! senior member", &[], &[OFFICER_ROLE]);
    let actions = core.handle(event, now);
    assert_eq!(sent(&mut core, actions, now), [format!("g invite {STEVE}")]);
    let actions = core.handle(line(INVITED), now + Duration::from_secs(6));
    assert!(
        actions.contains(&in_channel(said(
            "Hybridge invited **[VIP] Steve**. They have 5 minutes to accept.",
            GREEN
        ))),
        "{actions:?}"
    );
    let joined = now + Duration::from_secs(60);
    let actions = core.handle(line(JOINED), joined);
    assert_eq!(
        sent(&mut core, actions, joined),
        [format!("g setrank {STEVE} Senior Member")]
    );
}

// The entry names the linked player, also after the wait for Mojang.
#[test]
fn the_audit_entry_of_an_officers_command_has_the_name() {
    let invited = "Invited Steve, who has 5m to accept.";
    for (command, shown, done, game, text) in [
        (
            "invite",
            "Hybridge invited **[VIP] Steve**. They have 5 minutes to accept.",
            "Player invited",
            INVITED,
            invited,
        ),
        (
            "accept",
            "Hybridge accepted **[VIP] Steve** into the guild.",
            "Join request accepted",
            JOINED,
            JOINED,
        ),
    ] {
        for age in [DAY, 15 * DAY] {
            let (mut core, now) = settled_core_with(linked(age));
            let mut actions = core.handle(officer_slash(command, &["<@9>"], "t1"), now);
            if age > DAY {
                actions.extend(core.handle(steves_name(200, MOJANG_STEVE), now));
            }
            assert_eq!(actions[0], deferred_privately("t1"));
            assert_eq!(
                core.handle(line(game), now)[..2],
                [
                    result(slash_interaction("t1"), shown, GREEN),
                    entry_at(
                        done,
                        text,
                        GREEN,
                        Some(STEVE),
                        &[("Player", "Steve"), ("By", "<@7>")],
                        3
                    ),
                ],
                "{command}"
            );
        }
    }
}

#[test]
fn an_unconfirmed_name_gets_an_audit_entry_with_the_mention() {
    let (mut core, now) = settled_core_with(linked(15 * DAY));
    core.handle(officer_slash("invite", &["<@9>"], "t1"), now);
    assert_eq!(
        core.handle(no_player("steve"), now),
        [
            result_refused(slash_interaction("t1"), UNKNOWN_NAME),
            audit_at("Invite", "/invite <@9>", UNKNOWN_NAME, RED, 3),
        ]
    );
}

// The bans go by UUID, also when another player has the name in the kept names.
#[test]
fn an_invite_by_mention_checks_the_bans() {
    let mut kept = Kept {
        bans: vec![ban("griefing", None)],
        ..linked(DAY)
    };
    kept.player_names.push(PlayerName {
        uuid: ALEX,
        name: "Steve".into(),
        at: wall(1),
    });
    let (mut core, now) = settled_core_with(kept);
    let actions = core.handle(officer_slash("invite", &["<@9>"], "t1"), now);
    assert_eq!(actions[0], banned_refusal("without an end"));
    assert_eq!(sent(&mut core, actions, now), [""; 0]);
}

#[test]
fn an_officers_command_with_a_mention_of_a_member_without_a_link_says_so() {
    let text = |who: &str| {
        format!("{who} has no linked Minecraft account. Type their Minecraft name instead.")
    };
    for (command, title) in [("invite", "Invite"), ("accept", "Accept")] {
        // Without a guild, /accept has no request to accept.
        let (mut core, now) = settled_core_with(linked(DAY));
        assert_eq!(
            core.handle(officer_slash(command, &["<@8>"], "t1"), now),
            [
                refused_officer(&text("<@8>")),
                audit_at(title, &format!("/{command} <@8>"), &text("<@8>"), RED, 3),
            ]
        );
    }
    for (names, who) in [
        (vec![(8, "Zed_")], "Zed\\_"),
        (vec![], "This Discord member"),
    ] {
        let (mut core, now) = ready_core_with(linked(DAY));
        assert_eq!(
            core.handle(prefix("!invite <@8> Member", &names, &[OFFICER_ROLE]), now),
            [
                in_channel(refusal_card(&text(who))),
                audit("Invite", "/invite <@8> Member", &text(who), RED),
            ]
        );
    }
}

#[test]
fn a_member_who_may_not_invite_hears_that_first() {
    let (mut core, now) = ready_core_with(linked(DAY));
    let text = "Only officers can use /invite.";
    assert_eq!(
        core.handle(prefix("!invite <@8>", &[(8, "Zed")], &[]), now),
        [
            in_channel(refusal_card(text)),
            audit("Invite", "/invite \\<\\@8>", text, RED),
        ]
    );
}

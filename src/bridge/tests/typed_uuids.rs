// Staff can type the UUID of a player in place of the name.
use super::approvals::waits;
use super::bans::{ban, officer, open_page, press_interaction};
use super::escaped_officer_names::admin_slash;
use super::members_page::fetches;
use super::mentioned_names::prefix;
use super::moderation::{
    MUTED, audit_at, deferred_privately, officer_slash, press, result, result_refused, said,
    slash_interaction, submit, title,
};
use super::player_links::{MOJANG_STEVE, directory_knows, uuid_for};
use super::*;

const STEVES_UUID: &str = "8667ba71b85a4004af54457a9734eed7";
const WITH_DASHES: &str = "8667ba71-b85a-4004-af54-457a9734eed7";
const IN_CAPITALS: &str = "8667BA71-B85A-4004-AF54-457A9734EED7";
const NO_PLAYER: &str = "No player has this UUID.";
const NO_ANSWER: &str = "The Mojang API is not available. Try again later.";

// The directory does not know Steve.
fn without_steve() -> Kept {
    let mut kept = ranked_kept();
    kept.player_names.remove(0);
    kept
}

// Steve is a Member, or outside the guild for an invite.
fn core_for(line: &str, kept: Kept) -> (Core, Instant) {
    if line.starts_with("g invite") {
        settled_core_with(kept)
    } else {
        ranked_core_with(kept)
    }
}

fn mojang(status: u16) -> Event {
    let body = if status == 200 { MOJANG_STEVE } else { "" };
    fetched_with_limit(Fetch::NameOfUuid(STEVE), status, body, None)
}

// Each command with the player, and its line to Hypixel.
fn commands(player: &str) -> [(Event, String); 9] {
    let slash = |command: &str, second: &[&str]| {
        let arguments = [&[player], second].concat();
        admin_slash(command, &arguments, "t1")
    };
    let line = |line: &str| line.replace("Steve", STEVES_UUID);
    [
        (
            slash("setrank", &["Officer"]),
            line("g setrank Steve Officer"),
        ),
        (slash("promote", &[]), line("g promote Steve")),
        (slash("demote", &[]), line("g demote Steve")),
        (slash("kick", &["spam"]), line("g kick Steve spam")),
        (slash("mute", &["1h"]), line("g mute Steve 1h")),
        (slash("unmute", &[]), line("g unmute Steve")),
        (slash("invite", &[]), line("g invite Steve")),
        (slash("accept", &[]), line("g accept Steve")),
        (
            prefix(&format!("!invite {player}"), &[], &[OFFICER_ROLE]),
            line("g invite Steve"),
        ),
    ]
}

// The lines that name the player, once the officer confirmed a kick with the name.
fn lines(core: &mut Core, mut actions: Vec<Action>, now: Instant) -> Vec<Action> {
    actions.extend(core.handle(press("confirm:600", "b1"), now));
    actions.extend(core.handle(submit("Steve"), now));
    (sends_over_time(core, actions, now).into_iter())
        .filter(|line| matches!(line, Action::SendInGame(line) if line.contains(STEVES_UUID)))
        .collect()
}

// Mojang gave Steve's name 15 days ago, and no request asks about it.
#[test]
fn a_typed_uuid_in_any_form_takes_the_name_that_the_directory_has() {
    for player in [
        STEVES_UUID,
        WITH_DASHES,
        IN_CAPITALS,
        "8667BA71B85A4004AF54457A9734EED7",
    ] {
        for (event, line) in commands(player) {
            let mut kept = ranked_kept();
            kept.player_names[0].at -= Duration::from_secs(15 * 86_400);
            kept.last_seen = vec![Seen {
                uuid: STEVE,
                at: wall(0),
            }];
            let (mut core, now) = core_for(&line, kept);
            let actions = core.handle(event, now);
            assert_eq!(fetches(&actions), Vec::<&Fetch>::new(), "{player} {line}");
            assert_eq!(
                lines(&mut core, actions, now),
                [Action::SendInGame(line)],
                "{player}"
            );
        }
    }
}

#[test]
fn a_typed_uuid_without_a_known_name_asks_mojang_once_and_goes_on_with_the_answer() {
    for (event, line) in commands(WITH_DASHES) {
        let (mut core, now) = core_for(&line, without_steve());
        let actions = core.handle(event, now);
        assert_eq!(fetches(&actions), [&Fetch::NameOfUuid(STEVE)], "{line}");
        assert_eq!(sends(actions), [], "{line}");
        let actions = core.handle(mojang(200), now);
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new(), "{line}");
        assert_eq!(lines(&mut core, actions, now), [Action::SendInGame(line)]);
    }
}

#[test]
fn a_typed_uuid_that_mojang_does_not_name_runs_no_command() {
    let commands: [(&str, &[&str]); 9] = [
        ("setrank", &["Officer"]),
        ("promote", &[]),
        ("demote", &[]),
        ("kick", &["*spam*"]),
        ("mute", &["1h"]),
        ("unmute", &[]),
        ("invite", &[]),
        ("accept", &[]),
        ("ban", &["*spam*", ""]),
    ];
    for (command, second) in commands {
        for (status, text) in [(404, NO_PLAYER), (503, NO_ANSWER)] {
            let (mut core, now) = ranked_core_with(without_steve());
            let arguments = [&[IN_CAPITALS], second].concat();
            assert_eq!(
                core.handle(officer_slash(command, &arguments, "t1"), now),
                [
                    deferred_privately("t1"),
                    Action::Fetch(Fetch::NameOfUuid(STEVE)),
                ],
                "{command}"
            );
            // The reason shows its markdown as typed.
            let written = format!("/{command} {}", arguments.join(" ")).replace('*', "\\*");
            assert_eq!(
                core.handle(mojang(status), now),
                [
                    result_refused(slash_interaction("t1"), text),
                    audit_at(&title(command), &written, text, RED, 3),
                ],
                "{command} {status}"
            );
        }
    }
}

#[test]
fn the_answer_and_the_audit_entry_have_the_name() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("mute", &[STEVES_UUID, "1h"], "t1"), now);
    let actions = without_saves(core.handle(line(MUTED), now));
    let facts = [
        ("Player", "Steve"),
        ("By", "<@7>"),
        ("Until", "<t:1700003603:f>"),
    ];
    assert_eq!(
        actions[..2],
        [
            result(
                slash_interaction("t1"),
                "Hybridge muted **[VIP] Steve** for 1 hour.",
                RED
            ),
            entry_at("Member muted", MUTED, GREEN, Some(STEVE), &facts, 3),
        ]
    );
}

#[test]
fn the_approval_request_has_the_name() {
    let asks = settings().with_demote_approval(true);
    let (mut core, now) = ready_core_with((asks, ranked_kept()));
    read_ranks(&mut core, now);
    let actions = untagged(core.handle(officer_slash("demote", &[IN_CAPITALS], "t1"), now));
    let request = waits(600, "Demote", "/demote Steve");
    assert!(actions.contains(&request), "{actions:?}");
}

// The directory knows a player with the name of the word.
#[test]
fn only_the_word_everyone_means_the_whole_guild_chat() {
    let uuid = uuid_for("everyone").to_string();
    for (player, line) in [
        ("everyone", "g mute everyone 1h".to_string()),
        ("Everyone", "g mute Everyone 1h".to_string()),
        (&uuid, format!("g mute {uuid} 1h")),
    ] {
        let mut kept = ranked_kept();
        kept.player_names.extend(directory_knows(&["everyone"]));
        let (mut core, now) = ranked_core_with(kept);
        let actions = core.handle(admin_slash("mute", &[player, "1h"], "t1"), now);
        assert_eq!(sends(actions), [Action::SendInGame(line)], "{player}");
    }
}

#[test]
fn a_member_without_the_officer_role_causes_no_request_with_a_uuid() {
    let (mut core, now) = ranked_core_with(without_steve());
    let asked = prefix(&format!("!invite {STEVES_UUID}"), &[], &[]);
    let actions = core.handle(asked, now);
    assert_eq!(fetches(&actions), Vec::<&Fetch>::new());
    for command in ["invite", "kick", "ban", "unban"] {
        let mut slash = officer_slash(command, &[STEVES_UUID, "spam", ""], "t1");
        if let Event::SlashCommand(slash) = &mut slash {
            slash.roles.clear();
        }
        let actions = core.handle(slash, now);
        assert_eq!(fetches(&actions), Vec::<&Fetch>::new(), "{command}");
    }
}

#[test]
fn a_ban_takes_a_uuid_from_the_command_and_from_the_bans_page() {
    let on_page = |player: &str| officer("bans:save", &[player, "spam", ""], "f1");
    let as_command = |player: &str| officer_slash("ban", &[player, "spam", ""], "t1");
    for named in [true, false] {
        for (label, event, interaction) in [
            ("command", as_command(IN_CAPITALS), slash_interaction("t1")),
            ("page", on_page(STEVES_UUID), press_interaction("f1")),
        ] {
            let kept = if named {
                ranked_kept()
            } else {
                without_steve()
            };
            let (mut core, now) = settled_core_with(kept);
            open_page(&mut core, now);
            let mut actions = core.handle(event, now);
            if !named {
                assert_eq!(
                    actions,
                    [
                        Action::Respond {
                            interaction,
                            response: Response::Deferred { ephemeral: true },
                        },
                        Action::Fetch(Fetch::NameOfUuid(STEVE)),
                    ],
                    "{label}"
                );
                actions = core.handle(mojang(200), now);
            }
            let answered = format!("{actions:?}").contains("Hybridge banned **Steve**");
            assert!(answered, "{label} {named}: {actions:?}");
            let bans = Action::Save(Part::Bans(vec![Ban {
                at: wall(3),
                ..ban("spam", None)
            }]));
            assert!(actions.contains(&bans), "{label} {named}: {actions:?}");
        }
    }
}

#[test]
fn a_ban_by_uuid_that_is_refused_after_the_wait_says_why() {
    let (mut core, now) = settled_core_with(without_steve());
    let arguments = [STEVES_UUID, "spam", "30x"];
    core.handle(officer_slash("ban", &arguments, "t1"), now);
    let text =
        "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month.";
    assert!(
        core.handle(mojang(200), now)
            .contains(&result_refused(slash_interaction("t1"), text))
    );
}

#[test]
fn unban_takes_a_uuid() {
    let lifted = "Hybridge lifted the ban of **Steve**.";
    for (known, status, text, color) in [
        (true, 200, lifted, GREEN),
        (false, 200, lifted, GREEN),
        (false, 404, NO_PLAYER, RED),
        (false, 503, NO_ANSWER, RED),
    ] {
        let kept = Kept {
            bans: vec![ban("spam", None)],
            ..if known {
                ranked_kept()
            } else {
                without_steve()
            }
        };
        let (mut core, now) = settled_core_with(kept);
        let mut actions = core.handle(officer_slash("unban", &[WITH_DASHES], "t1"), now);
        if known {
            let answer = Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(said(text, color)),
            };
            assert_eq!(actions[0], answer);
        } else {
            assert_eq!(
                actions,
                [
                    deferred_privately("t1"),
                    Action::Fetch(Fetch::NameOfUuid(STEVE)),
                ]
            );
            actions = core.handle(mojang(status), now);
            let answer = match color {
                GREEN => result(slash_interaction("t1"), text, GREEN),
                _ => result_refused(slash_interaction("t1"), text),
            };
            assert!(actions.contains(&answer), "{status}: {actions:?}");
        }
        let saved = Action::Save(Part::Bans(vec![]));
        assert_eq!(actions.contains(&saved), color == GREEN, "{status}");
    }
}

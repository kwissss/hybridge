use super::moderation::{HIGHER_RANK, MUTED, officer_slash, result, slash_interaction, title};
use super::rank_limits::slash_as;
use super::*;

const NO_ANSWER: &str = "Hypixel did not answer.";

// Hypixel holds an admin to the bridge account's rank, so its refusals come back.
const ADMIN: &[u64] = &[ADMIN_ROLE];

#[test]
fn a_refusal_comes_back_to_the_officer_and_the_audit() {
    let (mut core, now) = settled_core();
    core.handle(slash_as("mute", &["Boss", "1h"], ADMIN), now);
    assert_eq!(
        without_ends(core.handle(line(HIGHER_RANK), now)),
        [
            result(slash_interaction("t1"), "Mute", HIGHER_RANK, RED),
            entry_at(
                "Mute",
                HIGHER_RANK,
                RED,
                None,
                &[("Player", "Boss"), ("By", "<@7>")],
                3
            ),
        ]
    );
}

// Hypixel glued its divider to the end of a refusal in the captured "…rank!-----".
#[test]
fn a_refusal_with_a_glued_divider_comes_back_without_it() {
    let (mut core, now) = settled_core();
    core.handle(slash_as("mute", &["Boss", "1h"], ADMIN), now);
    let glued = format!("{HIGHER_RANK}----------------------------------------------------");
    assert_eq!(
        core.handle(line(&glued), now)[0],
        result(slash_interaction("t1"), "Mute", HIGHER_RANK, RED)
    );
}

#[test]
fn a_late_refusal_answers_the_command_sent_before_a_query() {
    let (mut core, now) = settled_core();
    let later = now + Duration::from_secs(1);
    core.handle(slash_as("mute", &["Boss", "1h"], ADMIN), now);
    core.handle(slash("guildinfo", 7, "t2"), now);
    assert!(
        core.handle(Event::Tick, later)
            .contains(&Action::SendInGame("g info".into()))
    );
    assert_eq!(
        without_ends(core.handle(line(HIGHER_RANK), later)),
        [
            result(slash_interaction("t1"), "Mute", HIGHER_RANK, RED),
            entry_at(
                "Mute",
                HIGHER_RANK,
                RED,
                None,
                &[("Player", "Boss"), ("By", "<@7>")],
                4
            ),
        ]
    );
}

#[test]
fn only_a_reply_about_the_player_answers() {
    let (mut core, now) = ready_core();
    core.handle(slash_as("mute", &["Steve", "1h"], ADMIN), now);
    let cases = [
        "[MVP+] KRISTIAAAAAAAAAN has muted [VIP] Alex for 1h",
        "[MVP++] Boss has muted [VIP] Steve for 1h",
        "Guild > [VIP] Alex [Member]: You cannot kick this player!",
    ];
    for text in cases {
        let actions = core.handle(line(text), now);
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::Audit { .. })),
            "{text}"
        );
    }
    assert!(
        core.handle(line(MUTED), now)
            .iter()
            .any(|action| matches!(action, Action::Audit { .. }))
    );
}

#[test]
fn hypixel_has_ten_seconds_after_the_send() {
    let (mut core, now) = ready_core();
    // A Discord message goes out first, so both commands wait in the send queue.
    core.handle(discord("Bob", "hi"), now);
    core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    core.handle(officer_slash("unmute", &["Alex"], "t2"), now);
    core.handle(Event::Tick, now + Duration::from_secs(1));
    core.handle(Event::Tick, now + Duration::from_secs(2));
    assert_eq!(
        without_ends(core.handle(Event::Tick, now + Duration::from_secs(11))),
        [
            result(
                slash_interaction("t1"),
                "Unmute",
                "Hypixel did not answer.",
                YELLOW
            ),
            entry_at(
                "Unmute",
                NO_ANSWER,
                YELLOW,
                None,
                &[("Player", "Steve"), ("By", "<@7>")],
                13
            ),
        ]
    );
    assert_eq!(
        without_ends(core.handle(Event::Tick, now + Duration::from_secs(12))),
        [
            result(
                slash_interaction("t2"),
                "Unmute",
                "Hypixel did not answer.",
                YELLOW
            ),
            entry_at(
                "Unmute",
                NO_ANSWER,
                YELLOW,
                None,
                &[("Player", "Alex"), ("By", "<@7>")],
                14
            ),
        ]
    );
}

#[test]
fn hypixels_refusals_come_back_to_the_officer() {
    let dashes = "-----------------------------------------------------";
    let cases = [
        (
            "captured: mute yourself",
            "mute",
            vec!["KRISTIAAAAAAAAAN", "1h"],
            "You cannot mute yourself from the guild!",
        ),
        (
            "captured: unknown player",
            "unmute",
            vec!["NoSuchPlayer123"],
            "Can't find a player by the name of 'NoSuchPlayer123'",
        ),
        // The bridge's member list is older than Hypixel's ranks.
        (
            "rank limit on a demotion",
            "demote",
            vec!["Steve"],
            "You can only demote up to your own rank!",
        ),
        (
            "rank already held",
            "setrank",
            vec!["Steve", "Member"],
            "They already have that rank!",
        ),
        (
            "captured: own rank, with the dashes glued on",
            "setrank",
            vec!["Steve", "Member"],
            "You can only demote up to your own rank!----------------------------------------------------",
        ),
    ];
    for (label, command, arguments, refusal) in cases {
        let (mut core, now) = ranked_core_with(ranked_kept());
        core.handle(slash_as(command, &arguments, ADMIN), now);
        // Hypixel frames most refusals with dashed lines, each its own chat line.
        assert_eq!(core.handle(line(dashes), now), [], "{label}");
        let actions = core.handle(line(refusal), now);
        assert_eq!(
            actions.first(),
            Some(&Action::EditResponse {
                interaction: slash_interaction("t1"),
                card: answer(&title(command), refusal.trim_end_matches('-'), RED)
            }),
            "{label}"
        );
    }
}

#[test]
fn a_line_that_rejects_any_send_also_rejects_the_command() {
    let (mut core, now) = settled_core();
    core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    let rejection = "You are sending commands too fast!";
    assert_eq!(
        core.handle(line(rejection), now)[..2],
        [
            result(slash_interaction("t1"), "Unmute", rejection, RED),
            entry_at(
                "Unmute",
                rejection,
                RED,
                None,
                &[("Player", "Steve"), ("By", "<@7>")],
                3
            ),
        ]
    );
}

// /boo, the Halloween version of /boop.
use super::boop::{BOOPED, slash_boop};
use super::boop_refusals::{COOLDOWN, HYPIXEL_MUTE};
use super::mentioned_names::{linked, prefix};
use super::worst_name_rows::known;
use super::worst_names::{Asked, Row, types};
use super::*;

// Inferred from Hypixel's answer to /boop, because /boo works only in the Halloween season.
const BOOED: &str = "To [VIP] Alex: Boo!";
// Captured on 2027-01-01.
const OFF_SEASON: &str = "You can only do this during Halloween!";

const STEVE_BOOS: &str = "Guild > [VIP] Steve [Member]: !boo alex";

// A slash command of another member each time, so no member's own cooldown applies.
fn asks(command: &str, member: u64, player: &str) -> Event {
    let mut event = slash(command, member, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

fn sent(line: &str) -> Action {
    Action::SendInGame(line.into())
}

fn refused(title: &str) -> Action {
    reply("t1", answer(title, COOLDOWN, RED), false)
}

#[test]
fn a_boo_answers_in_the_game_with_the_word_of_a_boo() {
    for (label, answer, expected) in [
        ("inferred: booed", BOOED, "Booed Alex."),
        ("captured: off season", OFF_SEASON, OFF_SEASON),
        ("captured: cooldown", COOLDOWN, COOLDOWN),
        (
            "offline",
            "That player is not online!",
            "alex is not online. Boo them when they are.",
        ),
        (
            "unknown",
            "Can't find a player by the name of 'alex'",
            "No player is named alex. Check the spelling.",
        ),
        (
            "no messages",
            "You cannot message this player.",
            "alex takes no messages, so a boo cannot reach them.",
        ),
        (
            "repeat",
            REPEAT,
            "Hypixel refuses two boos in a row. Try again in a few minutes.",
        ),
        (
            "muted",
            HYPIXEL_MUTE,
            "The bridge account is muted, so it can't boo anyone right now.",
        ),
    ] {
        let (mut core, now) = settled_core_with(knows_steve());
        let actions = core.handle(line(STEVE_BOOS), now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [sent("boo alex")],
            "{label}"
        );
        let later = now + Duration::from_secs(1);
        let actions = core.handle(line(answer), later);
        if label == "muted" {
            let shown = format!("{actions:?}");
            assert!(shown.contains(expected), "{shown}");
        } else {
            let sent = sends_over_time(&mut core, actions, later);
            assert_eq!(sent, [gc(expected)], "{label}");
        }
    }
}

#[test]
fn a_boo_from_discord_goes_out_once_and_edits_the_answer() {
    for (shown, text, color) in [(BOOED, "Booed Alex.", GREEN), (OFF_SEASON, OFF_SEASON, RED)] {
        let (mut core, now) = settled_core();
        assert_eq!(
            core.handle(asks("boo", 7, "alex"), now),
            [
                Action::Respond {
                    interaction: interaction("t1"),
                    response: Response::Deferred { ephemeral: false },
                },
                sent("boo alex"),
            ]
        );
        assert_eq!(
            core.handle(line(shown), now + Duration::from_secs(1)),
            [Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Boo", text, color),
            }]
        );
    }
}

#[test]
fn a_boo_without_a_player_shows_an_example() {
    let (mut core, now) = settled_core();
    let actions = core.handle(discord("Alice", "!boo"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !boo"),
            gc("Name a player, for example !boo PolarBlunk."),
        ]
    );
}

#[test]
fn a_boo_takes_a_tag_in_place_of_the_name() {
    let (mut core, now) = settled_core_with(linked(Duration::ZERO));
    let actions = core.handle(prefix("!boo <@9>", &[], &[]), now);
    let lines = sends_over_time(&mut core, actions, now);
    assert_eq!(lines, [gc("Alice: !boo @unknown"), sent("boo Steve")]);
}

// A boop that waits takes no line about the season, which Hypixel sends for a boo only.
#[test]
fn the_line_about_the_season_answers_nothing_while_no_boo_waits() {
    let unhandled = || Action::LogUnhandled {
        line: OFF_SEASON.into(),
        count: 1,
    };
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    assert_eq!(core.handle(line(OFF_SEASON), now), [unhandled()]);
    let (mut core, _) = settled_core();
    core.handle(slash_boop("alex"), now);
    assert_eq!(core.handle(line(OFF_SEASON), at(100)), [unhandled()]);
    assert_eq!(
        core.handle(line(BOOPED), at(200)),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Boop", "Booped Alex.", GREEN),
        }]
    );
}

#[test]
fn a_boop_and_a_boo_keep_5_seconds_between_them() {
    for (first, shown, second, title) in [
        ("boop", BOOPED, "boo", "Boo"),
        ("boo", BOOED, "boop", "Boop"),
    ] {
        let (mut core, now) = settled_core();
        let at = |ms| now + Duration::from_millis(ms);
        core.handle(asks(first, 7, "alex"), now);
        core.handle(line(shown), at(100));
        assert_eq!(
            core.handle(asks(second, 8, "bob"), at(4_999)),
            [refused(title)]
        );
        let actions = core.handle(asks(second, 9, "bob"), at(5_000));
        assert!(
            actions.contains(&sent(&format!("{second} bob"))),
            "{actions:?}"
        );
    }
}

// The first one still waits for its turn, so no time of a send exists yet.
#[test]
fn a_boo_that_waits_to_go_out_refuses_a_boop() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(asks("boo", 7, "alex"), now);
    assert_eq!(core.handle(asks("boop", 8, "bob"), now), [refused("Boop")]);
}

fn boo(player: &str) -> Asked {
    let (core, now) = settled_core_with(known(player));
    let booed = line(&format!("To [MVP+] {player}: Boo!"));
    let question = types(player, &format!("!boo {player}"));
    (core, now, vec![question, booed])
}

pub(super) const BOO_ROWS: &[Row] = &[("boo", boo, &["Booed {player}."])];

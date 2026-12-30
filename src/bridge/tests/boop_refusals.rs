// Hypixel's cooldown of /boop and its refusal of a repeated private message.
use super::boop::{BOOPED, slash_boop};
use super::moderation::{officer_slash, slash_interaction};
use super::*;

// Captured on 2026-12-25.
const COOLDOWN: &str = "This command is on cooldown!";
const TOO_SOON: &str = "Someone was booped a moment ago. Try again in a few seconds.";
const REPEATED_BOOP: &str = "Hypixel refuses two boops in a row. Try again in a few minutes.";

const STEVE_BOOPS: &str = "Guild > [VIP] Steve [Member]: !boop alex";

fn boop(player: &str) -> Action {
    Action::SendInGame(format!("boop {player}"))
}

fn edited(text: &str) -> Action {
    Action::EditResponse {
        interaction: interaction("t1"),
        card: answer("Boop", text, RED),
    }
}

// The repeat line is captured for guild chat only. That Hypixel answers a repeated boop with it
// is inferred.
const REFUSALS: [(&str, &str, &str); 2] = [
    ("captured: cooldown", COOLDOWN, TOO_SOON),
    ("repeat", REPEAT, REPEATED_BOOP),
];

#[test]
fn a_refused_boop_answers_at_once_in_the_game_and_only_once() {
    for (label, refusal, text) in REFUSALS {
        let (mut core, now) = settled_core_with(knows_steve());
        let at = |ms| now + Duration::from_millis(ms);
        assert_eq!(
            sends(core.handle(line(STEVE_BOOPS), now)),
            [boop("alex")],
            "{label}"
        );
        core.handle(line(refusal), at(100));
        assert_eq!(
            sends(core.handle(Event::Tick, at(500))),
            [gc(text)],
            "{label}"
        );
        core.handle(echo(text), at(600));
        for second in 1..=15 {
            let actions = core.handle(Event::Tick, at(second * 1000));
            assert_eq!(sends(actions), [], "{label}, {second} seconds");
        }
    }
}

#[test]
fn a_refused_boop_answers_the_slash_command_at_once_and_only_once() {
    for (label, refusal, text) in REFUSALS {
        let (mut core, now) = settled_core();
        let at = |ms| now + Duration::from_millis(ms);
        core.handle(slash_boop("alex"), now);
        assert_eq!(
            core.handle(line(refusal), at(100)),
            [edited(text)],
            "{label}"
        );
        for second in 1..=15 {
            let actions = core.handle(Event::Tick, at(second * 1000));
            assert_eq!(actions, [], "{label}, {second} seconds");
        }
    }
}

fn run(core: &mut Core, now: Instant, steps: Vec<(Event, u64, Vec<Action>)>) {
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        let at = now + Duration::from_millis(ms);
        assert_eq!(core.handle(event, at), expected, "step {step}");
    }
}

fn deferred() -> Action {
    Action::Respond {
        interaction: interaction("t1"),
        response: Response::Deferred { ephemeral: false },
    }
}

// Hypixel answers in order, so the refusal is the boop's although the message went out after it.
#[test]
fn a_repeat_refusal_of_a_boop_leaves_the_message_after_it() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (slash_boop("alex"), 0, vec![deferred(), boop("alex")]),
        (discord_with_id(1, "hi"), 500, vec![gc("Alice: hi")]),
        (line(REPEAT), 600, vec![edited(REPEATED_BOOP)]),
        (
            echo("Alice: hi"),
            700,
            vec![Action::RelayedToGame(Chat::Guild)],
        ),
        (Event::Tick, 1000, vec![]),
        (Event::Tick, 11_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// The answer to a boop comes within the answer wait of 4 seconds or not at all.
#[test]
fn a_repeat_refusal_of_a_message_leaves_the_boop_before_it() {
    let (mut core, now) = settled_core();
    let booped = Action::EditResponse {
        interaction: interaction("t1"),
        card: answer("Boop", "Booped Alex.", GREEN),
    };
    let steps = vec![
        (slash_boop("alex"), 0, vec![deferred(), boop("alex")]),
        (discord_with_id(1, "hi"), 4000, vec![gc("Alice: hi")]),
        (line(REPEAT), 4100, vec![]),
        (Event::Tick, 4500, vec![gc("Alice: hi ...")]),
        (line(BOOPED), 4600, vec![booped]),
    ];
    run(&mut core, now, steps);
}

// Hypixel calls only a message a repeat, never a guild command.
#[test]
fn a_repeat_refusal_of_a_boop_leaves_the_guild_command_before_it() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(officer_slash("unmute", &["Steve"], "t2"), now);
    core.handle(slash_boop("alex"), at(500));
    assert_eq!(core.handle(line(REPEAT), at(600)), [edited(REPEATED_BOOP)]);
    let unmuted = core.handle(
        line("[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve"),
        at(700),
    );
    assert!(
        unmuted.iter().any(|action| matches!(
            action,
            Action::EditResponse { interaction, card }
                if *interaction == slash_interaction("t2") && card.color == Some(GREEN)
        )),
        "{unmuted:?}"
    );
}

// A slash command of another member each time, so no member's own cooldown applies.
fn member_boops(member: u64, player: &str) -> Event {
    let mut event = slash("boop", member, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

fn refused() -> Action {
    reply("t1", answer("Boop", TOO_SOON, RED), false)
}

#[test]
fn a_boop_of_another_member_within_5_seconds_answers_at_once_and_does_not_go_out() {
    for player in ["alex", "bob"] {
        for ms in [500, 4999] {
            let label = format!("{player} after {ms} ms");
            let (mut core, now) = settled_core_with(knows_steve());
            let at = now + Duration::from_millis(ms);
            core.handle(slash_boop("alex"), now);
            core.handle(line(BOOPED), now);
            assert_eq!(
                core.handle(member_boops(8, player), at),
                [refused()],
                "{label}, slash command"
            );
            let said = format!("Guild > [VIP] Steve [Member]: !boop {player}");
            assert_eq!(
                sends(core.handle(line(&said), at)),
                [gc(TOO_SOON)],
                "{label}, in the game"
            );
        }
    }
}

#[test]
fn a_boop_of_another_member_after_5_seconds_goes_out() {
    let (mut core, now) = settled_core();
    core.handle(slash_boop("alex"), now);
    core.handle(line(BOOPED), now);
    assert_eq!(
        core.handle(member_boops(8, "bob"), now + Duration::from_secs(5)),
        [deferred(), boop("bob")]
    );
}

// Hypixel starts its cooldown when the boop reaches it, not when the member asks.
#[test]
fn the_5_seconds_count_from_when_the_boop_goes_out() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (discord_with_id(1, "hi"), 0, vec![gc("Alice: hi")]),
        (member_boops(7, "alex"), 10, vec![deferred()]),
        (member_boops(8, "bob"), 20, vec![refused()]),
        (
            echo("Alice: hi"),
            2000,
            vec![Action::RelayedToGame(Chat::Guild), boop("alex")],
        ),
        (member_boops(9, "bob"), 6999, vec![refused()]),
        (member_boops(10, "bob"), 7000, vec![deferred(), boop("bob")]),
    ];
    run(&mut core, now, steps);
}

// Reported by a player on 2026-12-29, with another mute ID.
const HYPIXEL_MUTE: &str = "-----------------------------------------------------\n\
    You are currently muted for a Major Chat Infraction.\n\
    Your mute will expire in 1d 4h 52m 27s\n\n\
    Find out more here: www.hypixel.net/mutes\n\
    Mute ID: #12345678\n\
    -----------------------------------------------------";
const ACCOUNT_MUTED: &str = "The bridge account is muted, so it can't boop anyone right now.";

#[test]
fn a_hypixel_mute_answers_the_slash_command_at_once_and_still_alerts() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(slash_boop("alex"), now);
    assert_eq!(
        core.handle(line(HYPIXEL_MUTE), at(100)),
        [
            edited(ACCOUNT_MUTED),
            alert(
                AlertKind::Muted,
                "The bridge account is muted, so Discord messages don't reach the game. Hypixel says: You are currently muted for a Major Chat Infraction.\nYour mute will expire in 1d 4h 52m 27s\nFind out more here: www.hypixel.net/mutes\nMute ID: #12345678",
                RED,
            ),
            Action::SetAccountState(AccountState::Muted),
        ]
    );
    for second in 1..=15 {
        let actions = core.handle(Event::Tick, at(second * 1000));
        assert_eq!(actions, [], "{second} seconds");
    }
}

fn muted_answer_post() -> Action {
    line_card_to(
        GUILD_CHANNEL,
        said_card("TIDEWATERRRRRRRR", GRAY, &[ACCOUNT_MUTED]),
    )
}

#[test]
fn a_boop_from_the_guild_channel_answers_on_discord_while_the_account_is_muted() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(discord("Alice", "!boop alex"), now);
    let refused = core.handle(line(HYPIXEL_MUTE), at(100));
    assert!(
        refused.contains(&Action::SetAccountState(AccountState::Muted)),
        "{refused:?}"
    );
    assert_eq!(core.handle(Event::Tick, at(1000)), [boop("alex")]);
    assert_eq!(
        core.handle(line(HYPIXEL_MUTE), at(1100)),
        [muted_answer_post()]
    );
    for second in 2..=15 {
        let actions = core.handle(Event::Tick, at(second * 1000));
        assert_eq!(actions, [], "{second} seconds");
    }
}

// The answer's own line shows Discord the answer once Hypixel refuses that line too.
#[test]
fn a_boop_that_first_shows_the_mute_answers_in_the_guild_channel() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(discord("Alice", "!boop alex"), now);
    core.handle(echo("Alice: !boop alex"), at(100));
    assert_eq!(core.handle(Event::Tick, at(1000)), [boop("alex")]);
    core.handle(line(HYPIXEL_MUTE), at(1100));
    assert_eq!(core.handle(Event::Tick, at(2000)), [gc(ACCOUNT_MUTED)]);
    assert_eq!(
        core.handle(line(HYPIXEL_MUTE), at(2100)),
        [muted_answer_post()]
    );
}

// A guild mute refuses the message that went out after the boop, not the boop.
#[test]
fn a_guild_mute_leaves_the_boop_in_flight() {
    let (mut core, now) = settled_core();
    let at = |ms| now + Duration::from_millis(ms);
    core.handle(slash_boop("alex"), now);
    assert_eq!(
        core.handle(discord_with_id(1, "hi"), at(500)),
        [gc("Alice: hi")]
    );
    let refused = core.handle(line("You're currently guild muted for 59m 59s!"), at(600));
    assert!(
        refused.contains(&Action::SetAccountState(AccountState::Muted)),
        "{refused:?}"
    );
    assert!(
        !(refused.iter()).any(|action| matches!(action, Action::EditResponse { .. })),
        "{refused:?}"
    );
    assert_eq!(
        core.handle(line(BOOPED), at(700)),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Boop", "Booped Alex.", GREEN),
        }]
    );
}

use super::worst_name_rows::known;
use super::worst_names::{Asked, Row, types};
use super::*;

// From research of Hypixel's answer to /boop, not captured.
pub(super) const BOOPED: &str = "To [MVP+] Alex: Boop!";

#[test]
fn a_boop_from_guild_chat_goes_out_once_and_answers_there() {
    let (mut core, now) = settled_core_with(knows_steve());
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !boop alex"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame("boop alex".into())]
    );
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(BOOPED), later);
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [gc("Booped Alex.")]
    );
}

fn boop_answer(answer: &str) -> Vec<Action> {
    let (mut core, now) = settled_core_with(knows_steve());
    core.handle(line("Guild > [VIP] Steve [Member]: !boop alex"), now);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(answer), later);
    sends_over_time(&mut core, actions, later)
}

#[test]
fn each_refusal_of_a_boop_answers_in_plain_words() {
    // From research of Hypixel's answers to /boop, not captured.
    let cases = [
        (
            "offline",
            "That player is not online!",
            "alex is not online. Boop them when they are.",
        ),
        (
            "unknown",
            "Can't find a player by the name of 'alex'",
            "No player is named alex. Check the spelling.",
        ),
        (
            "no messages",
            "You cannot message this player.",
            "alex takes no messages, so a boop cannot reach them.",
        ),
        ("booped", BOOPED, "Booped Alex."),
    ];
    for (label, answer, reply) in cases {
        assert_eq!(boop_answer(answer), [gc(reply)], "{label}");
    }
}

// Hypixel's limits are short-lived, so the boop goes again once first.
#[test]
fn a_boop_refused_for_speed_twice_answers_in_plain_words() {
    let cases = [
        (
            "captured: too fast",
            TOO_FAST,
            "Hypixel got commands too fast. Try again in a few seconds.",
        ),
        (
            "captured: too many commands",
            TOO_MANY,
            "Hypixel got commands too fast. Try again in a few seconds.",
        ),
        (
            "captured: excessive spam",
            SPAM,
            "Hypixel got messages too fast. Try again in a few seconds.",
        ),
    ];
    for (label, refusal, answer) in cases {
        let (mut core, now) = settled_core_with(knows_steve());
        core.handle(line("Guild > [VIP] Steve [Member]: !boop alex"), now);
        assert_eq!(sends(core.handle(line(refusal), now)), [], "{label}");
        let later = now + Duration::from_secs(2);
        assert_eq!(
            sends(core.handle(Event::Tick, later)),
            [Action::SendInGame("boop alex".into())],
            "{label}"
        );
        let actions = core.handle(line(refusal), later);
        assert_eq!(
            sends_over_time(&mut core, actions, later),
            [gc(answer)],
            "{label}"
        );
    }
}

pub(super) fn slash_boop(player: &str) -> Event {
    let mut event = slash("boop", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

#[test]
fn a_boop_from_discord_goes_out_once_and_edits_the_answer() {
    let (mut core, now) = settled_core();
    assert_eq!(
        core.handle(slash_boop("alex"), now),
        [
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred { ephemeral: false },
            },
            Action::SendInGame("boop alex".into()),
        ]
    );
    let edited = |description: &str, color| Action::EditResponse {
        interaction: interaction("t1"),
        card: answer("Boop", description, color),
    };
    assert_eq!(
        core.handle(line(BOOPED), now + Duration::from_secs(1)),
        [edited("Booped Alex.", GREEN)]
    );
    core.handle(slash_boop("alex"), now + Duration::from_secs(20));
    assert_eq!(
        core.handle(Event::Tick, now + Duration::from_secs(30)),
        [edited("Hypixel did not answer.", YELLOW)]
    );
}

#[test]
fn a_boop_that_cannot_go_out_answers_at_once() {
    let (mut core, now) = settled_core();
    let actions = core.handle(discord("Alice", "!boop"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: !boop"),
            gc("Name a player, for example !boop PolarBlunk."),
        ]
    );
    let refused = |text: &str| reply("t1", answer("Boop", text, RED), false);
    assert_eq!(
        core.handle(slash_boop("no such name"), now),
        [refused("That is not a valid player name.")]
    );
    let mut core = core_from(settings());
    core.handle(Event::Connected(Side::Discord), now);
    assert_eq!(
        core.handle(slash_boop("alex"), now),
        [refused("The bridge is not connected to Hypixel.")]
    );
}

#[test]
fn bp_boops_as_boop_does() {
    let (mut core, now) = settled_core_with(knows_steve());
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !bp alex"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame("boop alex".into())]
    );
}

// The bridge's own answers on Discord, apart from the relayed lines of players.
fn answers(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| match action {
            Action::PostChat(post) => post.relayed.is_empty(),
            Action::Respond { .. }
            | Action::EditResponse { .. }
            | Action::Reply { .. }
            | Action::PostCard { .. } => true,
            _ => false,
        })
        .collect()
}

// Each row is where the boop was asked, the lines that go into the game, and the answers on
// Discord. The answer comes after the boop went out, so a slash command defers.
#[test]
fn a_boop_answers_whoever_asked() {
    let bridge_line = |channel| {
        vec![line_card_to(
            channel,
            said_card("TIDEWATERRRRRRRR", GRAY, &["Booped Alex."]),
        )]
    };
    let deferred_and_edited = || {
        vec![
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred { ephemeral: false },
            },
            Action::EditResponse {
                interaction: interaction("t1"),
                card: answer("Boop", "Booped Alex.", GREEN),
            },
        ]
    };
    let prefix_in = |channel| {
        Event::DiscordMessage(Box::new(DiscordMessage {
            channel,
            ..message("!boop alex")
        }))
    };
    let cases = [
        (
            "guild chat",
            line("Guild > [VIP] Steve [Member]: !boop alex"),
            vec!["boop alex", "gc Booped Alex."],
            bridge_line(GUILD_CHANNEL),
        ),
        (
            "officer chat",
            line("Officer > [VIP] Steve [Officer]: !boop alex"),
            vec!["boop alex", "oc Booped Alex."],
            bridge_line(OFFICER_CHANNEL),
        ),
        (
            "prefix in the guild channel",
            prefix_in(GUILD_CHANNEL),
            vec!["gc Alice: !boop alex", "boop alex", "gc Booped Alex."],
            bridge_line(GUILD_CHANNEL),
        ),
        (
            "prefix in the officer channel",
            prefix_in(OFFICER_CHANNEL),
            vec!["oc Alice: !boop alex", "boop alex", "oc Booped Alex."],
            bridge_line(OFFICER_CHANNEL),
        ),
        (
            "slash in the guild channel",
            slash_in(GUILD_CHANNEL, "boop", Some("alex")),
            vec!["gc Alice: /boop alex", "boop alex", "gc Booped Alex."],
            deferred_and_edited(),
        ),
        (
            "slash elsewhere",
            slash_in(OTHER_CHANNEL, "boop", Some("alex")),
            vec!["boop alex"],
            deferred_and_edited(),
        ),
    ];
    for (label, event, lines, expected) in cases {
        let (mut core, now) = settled_core_with(knows_steve());
        let mut actions = core.handle(event, now);
        for second in 1..=5 {
            actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
        }
        let later = now + Duration::from_secs(6);
        let mut answer = core.handle(line(BOOPED), later);
        answer.extend(core.handle(Event::Tick, later + Duration::from_secs(1)));
        actions.extend(shown_back(
            &mut core,
            answer,
            later + Duration::from_secs(1),
        ));
        let (sent, others): (Vec<Action>, Vec<Action>) = actions
            .into_iter()
            .partition(|action| matches!(action, Action::SendInGame(_)));
        let lines: Vec<Action> = lines
            .into_iter()
            .map(|text| Action::SendInGame(text.into()))
            .collect();
        assert_eq!(sent, lines, "{label}");
        assert_eq!(answers(others), expected, "{label}");
    }
}

// Hypixel answers none of the lines ahead of the boop, so each holds the next for 4 seconds.
#[test]
fn a_queued_boop_that_waits_15_seconds_while_connected_fails() {
    let (mut core, now) = settled_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    for id in 1..=6 {
        core.handle(discord_with_id(id, "chat"), now);
    }
    core.handle(slash_boop("alex"), now);
    let mut early = Vec::new();
    for second in 1..=14 {
        early.extend(core.handle(Event::Tick, at(second)));
    }
    let failed = Action::EditResponse {
        interaction: interaction("t1"),
        card: answer(
            "Boop",
            "The bridge took too long to send it. Try again.",
            RED,
        ),
    };
    assert!(!early.contains(&failed), "{early:?}");
    let actions = core.handle(Event::Tick, at(15));
    assert!(actions.contains(&failed), "{actions:?}");
    let sent = sends_over_time(&mut core, actions, at(15));
    let boop = Action::SendInGame("boop alex".into());
    assert!(!sent.contains(&boop), "{sent:?}");
}

fn boop(player: &str) -> Asked {
    let (core, now) = settled_core_with(known(player));
    let booped = line(&format!("To [MVP+] {player}: Boop!"));
    let question = types(player, &format!("!boop {player}"));
    (core, now, vec![question, booped])
}

pub(super) const BOOP_ROWS: &[Row] = &[("boop", boop, &["Booped {player}."])];

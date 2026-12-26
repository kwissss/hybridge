// The Discord post of an answer waits for the game line of the answer, so Discord shows the answer
// when the game does, and after the reaction and the reply of a refused message ahead of it.
use super::fun::{fun_core, steve_types};
use super::lost_replies::{REPEATED, lost_reply};
use super::*;

const PICK: &str = "!pick Slayer, Dungeons";

fn answer_post(text: &str) -> Action {
    line_card_to(GUILD_CHANNEL, said_card("TIDEWATERRRRRRRR", GRAY, &[text]))
}

// The lines for the game, and what the members see on Discord.
fn seen(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::SendInGame(_)
                    | Action::PostChat(_)
                    | Action::PostCard { .. }
                    | Action::AddReaction { .. }
                    | Action::Reply { .. }
            )
        })
        .collect()
}

// Each step at its time in milliseconds.
fn run(core: &mut Core, now: Instant, steps: Vec<(Event, u64, Vec<Action>)>) {
    for (step, (event, ms, expected)) in steps.into_iter().enumerate() {
        let actions = core.handle(event, now + Duration::from_millis(ms));
        assert_eq!(seen(actions), expected, "step {step}");
    }
}

#[test]
fn the_answer_to_a_command_from_the_game_shows_on_discord_with_its_echo() {
    let (mut core, now) = fun_core(settings(), &[(2, 0)]);
    let typed = chat_post(
        GUILD_CHANNEL,
        said_card("Steve", GRAY, &[PICK]),
        Chat::Guild,
        1,
    );
    let steps = vec![
        (
            steve_types(PICK),
            0,
            vec![typed, gc("Steve, I pick Slayer.")],
        ),
        (Event::Tick, 500, vec![]),
        (
            echo("Steve, I pick Slayer."),
            600,
            vec![answer_post("Steve, I pick Slayer.")],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// "Alice: !pick Slayer, Dungeons" has 29 characters, and 0.18 of 29 rounds up to 6, so the ending
// has 7 dots.
#[test]
fn the_refusal_of_the_message_shows_before_the_answer_to_its_command() {
    let (mut core, now) = fun_core(settings(), &[(2, 0)]);
    let steps = vec![
        (
            discord_with_id(1, PICK),
            0,
            vec![gc(&format!("Alice: {PICK}"))],
        ),
        (line(REPEAT), 100, vec![]),
        (
            Event::Tick,
            500,
            vec![gc(&format!("Alice: {PICK} ......."))],
        ),
        (
            line(REPEAT),
            600,
            vec![
                rejected(NonZeroU64::new(1).unwrap()),
                lost_reply(1, REPEATED),
            ],
        ),
        (Event::Tick, 1000, vec![gc("Alice, I pick Slayer.")]),
        (
            echo("Alice, I pick Slayer."),
            1100,
            vec![answer_post("Alice, I pick Slayer.")],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// Steve's !pick goes out at 0 ms, and each row says when Discord shows its answer.
#[test]
fn each_end_of_the_game_line_posts_the_answer_once() {
    let answer = "Steve, I pick Slayer.";
    let refused = "You cannot send guild chat with your guild chat disabled!";
    let rows = [
        ("shown", vec![(100, echo(answer))], 100),
        (
            "a repeat, and then shown with the ending",
            vec![
                (100, line(REPEAT)),
                (500, Event::Tick),
                (600, echo("Steve, I pick Slayer. .....")),
            ],
            600,
        ),
        (
            "too fast, and then shown",
            vec![
                (100, line(TOO_FAST)),
                (500, Event::Tick),
                (600, echo(answer)),
            ],
            600,
        ),
        ("refused", vec![(100, line(refused))], 100),
        (
            "a repeat twice",
            vec![(100, line(REPEAT)), (500, Event::Tick), (600, line(REPEAT))],
            600,
        ),
        (
            "too fast twice",
            vec![
                (100, line(TOO_FAST)),
                (500, Event::Tick),
                (600, line(TOO_FAST)),
            ],
            600,
        ),
        (
            "no answer, and then a late one",
            vec![(3000, Event::Tick), (3500, echo(answer))],
            3000,
        ),
        (
            "too old",
            vec![
                (100, line(TOO_FAST)),
                (200, Event::Disconnected(Side::Minecraft)),
                (14_999, Event::Tick),
                (15_000, Event::Tick),
            ],
            15_000,
        ),
        (
            "disconnected on its way",
            vec![(100, Event::Disconnected(Side::Minecraft))],
            100,
        ),
        (
            "stopping on its way",
            vec![(100, Event::ShuttingDown(StopReason::Sigterm))],
            100,
        ),
        (
            "stopping in the queue",
            vec![
                (100, line(TOO_FAST)),
                (200, Event::ShuttingDown(StopReason::Sigterm)),
            ],
            200,
        ),
    ];
    let mut posted = Vec::new();
    let mut expected = Vec::new();
    for (row, mut steps, at) in rows {
        let (mut core, now) = fun_core(settings(), &[(2, 0)]);
        steps.insert(0, (0, steve_types(PICK)));
        steps.extend([(20_000, Event::Tick), (40_000, Event::Tick)]);
        for (ms, event) in steps {
            let actions = core.handle(event, now + Duration::from_millis(ms));
            let posts = actions.iter().filter(|&post| *post == answer_post(answer));
            posted.extend(posts.map(|_| (row, ms)));
        }
        expected.push((row, at));
    }
    assert_eq!(posted, expected);
}

#[test]
fn an_answer_in_several_lines_posts_each_line_with_its_echo() {
    let (mut core, now) = settled_core_with(knows_steve());
    let [first, more] = super::help::HELP;
    let typed = chat_post(
        GUILD_CHANNEL,
        said_card("Steve", GRAY, &["!help"]),
        Chat::Guild,
        1,
    );
    let steps = vec![
        (steve_types("!help"), 0, vec![typed, gc(first)]),
        (echo(first), 100, vec![answer_post(first)]),
        (Event::Tick, 500, vec![gc(more)]),
        (echo(more), 600, vec![answer_post(more)]),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

const ONLINE_COUNT: &str = "2 of 2 online. List sent to Discord.";

fn online_card() -> Card {
    answer(
        "Online Members: 2 of 2",
        "**Guild Master**\n`[VIP+] TIDEWATERRRRRRRR`\n**Officer**\n`[MVP] Steve`",
        GREEN,
    )
}

#[test]
fn the_list_card_of_online_from_the_game_comes_with_the_echo_of_the_count() {
    let (mut core, now) = settled_core_with(knows_steve());
    let at = |ms| now + Duration::from_millis(ms);
    let typed = chat_post(
        GUILD_CHANNEL,
        said_card("Steve", GRAY, &["!online"]),
        Chat::Guild,
        1,
    );
    assert_eq!(
        seen(core.handle(steve_types("!online"), now)),
        [typed, Action::SendInGame(ONLINE_QUERY.into())]
    );
    assert_eq!(seen(super::online::feed(&mut core, at(100))), []);
    assert_eq!(seen(core.handle(Event::Tick, at(500))), [gc(ONLINE_COUNT)]);
    assert_eq!(
        seen(core.handle(echo(ONLINE_COUNT), at(600))),
        [
            answer_post(ONLINE_COUNT),
            Action::PostCard {
                channel: GUILD_CHANNEL,
                card: online_card()
            }
        ]
    );
    assert_eq!(seen(core.handle(Event::Tick, at(10_000))), []);
}

#[test]
fn the_list_card_of_online_with_the_prefix_comes_with_the_echo_of_the_count() {
    let (mut core, now) = settled_core();
    let steps = vec![
        (discord("Alice", "!online"), 0, vec![gc("Alice: !online")]),
        (echo("Alice: !online"), 100, vec![]),
        (
            Event::Tick,
            500,
            vec![Action::SendInGame(ONLINE_QUERY.into())],
        ),
    ];
    run(&mut core, now, steps);
    let at = |ms| now + Duration::from_millis(ms);
    assert_eq!(seen(super::online::feed(&mut core, at(600))), []);
    let steps = vec![
        (Event::Tick, 1000, vec![gc(ONLINE_COUNT)]),
        (
            echo(ONLINE_COUNT),
            1100,
            vec![
                answer_post(ONLINE_COUNT),
                super::invites::in_channel(online_card()),
            ],
        ),
        (Event::Tick, 10_000, vec![]),
    ];
    run(&mut core, now, steps);
}

// What the game gets for a command of Steve, and the texts of its posts on Discord, the command
// first.
fn sent_and_posted(core: &mut Core, command: &str, now: Instant) -> (Vec<Action>, Vec<String>) {
    let actions = core.handle(steve_types(command), now);
    let actions = shown_over_time(core, actions, now);
    let posted = (actions.iter())
        .filter_map(|action| match action {
            Action::PostChat(ChatPost {
                lines: RelayedLines::Card(card),
                ..
            }) => Some(card.sections[1].clone()),
            _ => None,
        })
        .collect();
    (sends(actions), posted)
}

#[test]
fn an_answer_shows_each_prefix_as_typed_on_discord_only() {
    for (prefix, shown) in [
        ("*", "\\*"),
        ("_", "\\_"),
        ("~", "\\~"),
        (">", ">"),
        ("!", "!"),
    ] {
        let start = settings().with_command_prefix(prefix.into());
        let (mut core, now) = settled_core_with((start, knows_steve()));
        let (sent, posted) = sent_and_posted(&mut core, &format!("{prefix}dicetop"), now);
        let answer = |prefix| {
            format!(
                "Nobody has 10 rolls yet. Roll with {prefix}dice for a place on the dice board."
            )
        };
        assert_eq!(sent, [gc(&answer(prefix))]);
        assert_eq!(posted[1..], [answer(shown)]);
    }
}

#[test]
fn an_answer_shows_a_name_as_typed_on_discord_only() {
    let (mut core, now) = settled_core_with(knows_steve());
    core.handle(steve_types("!boop _Eve_"), now);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line("To [MVP+] _Eve_: Boop!"), later);
    let actions = shown_over_time(&mut core, actions, later);
    assert!(actions.contains(&gc("Booped _Eve_.")), "{actions:?}");
    assert!(
        actions.contains(&answer_post("Booped \\_Eve\\_.")),
        "{actions:?}"
    );
}

#[test]
fn a_line_of_a_player_keeps_its_formatting() {
    let start = settings().with_command_prefix("*".into());
    let (mut core, now) = settled_core_with((start, knows_steve()));
    let (_, posted) = sent_and_posted(&mut core, "**nice** _run_ ~~Bob~~", now);
    assert_eq!(posted, ["**nice** _run_ ~~Bob~~"]);
}

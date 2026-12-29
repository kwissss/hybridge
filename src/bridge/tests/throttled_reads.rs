use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::coleweight::{GOOD, asked, coleweight, throttled};
use super::coleweight_rounds::{COSTS, costs, leaderboards_on};
use super::coleweight_top::in_game;
use super::*;

const PLAYERS: [(&str, PlayerUuid); 4] = [
    ("Alex", ALEX),
    ("Bob", BOB),
    ("Carl", CARL),
    ("Steve", STEVE),
];

// A round reads one player when another player's read gets a throttle of 10 seconds. The player on
// the way can type !cw then. Gives their name and the leaderboard after the round.
fn leaderboard(types_too: bool) -> (&'static str, String) {
    let (mut core, now, _) = logged_in((leaderboards_on(), members(vec![])));
    let first = core.handle(costs(COSTS), now);
    let [Fetch::Coleweight(on_the_way)] = asked(&first)[..] else {
        panic!("{first:?}");
    };
    let (name, _) = PLAYERS[PLAYERS
        .iter()
        .position(|(_, uuid)| *uuid == on_the_way)
        .unwrap()];
    let (other, other_uuid) = PLAYERS[usize::from(name == "Alex")];
    let types = |who: &str| line(&format!("Guild > [VIP] {who} [Member]: !cw"));
    core.handle(types(other), now);
    core.handle(throttled(other_uuid, Some(Duration::from_secs(10))), now);
    if types_too {
        core.handle(types(name), now);
    }
    let mut asks = asked(&core.handle(fetched(coleweight(on_the_way), GOOD), now));
    for second in 0..120 {
        let at = now + Duration::from_secs(second);
        asks.extend(asked(&core.handle(Event::Tick, at)));
        while let Some(fetch) = asks.pop() {
            let answer = match fetch {
                Fetch::Coleweight(uuid) => fetched(coleweight(uuid), GOOD),
                _ => costs(COSTS),
            };
            asks.extend(asked(&core.handle(answer, at)));
        }
    }
    let end = now + Duration::from_secs(300);
    (name, in_game(&mut core, "!cw top", end))
}

#[test]
fn a_throttle_does_not_fail_a_read_that_is_on_its_way() {
    let (name, top) = leaderboard(false);
    assert!(top.contains(name), "control: {name} in {top}");
    let (name, top) = leaderboard(true);
    assert!(top.contains(name), "{name} in {top}");
}

// Two members without a link ask for the same player, so their requests are the same.
#[test]
fn a_throttle_does_not_fail_a_soopy_command_that_is_on_its_way() {
    let kept = Kept {
        player_names: player_links::directory_knows(&["Refraction"]),
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((soopy::soopy_on(), kept));
    let types = |member, text: &str| {
        Event::DiscordMessage(Box::new(DiscordMessage {
            user: NonZeroU64::new(member).unwrap(),
            ..message(text)
        }))
    };
    let first = core.handle(types(10, "-nw Refraction"), now);
    assert_eq!(soopy::asked(&first), [": nw Refraction"]);
    core.handle(types(11, "-mayor"), now);
    let throttled = fetched_with_limit(soopy::soopy("", "mayor"), 429, "", None);
    core.handle(throttled, now);
    // The lines so far go into the game.
    for second in 1..=30 {
        core.handle(Event::Tick, now + Duration::from_secs(second));
    }
    let at = now + Duration::from_secs(30);
    let second = core.handle(types(12, "-nw Refraction"), at);
    assert_eq!(soopy::asked(&second), [""; 0]);
    assert_eq!(
        sends_over_time(&mut core, second, at),
        [gc("Alice: -nw Refraction")]
    );
    let at = now + Duration::from_secs(40);
    let body = r#"{"success":true,"raw":"Refraction's networth: $1"}"#;
    let answered = core.handle(fetched(soopy::soopy("", "nw Refraction"), body), at);
    assert_eq!(
        sends_over_time(&mut core, answered, at),
        [
            gc("Soopy: Refraction's networth: $1"),
            gc("Soopy: Refraction's networth: $1"),
        ]
    );
}

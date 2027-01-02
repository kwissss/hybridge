use super::auto_rank_runs::logged_in;
use super::auto_ranks::members;
use super::coleweight::{GOOD, asked, coleweight, throttled};
use super::coleweight_next_ranks::{alex, elite_at, one_profile};
use super::coleweight_rounds::{COSTS, costs, leaderboards_on};
use super::coleweight_top::in_game;
use super::fun::steve_types;
use super::next_ranks::with_guild_data;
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
    // With a notice, a third member who writes does not start a /g notifications.
    core.handle(line("Guild > Steve left."), now);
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

// The read of another player gets the throttle while the leaderboard is on its way.
#[test]
fn a_throttle_does_not_cut_the_answer_while_the_leaderboard_is_on_its_way() {
    let cards = |actions: Vec<Action>| -> Vec<String> {
        let texts = actions.into_iter().filter_map(|action| match action {
            Action::EditResponse { card, .. } => Some(whole_text(&card)),
            _ => None,
        });
        texts.collect()
    };
    let failed = lookups::answered(Fetch::ColeweightLeaderboard, 502, "");
    for (board, amount) in [
        (
            coleweight_next_ranks::leaderboard(),
            ", 24,613.24 Coleweight short",
        ),
        (failed, ""),
    ] {
        let (mut core, now) = with_guild_data(elite_at(5));
        core.handle(next_ranks::asked("Alex"), now);
        let first = core.handle(alex(&one_profile()), now);
        assert_eq!(asked(&first), [Fetch::ColeweightLeaderboard]);
        let other = core.handle(steve_types("!cw"), now);
        assert_eq!(asked(&other), [coleweight(STEVE)]);
        let wait = Duration::from_secs(30);
        core.handle(throttled(STEVE, Some(wait)), now);
        // The cooldown of the command ends 3 seconds after the last use.
        let at = now + Duration::from_secs(4);
        let second = core.handle(next_ranks::asked("Alex"), at);
        assert_eq!(asked(&second), []);
        assert_eq!(cards(second), [""; 0]);
        let place = format!("❌ Top 5 in Coleweight (is **#17,745**{amount})");
        let expected = format!("**Alex**'s next rank is **Elite**.\n{place}");
        assert_eq!(cards(core.handle(board, at)), [expected.clone(), expected]);
    }
}

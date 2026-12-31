// !nucleus, whose answer needs the player's achievements and then the profiles. Both are written by
// hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::player_links::directory_knows;
use super::*;

const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const PROFILES: Fetch = Fetch::Profiles(POLARBLUNK);
const BOTH: &str =
    "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles";
const RUNS: &str = "PolarBlunk (Apple) 58 Crystal Nucleus runs";

pub(super) fn found(treasures: u64) -> String {
    json!({"success": true, "player": {
        "achievements": {"skyblock_divans_treasures": treasures, "skyblock_hard_working_miner": 7},
    }})
    .to_string()
}

fn placed(runs: u64) -> Value {
    let kinds = ["jade", "amber", "amethyst", "sapphire", "topaz"];
    let crystals = (kinds.iter())
        .map(|kind| (format!("{kind}_crystal"), json!({"total_placed": runs})))
        .collect();
    json!({"mining_core": {"crystals": Value::Object(crystals)}})
}

fn world() -> (Core, Instant) {
    settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    })
}

// The line, the post, and the requests.
fn shown(
    core: &mut Core,
    asks: Event,
    (status, player): (u16, &str),
    runs: u64,
    now: Instant,
) -> (String, String, Vec<Fetch>) {
    let mut actions = core.handle(asks, now);
    let mut requests: Vec<Fetch> = Vec::new();
    while let Some(fetch) = fetches(&actions).get(requests.len()).copied().cloned() {
        requests.push(fetch.clone());
        let answer = match fetch {
            Fetch::Player(_) => answered(fetch, status, player),
            _ => fetched(fetch, &polarblunk_profiles(placed(runs))),
        };
        actions.extend(core.handle(answer, now));
    }
    let (line, post) = told(shown_over_time(core, actions, now));
    (
        line.strip_prefix("gc ").expect(&line).into(),
        post,
        requests,
    )
}

#[test]
fn the_answer_shows_the_runs_and_the_treasures() {
    for (label, player, runs, line, post) in [
        (
            "both",
            (200, found(950)),
            58,
            BOTH,
            "**PolarBlunk** (Apple) **58** Crystal Nucleus runs, **950** Mines of Divan treasures on all profiles",
        ),
        (
            "one of each",
            (200, found(1)),
            1,
            "PolarBlunk (Apple) 1 Crystal Nucleus run, 1 Mines of Divan treasure on all profiles",
            "**PolarBlunk** (Apple) **1** Crystal Nucleus run, **1** Mines of Divan treasure on all profiles",
        ),
        (
            "only treasures",
            (200, found(950)),
            0,
            "PolarBlunk (Apple) 0 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles",
            "**PolarBlunk** (Apple) **0** Crystal Nucleus runs, **950** Mines of Divan treasures on all profiles",
        ),
        (
            "no treasures",
            (200, found(0)),
            58,
            RUNS,
            "**PolarBlunk** (Apple) **58** Crystal Nucleus runs",
        ),
        (
            "a failed read of the treasures",
            (502, String::new()),
            58,
            RUNS,
            "**PolarBlunk** (Apple) **58** Crystal Nucleus runs",
        ),
    ] {
        for asks in from_both("!nucleus PolarBlunk") {
            let (mut core, now) = world();
            let (status, body) = &player;
            let answer = shown(&mut core, asks, (*status, body), runs, now);
            let expected = (line.into(), post.into(), vec![PLAYER, PROFILES]);
            assert_eq!(answer, expected, "{label}");
        }
    }
}

#[test]
fn a_failed_read_of_the_treasures_counts_for_a_minute() {
    let (mut core, now) = world();
    let mut asks = |user: u64, seconds: u64, player: (u16, &str)| {
        let at = now + Duration::from_secs(seconds);
        let event = prefix_from(user, "!nucleus PolarBlunk");
        let (line, _, requests) = shown(&mut core, event, player, 58, at);
        (line, requests)
    };
    assert_eq!(asks(7, 0, (502, "")), (RUNS.into(), vec![PLAYER, PROFILES]));
    assert_eq!(asks(8, 59, (502, "")), (RUNS.into(), vec![]));
    assert_eq!(asks(9, 60, (200, &found(950))), (BOTH.into(), vec![PLAYER]));
}

// The treasures were read half an hour before the profile.
#[test]
fn an_answer_is_as_old_as_its_oldest_data() {
    let (mut core, now) = world();
    let later = now + Duration::from_secs(1800);
    core.handle(prefix_from(7, "!commissions PolarBlunk"), now);
    core.handle(fetched(PLAYER, &found(950)), now);
    let asks = prefix_from(8, "!nucleus PolarBlunk");
    let (line, post, requests) = shown(&mut core, asks, (502, ""), 58, later);
    assert_eq!((line.as_str(), requests), (BOTH, vec![PROFILES]));
    assert!(post.ends_with("\n-# Updated <t:1700000003:R>."), "{post}");
}

#[test]
fn nucleus_and_commissions_share_one_read() {
    let (mut core, now) = world();
    let mut actions = core.handle(prefix_from(7, "!commissions PolarBlunk"), now);
    actions.extend(core.handle(prefix_from(8, "!nucleus PolarBlunk"), now));
    assert!(!actions.contains(&Action::Fetch(PROFILES)), "{actions:?}");
    actions.extend(core.handle(fetched(PLAYER, &found(950)), now));
    assert!(actions.contains(&Action::Fetch(PROFILES)), "{actions:?}");
    actions.extend(core.handle(fetched(PROFILES, &polarblunk_profiles(placed(58))), now));
    // The profile has no ID, so its answer does not wait for the player history.
    assert_eq!(
        answers(&mut core, actions, now),
        [gc(BOTH), gc("PolarBlunk has done 7 mining commissions.")]
    );
}

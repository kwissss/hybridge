// What the core gives to the player history, and its alerts. What the file keeps of it is in the
// tests of src/player_history.
use serde_json::json;

use super::commissions::did;
use super::fun::steve_types;
use super::garden::garden;
use super::lookups::prefix_from;
use super::networth::{World, museums, profile_id};
use super::player_links::directory_knows;
use super::seen::OFFLINE;
use super::*;

const PLAYERS: Fetch = Fetch::Player(POLARBLUNK);

// Each answer that goes to the history.
fn answers_kept(actions: &[Action]) -> Vec<(Fetch, String, SystemTime)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::KeepPlayerHistory(PlayerHistoryEntry::Answer { fetch, body, at }) => {
                Some((fetch.clone(), body.clone(), *at))
            }
            _ => None,
        })
        .collect()
}

fn totals_kept(actions: &[Action]) -> Vec<NetworthTotal> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::KeepPlayerHistory(PlayerHistoryEntry::Networth(total)) => Some(total.clone()),
            _ => None,
        })
        .collect()
}

fn knows_polarblunk() -> (Core, Instant) {
    settled_core_with(Kept {
        player_names: directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    })
}

fn body_of(fetch: &Fetch) -> String {
    match fetch {
        Fetch::Profiles(_) => json!({"success": true, "profiles": [{
            "profile_id": profile_id().to_string(),
            "cute_name": "Apple",
            "selected": true,
            "members": {POLARBLUNK.as_str(): {}},
        }]})
        .to_string(),
        Fetch::Museum(_) => {
            museums(json!({POLARBLUNK.as_str(): {"value": 1, "items": {}}})).to_string()
        }
        Fetch::Garden(_) => garden(70, 1, 1),
        Fetch::Player(_) => did(1),
        Fetch::OnlineStatus(_) => OFFLINE.into(),
        fetch => panic!("{fetch:?}"),
    }
}

// The actions after a question, and after the answer to each request that follows.
fn asks(core: &mut Core, question: Event, now: Instant) -> Vec<Action> {
    let mut actions = core.handle(question, now);
    let mut at = 0;
    while at < actions.len() {
        if let Action::Fetch(fetch) = &actions[at] {
            let answer = fetched(fetch.clone(), &body_of(fetch));
            actions.extend(core.handle(answer, now));
        }
        at += 1;
    }
    actions
}

#[test]
fn each_kind_of_answer_about_a_player_goes_to_the_history_with_the_time_of_the_read() {
    let profiles = Fetch::Profiles(POLARBLUNK);
    for (command, expected) in [
        ("!level PolarBlunk", vec![profiles.clone()]),
        ("!commissions PolarBlunk", vec![PLAYERS]),
        (
            "!museum PolarBlunk",
            vec![profiles.clone(), Fetch::Museum(profile_id())],
        ),
        (
            "!garden PolarBlunk",
            vec![profiles, Fetch::Garden(profile_id())],
        ),
        // The cache keeps nothing of this answer, and the history does.
        ("!seen PolarBlunk", vec![PLAYERS]),
    ] {
        let (mut core, start) = knows_polarblunk();
        let later = Duration::from_secs(90);
        let actions = asks(&mut core, prefix_from(7, command), start + later);
        let expected: Vec<_> = (expected.into_iter())
            .map(|fetch| (fetch.clone(), body_of(&fetch), wall(3) + later))
            .collect();
        assert_eq!(answers_kept(&actions), expected, "{command}");
    }
}

#[test]
fn an_answer_goes_to_the_history_ahead_of_what_the_member_gets() {
    let (mut core, now) = knows_polarblunk();
    core.handle(steve_types("!commissions PolarBlunk"), now);
    let actions = core.handle(fetched(PLAYERS, &did(1)), now);
    assert!(
        matches!(actions.first(), Some(Action::KeepPlayerHistory(_))),
        "{actions:?}"
    );
    assert!(actions.len() > 1, "{actions:?}");
}

#[test]
fn a_kept_answer_a_failed_one_and_one_that_no_request_waits_for_do_not_go_to_the_history() {
    let (mut core, now) = knows_polarblunk();
    let unexpected = core.handle(fetched(PLAYERS, &did(1)), now);
    assert_eq!(answers_kept(&unexpected), []);
    let first = asks(&mut core, prefix_from(7, "!commissions PolarBlunk"), now);
    assert_eq!(answers_kept(&first).len(), 1);
    let second = asks(&mut core, prefix_from(8, "!commissions PolarBlunk"), now);
    assert_eq!(answers_kept(&second), []);

    let (mut core, now) = knows_polarblunk();
    core.handle(prefix_from(7, "!commissions PolarBlunk"), now);
    let failed = core.handle(fetched_with_limit(PLAYERS, 500, &did(1), None), now);
    assert_eq!(answers_kept(&failed), []);
}

#[test]
fn a_networth_total_goes_to_the_history_with_what_it_counts() {
    let shown = museums(json!({POLARBLUNK.as_str(): {"value": 1, "items": {}}}));
    let hidden = museums(json!({}));
    for (label, bank, museum, counts) in [
        ("all of it", Some(1e9), (200, shown.clone()), (true, true)),
        ("a hidden bank", None, (200, shown.clone()), (false, true)),
        ("a hidden museum", Some(1e9), (200, hidden), (true, false)),
        (
            "a museum that failed",
            Some(1e9),
            (500, shown),
            (true, false),
        ),
    ] {
        let mut world = World::new();
        world.bank = bank;
        world.museum = museum;
        world.total = Ok(5_000_000.5);
        let now = world.at(90);
        let (actions, _) = world.run(prefix_from(7, "!networth PolarBlunk"), now);
        let expected = NetworthTotal {
            player: POLARBLUNK,
            profile: profile_id(),
            at: wall(93),
            total: 5_000_000.5,
            bank: counts.0,
            museum: counts.1,
        };
        assert_eq!(totals_kept(&actions), [expected], "{label}");
    }
}

#[test]
fn a_networth_total_has_the_time_of_its_data() {
    let mut world = World::new();
    let read = world.at(0);
    world.run(prefix_from(7, "!level PolarBlunk"), read);
    let later = world.at(600);
    let (actions, _) = world.run(prefix_from(8, "!networth PolarBlunk"), later);
    let at: Vec<SystemTime> = (totals_kept(&actions).iter())
        .map(|total| total.at)
        .collect();
    assert_eq!(at, [wall(3)]);
}

// It would replace the total that the first read gave at that time.
#[test]
fn a_networth_with_data_that_stands_in_for_a_failed_read_does_not_go_to_the_history() {
    let mut world = World::new();
    world.total = Ok(1.0);
    let read = world.at(0);
    let (actions, _) = world.run(prefix_from(7, "!networth PolarBlunk"), read);
    assert_eq!(totals_kept(&actions).len(), 1);
    world.museum.0 = 500;
    let later = world.at(5 * 3600);
    let (actions, answer) = world.run(prefix_from(8, "!networth PolarBlunk"), later);
    assert!(totals_kept(&actions).is_empty(), "{answer:?}: {actions:?}");
}

#[test]
fn a_networth_without_a_total_or_a_valid_profile_id_does_not_go_to_the_history() {
    let mut world = World::new();
    world.total = Err(NetworthFailure::Other);
    let now = world.at(0);
    let (actions, _) = world.run(prefix_from(7, "!networth PolarBlunk"), now);
    assert_eq!(totals_kept(&actions), []);

    let mut world = World::new();
    world.profile_id = "no ID".into();
    let now = world.at(0);
    let (actions, _) = world.run(prefix_from(7, "!networth PolarBlunk"), now);
    assert!(totals_kept(&actions).is_empty(), "{actions:?}");
}

#[test]
fn a_history_that_cannot_be_used_posts_one_alert() {
    let (mut core, now) = settled_core();
    let news = PlayerHistoryNews::Off("player-history.db is damaged".into());
    assert_eq!(
        core.handle(Event::PlayerHistory(news), now),
        [bridge_alert(
            AlertKind::PlayerHistoryOff,
            "Player history off",
            RED,
            &[
                ("Error", "player-history.db is damaged"),
                (
                    "Effect",
                    "The player history is off until the next start. Everything else works.",
                ),
            ],
            3,
        )]
    );
}

#[test]
fn a_long_history_without_the_variable_posts_an_alert_that_names_it() {
    let (mut core, now) = settled_core();
    assert_eq!(
        core.handle(Event::PlayerHistory(PlayerHistoryNews::NothingDeleted), now),
        [bridge_alert(
            AlertKind::PlayerHistoryGrows,
            "Player history keeps too much",
            RED,
            &[
                (
                    "Effect",
                    "The player history holds more than 30 days, and `HYBRIDGE__PLAYER_HISTORY__KEEP` is not set, so Hybridge deletes nothing of it.",
                ),
                (
                    "What to do",
                    "Set the variable to `7d` to delete the old data, or to `forever` to keep it.",
                ),
            ],
            3,
        )]
    );
}

#[test]
fn a_nearly_full_volume_posts_an_alert_that_says_what_happens_to_new_data() {
    let (mut core, now) = settled_core();
    for (news, icon, effect) in [
        (
            PlayerHistoryNews::OldestDeleted,
            "⚠️",
            "The volume of Hybridge has less than 64 MiB free, so new data about players replaces the oldest.",
        ),
        (
            PlayerHistoryNews::NothingStored,
            "❌",
            "The volume of Hybridge has less than 64 MiB free, so Hybridge stores no new data about players.",
        ),
    ] {
        let facts = [
            ("Effect", effect),
            ("What to do", "Free some space, or make the volume larger."),
        ];
        let header = "Player history low on space";
        assert_eq!(
            core.handle(Event::PlayerHistory(news), now),
            [log_alert(
                AlertKind::PlayerHistoryShort,
                log_card(icon, header, RED, None, &facts, 3)
            )]
        );
    }
}

#[test]
fn only_the_first_failed_write_of_a_run_posts_an_alert() {
    let (mut core, now) = settled_core();
    let failed = |err: &str| Event::PlayerHistory(PlayerHistoryNews::Written(Err(err.into())));
    let works = || Event::PlayerHistory(PlayerHistoryNews::Written(Ok(())));
    let alerted = |err| {
        bridge_alert(
            AlertKind::PlayerHistoryFailing,
            "Player history not saving",
            RED,
            &[
                ("Error", err),
                (
                    "Effect",
                    "New data about players is lost until a write works again.",
                ),
                (
                    "What to do",
                    "Check the free disk space. Check the permissions of `player-history.db`.",
                ),
            ],
            3,
        )
    };
    assert_eq!(
        core.handle(failed("disk full"), now),
        [alerted("disk full")]
    );
    assert_eq!(core.handle(failed("disk full"), now), []);
    assert_eq!(core.handle(works(), now), []);
    assert_eq!(
        core.handle(failed("read only"), now),
        [alerted("read only")]
    );
}

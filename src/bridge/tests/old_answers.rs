// A stat command answers with the last good answer about the player, for a day, while Hypixel does
// not answer. The answers of Hypixel are written by hand.
use serde_json::{Value, json};

use super::failed_reads::{UNAVAILABLE, no_answer, unusable};
use super::fun::steve_types;
use super::guild_key_refusals::{INVALID, OUTSIDE, alerts, refused};
use super::guild_keys::{ONLY_MEMBERS, keys, steve_in_the_guild};
use super::lookup_fetches::{no_profiles, random_text};
use super::lookups::{answers, prefix_from};
use super::networth::only_total;
use super::next_rank_promotions::{check, failed};
use super::player_links::directory_knows;
use super::rejected_keys::API_KEY_REFUSED;
use super::*;

pub(super) const HOUR: u64 = 3600;
const MINUTE: u64 = 60;
const PROFILES: Fetch = Fetch::Profiles(POLARBLUNK);
const PLAYER: Fetch = Fetch::Player(POLARBLUNK);
const LEVEL: &str =
    "SkyBlock level for PolarBlunk (Apple): 12 | Total XP: 1,234 | XP for level 13: 66";
// When a World starts.
const UPDATED: &str = "Updated <t:1700000003:R>.";

fn apple() -> ProfileId {
    ProfileId::parse("11111111-1111-1111-1111-111111111111").unwrap()
}

fn member() -> Value {
    let crystals: serde_json::Map<String, Value> =
        ["jade", "amber", "amethyst", "sapphire", "topaz"]
            .map(|kind| (format!("{kind}_crystal"), json!({"total_placed": 58})))
            .into_iter()
            .collect();
    json!({
        "leveling": {"experience": 1_234},
        "currencies": {"coin_purse": 5_000},
        "inventory": {"inv_contents": {"type": 0, "data": "H4sI"}},
        "mining_core": {"crystals": crystals},
        "trophy_fish": {"blobfish_bronze": 7, "blobfish_diamond": 1},
    })
}

fn achievements(treasures: u64) -> String {
    json!({"success": true, "player": {"achievements": {
        "skyblock_hard_working_miner": 2_340, "skyblock_divans_treasures": treasures,
    }}})
    .to_string()
}

// The answer of Hypixel about PolarBlunk and Steve.
fn good(fetch: &Fetch) -> Event {
    let body = match fetch {
        Fetch::Profiles(uuid) => json!({"success": true, "profiles": [{
            "profile_id": apple().to_string(),
            "cute_name": "Apple",
            "selected": true,
            "members": { uuid.as_str(): member() },
        }]})
        .to_string(),
        Fetch::Player(_) => achievements(950),
        Fetch::Museum(_) => json!({"success": true, "members": {
            POLARBLUNK.as_str(): {"value": 4_200_000, "items": {"A": {}, "B": {}}},
        }})
        .to_string(),
        Fetch::Garden(_) => super::garden::garden(30_120, 1_480, 84),
        Fetch::NetworthPrices | Fetch::NetworthItems => String::new(),
        fetch => panic!("{fetch:?}"),
    };
    fetched(fetch.clone(), &body)
}

// Only the read of the profiles works.
fn only_profiles(fetch: &Fetch) -> Event {
    match fetch {
        Fetch::Profiles(_) => good(fetch),
        _ => failed(fetch),
    }
}

fn rejected_key(fetch: &Fetch) -> Event {
    refused(fetch.clone(), INVALID)
}

// Reads of what Hypixel says about a player.
pub(super) fn is_read(fetch: &Fetch) -> bool {
    matches!(
        fetch,
        Fetch::Profiles(_) | Fetch::Player(_) | Fetch::Museum(_) | Fetch::Garden(_)
    )
}

struct Shown {
    line: String,
    post: String,
    // Of what Hypixel says about a player.
    requests: Vec<Fetch>,
    alerts: usize,
}

struct World {
    core: Core,
    start: Instant,
    // Each question comes from another member, because each has a cooldown.
    asked: u64,
}

impl World {
    fn new() -> Self {
        Self::with(settings())
    }

    fn with(settings: Settings) -> Self {
        let kept = Kept {
            player_names: directory_knows(&["PolarBlunk", "Steve"]),
            ..Kept::default()
        };
        Self::of(settled_core_with((settings, kept)))
    }

    fn of((core, start): (Core, Instant)) -> Self {
        let asked = 0;
        Self { core, start, asked }
    }

    // Each request of the prices and the items works, and the other ones get these answers.
    fn run(&mut self, second: u64, question: Event, answer: &dyn Fn(&Fetch) -> Event) -> Shown {
        let now = self.start + Duration::from_secs(second);
        let mut actions = self.core.handle(question, now);
        let mut requests = Vec::new();
        let mut at = 0;
        while at < actions.len() {
            let event = match &actions[at] {
                Action::Fetch(fetch) | Action::FetchWithGuildKey(fetch) if is_read(fetch) => {
                    requests.push(fetch.clone());
                    Some(answer(fetch))
                }
                Action::Fetch(fetch) => Some(good(fetch)),
                Action::CalculateNetworth {
                    player, profile, ..
                } => Some(Event::NetworthCalculated {
                    player: *player,
                    profile: profile.clone(),
                    total: Ok(only_total(7_000_000.0)),
                }),
                _ => None,
            };
            actions.extend(event.into_iter().flat_map(|it| self.core.handle(it, now)));
            at += 1;
        }
        let alerts = alerts(&actions).len();
        let (mut line, mut post) = (String::new(), String::new());
        for action in shown_over_time(&mut self.core, actions, now) {
            match action {
                Action::SendInGame(sent) if sent.starts_with("gc ") => {
                    line = sent["gc ".len()..].into();
                }
                Action::PostChat(ChatPost {
                    lines: RelayedLines::Card(card),
                    ..
                }) => post = card.sections[1..].join("\n"),
                _ => {}
            }
        }
        Shown {
            line,
            post,
            requests,
            alerts,
        }
    }

    fn asks(&mut self, second: u64, command: &str, answer: &dyn Fn(&Fetch) -> Event) -> Shown {
        self.asked += 1;
        self.run(second, prefix_from(self.asked, command), answer)
    }

    // The line in the game after a question whose reads all get this answer.
    fn line(&mut self, second: u64, command: &str, answer: &dyn Fn(&Fetch) -> Event) -> String {
        self.asks(second, command, answer).line
    }
}

// Each command, its answer, and the reads that it needs.
fn covered() -> [(&'static str, &'static str, Vec<Fetch>); 7] {
    let (museum, garden) = (Fetch::Museum(apple()), Fetch::Garden(apple()));
    [
        ("!level PolarBlunk", LEVEL, vec![PROFILES]),
        (
            "!trophyfish PolarBlunk",
            "Trophy fish for PolarBlunk (Apple): Total: 8 | Bronze: 1/18 | Silver: 0/18 | Gold: 0/18 | Diamond: 1/18",
            vec![PROFILES],
        ),
        (
            "!commissions PolarBlunk",
            "PolarBlunk has done 2,340 mining commissions.",
            vec![PLAYER],
        ),
        (
            "!nucleus PolarBlunk",
            "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles",
            vec![PLAYER, PROFILES],
        ),
        (
            "!garden PolarBlunk",
            "PolarBlunk (Apple) Garden level 12, 1,480 visitors served, 84 unique visitors",
            vec![PROFILES, garden],
        ),
        (
            "!museum PolarBlunk",
            "PolarBlunk (Apple) donated 2 items to the museum, worth 4.2M.",
            vec![PROFILES, museum.clone()],
        ),
        (
            "!networth PolarBlunk",
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden",
            vec![PROFILES, museum],
        ),
    ]
}

#[test]
fn an_old_answer_stands_in_after_each_kind_of_failure_and_during_its_pause() {
    type Fails = fn(&Fetch) -> Event;
    let kinds: [(&str, Fails, u64); 4] = [
        ("an error status", failed, MINUTE),
        ("no answer", no_answer, MINUTE),
        ("an answer that the reader refuses", unusable, MINUTE),
        ("a rejected key", rejected_key, 5 * MINUTE),
    ];
    for (command, line, reads) in covered() {
        for (kind, fails, pause) in kinds {
            for in_game in [true, false] {
                let mut world = World::new();
                let mut asks = |second: u64, answer: &dyn Fn(&Fetch) -> Event| {
                    if in_game {
                        world.run(second, steve_types(command), answer)
                    } else {
                        world.asks(second, command, answer)
                    }
                };
                let label = format!("{command} after {kind}, in the game: {in_game}");
                let fresh = asks(0, &good);
                assert_eq!(fresh.line, line, "{label}");
                assert_eq!(fresh.requests, reads, "{label}");
                for (later, sends) in [(0, true), (pause - 10, false), (pause, true)] {
                    let old = asks(5 * HOUR + later, &fails);
                    let label = format!("{label}, {later} seconds later");
                    assert_eq!(old.line, format!("{line} (5h old)"), "{label}");
                    let post = format!("{}\n-# {UPDATED}", fresh.post);
                    assert_eq!(old.post, post, "{label}");
                    // The key pauses after the first request that it is rejected for.
                    let sent = match (sends, kind) {
                        (false, _) => &[][..],
                        (true, "a rejected key") => &reads[..1],
                        (true, _) => &reads[..],
                    };
                    assert_eq!(old.requests, sent, "{label}");
                    let alerted = usize::from(kind == "a rejected key" && later == 0);
                    assert_eq!(old.alerts, alerted, "{label}");
                }
            }
        }
    }
}

#[test]
fn a_rejected_key_gives_the_old_answer_about_another_player_and_its_text_only_without_one() {
    let mut world = World::new();
    world.asks(0, "!level PolarBlunk", &good);
    let steves = world.asks(5 * HOUR, "!level Steve", &rejected_key);
    assert_eq!((steves.line.as_str(), steves.alerts), (API_KEY_REFUSED, 1));
    let polarblunks = world.asks(5 * HOUR + 299, "!level PolarBlunk", &rejected_key);
    assert_eq!(polarblunks.line, format!("{LEVEL} (5h old)"));
    assert_eq!(polarblunks.requests, []);
}

#[test]
fn an_answer_counts_for_an_hour_and_stands_in_for_a_day() {
    for (second, requests, line, updated) in [
        (59 * MINUTE, 0, LEVEL.to_string(), true),
        (HOUR, 1, format!("{LEVEL} (1h old)"), true),
        (2 * HOUR - 1, 1, format!("{LEVEL} (1h old)"), true),
        (23 * HOUR, 1, format!("{LEVEL} (23h old)"), true),
        (24 * HOUR - 1, 1, format!("{LEVEL} (23h old)"), true),
        (24 * HOUR, 1, UNAVAILABLE.into(), false),
    ] {
        let mut world = World::new();
        world.asks(0, "!level PolarBlunk", &good);
        let shown = world.asks(second, "!level PolarBlunk", &failed);
        assert_eq!(shown.line, line, "{second}");
        assert_eq!(shown.requests.len(), requests, "{second}");
        assert_eq!(shown.post.ends_with(UPDATED), updated, "{second}");
    }
}

#[test]
fn a_good_read_replaces_the_old_answer_also_when_it_says_something_else() {
    let skills = |fetch: &Fetch| {
        let member = json!({"player_data": {"experience": {"SKILL_FARMING": 50}}});
        let body = super::answer_ages::polarblunk_profiles(member);
        fetched(fetch.clone(), &body)
    };
    let no_skills = |fetch: &Fetch| {
        let body = super::answer_ages::polarblunk_profiles(json!({}));
        fetched(fetch.clone(), &body)
    };
    let no_profile = |fetch: &Fetch| fetched(fetch.clone(), &no_profiles(""));
    for (command, new, line) in [
        (
            "!skills PolarBlunk",
            &no_skills as &dyn Fn(&Fetch) -> Event,
            "PolarBlunk turned off the Skills API on Apple.",
        ),
        (
            "!skills PolarBlunk",
            &no_profile,
            "PolarBlunk has no SkyBlock profile.",
        ),
    ] {
        let mut world = World::new();
        let first = world.line(0, command, &skills);
        assert!(first.contains("Farming 1"), "{first}");
        assert_eq!(world.line(2 * HOUR, command, &new), line);
        let old = world.line(5 * HOUR, command, &failed);
        assert_eq!(old, format!("{line} (3h old)"));
    }
}

#[test]
fn a_player_whom_no_key_reads_gets_that_text_and_no_old_answer() {
    let outside = |fetch: &Fetch| refused(fetch.clone(), OUTSIDE);
    let mut world = World::of(steve_in_the_guild(keys(false, true)));
    let command = "!commissions Steve";
    let line = "Steve has done 2,340 mining commissions.";
    assert_eq!(world.line(0, command, &good), line);
    assert_eq!(
        world.line(2 * HOUR, command, &failed),
        format!("{line} (2h old)")
    );
    for second in [0, 30, 59] {
        let shown = world.asks(5 * HOUR + second, command, &outside);
        assert_eq!(shown.line, ONLY_MEMBERS, "{second}");
        assert_eq!(shown.post, ONLY_MEMBERS, "{second}");
    }
}

// Two answers of this size fit, and three do not.
#[test]
fn a_new_read_of_one_player_keeps_the_old_answer_of_another_one_that_fits() {
    let body = no_profiles(&random_text(8));
    let large = |fetch: &Fetch| fetched(fetch.clone(), &body);
    let mut world = World::new();
    world.asks(0, "!level PolarBlunk", &large);
    world.asks(20, "!level Steve", &large);
    world.asks(20 + HOUR, "!level Steve", &large);
    assert_eq!(
        world.line(2 * HOUR, "!level PolarBlunk", &failed),
        "PolarBlunk has no SkyBlock profile. (2h old)"
    );
}

#[test]
fn an_answer_from_two_reads_shows_the_age_of_the_older_one() {
    let without_treasures = |fetch: &Fetch| match fetch {
        Fetch::Player(_) => fetched(fetch.clone(), &achievements(0)),
        _ => good(fetch),
    };
    let only_the_rest = |fetch: &Fetch| match fetch {
        Fetch::Profiles(_) => failed(fetch),
        _ => good(fetch),
    };
    let no_profile = |fetch: &Fetch| match fetch {
        Fetch::Profiles(_) => fetched(fetch.clone(), &no_profiles("")),
        _ => failed(fetch),
    };
    let hidden_museum = |fetch: &Fetch| match fetch {
        Fetch::Museum(_) => fetched(fetch.clone(), r#"{"success":true,"members":{}}"#),
        _ => good(fetch),
    };
    type Answers<'a> = &'a dyn Fn(&Fetch) -> Event;
    for (command, first, later, line) in [
        (
            "!networth PolarBlunk",
            &good as Answers,
            &only_profiles as Answers,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (5h old)",
        ),
        (
            "!networth PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (5h old)",
        ),
        (
            "!networth PolarBlunk",
            &hidden_museum,
            &only_profiles,
            "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden, museum hidden (5h old)",
        ),
        (
            "!museum PolarBlunk",
            &good,
            &only_profiles,
            "PolarBlunk (Apple) donated 2 items to the museum, worth 4.2M. (5h old)",
        ),
        (
            "!garden PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) Garden level 12, 1,480 visitors served, 84 unique visitors (5h old)",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &only_profiles,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles (5h old)",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &only_the_rest,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs, 950 Mines of Divan treasures on all profiles (5h old)",
        ),
        // The old treasures are not in these lines.
        (
            "!nucleus PolarBlunk",
            &without_treasures,
            &only_profiles,
            "PolarBlunk (Apple) 58 Crystal Nucleus runs",
        ),
        (
            "!nucleus PolarBlunk Mango",
            &good,
            &only_profiles,
            "PolarBlunk has no profile Mango, only Apple.",
        ),
        (
            "!nucleus PolarBlunk",
            &good,
            &no_profile,
            "PolarBlunk has no SkyBlock profile.",
        ),
    ] {
        let mut world = World::new();
        world.asks(0, command, first);
        let shown = world.asks(5 * HOUR, command, later);
        assert_eq!(shown.line, line, "{command}");
        let old = line.ends_with(" (5h old)");
        assert_eq!(shown.post.ends_with(UPDATED), old, "{line}");
    }
    // The museum came an hour after the profiles, and both are old.
    let mut world = World::new();
    world.asks(0, "!level PolarBlunk", &good);
    world.asks(HOUR - 1, "!museum PolarBlunk", &good);
    let line = world.line(3 * HOUR, "!museum PolarBlunk", &failed);
    assert!(line.ends_with(" (3h old)"), "{line}");
}

// The calculation of PolarBlunk's networth ends 2 seconds after the question.
fn networth(
    world: &mut World,
    second: u64,
    reads: &dyn Fn(&Fetch) -> Event,
    total: Result<f64, NetworthFailure>,
) -> Vec<Action> {
    let now = world.start + Duration::from_secs(second);
    let answer = |fetch: &Fetch| {
        if is_read(fetch) {
            reads(fetch)
        } else {
            good(fetch)
        }
    };
    let asks = prefix_from(99, "!networth PolarBlunk");
    let mut actions = check(&mut world.core, asks, &answer, now);
    let ended = now + Duration::from_secs(2);
    let calculated = Event::NetworthCalculated {
        player: POLARBLUNK,
        profile: "Apple".into(),
        total: total.map(only_total),
    };
    actions.extend(world.core.handle(calculated, ended));
    answers(&mut world.core, actions, ended)
}

#[test]
fn a_networth_that_ends_after_its_data_is_a_day_old_shows_23_hours() {
    let mut world = World::new();
    world.asks(0, "!networth PolarBlunk", &good);
    let line = "PolarBlunk (Apple) networth 7M, purse 5K, bank hidden (23h old)";
    let shown = networth(&mut world, 24 * HOUR - 1, &failed, Ok(7_000_000.0));
    assert!(shown.contains(&gc(line)), "{shown:?}");
}

#[test]
fn a_networth_with_an_unreadable_item_is_as_old_as_the_data_that_can_hold_the_item() {
    let hidden_museum = |fetch: &Fetch| match fetch {
        Fetch::Museum(_) => fetched(fetch.clone(), r#"{"success":true,"members":{}}"#),
        _ => good(fetch),
    };
    for (first, line) in [
        (
            &good as &dyn Fn(&Fetch) -> Event,
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known. (5h old)",
        ),
        (
            &hidden_museum,
            "PolarBlunk (Apple) has an item that Hybridge can't read, so the networth is not known.",
        ),
    ] {
        let mut world = World::new();
        world.asks(0, "!networth PolarBlunk", first);
        let unreadable = Err(NetworthFailure::Undecodable);
        let shown = networth(&mut world, 5 * HOUR, &only_profiles, unreadable);
        assert!(shown.contains(&gc(line)), "{shown:?}");
    }
}

#[test]
fn a_bridge_channel_shows_the_age_once_also_when_it_shows_the_line_of_the_game() {
    let censored = LEVEL.replace("Apple", "[censored]");
    for (label, word, line) in [
        ("a word of the line", "apple", censored.as_str()),
        ("a word of the text for the channel", "updated", LEVEL),
    ] {
        let mut world = World::with(settings().with_filtered_words(vec![word.into()]));
        world.asks(0, "!level PolarBlunk", &good);
        let shown = world.asks(5 * HOUR, "!level PolarBlunk", &failed);
        assert_eq!(shown.line, format!("{line} (5h old)"), "{label}");
        let post = shown.post.replace("**", "").replace('\\', "");
        assert_eq!(post, format!("{line} (5h old)"), "{label}");
    }
}

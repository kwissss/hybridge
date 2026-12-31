// The gain of up to 7 days behind the numbers of a stat command. The answers of Hypixel are written
// by hand, and a file of the player history holds the earlier ones.
use serde_json::{Value, json};

use super::bold_lines::last_post;
use super::fun::steve_types;
use super::lookups::prefix_from;
use super::networth::{only_total, profile_id};
use super::next_rank_promotions::failed;
use super::player_links::directory_knows;
use super::repeat_endings::tries_of;
use super::*;
use crate::config::{PlayerHistoryKeep, Setting};
use crate::player_history::PlayerHistory;
use crate::store::tests::Folder;

pub(super) const DAY: u64 = 86_400;
const HOUR: u64 = 3_600;

const PROFILES: Fetch = Fetch::Profiles(POLARBLUNK);

pub(super) fn profile(member: &Value) -> Value {
    json!({
        "profile_id": profile_id().to_string(),
        "cute_name": "Apple",
        "selected": true,
        "members": {POLARBLUNK.as_str(): member},
    })
}

pub(super) fn answer_with(profiles: &[Value]) -> String {
    json!({"success": true, "profiles": profiles}).to_string()
}

// What the member who asks sees in the game and in the bridge channel.
#[derive(Debug, PartialEq)]
pub(super) struct Shown {
    pub(super) line: String,
    pub(super) post: String,
}

pub(super) struct World {
    core: Core,
    start: Instant,
    history: PlayerHistory,
    _folder: Folder,
    // Without it, a test hands over the results itself.
    history_answers: bool,
    // Each question comes from another member, because each has a cooldown.
    asked: u64,
    // What the engine calculates.
    pub(super) networth: f64,
}

impl World {
    pub(super) fn new() -> Self {
        Self::with(settings(), "PolarBlunk")
    }

    // The player with the UUID of PolarBlunk has this name.
    pub(super) fn with(settings: Settings, player: &str) -> Self {
        let mut player_names = directory_knows(&["Steve"]);
        player_names.push(PlayerName {
            uuid: POLARBLUNK,
            name: player.into(),
            at: wall(0),
        });
        let kept = Kept {
            player_names,
            ..Kept::default()
        };
        let (core, start) = settled_core_with((settings, kept));
        let folder = Folder::new("gains");
        let forever = Setting {
            value: PlayerHistoryKeep::Forever,
            source: Source::Default,
        };
        let file = folder.0.join("player-history.db");
        let history = PlayerHistory::open(&file, &forever, wall(3), drop).unwrap();
        Self {
            core,
            start,
            history,
            _folder: folder,
            history_answers: true,
            asked: 0,
            networth: 0.0,
        }
    }

    // Somebody asked about the player so many seconds before the start.
    pub(super) fn read_before(&mut self, seconds: u64, profiles: &[Value]) {
        self.answered_before(seconds, PROFILES, answer_with(profiles));
    }

    pub(super) fn answered_before(&mut self, seconds: u64, fetch: Fetch, body: String) {
        let at = wall(3) - Duration::from_secs(seconds);
        let entry = PlayerHistoryEntry::Answer { fetch, body, at };
        self.history
            .write(&entry, at, u64::MAX)
            .expect("a record")
            .unwrap();
    }

    // The bridge calculated the networth of the profile of `profile` so many seconds before the
    // start.
    pub(super) fn calculated_before(
        &mut self,
        seconds: u64,
        total: f64,
        [bank, museum]: [bool; 2],
    ) {
        let at = wall(3) - Duration::from_secs(seconds);
        let entry = PlayerHistoryEntry::Networth(NetworthTotal {
            player: POLARBLUNK,
            profile: profile_id(),
            at,
            total,
            bank,
            museum,
        });
        self.history
            .write(&entry, at, u64::MAX)
            .expect("a total")
            .unwrap();
    }

    fn read(&self, question: &GainQuestion) -> Event {
        Event::PlayerHistoryRead {
            question: question.id,
            earlier: Some(self.history.earlier(question, || true).unwrap()),
        }
    }

    // The actions after the event, and after the answers of Hypixel and of the player history.
    fn run(&mut self, event: Event, answer: &dyn Fn(Fetch) -> Event, now: Instant) -> Vec<Action> {
        let mut actions = self.core.handle(event, now);
        let mut at = 0;
        while at < actions.len() {
            let event = match &actions[at] {
                Action::Fetch(fetch) => Some(answer(fetch.clone())),
                Action::KeepPlayerHistory(entry) => {
                    self.history
                        .write(entry, wall(3), u64::MAX)
                        .transpose()
                        .unwrap();
                    None
                }
                Action::ReadPlayerHistory(question) if self.history_answers => {
                    Some(self.read(question))
                }
                Action::CalculateNetworth {
                    player, profile, ..
                } => Some(Event::NetworthCalculated {
                    player: *player,
                    profile: profile.clone(),
                    total: Ok(only_total(self.networth)),
                }),
                _ => None,
            };
            actions.extend(
                event
                    .into_iter()
                    .flat_map(|event| self.core.handle(event, now)),
            );
            at += 1;
        }
        actions
    }

    fn shown(&mut self, actions: Vec<Action>, now: Instant) -> Shown {
        let shown = shown_over_time(&mut self.core, actions, now);
        let line = lines(&shown).pop().expect("a line");
        let post = last_post(&shown);
        Shown { line, post }
    }

    // The answer in the game to a question of guild chat, when Hypixel refuses the first try.
    pub(super) fn tries(&mut self, command: &str, answer: &dyn Fn(Fetch) -> Event) -> Vec<String> {
        self.history_answers = false;
        let actions = self.run(steve_types(command), answer, self.start);
        let result = self.read(questions(&actions)[0]);
        tries_of(&mut self.core, result, self.start)
    }

    // Whether the answer waits for the player history.
    pub(super) fn reads_history(&mut self, command: &str, answer: &dyn Fn(Fetch) -> Event) -> bool {
        self.asked += 1;
        let actions = self.run(prefix_from(self.asked, command), answer, self.start);
        !questions(&actions).is_empty()
    }

    pub(super) fn asks(
        &mut self,
        seconds: u64,
        command: &str,
        answer: &dyn Fn(Fetch) -> Event,
    ) -> Shown {
        self.asked += 1;
        let now = self.start + Duration::from_secs(seconds);
        let actions = self.run(prefix_from(self.asked, command), answer, now);
        self.shown(actions, now)
    }
}

// The lines in guild chat.
fn lines(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::SendInGame(line) => line.strip_prefix("gc ").map(String::from),
            _ => None,
        })
        .collect()
}

pub(super) fn found(profiles: &[Value]) -> impl Fn(Fetch) -> Event + use<> {
    let body = answer_with(profiles);
    move |fetch| fetched(fetch, &body)
}

// The answer about PolarBlunk with so many killed.
pub fn stoneworms(count: u64) -> String {
    answer_with(&[kills(&json!({"worm_5": count}))])
}

// What the core asks the player history about PolarBlunk when it reads 412 Stoneworms at wall(3).
pub fn question() -> GainQuestion {
    let mut world = World::new();
    let start = world.start;
    let answer = |fetch| fetched(fetch, &stoneworms(412));
    let actions = world.run(prefix_from(1, "!scatha PolarBlunk"), &answer, start);
    questions(&actions)[0].clone()
}

fn questions(actions: &[Action]) -> Vec<&GainQuestion> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::ReadPlayerHistory(question) => Some(question),
            _ => None,
        })
        .collect()
}

fn kills(kills: &Value) -> Value {
    profile(&json!({"player_stats": {"kills": kills}}))
}

// The line after these reads before the question, each so many seconds earlier.
pub(super) fn line_after(before: &[(u64, Value)], command: &str, now: &Value) -> String {
    let mut world = World::new();
    for (seconds, profile) in before {
        world.read_before(*seconds, std::slice::from_ref(profile));
    }
    world
        .asks(0, command, &found(std::slice::from_ref(now)))
        .line
}

#[test]
fn a_number_shows_what_it_gained_since_the_oldest_record_of_7_days() {
    let worms = |worms: u64| kills(&json!({"worm_5": worms, "scatha_10": 98}));
    for (label, before, expected) in [
        ("no record", vec![], "412"),
        ("no change", vec![(DAY, worms(412))], "412"),
        ("a number that fell", vec![(DAY, worms(413))], "412"),
        ("a gain", vec![(DAY, worms(411))], "412 (+1)"),
        (
            "the oldest of three records",
            vec![(6 * DAY, worms(100)), (DAY, worms(411)), (HOUR, worms(90))],
            "412 (+312)",
        ),
        ("7 days", vec![(7 * DAY, worms(411))], "412 (+1)"),
        ("a second more", vec![(7 * DAY + 1, worms(411))], "412"),
        (
            "a record that is 8 days old",
            vec![(8 * DAY, worms(100)), (DAY, worms(411))],
            "412 (+1)",
        ),
        (
            "an old record that was still unchanged 6 days ago",
            vec![(20 * DAY, worms(411)), (6 * DAY, worms(411))],
            "412 (+1)",
        ),
    ] {
        assert_eq!(
            line_after(&before, "!scatha PolarBlunk", &worms(412)),
            format!("PolarBlunk (Apple) killed {expected} Stoneworms and 98 Scathas (19%)."),
            "{label}"
        );
    }
}

#[test]
fn a_kind_that_is_missing_counts_as_0_only_in_an_object_that_is_there() {
    let now = kills(&json!({"worm_5": 1_500, "scatha_10": 1}));
    for (label, before, expected) in [
        (
            "the first Scatha",
            vec![(DAY, kills(&json!({"worm_5": 296})))],
            "1,500 (+1,204) Stoneworms and 1 (+1) Scatha (0%).",
        ),
        (
            "other mobs",
            vec![(DAY, kills(&json!({"zombie": 5})))],
            "1,500 (+1,500) Stoneworms and 1 (+1) Scatha (0%).",
        ),
        (
            "no kills in the record",
            vec![(DAY, profile(&json!({"player_stats": {}})))],
            "1,500 Stoneworms and 1 Scatha (0%).",
        ),
        (
            "kills only in the newer of two records",
            vec![
                (2 * DAY, profile(&json!({}))),
                (DAY, kills(&json!({"worm_5": 1_490}))),
            ],
            "1,500 (+10) Stoneworms and 1 (+1) Scatha (0%).",
        ),
    ] {
        assert_eq!(
            line_after(&before, "!scatha PolarBlunk", &now),
            format!("PolarBlunk (Apple) killed {expected}"),
            "{label}"
        );
    }
}

#[test]
fn each_number_of_a_line_counts_from_its_own_record() {
    let gifts = |gifts: Value| profile(&json!({"player_stats": {"gifts": gifts}}));
    let now = gifts(json!({"total_given": 50, "total_received": 40}));
    for (label, before, expected) in [
        (
            "a field that only the newer of two records has",
            vec![
                (2 * DAY, gifts(json!({"total_received": 10}))),
                (DAY, gifts(json!({"total_given": 45, "total_received": 35}))),
            ],
            "given 50 (+5) gifts and received 40 (+30).",
        ),
        (
            "a field that no record has",
            vec![(DAY, gifts(json!({"total_received": 10})))],
            "given 50 gifts and received 40 (+30).",
        ),
    ] {
        assert_eq!(
            line_after(&before, "!gifts PolarBlunk", &now),
            format!("PolarBlunk (Apple) has {expected}"),
            "{label}"
        );
    }
}

#[test]
fn a_profile_counts_from_its_own_records_also_after_a_new_name() {
    let of = |id: &str, name: &str, selected: bool, scathas: u64| {
        let mut profile = kills(&json!({"scatha_10": scathas}));
        profile["profile_id"] = id.into();
        profile["cute_name"] = name.into();
        profile["selected"] = selected.into();
        profile
    };
    let (first, second) = (
        profile_id().to_string(),
        "33333333-3333-3333-3333-333333333333",
    );
    let mut world = World::new();
    world.read_before(
        DAY,
        &[of(&first, "Lime", true, 10), of(second, "Pear", false, 100)],
    );
    let now = found(&[
        of(&first, "Apple", true, 12),
        of(second, "Pear", false, 105),
    ]);
    for (command, expected) in [
        (
            "!scatha PolarBlunk",
            "(Apple) killed 0 Stoneworms and 12 (+2)",
        ),
        (
            "!scatha PolarBlunk pear",
            "(Pear) killed 0 Stoneworms and 105 (+5)",
        ),
    ] {
        assert_eq!(
            world.asks(0, command, &now).line,
            format!("PolarBlunk {expected} Scathas (100%).")
        );
    }
}

// With 411 Stoneworms a day before the question, and 412 now.
fn a_gain_of_one() -> (World, impl Fn(Fetch) -> Event) {
    let mut world = World::new();
    world.read_before(DAY, &[kills(&json!({"worm_5": 411}))]);
    (world, found(&[kills(&json!({"worm_5": 412}))]))
}

const WITHOUT_GAIN: &str = "PolarBlunk (Apple) killed 412 Stoneworms and 0 Scathas (0%).";
const WITH_GAIN: &str = "PolarBlunk (Apple) killed 412 (+1) Stoneworms and 0 Scathas (0%).";

#[test]
fn a_failed_read_of_the_history_answers_at_once_without_gain() {
    let (mut world, now) = a_gain_of_one();
    world.history_answers = false;
    let start = world.start;
    let actions = world.run(steve_types("!scatha PolarBlunk"), &now, start);
    assert_eq!(lines(&actions), [""; 0]);
    let failed = Event::PlayerHistoryRead {
        question: questions(&actions)[0].id,
        earlier: None,
    };
    let actions = world.core.handle(failed, start);
    assert_eq!(lines(&actions), [WITHOUT_GAIN]);
}

#[test]
fn an_answer_waits_a_second_for_the_history_and_a_late_result_does_nothing() {
    for late_result_ends_the_wait in [false, true] {
        let (mut world, now) = a_gain_of_one();
        world.history_answers = false;
        let start = world.start;
        let after = |millis| start + Duration::from_millis(millis);
        let actions = world.run(prefix_from(1, "!scatha PolarBlunk"), &now, start);
        let result = || world.read(questions(&actions)[0]);
        let (first, late) = (result(), result());
        let early = world.core.handle(Event::Tick, after(999));
        assert_eq!(lines(&early), [""; 0]);
        let first = if late_result_ends_the_wait {
            first
        } else {
            Event::Tick
        };
        let actions = world.core.handle(first, after(1_000));
        assert_eq!(world.shown(actions, after(1_000)).line, WITHOUT_GAIN);
        let actions = world.core.handle(late, after(9_000));
        let shown = shown_over_time(&mut world.core, actions, after(9_000));
        assert_eq!(lines(&shown), [""; 0]);
    }
}

#[test]
fn two_questions_about_a_player_at_the_same_time_each_get_their_answer() {
    let of = |given: u64, worms: u64| {
        profile(&json!({"player_stats": {
            "gifts": {"total_given": given, "total_received": 1},
            "kills": {"worm_5": worms},
        }}))
    };
    let mut world = World::new();
    world.history_answers = false;
    world.read_before(DAY, &[of(5, 411)]);
    let (start, now) = (world.start, found(&[of(7, 412)]));
    let first = world
        .core
        .handle(prefix_from(1, "!scatha PolarBlunk"), start);
    assert!(first.contains(&Action::Fetch(PROFILES)));
    let second = world
        .core
        .handle(prefix_from(2, "!gifts PolarBlunk"), start);
    assert!(!second.contains(&Action::Fetch(PROFILES)));
    let actions = world.run(now(PROFILES), &now, start);
    let [scatha, gifts] = questions(&actions)[..] else {
        panic!("{actions:?}");
    };
    let mut answers = Vec::new();
    for question in [gifts, scatha] {
        let result = world.read(question);
        answers.extend(world.core.handle(result, start));
    }
    let mut shown = shown_over_time(&mut world.core, answers, start);
    // The question itself goes to the game first.
    let later = start + Duration::from_secs(6);
    shown.extend(shown_over_time(&mut world.core, vec![], later));
    let gifts = "PolarBlunk (Apple) has given 7 (+2) gifts and received 1.";
    let answers: Vec<String> = (lines(&shown).into_iter())
        .filter(|line| !line.starts_with("Alice: "))
        .collect();
    assert_eq!(answers, [gifts, WITH_GAIN]);
}

// The history has more than the 7 days before the data, and less than the 7 days before the
// question.
#[test]
fn the_gain_of_data_that_the_bridge_kept_counts_back_from_the_time_of_the_data() {
    let mut world = World::new();
    let worms = |count: u64| kills(&json!({"worm_5": count}));
    world.read_before(7 * DAY + 1, &[worms(1)]);
    world.read_before(7 * DAY, &[worms(411)]);
    let now = found(&[worms(412)]);
    assert_eq!(world.asks(0, "!scatha PolarBlunk", &now).line, WITH_GAIN);
    let no_request = |fetch| panic!("{fetch:?}");
    let from_memory = world.asks(1_800, "!scatha PolarBlunk", &no_request);
    assert_eq!(from_memory.line, WITH_GAIN);
    let failed = |fetch| failed(&fetch);
    let old = world.asks(5 * HOUR, "!scatha PolarBlunk", &failed);
    assert_eq!(old.line, format!("{WITH_GAIN} (5h old)"));
    let post = "**PolarBlunk** (Apple) killed **412** (+1) Stoneworms and **0** Scathas (0%).\n\
                -# Updated <t:1700000003:R>.";
    assert_eq!(old.post, post);
}

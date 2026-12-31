// The read of the list of collections that a lookup needs, and any text in place of an item.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use serde_json::json;

use super::bestiary::answered;
use super::collections::{UNKNOWN, collections, profile};
use super::fun::steve_types;
use super::lookups::{answers, prefix_from, uuid};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;
use crate::api::price_tables;

const NO_LIST: &str = "The list of collections is not available. Try again later.";
const LOTUS: &str = "Lotus data for PolarBlunk (Apple): 10/11 (239,447/250,000)";
const DAY: u64 = 86_400;

fn down() -> Event {
    fetched_with_limit(Fetch::Collections, 503, "<html>", None)
}

fn lotuses() -> String {
    profile(json!({ "LOTUS": 239_447 }))
}

struct Bridge {
    core: Core,
    start: Instant,
}

impl Bridge {
    fn new() -> Self {
        let (core, start) = settled_core_with(knows_steve());
        Self { core, start }
    }

    // What Steve gets in the game after these seconds, and the requests that it takes.
    fn asks(
        &mut self,
        seconds: u64,
        command: &str,
        list: fn() -> Event,
    ) -> (Vec<Action>, Vec<Fetch>) {
        let now = self.start + Duration::from_secs(seconds);
        let event = steve_types(command);
        let (actions, requests) = answered(&mut self.core, event, now, &lotuses(), list);
        (answers(&mut self.core, actions, now), requests)
    }

    fn reads(&mut self, seconds: u64, list: fn() -> Event) -> bool {
        let (sent, requests) = self.asks(seconds, "!coll PolarBlunk lotus", list);
        assert_eq!(sent, [gc(LOTUS)], "{seconds}");
        requests.contains(&Fetch::Collections)
    }

    fn member_list_came(&mut self, seconds: u64) {
        member_list_came(&mut self.core, self.start + Duration::from_secs(seconds));
    }
}

#[test]
fn the_list_is_read_at_the_first_question_and_again_after_a_day() {
    let mut bridge = Bridge::new();
    assert!(bridge.reads(0, collections));
    assert!(!bridge.reads(10, collections));
    let (sent, requests) = bridge.asks(20, "!coll PolarBlunk redsand", collections);
    let red_sand = "Red Sand data for PolarBlunk (Apple): 0/8 (0/50)";
    assert_eq!((sent, requests), (vec![gc(red_sand)], vec![]));
    bridge.member_list_came(DAY - 60);
    assert!(!bridge.reads(DAY - 10, collections));
    assert!(bridge.reads(DAY, collections));
    assert!(!bridge.reads(DAY + 10, collections));
}

#[test]
fn members_who_ask_before_the_list_comes_share_one_read() {
    let (mut core, now) = settled_core_with(knows_steve());
    let asked = |actions: &[Action]| {
        let fetch = Action::Fetch(Fetch::Collections);
        actions.iter().filter(|action| **action == fetch).count()
    };
    let first = core.handle(steve_types("!coll PolarBlunk lotus"), now);
    assert_eq!(asked(&first), 1);
    let second = core.handle(prefix_from(7, "!coll PolarBlunk mithril"), now);
    assert_eq!(asked(&second), 0);
    let mut actions = core.handle(collections(), now);
    assert_eq!(asked(&actions), 0);
    actions.extend(core.handle(fetched(uuid("polarblunk"), MOJANG_POLARBLUNK), now));
    actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), &lotuses()), now));
    // An answer without a number that can have a gain does not wait for the player history.
    assert_eq!(
        answers(&mut core, actions, now),
        [
            gc("Mithril data for PolarBlunk (Apple): 0/9 (0/50)"),
            gc(LOTUS),
        ]
    );
}

#[test]
fn after_a_failed_read_the_old_list_stays_in_use() {
    let mut bridge = Bridge::new();
    assert!(bridge.reads(0, collections));
    bridge.member_list_came(DAY - 60);
    assert!(bridge.reads(DAY, down));
    // The next try waits for a minute.
    assert!(!bridge.reads(DAY + 50, down));
    assert!(bridge.reads(DAY + 70, collections));
    assert!(!bridge.reads(DAY + 200, collections));
}

#[test]
fn without_a_list_the_answer_says_so() {
    let mut bridge = Bridge::new();
    for (seconds, requests) in [
        (0, vec![Fetch::Collections]),
        (50, vec![]),
        (60, vec![Fetch::Collections]),
    ] {
        let got = bridge.asks(seconds, "!coll PolarBlunk lotus", down);
        assert_eq!(got, (vec![gc(NO_LIST)], requests), "{seconds}");
    }
    assert!(bridge.reads(130, collections));
}

#[test]
fn an_answer_without_a_collection_counts_as_a_failed_read() {
    let items = r#""collections":{"MINING":{"items":{"ICE":{"name":"Ice","tiers":[]}}}}"#;
    for body in [
        "<html>",
        "{}",
        r#"{"success":true}"#,
        r#"{"success":true,"collections":{"MINING":{"items":{}}}}"#,
        &format!(r#"{{"success":false,{items}}}"#),
    ] {
        let table = price_tables::table(&Fetch::Collections, body);
        assert!(table.is_err(), "{body}");
    }
    let (sent, _) = Bridge::new().asks(0, "!coll PolarBlunk lotus", || {
        fetched(Fetch::Collections, "<html>")
    });
    assert_eq!(sent, [gc(NO_LIST)]);
}

// A new collection can come in a form that the bridge does not know yet.
#[test]
fn a_collection_that_the_adapter_cannot_read_leaves_the_others() {
    for other in [
        r#"{"name":5,"tiers":[]}"#,
        r#"{"name":"Ice"}"#,
        r#"{"name":"Ice","tiers":[{"tier":1}]}"#,
    ] {
        let body = format!(
            r#"{{"success":true,"collections":{{"MINING":{{"items":{{"ICE":{other},"SAND:1":
            {{"name":"Red Sand","tiers":[{{"amountRequired":50}},{{"amountRequired":500}}]}}}}}}}}}}"#
        );
        assert_eq!(
            price_tables::table(&Fetch::Collections, &body).unwrap(),
            r#"[["SAND:1","Red Sand",[50,500]]]"#,
            "{other}"
        );
    }
}

#[test]
fn a_collection_and_another_lookup_of_one_player_send_one_request_to_hypixel() {
    let mut bridge = Bridge::new();
    let (_, requests) = bridge.asks(0, "!coll PolarBlunk lotus", collections);
    let [list, name] = [Fetch::Collections, uuid("polarblunk")];
    assert_eq!(requests, [list, name, Fetch::Profiles(POLARBLUNK)]);
    let (sent, requests) = bridge.asks(59 * 60, "!skills PolarBlunk", collections);
    assert_eq!((sent.len(), requests), (1, vec![]));
}

#[test]
fn without_an_api_key_no_request_goes_out() {
    let (mut core, now) = settled_core_with((settings().with_lookups(false), knows_steve()));
    let command = steve_types("!coll PolarBlunk lotus");
    let (actions, requests) = answered(&mut core, command, now, "", collections);
    assert_eq!(requests, []);
    let text = "Lookups need a Hypixel key. The person who hosts the bridge can set one.";
    assert_eq!(answers(&mut core, actions, now), [gc(text)]);
}

fn typed_item() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(vec![
            "lotus",
            "red",
            "sand",
            "log ",
            "oak",
            "7",
            " ",
            ": ",
            "|",
            "§c",
            "/gc",
            "\n",
            "<@5>",
            "**",
            "🍕",
            "https://example.com/a",
        ])
        .prop_map(String::from),
        "[a-z ]{1,60}",
        any::<String>(),
    ];
    prop::collection::vec(piece, 1..8).prop_map(|pieces| pieces.concat())
}

// Each answer about PolarBlunk names only what the list holds.
fn is_known_answer(line: &str) -> bool {
    let names = "Cocoa Beans|Mushroom|Sand|Gold Ingot|Mithril|Red Sand|Oak Log|Dark Oak Log|\
                 Pufferfish|Half-Eaten Carrot";
    let nothing = format!(r"^(?:{names}) data for PolarBlunk \(Apple\): 0/\d+ \(0/\d+\)$");
    let hint = "Name a player and a collection, for example !collection me Mithril.";
    [UNKNOWN, LOTUS, hint].contains(&line) || regex::Regex::new(&nothing).unwrap().is_match(line)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_item_gives_at_most_one_safe_line_without_the_typed_text(item in typed_item()) {
        let command = format!("!coll PolarBlunk {item}");
        for (event, most) in [
            (steve_types(&command), 1),
            // The relayed command takes up to four lines before the answer.
            (prefix_from(7, &command), 5),
        ] {
            let relayed = most > 1;
            let (mut core, now) = settled_core_with(knows_steve());
            let (actions, _) = answered(&mut core, event, now, &lotuses(), collections);
            let sent = echoed_parts(&mut core, actions, now);
            prop_assert!(sent.len() <= most, "{sent:?}");
            let lines: Vec<&str> = (sent.iter())
                .filter_map(|action| match action {
                    Action::SendInGame(line) => line.strip_prefix("gc "),
                    _ => None,
                })
                .filter(|line| {
                    !(relayed && (line.starts_with("Alice: ") || line.starts_with('➩')))
                })
                .collect();
            if relayed {
                prop_assert_eq!(lines.len(), 1);
            }
            for line in lines {
                prop_assert!(is_known_answer(line), "{line}");
            }
        }
    }
}

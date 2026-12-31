// The read of the bestiary table that a family or an area needs, and any text in place of their
// names.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::bestiary::{UNKNOWN, answered, families, profile};
use super::fun::steve_types;
use super::lookups::{answers, prefix_from, uuid};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;
use crate::api::price_tables;

const NO_TABLE: &str = "The list of bestiary families is not available. Try again later.";
const TIKI: &str = "Wiki Tiki data for PolarBlunk (Apple) k/d (kdr): 211/0";
const DAY: u64 = 86_400;

fn down() -> Event {
    fetched_with_limit(Fetch::BestiaryFamilies, 503, "<html>", None)
}

fn killed_tikis() -> String {
    profile(&[("wiki_tiki_400", 211)], &[])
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
        table: fn() -> Event,
    ) -> (Vec<Action>, Vec<Fetch>) {
        let now = self.start + Duration::from_secs(seconds);
        let event = steve_types(command);
        let (actions, requests) = answered(&mut self.core, event, now, &killed_tikis(), table);
        (answers(&mut self.core, actions, now), requests)
    }

    fn reads(&mut self, seconds: u64, table: fn() -> Event) -> bool {
        let (sent, requests) = self.asks(seconds, "!be PolarBlunk wiki tiki", table);
        assert_eq!(sent, [gc(TIKI)], "{seconds}");
        requests.contains(&Fetch::BestiaryFamilies)
    }

    fn member_list_came(&mut self, seconds: u64) {
        member_list_came(&mut self.core, self.start + Duration::from_secs(seconds));
    }
}

#[test]
fn the_table_is_read_at_the_first_question_and_again_after_a_day() {
    let mut bridge = Bridge::new();
    assert!(bridge.reads(10, families));
    let (_, requests) = bridge.asks(15, "!be PolarBlunk", families);
    assert!(!requests.contains(&Fetch::BestiaryFamilies));
    assert!(!bridge.reads(20, families));
    let (sent, requests) = bridge.asks(30, "!be PolarBlunk lotus atoll", families);
    let nothing = "PolarBlunk (Apple) has no Lotus Atoll kills or deaths.";
    assert_eq!((sent, requests), (vec![gc(nothing)], vec![]));
    bridge.member_list_came(DAY - 60);
    assert!(!bridge.reads(9 + DAY, families));
    assert!(bridge.reads(20 + DAY, families));
    assert!(!bridge.reads(30 + DAY, families));
}

#[test]
fn members_who_ask_before_the_table_comes_share_one_read() {
    let (mut core, now) = settled_core_with(knows_steve());
    let asked = |actions: &[Action]| {
        let fetch = Action::Fetch(Fetch::BestiaryFamilies);
        actions.iter().filter(|action| **action == fetch).count()
    };
    let first = core.handle(steve_types("!be PolarBlunk wiki tiki"), now);
    assert_eq!(asked(&first), 1);
    let second = core.handle(prefix_from(7, "!be PolarBlunk lotus atoll"), now);
    assert_eq!(asked(&second), 0);
    let mut actions = core.handle(families(), now);
    assert_eq!(asked(&actions), 0);
    actions.extend(core.handle(fetched(uuid("polarblunk"), MOJANG_POLARBLUNK), now));
    let body = killed_tikis();
    actions.extend(core.handle(fetched(Fetch::Profiles(POLARBLUNK), &body), now));
    // An answer without a number that can have a gain does not wait for the player history.
    assert_eq!(
        answers(&mut core, actions, now),
        [
            gc("PolarBlunk (Apple) has no Lotus Atoll kills or deaths."),
            gc(TIKI),
        ]
    );
}

#[test]
fn after_a_failed_read_the_old_table_stays_in_use() {
    let mut bridge = Bridge::new();
    assert!(bridge.reads(0, families));
    bridge.member_list_came(DAY - 60);
    assert!(bridge.reads(DAY, down));
    // The next try waits for a minute.
    assert!(!bridge.reads(DAY + 50, down));
    assert!(bridge.reads(DAY + 70, families));
    assert!(!bridge.reads(DAY + 200, families));
}

#[test]
fn without_a_table_only_a_family_or_an_area_has_no_answer() {
    let mut bridge = Bridge::new();
    let unavailable = |(sent, requests), expected: &[Fetch]| {
        assert_eq!((sent, requests), (vec![gc(NO_TABLE)], expected.to_vec()));
    };
    let read = [Fetch::BestiaryFamilies];
    unavailable(bridge.asks(0, "!be PolarBlunk wiki tiki", down), &read);
    unavailable(bridge.asks(50, "!be PolarBlunk the end", down), &[]);
    let (sent, requests) = bridge.asks(60, "!be PolarBlunk", down);
    let milestone = "PolarBlunk (Apple) bestiary milestone 371, counting claimed rewards";
    assert_eq!(sent, [gc(milestone)]);
    assert!(requests.contains(&Fetch::BestiaryFamilies));
    unavailable(bridge.asks(70, "!be PolarBlunk wiki tiki", down), &[]);
    assert!(bridge.reads(140, families));
}

#[test]
fn an_answer_without_a_family_counts_as_a_failed_read() {
    for body in ["<html>", "[]", "{}", r#"{"brackets":{"1":[1]}}"#] {
        let table = price_tables::table(&Fetch::BestiaryFamilies, body);
        assert!(table.is_err(), "{body}");
    }
    let (sent, _) = Bridge::new().asks(0, "!be PolarBlunk wiki tiki", || {
        fetched(Fetch::BestiaryFamilies, "<html>")
    });
    assert_eq!(sent, [gc(NO_TABLE)]);
}

// A new family can come in a form that the bridge does not know yet.
#[test]
fn a_family_that_the_adapter_cannot_read_leaves_the_others() {
    let family = |change: &str| {
        let mob = r#""name":"§aBat","mobs":["bat_1"],"bracket":1,"cap":5"#;
        format!(
            r#"{{"brackets":{{"1":[2,5,9]}},"hub":{{"name":"Hub","mobs":[{{{mob}}},{{{mob},{change}}}]}}}}"#
        )
    };
    for change in [
        r#""name":5"#,
        r#""mobs":[1]"#,
        r#""bracket":2"#,
        r#""bracketType":"BIRDS""#,
        r#""cap":null"#,
    ] {
        assert_eq!(
            price_tables::table(&Fetch::BestiaryFamilies, &family(change)).unwrap(),
            r#"[["§aBat",["Hub"],["bat_1"],[2,5]]]"#,
            "{change}"
        );
    }
}

#[test]
fn a_family_and_the_milestone_of_one_player_send_one_request_to_hypixel() {
    let mut bridge = Bridge::new();
    let (_, requests) = bridge.asks(0, "!be PolarBlunk wiki tiki", families);
    let [table, name] = [Fetch::BestiaryFamilies, uuid("polarblunk")];
    assert_eq!(requests, [table, name, Fetch::Profiles(POLARBLUNK)]);
    let (_, requests) = bridge.asks(59 * 60, "!be PolarBlunk", families);
    assert_eq!(requests, []);
}

#[test]
fn without_an_api_key_no_request_goes_out() {
    let (mut core, now) = settled_core_with((settings().with_lookups(false), knows_steve()));
    let command = steve_types("!be PolarBlunk wiki tiki");
    let (actions, requests) = answered(&mut core, command, now, "", families);
    assert_eq!(requests, []);
    assert_eq!(
        answers(&mut core, actions, now),
        [gc(
            "Lookups need a Hypixel key. The person who hosts the bridge can set one."
        )]
    );
}

fn typed_name() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(vec![
            "wiki",
            "tiki",
            "end",
            "the ",
            "spooky",
            "lotus",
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

// Each answer about PolarBlunk names only what the table holds.
fn is_known_answer(line: &str) -> bool {
    let names = "Tiki|Wiki Tiki|Bat|Enderman|Blaze|Titanoboa|Alligator|Spider's Den|The End|\
                 Crimson Isle|Spooky Festival|Fishing|Backwater Bayou|Catacombs|Lotus Atoll|\
                 Torrhus Canyon|Private Island|Arachne's Brood|Voidling Extremist|\
                 Barbarian Duke X|Flaming Spider|Kada Knight|Magma Boss|\
                 Magma Cube Rider|Millennia-Aged Blaze|Mushroom Bull|Smoldering Blaze|\
                 Wither Spectre|Crazy Witch|Scary Jerry|Jumpin' Jack|Atoll Croaker|\
                 Drowned Captain|Frog Prince";
    let nothing = format!(r"^PolarBlunk \(Apple\) has no (?:{names}) kills or deaths\.$");
    let fixed = [
        UNKNOWN,
        TIKI,
        "Fishing bestiary for PolarBlunk (Apple) k/d (kdr): Wiki Tiki 211/0",
        "PolarBlunk (Apple) bestiary milestone 371, counting claimed rewards",
    ];
    fixed.contains(&line) || regex::Regex::new(&nothing).unwrap().is_match(line)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        ..ProptestConfig::with_failure_persistence(
            FileFailurePersistence::WithSource("proptest-regressions"),
        )
    })]

    #[test]
    fn any_family_gives_at_most_one_safe_line_without_the_typed_text(name in typed_name()) {
        let command = format!("!be PolarBlunk {name}");
        for (event, most) in [
            (steve_types(&command), 1),
            // The relayed command takes up to four lines before the answer.
            (prefix_from(7, &command), 5),
        ] {
            let relayed = most > 1;
            let (mut core, now) = settled_core_with(knows_steve());
            let (actions, _) = answered(&mut core, event, now, &killed_tikis(), families);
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

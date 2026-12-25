// The item that a member means, as the answers of /bz and /ah name it.
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use super::interaction_answers::slash_with;
use super::market_prices::{answered_by, game_answer, prices_core, recorded, table};
use super::soopy::steve_types;
use super::*;

// The name in an answer with a price.
fn found(command: &str) -> String {
    named(&game_answer(command))
}

fn named(answer: &str) -> String {
    let pattern = r"^(?:Bazaar data for (.+): insta-buy: .+|Lowest BIN for (.+) is .+)$";
    let pattern = regex::Regex::new(pattern).unwrap();
    let groups = pattern.captures(answer).expect(answer);
    (groups.get(1).or(groups.get(2))).unwrap().as_str().into()
}

fn assert_found(cases: &[(&str, &str)]) {
    for (command, name) in cases {
        assert_eq!(found(command), *name, "{command}");
    }
}

#[test]
fn an_exact_name_wins() {
    assert_found(&[
        ("!bz enchanted diamond", "Enchanted Diamond"),
        ("!bz ENCHANTED DIAMOND BLOCK", "Enchanted Diamond Block"),
        ("!ah new year cake", "New Year Cake"),
        ("!ah Aspect of the End", "Aspect of the End"),
    ]);
}

#[test]
fn the_starts_of_words_in_their_order_find_the_shortest_name() {
    assert_found(&[
        ("!bz e dia block", "Enchanted Diamond Block"),
        ("!bz e dia", "Enchanted Diamond"),
        ("!bz recomb", "Recombobulator 3000"),
        ("!bz young frag", "Young Dragon Fragment"),
        ("!ah end", "Aspect of the End"),
        ("!ah cake 100", "New Year Cake 100"),
    ]);
    assert!(game_answer("!bz block diamond e").starts_with("No item"));
}

#[test]
fn a_small_typo_finds_the_closest_name() {
    assert_found(&[
        ("!bz boster cookie", "Booster Cookie"),
        ("!bz enchanetd diamondb lock", "Enchanted Diamond Block"),
        ("!ah hyperoin", "Hyperion"),
        ("!ah terminatr", "Terminator"),
    ]);
    assert!(game_answer("!ah hyxxxion").starts_with("No item"));
}

#[test]
fn a_nickname_finds_an_item_whose_name_shares_no_words() {
    assert_found(&[
        ("!ah hype", "Hyperion"),
        ("!ah god pot", "God Potion"),
        ("!ah AOTE", "Aspect of the End"),
        ("!ah gdrag", "Legendary Golden Dragon Pet"),
        ("!bz fpb", "Fuming Potato Book"),
    ]);
}

// A number is no start of a longer one, or Sharpness 1 would find another level.
#[test]
fn a_number_and_a_roman_numeral_mean_the_same() {
    assert_found(&[
        ("!bz sharpness 7", "Sharpness 7"),
        ("!bz sharpness VII", "Sharpness 7"),
        ("!bz sharp vii", "Sharpness 7"),
        ("!bz efficiency x", "Efficiency 10"),
    ]);
    for command in ["!bz efficiency 1", "!bz efficiency i", "!bz sharpness 5"] {
        assert!(game_answer(command).starts_with("No item"), "{command}");
    }
    assert_eq!(
        game_answer("!ah cactus knife mk 2"),
        "Nobody sells Cactus Knife Mk. II as BIN right now."
    );
}

#[test]
fn an_item_without_a_name_from_hypixel_gets_one_from_its_id() {
    assert_found(&[
        // A pet, with its rarity, and with its level.
        ("!ah legendary black cat pet", "Legendary Black Cat Pet"),
        ("!ah black cat 100", "Legendary Black Cat Pet Level 100"),
        ("!ah purranormal", "Purranormal Black Cat Skin"),
        ("!ah necron dye", "Necron Dye"),
        ("!ah charcoal", "Charcoal"),
        ("!ah pestilence rune", "Pestilence Rune 3"),
        // Enchantments, where most ultimate ones drop that word.
        ("!bz soul eater 5", "Soul Eater 5"),
        ("!bz ultimate wise 5", "Ultimate Wise 5"),
        ("!bz duplex", "Duplex 1"),
        ("!bz drain", "Drain 5"),
        // A shard and an essence.
        ("!bz zealot shard", "Zealot Shard"),
        ("!bz field mouse", "Field Mouse Shard"),
        ("!bz wither essence", "Wither Essence"),
    ]);
}

#[test]
fn an_item_whose_id_is_not_its_name_gets_the_name_of_the_game() {
    for (id, typed, name) in [
        ("SNOW_UNION", "snow union", "Snow Union I"),
        // The colon of "Abiphone Flip: Volcano" would give the answer another look.
        (
            "ABIPHONE_FLIP_VOLCANO",
            "abiphone flip volcano",
            "Abiphone Flip Volcano",
        ),
    ] {
        let (mut core, now) = prices_core(settings());
        let bins = |fetch: &Fetch| match fetch {
            Fetch::LowestBins => table(fetch, &format!(r#"{{"{id}":2.0}}"#)),
            fetch => recorded(fetch),
        };
        let command = steve_types(&format!("!ah {typed}"));
        let (actions, _) = answered_by(&mut core, command, now, bins);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(&format!("Lowest BIN for {name} is 2"))],
            "{id}"
        );
    }
}

// Sharpness 6 has more trade than Sharpness 7. The Legendary Black Cat comes before the Mythic
// one by the alphabet, and in this table it costs more.
#[test]
fn of_two_equal_matches_the_trade_or_the_alphabet_decides() {
    assert_found(&[
        ("!bz sharpness", "Sharpness 6"),
        ("!ah black cat pet", "Legendary Black Cat Pet"),
    ]);
    let (mut core, now) = prices_core(settings());
    let bins = |fetch: &Fetch| match fetch {
        Fetch::LowestBins => table(
            fetch,
            r#"{"PET-BLACK_CAT-MYTHIC":1.0,"PET-BLACK_CAT-LEGENDARY":2.0}"#,
        ),
        fetch => recorded(fetch),
    };
    let (actions, _) = answered_by(&mut core, steve_types("!ah black cat"), now, bins);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Lowest BIN for Legendary Black Cat Pet is 2")]
    );
}

// By the alphabet, "Ancient" comes before "Legendary".
#[test]
fn a_skin_comes_after_an_equal_match_that_is_no_skin() {
    for (typed, name) in [
        ("golden dragon", "Legendary Golden Dragon Pet"),
        ("golden dragon skin", "Ancient Golden Dragon Skin"),
    ] {
        let (mut core, now) = prices_core(settings());
        let bins = |fetch: &Fetch| match fetch {
            Fetch::LowestBins => table(
                fetch,
                r#"{"ANCIENT_GOLDEN_DRAGON_SKIN":2.0,"PET-GOLDEN_DRAGON-LEGENDARY":2.0}"#,
            ),
            fetch => recorded(fetch),
        };
        let command = steve_types(&format!("!ah {typed}"));
        let (actions, _) = answered_by(&mut core, command, now, bins);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            [gc(&format!("Lowest BIN for {name} is 2"))]
        );
    }
}

// Each answer without its item. A name in it is one of the tables and not the typed text.
fn is_known_answer(line: &str) -> bool {
    let fixed = [
        "No item has that name. Check the spelling.",
        "Name an item, for example !bz Booster Cookie.",
        "Name an item, for example !ah Hyperion.",
    ];
    let named = [
        r"^Bazaar data for (.+): insta-buy: (?:none|[0-9.]+[KMB]?), insta-sell: (?:none|[0-9.]+[KMB]?)$",
        r"^Lowest BIN for (.+) is [0-9.]+[KMB]?$",
        r"^Nobody sells (.+) as BIN right now\.$",
        r"^(.+) is not on the bazaar\. Try !ah .+\.$",
        r"^(.+) is not on the auction house\. Try !bz .+\.$",
    ];
    fixed.contains(&line)
        || named.iter().any(|pattern| {
            let groups = regex::Regex::new(pattern).unwrap().captures(line);
            groups.is_some_and(|groups| ITEM_NAMES.contains(&&groups[1]))
        })
}

// The names of all items in the three recorded tables.
const ITEM_NAMES: &[&str] = &[
    "Aspect of the End",
    "Booster Cookie",
    "Cactus Knife Mk. II",
    "Cayenne 3",
    "Celestial Necron's Helmet Skin",
    "Charcoal",
    "Dirt",
    "Drain 5",
    "Duplex 1",
    "Efficiency 10",
    "Enchanted Carrot on a Stick",
    "Enchanted Diamond",
    "Enchanted Diamond Block",
    "Field Mouse Shard",
    "Fuming Potato Book",
    "God Potion",
    "Hyperion",
    "Juju Shortbow",
    "Legendary Black Cat Pet",
    "Legendary Black Cat Pet Level 100",
    "Legendary Golden Dragon Pet",
    "Mythic Black Cat Pet",
    "Necron Dye",
    "Necron's Handle",
    "New Year Cake",
    "New Year Cake 100",
    "New Year Cake 40",
    "Perfect Ruby Gemstone",
    "Pestilence Rune 3",
    "Purranormal Black Cat Skin",
    "Recombobulator 3000",
    "Sharpness 6",
    "Sharpness 7",
    "Sinseeker Scythe",
    "Solved Rubix Prism",
    "Soul Eater 5",
    "Spruce Log",
    "Terminator",
    "Turbo Rose 2",
    "Ultimate Wise 5",
    "Wither Essence",
    "Young Dragon Fragment",
    "Zealot Shard",
];

fn typed_item() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        prop::sample::select(vec![
            "hyperion",
            "enchanted",
            "dia",
            "vii",
            "7",
            "black cat",
            "necron's",
            " ",
            ": ",
            "|",
            "§c",
            "https://example.com/a",
            "/gc",
            "\n",
            "<@5>",
            "🍕",
        ])
        .prop_map(String::from),
        "[a-z ]{1,60}",
        any::<String>(),
    ];
    prop::collection::vec(piece, 0..8).prop_map(|pieces| pieces.concat())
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
        for name in ["bz", "ah"] {
            for (event, most) in [
                (steve_types(&format!("!{name} {item}")), 1),
                // The relayed command takes up to four lines before the answer.
                (slash_with(GUILD_CHANNEL, name, &[&item]), 5),
            ] {
                let relayed = most > 1;
                let (mut core, now) = prices_core(settings());
                let (actions, _) = answered_by(&mut core, event, now, recorded);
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
}

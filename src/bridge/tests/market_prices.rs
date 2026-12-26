use super::interaction_answers::slash_with;
use super::soopy::steve_types;
use super::*;
use crate::api::price_tables;

// Recorded on 2026-12-25 from Hypixel's /v2/skyblock/bazaar and /v2/resources/skyblock/items and
// from lb.tricked.dev, cut down to a few items, the first two orders of each product, and a few
// fields of each item.
const BAZAAR: &str = include_str!("fixtures/hypixel_bazaar.json");
const ITEMS: &str = include_str!("fixtures/hypixel_items.json");
const LOWEST_BINS: &str = include_str!("fixtures/lowest_bins.json");

// The patterns from formats_default.json of shrimple-guild/pridge at commit 480d447.
const PRIDGE_BAZAAR: &str = r"^Bazaar data for (.+): insta-buy: (.+), insta-sell: (.+)$";
const PRIDGE_LOWEST_BIN: &str = r"^Lowest BIN for (.+) is (.+)$";

const NO_SUCH_ITEM: &str = "No item has that name. Check the spelling.";
const HYPIXEL_DOWN: &str = "The Hypixel API is not available. Try again later.";
const AUCTIONS_DOWN: &str = "The auction prices are not available. Try again later.";
const ONLY_NOT_ON_BAZAAR: &str = "The bazaar has no item with that name, and the auction prices are not available. Try again later.";
const ONLY_NOT_ON_AUCTIONS: &str = "The auction house has no item with that name, and the bazaar prices are not available. Try again later.";

fn body_of(fetch: &Fetch) -> &'static str {
    match fetch {
        Fetch::Bazaar => BAZAAR,
        Fetch::ItemNames => ITEMS,
        Fetch::LowestBins => LOWEST_BINS,
        fetch => panic!("{fetch:?} is about no price"),
    }
}

fn asked(actions: &[Action]) -> Vec<Fetch> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Fetch(fetch) if fetch.source() == crate::bridge::Source::Prices => {
                Some(fetch.clone())
            }
            _ => None,
        })
        .collect()
}

// What the API adapter sends after an answer with this body.
pub(super) fn table(fetch: &Fetch, body: &str) -> Event {
    fetched(
        fetch.clone(),
        &price_tables::table(fetch, body).expect("a table"),
    )
}

fn down(fetch: &Fetch) -> Event {
    fetched_with_limit(fetch.clone(), 503, "<html>", None)
}

// The event, and then an answer to each request that follows from it. The requests come back too.
pub(super) fn answered_by(
    core: &mut Core,
    event: Event,
    now: Instant,
    answer: impl Fn(&Fetch) -> Event,
) -> (Vec<Action>, Vec<Fetch>) {
    let mut actions = core.handle(event, now);
    let mut requests = asked(&actions);
    let mut at = 0;
    while let Some(fetch) = requests.get(at).cloned() {
        let more = core.handle(answer(&fetch), now);
        requests.extend(asked(&more));
        actions.extend(more);
        at += 1;
    }
    (actions, requests)
}

pub(super) fn recorded(fetch: &Fetch) -> Event {
    table(fetch, body_of(fetch))
}

pub(super) fn prices_core(settings: Settings) -> (Core, Instant) {
    settled_core_with((settings, knows_steve()))
}

fn game_answer_with(
    settings: Settings,
    command: &str,
    answer: impl Fn(&Fetch) -> Event,
) -> (String, Vec<Fetch>) {
    let (mut core, now) = prices_core(settings);
    let (actions, requests) = answered_by(&mut core, steve_types(command), now, answer);
    let sent = sends_over_time(&mut core, actions, now);
    let [Action::SendInGame(line)] = sent.as_slice() else {
        panic!("{command}: {sent:?}");
    };
    (line.strip_prefix("gc ").unwrap().into(), requests)
}

pub(super) fn game_answer(command: &str) -> String {
    game_answer_with(settings(), command, recorded).0
}

// The text on the card of a slash command outside the bridge channels.
fn card_answer_with(
    settings: Settings,
    name: &str,
    item: &str,
    answer: impl Fn(&Fetch) -> Event,
) -> String {
    let (mut core, now) = prices_core(settings);
    let event = slash_with(OTHER_CHANNEL, name, &[item]);
    let (actions, _) = answered_by(&mut core, event, now, answer);
    let cards: Vec<_> = (actions.iter())
        .filter_map(|action| match action {
            Action::EditResponse { card, .. } => Some(card_text(card)),
            _ => None,
        })
        .collect();
    let [card] = cards.as_slice() else {
        panic!("/{name} {item}: {actions:?}");
    };
    card.clone()
}

fn card_answer(name: &str, item: &str) -> String {
    card_answer_with(settings(), name, item, recorded)
}

fn matches(pattern: &str, answer: &str) -> bool {
    regex::Regex::new(pattern).unwrap().is_match(answer)
}

#[test]
fn bz_answers_in_the_shape_of_pridge_with_the_first_orders() {
    for (command, expected) in [
        (
            "!bz booster cookie",
            "Bazaar data for Booster Cookie: insta-buy: 13.3M, insta-sell: 13M",
        ),
        (
            "!bazaar Enchanted Diamond Block",
            "Bazaar data for Enchanted Diamond Block: insta-buy: 205K, insta-sell: 202.4K",
        ),
        // Below 1,000 coins, the tenths count too.
        (
            "!bz spruce log",
            "Bazaar data for Spruce Log: insta-buy: 99.8, insta-sell: 26.8",
        ),
        (
            "!bz turbo rose 2",
            "Bazaar data for Turbo Rose 2: insta-buy: 300K, insta-sell: none",
        ),
        (
            "!bz cayenne 3",
            "Bazaar data for Cayenne 3: insta-buy: none, insta-sell: none",
        ),
    ] {
        let answer = game_answer(command);
        assert_eq!(answer, expected, "{command}");
        assert!(matches(PRIDGE_BAZAAR, &answer), "{command}: {answer}");
    }
}

#[test]
fn ah_answers_in_the_shape_of_pridge() {
    for (command, expected) in [
        ("!ah hyperion", "Lowest BIN for Hyperion is 499M"),
        (
            "!lbin juju shortbow",
            "Lowest BIN for Juju Shortbow is 12.9M",
        ),
        (
            "!ah celestial necron",
            "Lowest BIN for Celestial Necron's Helmet Skin is 2.1B",
        ),
        // Two items have this name, and the second one costs 740M.
        ("!ah terminator", "Lowest BIN for Terminator is 355M"),
        // Hypixel's name is "§4Sin§5seeker Scythe".
        (
            "!ah sinseeker scythe",
            "Lowest BIN for Sinseeker Scythe is 9.5M",
        ),
    ] {
        let answer = game_answer(command);
        assert_eq!(answer, expected, "{command}");
        assert!(matches(PRIDGE_LOWEST_BIN, &answer), "{command}: {answer}");
    }
}

#[test]
fn the_cards_show_the_full_prices() {
    assert_eq!(
        card_answer("bz", "booster cookie"),
        "**Booster Cookie**\n\
         **Insta-buy** · 13,336,989.2 coins\n**Insta-sell** · 13,000,005.5 coins"
    );
    assert_eq!(
        card_answer("bz", "turbo rose 2"),
        "**Turbo Rose 2**\n**Insta-buy** · 299,999.4 coins\n**Insta-sell** · none"
    );
    assert_eq!(
        card_answer("ah", "hyperion"),
        "**Hyperion**\n\
         **Lowest BIN** · 499,000,000 coins\n\
         -# The cheapest one. Stars, reforges, and enchantments don't count.\n\
         -# Prices from [lowestbins](https://github.com/Tricked-dev/lowestbins)"
    );
}

#[test]
fn an_item_without_a_price_gets_the_command_that_has_it_or_the_reason() {
    for (name, item, in_game, on_discord) in [
        (
            "bz",
            "hyperion",
            "Hyperion is not on the bazaar. Try !ah Hyperion.",
            "Hyperion is not on the bazaar. Try /ah Hyperion.",
        ),
        // Hypixel's list of the items has no pets.
        (
            "bz",
            "golden dragon",
            "Legendary Golden Dragon Pet is not on the bazaar. Try !ah Legendary Golden Dragon Pet.",
            "Legendary Golden Dragon Pet is not on the bazaar. Try /ah Legendary Golden Dragon Pet.",
        ),
        (
            "ah",
            "booster cookie",
            "Booster Cookie is not on the auction house. Try !bz Booster Cookie.",
            "Booster Cookie is not on the auction house. Try /bz Booster Cookie.",
        ),
        (
            "ah",
            "sharpness vii",
            "Sharpness 7 is not on the auction house. Try !bz Sharpness 7.",
            "Sharpness 7 is not on the auction house. Try /bz Sharpness 7.",
        ),
        (
            "ah",
            "necrons handle",
            "Nobody sells Necron's Handle as BIN right now.",
            "Nobody sells Necron's Handle as BIN right now.",
        ),
        ("bz", "xyzzy plugh", NO_SUCH_ITEM, NO_SUCH_ITEM),
        ("ah", "xyzzy plugh", NO_SUCH_ITEM, NO_SUCH_ITEM),
    ] {
        let answer = game_answer(&format!("!{name} {item}"));
        assert_eq!(answer, in_game, "{name} {item}");
        assert!(!answer.contains(": "), "{answer}");
        assert_eq!(card_answer(name, item), on_discord, "{name} {item}");
    }
}

#[test]
fn a_command_without_an_item_says_how_to_use_it() {
    let hint = |command: &str| {
        let (mut core, now) = prices_core(settings());
        let actions = core.handle(steve_types(command), now);
        assert_eq!(asked(&actions), []);
        sends_over_time(&mut core, actions, now)
    };
    assert_eq!(
        hint("!bz"),
        [gc("Name an item, for example !bz Booster Cookie.")]
    );
    assert_eq!(hint("!ah"), [gc("Name an item, for example !ah Hyperion.")]);
}

#[test]
fn a_slash_command_in_the_guild_channel_answers_in_the_game_too() {
    let (mut core, now) = prices_core(settings());
    let event = slash_with(GUILD_CHANNEL, "ah", &["hyperion"]);
    let (actions, _) = answered_by(&mut core, event, now, recorded);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: /ah hyperion"),
            gc("Lowest BIN for Hyperion is 499M")
        ]
    );
}

#[test]
fn two_commands_within_60_seconds_send_one_request() {
    for (name, item, table) in [
        ("bz", "booster cookie", Fetch::Bazaar),
        ("ah", "hyperion", Fetch::LowestBins),
    ] {
        let (mut core, start) = prices_core(settings());
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut requests = |event, now| answered_by(&mut core, event, now, recorded).1;
        let ask = || steve_types(&format!("!{name} {item}"));
        assert_eq!(
            requests(ask(), start),
            [Fetch::ItemNames, table.clone()],
            "{name}"
        );
        assert_eq!(requests(ask(), at(59)), [], "{name}");
        // The names count for a day.
        assert_eq!(
            requests(ask(), at(63)),
            std::slice::from_ref(&table),
            "{name}"
        );
        assert_eq!(requests(Event::Tick, at(86_399)), [], "{name}");
        assert_eq!(
            requests(ask(), at(86_400)),
            [Fetch::ItemNames, table],
            "{name}"
        );
    }
}

#[test]
fn a_second_member_waits_for_the_same_request() {
    let (mut core, now) = prices_core(settings());
    let requests = asked(&core.handle(steve_types("!bz booster cookie"), now));
    assert_eq!(requests, [Fetch::ItemNames, Fetch::Bazaar]);
    let more = core.handle(slash_with(OTHER_CHANNEL, "bz", &["spruce log"]), now);
    assert_eq!(asked(&more), []);
    core.handle(recorded(&Fetch::ItemNames), now);
    let answered = core.handle(recorded(&Fetch::Bazaar), now);
    let cards = (answered.iter()).filter(|action| matches!(action, Action::EditResponse { .. }));
    assert_eq!(cards.count(), 1);
    assert_eq!(
        sends_over_time(&mut core, answered, now),
        [gc(
            "Bazaar data for Booster Cookie: insta-buy: 13.3M, insta-sell: 13M"
        )]
    );
}

#[test]
fn a_failed_read_is_not_repeated_within_60_seconds() {
    for (command, broken, text) in [
        ("!bz booster cookie", Fetch::Bazaar, HYPIXEL_DOWN),
        ("!bz booster cookie", Fetch::ItemNames, HYPIXEL_DOWN),
        ("!ah hyperion", Fetch::LowestBins, AUCTIONS_DOWN),
    ] {
        let (mut core, start) = prices_core(settings());
        let at = |seconds| start + Duration::from_secs(seconds);
        let answer = |fetch: &Fetch| match *fetch == broken {
            true => down(fetch),
            false => recorded(fetch),
        };
        let (actions, _) = answered_by(&mut core, steve_types(command), start, answer);
        assert_eq!(
            sends_over_time(&mut core, actions, start),
            [gc(text)],
            "{command}"
        );
        let (actions, requests) = answered_by(&mut core, steve_types(command), at(59), answer);
        assert!(!requests.contains(&broken), "{command}: {requests:?}");
        assert_eq!(
            sends_over_time(&mut core, actions, at(59)),
            [gc(text)],
            "{command}"
        );
        let (_, requests) = answered_by(&mut core, steve_types(command), at(63), recorded);
        assert!(requests.contains(&broken), "{command}: {requests:?}");
    }
}

// A service that starts again can answer 200 with an empty table for a while.
#[test]
fn an_answer_that_is_no_price_table_counts_as_failed() {
    for (fetch, bodies) in [
        (Fetch::Bazaar, ["{}", r#"{"success":false}"#, "<html>"]),
        (Fetch::ItemNames, ["{}", r#"{"items":[]}"#, "<html>"]),
        (Fetch::LowestBins, ["{}", "[]", "<html>"]),
    ] {
        for body in bodies {
            assert!(
                price_tables::table(&fetch, body).is_err(),
                "{fetch:?} {body}"
            );
            let command = match fetch {
                Fetch::LowestBins => "!ah hyperion",
                _ => "!bz booster cookie",
            };
            let (answer, _) = game_answer_with(settings(), command, |asked| {
                if *asked == fetch {
                    fetched(asked.clone(), body)
                } else {
                    recorded(asked)
                }
            });
            assert!(answer.ends_with("Try again later."), "{fetch:?}: {answer}");
        }
    }
}

#[test]
fn old_names_still_count_while_hypixel_does_not_give_new_ones() {
    let (mut core, start) = prices_core(settings());
    answered_by(&mut core, steve_types("!ah hyperion"), start, recorded);
    let later = start + Duration::from_secs(90_000);
    core.handle(Event::Tick, later);
    let answer = |fetch: &Fetch| match fetch {
        Fetch::ItemNames => down(fetch),
        fetch => recorded(fetch),
    };
    let (actions, requests) = answered_by(&mut core, steve_types("!ah hyperion"), later, answer);
    assert_eq!(requests, [Fetch::ItemNames, Fetch::LowestBins]);
    let sent = sends_over_time(&mut core, actions, later);
    assert!(
        sent.contains(&gc("Lowest BIN for Hyperion is 499M")),
        "{sent:?}"
    );
}

#[test]
fn without_the_auction_prices_only_ah_fails() {
    let no_auctions = |fetch: &Fetch| match fetch {
        Fetch::LowestBins => down(fetch),
        fetch => recorded(fetch),
    };
    for (command, expected) in [
        ("!ah hyperion", AUCTIONS_DOWN),
        (
            "!bz booster cookie",
            "Bazaar data for Booster Cookie: insta-buy: 13.3M, insta-sell: 13M",
        ),
        (
            "!bz hyperion",
            "Hyperion is not on the bazaar. Try !ah Hyperion.",
        ),
        // Only the auction prices can name a pet.
        ("!bz golden dragon pet", ONLY_NOT_ON_BAZAAR),
    ] {
        let (answer, _) = game_answer_with(settings(), command, no_auctions);
        assert_eq!(answer, expected, "{command}");
    }
    assert_eq!(
        card_answer_with(settings(), "ah", "hyperion", no_auctions),
        AUCTIONS_DOWN
    );
    assert_eq!(
        card_answer_with(settings(), "bz", "golden dragon pet", no_auctions),
        ONLY_NOT_ON_BAZAAR
    );
}

// The bazaar only tells which command has the item.
#[test]
fn without_the_bazaar_ah_still_answers() {
    let no_bazaar = |fetch: &Fetch| match fetch {
        Fetch::Bazaar => down(fetch),
        fetch => recorded(fetch),
    };
    for (command, expected) in [
        ("!ah hyperion", "Lowest BIN for Hyperion is 499M"),
        (
            "!ah necron's handle",
            "Nobody sells Necron's Handle as BIN right now.",
        ),
        // Only the bazaar can name an enchantment.
        ("!ah sharpness vii", ONLY_NOT_ON_AUCTIONS),
    ] {
        let (answer, _) = game_answer_with(settings(), command, no_bazaar);
        assert_eq!(answer, expected, "{command}");
    }
}

#[test]
fn while_auction_prices_are_off_ah_is_only_chat_and_asks_nobody() {
    let off = || settings().with_auction_prices(false);
    let (mut core, now) = prices_core(off());
    let (actions, requests) = answered_by(&mut core, steve_types("!ah hyperion"), now, recorded);
    assert_eq!(requests, []);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    assert_eq!(
        core.handle(slash_with(OTHER_CHANNEL, "ah", &["hyperion"]), now),
        [reply(
            "t1",
            answer(
                "Lowest BIN",
                "Auction prices are off. An admin can turn them on in /config.",
                RED
            ),
            true
        )]
    );
    // The bazaar names no command that is off, and a miss there does not ask the service.
    for (command, expected) in [
        ("!bz hyperion", "Hyperion is not on the bazaar."),
        ("!bz golden dragon pet", NO_SUCH_ITEM),
    ] {
        let (answer, requests) = game_answer_with(off(), command, recorded);
        assert_eq!(answer, expected, "{command}");
        assert_eq!(requests, [Fetch::ItemNames, Fetch::Bazaar], "{command}");
    }
}

#[test]
fn help_lists_ah_only_while_auction_prices_are_on() {
    for (settings, listed) in [
        (settings(), true),
        (settings().with_auction_prices(false), false),
    ] {
        let (mut core, now) = prices_core(settings);
        let actions = core.handle(slash("help", 7, "t1"), now);
        let [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] = actions.as_slice()
        else {
            panic!("{actions:?}");
        };
        let text = card_text(card);
        assert!(
            text.contains("`/bz <item>` (`!bazaar`) · Show what an item costs on the bazaar\n"),
            "{text}"
        );
        let ah = "`/ah <item>` (`!lbin`) · Show the lowest BIN of an item on the auction house\n";
        assert_eq!(text.contains(ah), listed, "{text}");
        assert_eq!(text.contains("/ah"), listed, "{text}");
        let help = core.handle(steve_types("!help skyblock"), now);
        let sent = sends_over_time(&mut core, help, now);
        assert_eq!(format!("{sent:?}").contains("!ah"), listed, "{sent:?}");
    }
}

// An operator can set the address of another service.
#[test]
fn the_commands_page_names_no_address_of_the_auction_prices() {
    let (mut core, now) = ready_core();
    super::panel::open(&mut core, now);
    let page = core.handle(super::panel::panel_press("area:commands", &[], "b1"), now);
    let text = super::panel::text(super::panel::panel_of(&page));
    assert!(
        text.contains("**Auction prices**\nThe command ah. Its prices come from lowestbins."),
        "{text}"
    );
}

#[test]
fn the_prices_need_no_api_key() {
    let (answer, _) = game_answer_with(settings().with_lookups(false), "!ah hyperion", recorded);
    assert_eq!(answer, "Lowest BIN for Hyperion is 499M");
}

// `!firesale`: the Fire Sale that runs, or the next one. The answers of Hypixel are made up, with the
// fields that its public API library names.
use serde_json::{Value, json};

use super::live_answers::{from_both, told};
use super::lookups::{answered, answers, prefix_from};
use super::members_page::fetches;
use super::next_mayor::core_at;
use super::worst_name_profiles::asks;
use super::worst_names::{Asked, Row};
use super::*;

const START: u64 = 1_766_682_000;
const END: u64 = 1_767_027_600;
const DAY: u64 = 86_400;

const NONE: &str = "No Fire Sale right now.";
const FAILED: &str = "The Hypixel API is not available. Try again later.";
const CANINE: &str = "PET_SKIN_WOLF_TACTICAL_CANINE";

fn sale(id: &str, start: u64, end: u64, amount: u64, price: u64) -> Value {
    json!({
        "item_id": id,
        "start": start * 1000,
        "end": end * 1000,
        "amount": amount,
        "price": price,
    })
}

fn canine() -> Value {
    sale(CANINE, START, END, 2_500, 950)
}

// Hypixel's list of items names it, as the API adapter gives a row of the list.
fn wolfhound(start: u64, end: u64) -> Value {
    sale("WOLFHOUND_TACTICAL_SET", start, end, 7_500, 1_800)
}

fn items() -> Event {
    fetched(
        Fetch::ItemNames,
        r#"[["WOLFHOUND_TACTICAL_SET", "Wolfhound Tactical"]]"#,
    )
}

fn body(sales: &[Value]) -> String {
    json!({"success": true, "sales": sales}).to_string()
}

fn sales_read(sales: &[Value]) -> Event {
    fetched(Fetch::FireSales, &body(sales))
}

// The line in the game and the text in the bridge channel, with the list of items known.
fn shown(asks: Event, time: u64, sales: &[Value]) -> (String, String) {
    let (mut core, now) = core_at(settings(), time);
    core.handle(items(), now);
    let mut actions = core.handle(asks, now);
    assert_eq!(fetches(&actions), [&Fetch::FireSales]);
    actions.extend(core.handle(sales_read(sales), now));
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

fn line_at(time: u64, sales: &[Value]) -> String {
    shown(prefix_from(7, "!firesale"), time, sales).0
}

#[test]
fn firesale_shows_the_sale_that_runs_the_next_one_or_none() {
    for (label, time, sales, line, post) in [
        (
            "a sale runs",
            END - 3 * DAY - 4 * 3600,
            vec![canine(), wolfhound(START, END)],
            "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, Wolfhound Tactical 7,500 for 1,800 gems, ends in 3d 4h",
            "Fire Sale, ends <t:1767027600:R>\n\
             Tactical Canine Wolf Skin 2,500 for **950** gems\n\
             Wolfhound Tactical 7,500 for **1,800** gems",
        ),
        (
            "the next sale",
            START - 5 * 3600 - 12 * 60,
            vec![canine()],
            "Next Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, starts in 5h 12m",
            "Next Fire Sale, starts <t:1766682000:R>\n\
             Tactical Canine Wolf Skin 2,500 for **950** gems",
        ),
        ("no sale", START, vec![], NONE, NONE),
    ] {
        for asks in from_both("!firesale") {
            assert_eq!(
                shown(asks, time, &sales),
                (line.into(), post.into()),
                "{label}"
            );
        }
    }
}

#[test]
fn a_sale_runs_from_its_start_until_right_before_its_end() {
    let item = "Tactical Canine Wolf Skin 2,500 for 950 gems";
    for (time, expected) in [
        (START - 1, format!("Next Fire Sale, {item}, starts in 1s")),
        (START, format!("Fire Sale, {item}, ends in 4d")),
        (END - 1, format!("Fire Sale, {item}, ends in 1s")),
        (END, NONE.into()),
    ] {
        assert_eq!(line_at(time, &[canine()]), expected, "{time}");
    }
}

#[test]
fn items_with_different_ends_have_their_own_times_and_the_first_end_comes_first() {
    let later = wolfhound(START, END + DAY);
    let sales = [later, canine()];
    let (line, post) = shown(prefix_from(7, "!firesale"), END - DAY, &sales);
    assert_eq!(
        line,
        "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, ends in 1d, Wolfhound Tactical 7,500 for 1,800 gems, ends in 2d"
    );
    assert_eq!(
        post,
        "Fire Sale\n\
         Tactical Canine Wolf Skin 2,500 for **950** gems, ends <t:1767027600:R>\n\
         Wolfhound Tactical 7,500 for **1,800** gems, ends <t:1767114000:R>"
    );
}

#[test]
fn a_later_sale_shows_only_once_the_one_before_it_ended() {
    let next = wolfhound(END + DAY, END + 2 * DAY);
    let last = sale("PET_SKIN_CAT_MOON", END + 2 * DAY, END + 3 * DAY, 100, 1);
    let sales = [last, next, canine()];
    let first = "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, ends in 1d";
    assert_eq!(line_at(END - DAY, &sales), first);
    assert_eq!(
        line_at(END, &sales),
        "Next Fire Sale, Wolfhound Tactical 7,500 for 1,800 gems, starts in 1d"
    );
    assert_eq!(
        line_at(END + 2 * DAY, &sales),
        "Fire Sale, Moon Black Cat Skin 100 for 1 gem, ends in 1d"
    );
}

// The names come from the ID until Hypixel's list of items is there, and nobody waits for the list.
#[test]
fn the_list_of_items_gives_the_names_once_it_is_there() {
    let (mut core, start) = core_at(settings(), END - DAY);
    let at = |seconds| start + Duration::from_secs(seconds);
    let mut actions = core.handle(prefix_from(1, "!firesale"), start);
    assert_eq!(fetches(&actions), [&Fetch::FireSales]);
    let read = core.handle(sales_read(&[wolfhound(START, END)]), start);
    assert_eq!(fetches(&read), [&Fetch::ItemNames]);
    actions.extend(read);
    assert_eq!(
        answers(&mut core, actions, start),
        [gc(
            "Fire Sale, Wolfhound Tactical Set 7,500 for 1,800 gems, ends in 1d"
        )]
    );
    core.handle(items(), at(10));
    let named = core.handle(prefix_from(2, "!firesale"), at(10));
    assert_eq!(fetches(&named), [] as [&Fetch; 0]);
    assert_eq!(
        answers(&mut core, named, at(10)),
        [gc(
            "Fire Sale, Wolfhound Tactical 7,500 for 1,800 gems, ends in 23h 59m"
        )]
    );
}

#[test]
fn without_a_sale_the_list_of_items_is_not_read() {
    let (mut core, now) = core_at(settings(), END);
    core.handle(prefix_from(1, "!firesale"), now);
    let read = core.handle(sales_read(&[canine()]), now);
    assert_eq!(fetches(&read), [] as [&Fetch; 0]);
    assert_eq!(answers(&mut core, read, now), [gc(NONE)]);
}

// Six items at once, which the bridge channel shows all.
#[test]
fn a_line_with_more_items_than_fit_still_has_the_time() {
    let colors = ["AMBER", "AZURE", "BLACK", "BROWN", "CORAL", "GREEN"];
    let sales = colors.map(|color| sale(&format!("DYE_{color}"), START, END, 12_500, 1_250));
    let (line, post) = shown(prefix_from(7, "!firesale"), END - DAY, &sales);
    assert_eq!(
        line,
        "Fire Sale, Amber Dye 12,500 for 1,250 gems, Azure Dye 12,500 for 1,250 gems, Black Dye 12,500 for 1,250 gems, Brown Dye 12,500 for 1,250 gems, Coral Dye 12,500 for 1,250 gems, ends in 1d"
    );
    assert_eq!(post.lines().count(), 7, "{post}");
    assert!(
        post.ends_with("\nGreen Dye 12,500 for **1,250** gems"),
        "{post}"
    );
}

#[test]
fn an_answer_counts_for_5_minutes() {
    let (mut core, start) = core_at(settings(), END - DAY);
    core.handle(items(), start);
    let at = |seconds| start + Duration::from_secs(seconds);
    let asked = |core: &mut Core, user, now| core.handle(prefix_from(user, "!firesale"), now);
    assert_eq!(fetches(&asked(&mut core, 1, start)), [&Fetch::FireSales]);
    // The read in flight answers both.
    assert_eq!(fetches(&asked(&mut core, 2, start)), [] as [&Fetch; 0]);
    let actions = core.handle(sales_read(&[canine()]), at(1));
    assert_eq!(answers(&mut core, actions, at(1)).len(), 2);
    let cached = asked(&mut core, 3, at(300));
    assert_eq!(fetches(&cached), [] as [&Fetch; 0]);
    assert_eq!(
        answers(&mut core, cached, at(300)),
        [gc(
            "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, ends in 23h 55m"
        )]
    );
    assert_eq!(fetches(&asked(&mut core, 4, at(301))), [&Fetch::FireSales]);
}

#[test]
fn a_failed_read_says_so_and_pauses_the_next_one_for_60_seconds() {
    let timeout = Event::Fetched(Fetched {
        fetch: Fetch::FireSales,
        result: Err("timed out".into()),
    });
    let mut endless = canine();
    endless.as_object_mut().unwrap().remove("end");
    for (label, failure) in [
        ("timeout", timeout),
        ("error", answered(Fetch::FireSales, 503, "<html>")),
        (
            "without sales",
            fetched(Fetch::FireSales, r#"{"success":true}"#),
        ),
        ("no sale is readable", sales_read(&[endless])),
    ] {
        let (mut core, start) = core_at(settings(), END - DAY);
        let at = |seconds| start + Duration::from_secs(seconds);
        core.handle(prefix_from(1, "!firesale"), start);
        let failed = core.handle(failure, at(1));
        assert_eq!(answers(&mut core, failed, at(1)), [gc(FAILED)], "{label}");
        let paused = core.handle(prefix_from(2, "!firesale"), at(60));
        assert_eq!(fetches(&paused), [] as [&Fetch; 0], "{label}");
        assert!(
            answers(&mut core, paused, at(60)).contains(&gc(FAILED)),
            "{label}"
        );
        let again = core.handle(prefix_from(3, "!firesale"), at(61));
        assert_eq!(fetches(&again), [&Fetch::FireSales], "{label}");
    }
}

#[test]
fn a_sale_that_misses_a_field_is_left_out() {
    for field in ["item_id", "start", "end", "amount", "price"] {
        let mut broken = wolfhound(START, END);
        broken.as_object_mut().unwrap().remove(field);
        assert_eq!(
            line_at(END - DAY, &[broken, canine()]),
            "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, ends in 1d",
            "{field}"
        );
    }
}

// Three items whose names are as long as a name can be, which is 80 characters.
fn longest_sales(player: &str) -> Asked {
    let id = "ENCHANTED_".repeat(6) + "SUPREME_DRAGON_BLADE";
    // The time of the core is 1700000003.
    let end = 1_700_000_003 + 100 * DAY - 1;
    let item = sale(&id, 1_600_000_000, end, 99_999, 99_999);
    let sales = [item.clone(), item.clone(), item];
    asks(player, "!firesale", vec![sales_read(&sales)])
}

pub(super) const FIRE_SALE_ROWS: &[Row] = &[(
    "firesale",
    longest_sales,
    &[
        "Fire Sale, Enchanted Enchanted Enchanted Enchanted Enchanted Enchanted Supreme Dragon Blade 99,999 for 99,999 gems, ends in 99d 23h",
    ],
)];

#[test]
fn an_answer_older_than_5_minutes_does_not_count_after_a_failed_read() {
    let (mut core, start) = core_at(settings(), END - DAY);
    core.handle(items(), start);
    let at = |seconds| start + Duration::from_secs(seconds);
    core.handle(prefix_from(1, "!firesale"), start);
    let first = core.handle(sales_read(&[canine()]), start);
    assert_eq!(
        answers(&mut core, first, start),
        [gc(
            "Fire Sale, Tactical Canine Wolf Skin 2,500 for 950 gems, ends in 1d"
        )]
    );
    let again = core.handle(prefix_from(2, "!firesale"), at(300));
    assert_eq!(fetches(&again), [&Fetch::FireSales]);
    let failed = core.handle(answered(Fetch::FireSales, 503, "<html>"), at(300));
    assert_eq!(answers(&mut core, failed, at(300)), [gc(FAILED)]);
    let paused = core.handle(prefix_from(3, "!firesale"), at(330));
    assert_eq!(fetches(&paused), [] as [&Fetch; 0]);
    assert_eq!(answers(&mut core, paused, at(330)), [gc(FAILED)]);
}

// The first answer after a day asks for the list again, and does not wait for it.
#[test]
fn the_names_of_an_old_list_of_items_still_show() {
    let (mut core, start) = core_at(settings(), END - 2 * DAY);
    core.handle(items(), start);
    let later = start + Duration::from_secs(DAY);
    core.handle(Event::Tick, later);
    core.handle(prefix_from(1, "!firesale"), later);
    let read = core.handle(sales_read(&[wolfhound(START, END)]), later);
    assert_eq!(fetches(&read), [&Fetch::ItemNames]);
    let sent = answers(&mut core, read, later);
    let named = gc("Fire Sale, Wolfhound Tactical 7,500 for 1,800 gems, ends in 1d");
    assert!(sent.contains(&named), "{sent:?}");
}

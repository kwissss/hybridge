// Each command whose answer in the game shows a name, with the worst names that Hypixel and the
// form allow. A line that is too long loses its end, and Hypixel's rewrite of an IP address can
// garble a name of digits. The short names of the other tests hide both.
use std::collections::BTreeSet;

use super::board_lines::longest_name;
use super::boo::BOO_ROWS;
use super::boop::BOOP_ROWS;
use super::fire_sale::FIRE_SALE_ROWS;
use super::guild_experience::GUILD_EXPERIENCE_ROWS;
use super::jacob::JACOB_ROWS;
use super::museums::MUSEUM_ROWS;
use super::next_rank_promotions::failed;
use super::old_answers::{HOUR, is_read};
use super::personal_bests::PERSONAL_BEST_ROWS;
use super::profile_facts::FACT_ROWS;
use super::profile_finds::FIND_ROWS;
use super::profile_line::PROFILE_LINE_ROWS;
use super::repeat_endings::tries_of;
use super::worst_name_profiles::PROFILE_ROWS;
use super::worst_name_rows::ROWS;
use super::*;

// The core that a player asks, the time, and the events from the question to the answer.
pub(super) type Asked = (Core, Instant, Vec<Event>);

// A command, the question of the player with this name, and each name and value that the line
// must show. `{player}` is that player, `{12}` to `{9}` are the members after them on a board, and
// `{competition}` is the longest name of a competition. A part that starts with `{short}`
// counts only for the short names, because a line with long names shows fewer of them.
pub(super) type Row = (&'static str, fn(&str) -> Asked, &'static [&'static str]);

// The members 1 to 13 of the guild, where the one who asks is member 13.
const DIGITS: fn(u32) -> String = |index| (12_333 + index).to_string();

pub(super) fn members_of(player: &str) -> fn(u32) -> String {
    if player == DIGITS(13) {
        DIGITS
    } else {
        longest_name
    }
}

pub(super) fn longest_competition() -> String {
    "🎄".repeat(40)
}

pub(super) fn types(player: &str, text: &str) -> Event {
    line(&format!("Guild > {player}: {text}"))
}

const NO_NAME: &str = "Its answer has no name of a player, a profile, or a competition.";
const ON_DISCORD: &str = "Its answer is only on Discord.";
const FOR_OFFICERS: &str = "Officers and admins run it on Discord, which shows the answer.";

const EXCEPTIONS: &[(&str, &str)] = &[
    ("online", NO_NAME),
    ("mayor", NO_NAME),
    ("nextmayor", NO_NAME),
    ("events", NO_NAME),
    ("weather", NO_NAME),
    ("fetchur", NO_NAME),
    ("calc", NO_NAME),
    ("status", NO_NAME),
    ("help", NO_NAME),
    ("inactivity", NO_NAME),
    ("back", NO_NAME),
    ("bz", NO_NAME),
    ("ah", NO_NAME),
    ("list", ON_DISCORD),
    ("requirements", ON_DISCORD),
    ("guildinfo", ON_DISCORD),
    ("quest", ON_DISCORD),
    ("top", ON_DISCORD),
    ("member", ON_DISCORD),
    ("history", FOR_OFFICERS),
    ("log", FOR_OFFICERS),
    ("reconnect", FOR_OFFICERS),
    ("logout", FOR_OFFICERS),
    ("mute", FOR_OFFICERS),
    ("unmute", FOR_OFFICERS),
    ("invite", FOR_OFFICERS),
    ("kick", FOR_OFFICERS),
    ("promote", FOR_OFFICERS),
    ("demote", FOR_OFFICERS),
    ("setrank", FOR_OFFICERS),
    ("accept", FOR_OFFICERS),
    ("leave", FOR_OFFICERS),
    ("join", FOR_OFFICERS),
    ("slow", FOR_OFFICERS),
    ("forcelink", FOR_OFFICERS),
    ("ban", FOR_OFFICERS),
    ("unban", FOR_OFFICERS),
];

pub(super) fn rows() -> impl Iterator<Item = &'static Row> {
    PROFILE_ROWS
        .iter()
        .chain(FACT_ROWS)
        .chain(FIND_ROWS)
        .chain(MUSEUM_ROWS)
        .chain(PROFILE_LINE_ROWS)
        .chain(PERSONAL_BEST_ROWS)
        .chain(GUILD_EXPERIENCE_ROWS)
        .chain(FIRE_SALE_ROWS)
        .chain(JACOB_ROWS)
        .chain(BOOP_ROWS)
        .chain(BOO_ROWS)
        .chain(ROWS)
}

#[test]
fn each_command_has_a_row_or_a_reason_why_its_answer_needs_none() {
    let tested: BTreeSet<&str> = rows().map(|(command, ..)| *command).collect();
    let excepted: BTreeSet<&str> = EXCEPTIONS.iter().map(|(command, _)| *command).collect();
    let both: Vec<_> = tested.intersection(&excepted).collect();
    assert!(both.is_empty(), "with a row and an exception: {both:?}");
    let listed: BTreeSet<&str> = tested.union(&excepted).copied().collect();
    let exist: BTreeSet<&str> = all_commands().map(|definition| definition.name).collect();
    let missing: Vec<_> = exist.difference(&listed).collect();
    assert!(missing.is_empty(), "without a row or a reason: {missing:?}");
    let unknown: Vec<_> = listed.difference(&exist).collect();
    assert!(unknown.is_empty(), "no command: {unknown:?}");
}

// The tries of the answer that the last event brings.
pub(super) fn tries_after(core: &mut Core, mut events: Vec<Event>, now: Instant) -> Vec<String> {
    let last = events.pop().expect("a question");
    for event in events {
        core.handle(event, now);
    }
    tries_of(core, last, now)
}

// Hypixel refuses the first try as a repeat, and the second one has an ending. A line that is too
// long for it loses its own end.
#[test]
fn each_answer_is_whole_with_the_worst_names_also_on_the_second_try() {
    let mut wrong = Vec::new();
    for (command, asks, shows) in rows() {
        for member in [longest_name, DIGITS] {
            let player = member(13);
            let (mut core, now, events) = asks(&player);
            let tries = tries_after(&mut core, events, now);
            let [first, second] = tries.as_slice() else {
                wrong.push(format!("{command} for {player}: {tries:?}"));
                continue;
            };
            let mut problems = Vec::new();
            if first.ends_with('…') {
                problems.push("the first try is cut".to_string());
            }
            if !second.starts_with(first.as_str()) {
                problems.push(format!("the second try is cut: {second}"));
            }
            for part in *shows {
                if part.starts_with("{short}") && player != DIGITS(13) {
                    continue;
                }
                let mut part = part
                    .replace("{short}", "")
                    .replace("{player}", &player)
                    .replace("{competition}", &longest_competition());
                for index in 9..13 {
                    part = part.replace(&format!("{{{index}}}"), &member(index));
                }
                if !first.contains(&part) {
                    problems.push(format!("no {part:?}"));
                }
            }
            if !problems.is_empty() {
                wrong.push(format!("{command}: {first}\n  {}", problems.join("\n  ")));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// The tries of the answer when each read about the player fails 23 hours after a good one. None for a
// command without such a read.
pub(super) fn tries_from_old_data(asks: impl Fn() -> Asked) -> Option<Vec<String>> {
    // The good read comes before the core starts, so the time is the one of a fresh answer.
    let (mut core, now, events) = asks();
    for event in events {
        core.handle(event, now - Duration::from_secs(23 * HOUR));
    }
    let mut reads = 0;
    let (_, _, mut events) = asks();
    for event in &mut events {
        if let Event::Fetched(Fetched { fetch, .. }) = event
            && is_read(fetch)
        {
            *event = failed(fetch);
            reads += 1;
        }
    }
    (reads > 0).then(|| tries_after(&mut core, events, now))
}

// The same after a failed read, with the age of the data at the end.
#[test]
fn each_answer_from_old_data_is_whole_with_the_worst_names_also_on_the_second_try() {
    const AGE: &str = " (23h old)";
    // With old data, these leave out what does not fit any more.
    const SHORTENED: [&str; 5] = ["ap", "forge", "kills", "lastrun", "traps"];
    let mut covered = BTreeSet::new();
    let mut shorter = BTreeSet::new();
    let mut wrong = Vec::new();
    // These act on the data of the player, and show no old one.
    let without_old = ["seen", "nextrank"];
    for (command, asks, _) in rows().filter(|(command, ..)| !without_old.contains(command)) {
        for member in [longest_name, DIGITS] {
            let player = member(13);
            let Some(old) = tries_from_old_data(|| asks(&player)) else {
                continue;
            };
            covered.insert(*command);
            let [first, second] = old.as_slice() else {
                wrong.push(format!("{command} for {player}: {old:?}"));
                continue;
            };
            if !first.ends_with(AGE) || !second.starts_with(first.as_str()) {
                wrong.push(format!("{command}: {first}\n  {second}"));
            }
            let (mut core, now, events) = asks(&player);
            let fresh = &tries_after(&mut core, events, now)[0];
            if *first != format!("{fresh}{AGE}") {
                shorter.insert(*command);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(shorter, BTreeSet::from(SHORTENED));
    let of_each_read = [
        "level",
        "commissions",
        "museum",
        "garden",
        "networth",
        "bingo",
    ];
    let missing: Vec<_> = (of_each_read.iter())
        .filter(|command| !covered.contains(*command))
        .collect();
    assert!(missing.is_empty(), "{missing:?} not in {covered:?}");
}

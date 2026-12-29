use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::duration;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::calendar;
use crate::bridge::cards::unix;
use crate::bridge::{Action, CommandAnswer, Core};

pub const FETCHUR: Definition = Definition {
    category: Some(Category::SkyBlock),
    ..Definition::new(
        "fetchur",
        "Fetchur",
        "Show the item that Fetchur wants today",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Chat(fetchur),
    )
};

// From https://hypixelskyblock.minecraft.wiki/w/Fetchur. The first day of each month starts the
// list again.
const WANTED: [&str; 12] = [
    "20 Yellow Stained Glass",
    "1 Compass",
    "20 Mithril",
    "1 Firework Rocket",
    "1 coffee",
    "1 door",
    "3 Rabbit's Foot",
    "1 Superboom TNT",
    "1 Pumpkin",
    "1 Flint and Steel",
    "50 Emerald",
    "50 Red Wool",
];

fn fetchur(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let wall = core.wall_time(now);
    let (day, next) = new_york_day(wall);
    let item = WANTED[(day as usize - 1) % WANTED.len()];
    let line = format!("Fetchur wants {} today, next item", bold(item));
    let left = duration(next.duration_since(wall).unwrap_or_default());
    let next = unix(next);
    let post = format!("{} <t:{next}:R>, <t:{next}:t>", on_discord(&line));
    core.answer(
        invocation.requester,
        CommandAnswer::in_game(format!("{line} in {left}")).posted_as(post),
    )
}

const DAY: Duration = Duration::from_secs(86_400);

// The day of the month in New York, and when it ends.
fn new_york_day(time: SystemTime) -> (u64, SystemTime) {
    // New York is behind UTC, so its day is the one of UTC or the day before.
    let today = UNIX_EPOCH + DAY * (unix(time) / DAY.as_secs()) as u32;
    let day = if new_york_midnight(today) <= time {
        today
    } else {
        today - DAY
    };
    (calendar::date(day).2, new_york_midnight(day + DAY))
}

// When the day that starts at this time in UTC starts in New York. The clocks change at 2 AM, so the
// midnight before the change still has the old time.
fn new_york_midnight(day: SystemTime) -> SystemTime {
    let (year, month, _) = calendar::date(day);
    let summer = match month {
        3 => day > sunday(year, 3, 2),
        11 => day <= sunday(year, 11, 1),
        _ => (4..=10).contains(&month),
    };
    day + Duration::from_secs(if summer { 4 } else { 5 } * 3600)
}

// The start in UTC of a Sunday of the month, counted from 1.
fn sunday(year: u64, month: u64, count: u32) -> SystemTime {
    let first = calendar::midnight(year, month, 1);
    // The days since the last Sunday. The Unix epoch was a Thursday.
    let weekday = (unix(first) / DAY.as_secs() + 4) as u32 % 7;
    first + DAY * ((7 - weekday) % 7 + (count - 1) * 7)
}

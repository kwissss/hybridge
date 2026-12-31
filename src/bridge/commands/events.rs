use std::time::{Duration, Instant, SystemTime};

use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::duration;
use crate::bridge::bold::bold;
use crate::bridge::cards::unix;
use crate::bridge::skyblock_calendar::{CalendarEvent, calendar_events};
use crate::bridge::{Action, CommandAnswer, Core};

pub const EVENTS: Definition = Definition {
    aliases: &["event"],
    other_names: &["da", "darkauction"],
    category: Some(Category::SkyBlock),
    ..Definition::new(
        "events",
        "Events",
        "Show the next SkyBlock events",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Chat(events),
    )
};

const AHEAD: Duration = Duration::from_secs(24 * 3600);

fn events(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let wall = core.wall_time(now);
    let events = calendar_events(wall, wall + AHEAD);
    let line: Vec<String> = events.iter().map(|event| in_game(event, wall)).collect();
    let post: Vec<String> = (events.iter())
        .map(|event| in_channel(event, wall))
        .collect();
    core.answer(
        invocation.requester,
        CommandAnswer::in_game(line.join(", ")).posted_as(post.join("\n")),
    )
}

fn in_game(event: &CalendarEvent, wall: SystemTime) -> String {
    format!(
        "{} {}",
        bold(event.name),
        when(event.start, event.end, wall)
    )
}

fn in_channel(event: &CalendarEvent, wall: SystemTime) -> String {
    let when = live_when(event.start, event.end, wall);
    format!("**{}** {when}", event.name)
}

// "in 22m", or "now (ends in 12m)" for what runs.
pub(super) fn when(start: SystemTime, end: SystemTime, wall: SystemTime) -> String {
    let until = |time: SystemTime| duration(time.duration_since(wall).unwrap_or_default());
    if start <= wall {
        return format!("now (ends in {})", until(end));
    }
    format!("in {}", until(start))
}

// The same as Discord text with live times.
pub(super) fn live_when(start: SystemTime, end: SystemTime, wall: SystemTime) -> String {
    let live = |time| format!("<t:{0}:R>, <t:{0}:t>", unix(time));
    if start <= wall {
        return format!("now (ends {})", live(end));
    }
    live(start)
}

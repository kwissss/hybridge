use std::time::{Instant, SystemTime};

use super::events::{live_when, when};
use super::weather_islands::{self, Island};
use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::skyblock_calendar::{Weather, next_weathers};
use crate::bridge::{Action, CommandAnswer, Core};

pub const WEATHER: Definition = Definition {
    category: Some(Category::SkyBlock),
    arguments: &[Argument {
        name: "island",
        description: "An island, such as Dwarven Mines",
        max_length: 100,
        required: false,
        kind: Kind::Rest,
    }],
    ..Definition::new(
        "weather",
        "Weather",
        "Show when SkyBlock has weather, or what it gives on an island",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(weather),
    )
};

fn weather(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let wall = core.wall_time(now);
    let weathers = next_weathers(wall);
    let answer = match invocation.argument() {
        None => times(&weathers, wall),
        Some(typed) => match weather_islands::find(&typed) {
            Some(island) => on_island(island, &weathers, wall),
            None => CommandAnswer::in_game("No weather on that island, try dwarven mines.".into()),
        },
    };
    core.answer(invocation.requester, answer)
}

fn times(weathers: &[Weather; 2], wall: SystemTime) -> CommandAnswer {
    let [first, second] = weathers.each_ref().map(|weather| {
        let (start, end) = (weather.start, weather.end);
        (weather, when(start, end, wall), live_when(start, end, wall))
    });
    let name = |weather: &Weather| match weather.extreme {
        true => "Extreme weather",
        false => "Mild weather",
    };
    let line = format!(
        "{} {}, {} {}",
        bold(name(first.0)),
        first.1,
        bold(strength(second.0)),
        second.1
    );
    let post = [first, second].map(|(weather, _, live)| format!("**{}** {live}", name(weather)));
    CommandAnswer::in_game(line).posted_as(post.join("\n"))
}

fn on_island(island: &Island, weathers: &[Weather; 2], wall: SystemTime) -> CommandAnswer {
    let effects = |weather: &Weather| match weather.extreme {
        true => &island.extreme,
        false => &island.mild,
    };
    let head = |weather: &Weather| {
        let name = bold(format!("{} {}", island.name, effects(weather).weather));
        format!("{name} ({})", strength(weather))
    };
    // The weather that runs, or else the next extreme one.
    let [first, second] = weathers;
    let shown = if first.start <= wall || first.extreme {
        first
    } else {
        second
    };
    let line = format!(
        "{} {}, {}",
        head(shown),
        when(shown.start, shown.end, wall),
        effects(shown).bonuses
    );
    let post = weathers.each_ref().map(|weather| {
        format!(
            "{} {}, {}",
            on_discord(&head(weather)),
            live_when(weather.start, weather.end, wall),
            effects(weather).bonuses
        )
    });
    CommandAnswer::in_game(line).posted_as(post.join("\n"))
}

fn strength(weather: &Weather) -> &'static str {
    match weather.extreme {
        true => "extreme",
        false => "mild",
    }
}

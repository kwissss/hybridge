use std::time::{Duration, Instant};

use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::version_notice::VERSION;
use crate::bridge::{Action, Card, CommandAnswer, Core};

pub const STATUS: Definition = Definition {
    name: "status",
    aliases: &[],
    title: "Status",
    description: "Show if the bridge is connected to Hypixel and Discord",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(status),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

fn status(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (minecraft, discord) = (core.connections.minecraft(), core.connections.discord());
    let uptime = now.duration_since(core.started.unwrap_or(now));
    let queued = core.send_queue.messages();
    let line = status_line(minecraft, discord, uptime, queued);
    let card = status_card(minecraft, discord, uptime, queued);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}

fn state(up: bool) -> &'static str {
    if up { "connected" } else { "disconnected" }
}

fn waiting(queued: usize) -> String {
    format!("{} waiting to send", plural(queued as u64, "line"))
}

fn status_line(minecraft: bool, discord: bool, uptime: Duration, queued: usize) -> String {
    let mut line = format!(
        "Hypixel {}, Discord {}, up {}, version {VERSION}",
        state(minecraft),
        state(discord),
        duration(uptime)
    );
    // Without a period after the version, where it would read as a part of it.
    if queued > 0 {
        line.push_str(&format!(", {}.", waiting(queued)));
    }
    line
}

fn status_card(minecraft: bool, discord: bool, uptime: Duration, queued: usize) -> Card {
    let mut description = format!(
        "Hypixel: {}\nDiscord: {}\nUptime: {}\nVersion: {VERSION}",
        state(minecraft),
        state(discord),
        duration(uptime)
    );
    if queued > 0 {
        description.push_str(&format!("\n{}", waiting(queued)));
    }
    let color = if minecraft && discord { GREEN } else { RED };
    Card::titled(STATUS.title, &description, color)
}

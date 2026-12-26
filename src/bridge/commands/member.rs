use std::time::{Duration, Instant};

use super::help::help;
use super::{Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run};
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

pub const HELP: Definition = Definition {
    name: "help",
    aliases: &[],
    title: "Help",
    description: "List the commands, or explain one",
    category: None,
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[Argument {
        name: "command",
        description: "A command or a category, such as bz or fun",
        max_length: 32,
        required: false,
        kind: Kind::Rest,
    }],
    run: Run::Answer(help),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub const RECONNECT: Definition = Definition {
    name: "reconnect",
    aliases: &[],
    title: "Reconnect",
    description: "Start a new Minecraft session",
    category: None,
    game_help: None,
    level: Level::Admin,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(reconnect),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[STATUS, HELP, RECONNECT];

fn status(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (minecraft, discord) = (core.connections.minecraft(), core.connections.discord());
    let uptime = now.duration_since(core.started.unwrap_or(now));
    let queued = core.send_queue.messages();
    let line = status_line(minecraft, discord, uptime, queued);
    let card = status_card(minecraft, discord, uptime, queued);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}

// Admin commands exist only on Discord.
fn reconnect(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    // A reconnect concerns everyone, so the answer is public.
    let (text, start) = if core.connections.end_stop() {
        (
            "Starting a new Minecraft session.",
            Some(Action::StartMinecraft),
        )
    } else if core.connections.plan_reconnect() {
        ("Reconnecting to Hypixel.", Some(Action::ReconnectMinecraft))
    } else {
        ("The bridge is already reconnecting to Hypixel.", None)
    };
    let card = Card::titled(RECONNECT.title, text, GREEN);
    let mut actions = core.answer(invocation.requester, CommandAnswer::on_discord(card));
    actions.extend(start);
    actions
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

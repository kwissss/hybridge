use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, Run, all, officer_prefix, works_in_game};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::in_game::GameLine;
use crate::bridge::version_notice::VERSION;
use crate::bridge::{Action, Card, Chat, CommandAnswer, Core, Settings, soopy};

pub const STATUS: Definition = Definition {
    name: "status",
    aliases: &[],
    title: "Status",
    description: "Show if the bridge is connected to Hypixel and Discord",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(status),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    switch: None,
};

pub const HELP: Definition = Definition {
    name: "help",
    aliases: &[],
    title: "Help",
    description: "List the commands",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(help),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    switch: None,
};

pub const RECONNECT: Definition = Definition {
    name: "reconnect",
    aliases: &[],
    title: "Reconnect",
    description: "Start a new Minecraft session",
    level: Level::Admin,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(reconnect),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[STATUS, HELP, RECONNECT];

fn status(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (minecraft, discord) = (core.connections.minecraft(), core.connections.discord());
    let uptime = now.duration_since(core.started.unwrap_or(now));
    let queued = core.send_queue.messages();
    let line = status_line(minecraft, discord, uptime, queued);
    let card = status_card(minecraft, discord, uptime, queued);
    core.answer(invocation.requester, CommandAnswer::new(line, card), now)
}

fn help(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let answer = CommandAnswer::new(help_line(&core.settings), help_card(&core.settings));
    core.answer(invocation.requester, answer.private(), now)
}

// Admin commands exist only on Discord.
fn reconnect(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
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
    let mut actions = core.answer(invocation.requester, CommandAnswer::on_discord(card), now);
    actions.extend(start);
    actions
}

// Only the names, because an argument can differ in the game, such as the code of !link. The short
// names go too when they do not fit.
fn help_line(settings: &Settings) -> String {
    let line = help_names(settings, true);
    if line.len() > GameLine::room(Chat::Guild.chat_prefix()) {
        help_names(settings, false)
    } else {
        line
    }
}

fn help_names(settings: &Settings, short_names: bool) -> String {
    let prefix = settings.command_prefix();
    let names: Vec<String> = all()
        .filter(|definition| works_in_game(definition) && definition.is_on(settings))
        .map(|definition| {
            match aliases(definition, |alias| format!("{prefix}{alias}")).filter(|_| short_names) {
                Some(aliases) => format!("{prefix}{} ({aliases})", definition.name),
                None => format!("{prefix}{}", definition.name),
            }
        })
        .collect();
    let (last, others) = names.split_last().expect("some commands work in the game");
    let soopy = soopy_prefix(settings).map_or_else(String::new, |prefix| {
        format!(" Soopy commands start with {prefix}, such as {prefix}nw.")
    });
    format!("The commands are {} and {last}.{soopy}", others.join(", "))
}

fn soopy_prefix(settings: &Settings) -> Option<&str> {
    settings.soopy_commands().then(|| settings.soopy_prefix())
}

fn help_card(settings: &Settings) -> Card {
    let prefix = settings.command_prefix();
    let mut text = String::new();
    for level in [Level::Everyone, Level::Officer, Level::Admin] {
        text.push_str(&format!("**For {}**\n", level.members()));
        for definition in
            all().filter(|definition| definition.level == level && definition.is_on(settings))
        {
            let usage =
                definition
                    .arguments
                    .iter()
                    .fold(definition.name.to_string(), |usage, argument| {
                        if argument.required {
                            format!("{usage} <{}>", argument.name)
                        } else {
                            format!("{usage} [{}]", argument.name)
                        }
                    });
            let mut written = match officer_prefix(definition) {
                true => format!("`/{usage}` or `{prefix}{usage}`"),
                false => format!("`/{usage}`"),
            };
            if let Some(aliases) = aliases(definition, |alias| format!("`{prefix}{alias}`")) {
                written.push_str(&format!(" ({aliases})"));
            }
            text.push_str(&format!("{written} · {}\n", definition.description));
        }
    }
    text.extend(soopy_prefix(settings).map(soopy::help_section));
    Card::titled(HELP.title, text.trim_end(), GREEN)
}

fn aliases(definition: &Definition, written: impl Fn(&str) -> String) -> Option<String> {
    let aliases: Vec<String> = definition
        .aliases
        .iter()
        .map(|alias| written(alias))
        .collect();
    (!aliases.is_empty()).then(|| aliases.join(", "))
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

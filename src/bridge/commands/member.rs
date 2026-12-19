use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, Run, all, officer_prefix, works_in_game};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::{Action, Card, Core, Requester, Response};

pub const STATUS: Definition = Definition {
    name: "status",
    aliases: &[],
    title: "Status",
    description: "Show if the bridge is connected to Hypixel and Discord",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(status),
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
};

pub(super) const COMMANDS: &[Definition] = &[STATUS, HELP, RECONNECT];

fn status(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (minecraft, discord) = (core.connections.minecraft(), core.connections.discord());
    let uptime = now.duration_since(core.started.unwrap_or(now));
    let queued = core.send_queue.messages();
    let line = status_line(minecraft, discord, uptime, queued);
    match invocation.requester {
        Requester::Game(chat) => core.reply_in_game(chat, line, now),
        Requester::Slash(interaction, chat) => {
            core.answer_in_game(chat, line);
            vec![Action::Respond {
                interaction,
                response: Response::Card(status_card(minecraft, discord, uptime, queued)),
            }]
        }
    }
}

fn help(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    match invocation.requester {
        Requester::Game(chat) => {
            let line = help_line(core.settings.command_prefix());
            core.reply_in_game(chat, line, now)
        }
        Requester::Slash(interaction, _) => vec![Action::Respond {
            interaction,
            response: Response::PrivateCard(help_card(core.settings.command_prefix())),
        }],
    }
}

// Admin commands exist only on Discord, so the requester is a slash command.
fn reconnect(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let Requester::Slash(interaction, _) = invocation.requester else {
        return vec![];
    };
    // A reconnect concerns everyone, so the answer is public.
    let mut actions = vec![Action::Respond {
        interaction,
        response: Response::Card(reconnect_card(core.connections.minecraft())),
    }];
    if core.connections.plan_reconnect() {
        actions.push(Action::ReconnectMinecraft);
    }
    actions
}

// Only the names, because an argument can differ in the game, such as the code of !link.
fn help_line(prefix: &str) -> String {
    let names: Vec<String> = all()
        .filter(|definition| works_in_game(definition))
        .map(
            |definition| match aliases(definition, |alias| format!("{prefix}{alias}")) {
                Some(aliases) => format!("{prefix}{} ({aliases})", definition.name),
                None => format!("{prefix}{}", definition.name),
            },
        )
        .collect();
    let (last, others) = names.split_last().expect("some commands work in the game");
    format!("The commands are {} and {last}.", others.join(", "))
}

fn help_card(prefix: &str) -> Card {
    let mut text = String::new();
    for level in [Level::Everyone, Level::Officer, Level::Admin] {
        text.push_str(&format!("**For {}**\n", level.members()));
        for definition in all().filter(|definition| definition.level == level) {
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
        "Hypixel {}, Discord {}, up {}",
        state(minecraft),
        state(discord),
        duration(uptime)
    );
    if queued > 0 {
        line.push_str(&format!(", {}", waiting(queued)));
    }
    line + "."
}

fn status_card(minecraft: bool, discord: bool, uptime: Duration, queued: usize) -> Card {
    let mut description = format!(
        "Hypixel: {}\nDiscord: {}\nUptime: {}",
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

// While Hypixel is down, the bridge already reconnects by itself.
fn reconnect_card(connected: bool) -> Card {
    let text = if connected {
        "Reconnecting to Hypixel."
    } else {
        "The bridge is already reconnecting to Hypixel."
    };
    Card::titled(RECONNECT.title, text, GREEN)
}

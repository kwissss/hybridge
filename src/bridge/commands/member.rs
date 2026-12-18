use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, Run, all, officer_prefix, result_embed, works_in_game};
use crate::bridge::answer_style::duration;
use crate::bridge::embeds::{Embed, GREEN, RED};
use crate::bridge::{Action, Core, Requester, Response};

pub const STATUS: Definition = Definition {
    name: "status",
    aliases: &[],
    title: "Status",
    description: "Show whether the bridge is connected to Hypixel and Discord",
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
    let line = status_line(minecraft, discord, uptime);
    match invocation.requester {
        Requester::Game(chat) => core.reply_in_game(chat, line, now),
        Requester::Slash(interaction, chat) => {
            core.answer_in_game(chat, line);
            vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed: status_embed(minecraft, discord, uptime, core.send_queue.messages()),
                    ephemeral: false,
                },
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
            response: Response::Embed {
                embed: help_embed(core.settings.command_prefix()),
                ephemeral: true,
            },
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
        response: Response::Embed {
            embed: reconnect_embed(core.connections.minecraft()),
            ephemeral: false,
        },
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

fn help_embed(prefix: &str) -> Embed {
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
    result_embed(HELP.title, text.trim_end(), GREEN)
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

fn status_line(minecraft: bool, discord: bool, uptime: Duration) -> String {
    format!(
        "Hypixel {}, Discord {}, up {}.",
        state(minecraft),
        state(discord),
        duration(uptime)
    )
}

fn status_embed(minecraft: bool, discord: bool, uptime: Duration, queued: usize) -> Embed {
    let mut description = format!(
        "Hypixel: {}\nDiscord: {}\nUptime: {}",
        state(minecraft),
        state(discord),
        duration(uptime)
    );
    if queued > 0 {
        description.push_str(&format!("\nSend queue: {queued}"));
    }
    Embed {
        author: Some(STATUS.title.into()),
        icon_url: None,
        color: if minecraft && discord { GREEN } else { RED },
        description,
        fields: Vec::new(),
    }
}

// While Hypixel is down, the bridge already reconnects by itself.
fn reconnect_embed(connected: bool) -> Embed {
    Embed {
        author: Some(RECONNECT.title.into()),
        icon_url: None,
        color: GREEN,
        description: if connected {
            "Reconnecting to Hypixel."
        } else {
            "The bridge is already reconnecting to Hypixel."
        }
        .into(),
        fields: Vec::new(),
    }
}

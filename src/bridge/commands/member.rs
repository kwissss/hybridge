use std::time::{Duration, Instant};

use super::skyblock::and_list;
use super::{Argument, Definition, Invocation, Level, Run, all, officer_prefix, works_in_game};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::components::TEXT;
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
    prefix_names: &[],
    second_words: &[],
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
    prefix_names: &[],
    second_words: &[],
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
    core.answer(invocation.requester, CommandAnswer::new(line, card), now)
}

fn help(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let answer = CommandAnswer::in_lines(help_lines(&core.settings), help_card(&core.settings));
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

// Only the names, because an argument can differ in the game, such as the code of !link. They take
// as many lines as they need, because a cut line would hide the last ones.
fn help_lines(settings: &Settings) -> Vec<String> {
    let prefix = settings.command_prefix();
    let names: Vec<String> = all()
        .filter(|definition| works_in_game(definition) && definition.is_on(settings))
        .map(|definition| match definition.prefix_names {
            [] => format!("{prefix}{}", definition.name),
            groups => name_groups(groups, prefix),
        })
        .collect();
    let soopy = soopy_prefix(settings).map_or_else(String::new, |prefix| {
        format!(" Soopy commands start with {prefix}, such as {prefix}nw.")
    });
    let fits = |line: &str| {
        GameLine::chat_text_length(line, settings.filtered_words())
            <= GameLine::room(Chat::Guild.chat_prefix())
    };
    let mut lines = Vec::new();
    let mut rest = names.as_slice();
    loop {
        let start = if lines.is_empty() {
            "The commands are"
        } else {
            "More commands are"
        };
        let line = |names: &[String]| format!("{start} {}.", and_list(names));
        let last = format!("{}{soopy}", line(rest));
        // Two names always fit, and the last line keeps two, so that it still reads as a list.
        if rest.len() < 4 || fits(&last) {
            lines.push(last);
            return lines;
        }
        let count = (2..=rest.len() - 2)
            .rev()
            .find(|&count| fits(&line(&rest[..count])))
            .unwrap_or(2);
        lines.push(line(&rest[..count]));
        rest = &rest[count..];
    }
}

// "!f1 to !f7, !m1 to !m7"
fn name_groups(groups: &[&[&str]], prefix: &str) -> String {
    let groups: Vec<String> = (groups.iter())
        .filter_map(|names| Some((names.first()?.to_lowercase(), names.last()?.to_lowercase())))
        .map(|(first, last)| format!("{prefix}{first} to {prefix}{last}"))
        .collect();
    groups.join(", ")
}

fn soopy_prefix(settings: &Settings) -> Option<&str> {
    settings.soopy_commands().then(|| settings.soopy_prefix())
}

fn help_card(settings: &Settings) -> Card {
    let card = help_with(settings, |definition| definition.arguments);
    if text_length(&card) <= TEXT {
        return card;
    }
    // Discord shows the arguments of a slash command while a member types it.
    help_with(settings, |_| &[])
}

fn text_length(card: &Card) -> usize {
    (card.sections.iter())
        .map(|section| section.chars().count())
        .sum()
}

fn help_with(settings: &Settings, arguments: fn(&Definition) -> &'static [Argument]) -> Card {
    let prefix = settings.command_prefix();
    let mut text = String::new();
    for level in [Level::Everyone, Level::Officer, Level::Admin] {
        text.push_str(&format!("**For {}**\n", level.members()));
        for definition in
            all().filter(|definition| definition.level == level && definition.is_on(settings))
        {
            let usage = arguments(definition).iter().fold(
                definition.name.to_string(),
                |usage, argument| {
                    if argument.required {
                        format!("{usage} <{}>", argument.name)
                    } else {
                        format!("{usage} [{}]", argument.name)
                    }
                },
            );
            let mut written = match officer_prefix(definition) {
                true => format!("`/{usage}` or `{prefix}{usage}`"),
                false => format!("`/{usage}`"),
            };
            let mut aliases: Vec<String> = (definition.aliases.iter())
                .map(|alias| format!("`{prefix}{alias}`"))
                .collect();
            if !definition.prefix_names.is_empty() {
                aliases.push(format!(
                    "`{}`",
                    name_groups(definition.prefix_names, prefix)
                ));
            }
            if !aliases.is_empty() {
                written.push_str(&format!(" ({})", aliases.join(", ")));
            }
            text.push_str(&format!("{written} · {}\n", definition.description));
        }
    }
    let card = |text: &str| Card::titled(HELP.title, text.trim_end(), GREEN);
    if let Some(prefix) = soopy_prefix(settings) {
        let room = TEXT.saturating_sub(text_length(&card(&text)) + 1);
        text.push_str(&soopy::help_section(prefix, room));
    }
    card(&text)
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

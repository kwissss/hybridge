use std::time::Instant;

use super::level::LEVEL;
use super::link::LINK;
use super::online::ONLINE;
use super::skyblock::{CATACOMBS, SKILLS, and_list, or_list};
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, all,
    failure_card, find, officer_prefix, typed, works_in_game,
};
use crate::bridge::cards::GREEN;
use crate::bridge::commands::run::without_signs;
use crate::bridge::components::TEXT;
use crate::bridge::{Action, CONFIG, Card, CommandAnswer, Core, Key, Settings, soopy};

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

// The commands that !help names. None has a switch, so none of them is ever off.
const COMMON: [&Definition; 5] = [&LEVEL, &SKILLS, &CATACOMBS, &ONLINE, &LINK];

const CATEGORIES: [Category; 3] = [Category::SkyBlock, Category::Guild, Category::Fun];

// Soopy commands have no definition, so they are a word of help, but no category.
const SOOPY: &str = "soopy";
const FROM_SOOPY: &str = "From Soopy";

// What the word after help names.
enum Topic {
    Everything,
    Category(Category),
    Command(&'static Definition),
    Config,
    Soopy,
    Unknown,
}

fn help(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let text = invocation.argument().unwrap_or_default();
    let topic = topic(&text, &core.settings);
    let answer = CommandAnswer::new(core.help_line(&topic), core.help_card(&topic));
    core.answer(invocation.requester, answer.private())
}

fn topic(text: &str, settings: &Settings) -> Topic {
    let mut words = text.split_whitespace();
    let word = without_signs(words.next().unwrap_or_default());
    let word = [settings.command_prefix(), settings.soopy_prefix(), "/"]
        .iter()
        .find_map(|start| word.strip_prefix(start))
        .unwrap_or(word);
    let is_word = |known: &str| known.eq_ignore_ascii_case(word);
    if word.is_empty() {
        return Topic::Everything;
    }
    if let Some(category) = (CATEGORIES.into_iter()).find(|category| is_word(category.name())) {
        return Topic::Category(category);
    }
    if is_word(SOOPY) {
        return Topic::Soopy;
    }
    let first = typed(word).map(|(definition, _)| definition);
    // The name of a command with names of its own for the prefix, such as floor, is only chat.
    if let Some(first) = first.or_else(|| find(word)) {
        let second = (words.next()).and_then(|word| first.with_second_word(without_signs(word)));
        return Topic::Command(second.unwrap_or(first));
    }
    if is_word(CONFIG) {
        Topic::Config
    } else if soopy::is_command(word) {
        Topic::Soopy
    } else {
        Topic::Unknown
    }
}

impl Core {
    // The setting that turns off what the topic names, while it is off.
    fn help_switch(&self, topic: &Topic) -> Option<Key> {
        let off = |definition: &Definition| {
            (definition.switch.as_ref())
                .filter(|_| !definition.is_on(&self.settings))
                .map(|switch| switch.key)
        };
        match topic {
            Topic::Category(category) if !category.is_on(&self.settings) => {
                category.commands().find_map(off)
            }
            Topic::Command(definition) => off(definition),
            Topic::Soopy if !self.settings.soopy_commands() => Some(Key::SoopyCommands),
            _ => None,
        }
    }

    fn help_line(&self, topic: &Topic) -> String {
        if let Some(key) = self.help_switch(topic) {
            return Self::off_in_game(key);
        }
        let prefix = self.settings.command_prefix();
        match topic {
            Topic::Everything => {
                let common = COMMON.map(|definition| game_name(definition, prefix));
                let words = (CATEGORIES.into_iter())
                    .filter(|category| category.is_on(&self.settings))
                    .map(|category| category.name().to_lowercase())
                    .chain((self.settings.soopy_commands()).then(|| SOOPY.into()));
                let words: Vec<String> = words
                    .map(|word| format!("{prefix}{} {word}", HELP.name))
                    .collect();
                let (common, words) = (or_list(&common), or_list(&words));
                format!("Try {common}. For more, use {words}.")
            }
            Topic::Category(category) => {
                let names: Vec<String> = (category.commands())
                    .filter(|definition| {
                        works_in_game(definition) && definition.is_on(&self.settings)
                    })
                    .map(|definition| game_name(definition, prefix))
                    .collect();
                format!("{} commands are {}.", category.name(), and_list(&names))
            }
            Topic::Command(definition) => command_line(definition, prefix),
            Topic::Config => {
                format!("/{CONFIG} on Discord, for officers and admins. Open the settings panel.")
            }
            Topic::Soopy => {
                let soopy = self.settings.soopy_prefix();
                format!(
                    "Soopy commands start with {soopy}, such as {soopy}nw. /help on Discord lists \
                     them."
                )
            }
            Topic::Unknown => format!("{UNKNOWN} Try {prefix}{}.", HELP.name),
        }
    }

    fn help_card(&self, topic: &Topic) -> Card {
        let settings = &self.settings;
        if let Some(key) = self.help_switch(topic) {
            let title = match topic {
                Topic::Category(category) => category.name(),
                Topic::Command(definition) => definition.title,
                _ => FROM_SOOPY,
            };
            return failure_card(title, &self.off_on_discord(key));
        }
        let card = |title: &str, text: &str| Card::titled(title, text.trim_end(), GREEN);
        match topic {
            Topic::Everything => everything(settings),
            Topic::Category(category) => {
                card(category.name(), &rows(category.commands(), settings))
            }
            Topic::Command(definition) => card(
                definition.title,
                &command_text(definition, settings.command_prefix()),
            ),
            Topic::Config => card(
                "Config",
                &format!("`/{CONFIG} [area]` · For officers and admins\nOpen the settings panel"),
            ),
            Topic::Soopy => card(
                FROM_SOOPY,
                &soopy::help_section(settings.soopy_prefix(), usize::MAX),
            ),
            Topic::Unknown => failure_card(HELP.title, &format!("{UNKNOWN} Try /{}.", HELP.name)),
        }
    }
}

const UNKNOWN: &str = "No command or category is named that.";

// The name that the prefix takes, or the names that it takes in its place.
fn game_name(definition: &Definition, prefix: &str) -> String {
    match definition.prefix_names {
        [] => format!("{prefix}{}", definition.name),
        groups => name_groups(groups, prefix),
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

// "level [player]"
fn usage<'a>(name: String, arguments: impl Iterator<Item = &'a Argument>) -> String {
    arguments.fold(name, |usage, argument| {
        if argument.required {
            format!("{usage} <{}>", argument.name)
        } else {
            format!("{usage} [{}]", argument.name)
        }
    })
}

fn command_line(definition: &Definition, prefix: &str) -> String {
    if !works_in_game(definition) {
        let level = match definition.level {
            Level::Everyone => String::new(),
            level => format!(", for {}", level.members()),
        };
        return format!(
            "/{} on Discord{level}. {}.",
            definition.name, definition.description
        );
    }
    let name = game_name(definition, prefix);
    if let Some(help) = &definition.game_help {
        return format!("{name}{}. {}.", help.arguments, help.description);
    }
    // A name such as !f7 is the first argument already.
    let named = usize::from(!definition.prefix_names.is_empty());
    let arguments = (definition.arguments.iter())
        .skip(named)
        .take_while(|argument| argument.kind.with_prefix());
    let usage = usage(name, arguments);
    let aliases: Vec<String> = (definition.aliases.iter())
        .map(|alias| format!("{prefix}{alias}"))
        .collect();
    let short_names = match aliases.as_slice() {
        [] => String::new(),
        [one] => format!(" The short name is {one}."),
        several => format!(" Short names are {}.", and_list(several)),
    };
    format!("{usage}. {}.{short_names}", definition.description)
}

// "`/invite <player> [rank]` or `!invite <player> [rank]`"
fn card_usage(definition: &Definition, prefix: &str) -> String {
    let usage = usage(definition.name.into(), definition.arguments.iter());
    match officer_prefix(definition) {
        true => format!("`/{usage}` or `{prefix}{usage}`"),
        false => format!("`/{usage}`"),
    }
}

fn card_short_names(definition: &Definition, prefix: &str) -> Vec<String> {
    let mut names: Vec<String> = (definition.aliases.iter())
        .map(|alias| format!("`{prefix}{alias}`"))
        .collect();
    if !definition.prefix_names.is_empty() {
        names.push(format!(
            "`{}`",
            name_groups(definition.prefix_names, prefix)
        ));
    }
    names
}

fn command_text(definition: &Definition, prefix: &str) -> String {
    let mut text = format!(
        "{} · For {}\n{}\n",
        card_usage(definition, prefix),
        definition.level.members(),
        definition.description
    );
    for argument in definition.arguments {
        text.push_str(&format!("`{}` · {}\n", argument.name, argument.description));
    }
    let short_names = card_short_names(definition, prefix);
    match short_names.as_slice() {
        [] => {}
        // The names of the floors are one text with several names.
        [one] if definition.prefix_names.is_empty() => {
            text.push_str(&format!("Short name: {one}"));
        }
        several => text.push_str(&format!("Short names: {}", several.join(", "))),
    }
    text
}

// One line for each command that is on.
fn rows(definitions: impl Iterator<Item = &'static Definition>, settings: &Settings) -> String {
    let prefix = settings.command_prefix();
    definitions
        .filter(|definition| definition.is_on(settings))
        .map(|definition| {
            let mut written = card_usage(definition, prefix);
            let short_names = card_short_names(definition, prefix);
            if !short_names.is_empty() {
                written.push_str(&format!(" ({})", short_names.join(", ")));
            }
            format!("{written} · {}\n", definition.description)
        })
        .collect()
}

fn everything(settings: &Settings) -> Card {
    let of_level = |level| all().filter(move |definition| definition.level == level);
    // Only help itself is for everyone and in no category.
    let help = of_level(Level::Everyone).filter(|definition| definition.category.is_none());
    let mut text = rows(help, settings);
    for category in CATEGORIES {
        if category.is_on(settings) {
            let rows = rows(category.commands(), settings);
            text.push_str(&format!("**{}**\n{rows}", category.name()));
        }
    }
    for level in [Level::Officer, Level::Admin] {
        let rows = rows(of_level(level), settings);
        text.push_str(&format!("**For {}**\n{rows}", level.members()));
    }
    let card = |text: &str| Card::titled(HELP.title, text.trim_end(), GREEN);
    if settings.soopy_commands() {
        text.push_str(&format!("**{FROM_SOOPY}**\n"));
        let length: usize = (card(&text).sections.iter())
            .map(|section| section.chars().count())
            .sum();
        // The card has the end of the heading's line only once a text follows it.
        let room = TEXT.saturating_sub(length + 1);
        text.push_str(&soopy::help_section(settings.soopy_prefix(), room));
    }
    card(&text)
}

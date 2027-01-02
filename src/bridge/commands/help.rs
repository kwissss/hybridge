use std::num::NonZeroU64;
use std::ops::Range;
use std::time::Instant;

use super::catacombs::CATACOMBS;
use super::grouped_names::{Group, all_names};
use super::level::LEVEL;
use super::link::LINK;
use super::online::ONLINE;
use super::profile_lookups::PROFILE;
use super::skills::SKILLS;
use super::{
    Argument, CORRECTION_COOLDOWN, Category, Definition, Invocation, Kind, Level, Run, all,
    failure_card, find, has_slash, officer_prefix, typed, works_in_game,
};
use crate::bridge::answer_pages::page_number;
use crate::bridge::answer_style::{and_list, or_list};
use crate::bridge::cards::GREEN;
use crate::bridge::commands::run::without_signs;
use crate::bridge::components::Paging;
use crate::bridge::in_game::GameLine;
use crate::bridge::private_pages::turn_buttons;
use crate::bridge::{
    Action, CONFIG, Card, CommandAnswer, Core, Key, Press, Response, Settings, answer_pages,
};

pub const HELP: Definition = Definition {
    other_names: &["commands", "cmds"],
    arguments: &[Argument {
        name: "command",
        description: "A command or a category, such as bz or fun",
        max_length: 32,
        required: false,
        kind: Kind::Rest,
    }],
    ..Definition::new(
        "help",
        "Help",
        "List the commands, or explain one",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Answer(help),
    )
};

// The commands that !help names. None has a switch, so none of them is ever off.
const COMMON: [&Definition; 5] = [&LEVEL, &SKILLS, &CATACOMBS, &ONLINE, &LINK];

const CATEGORIES: [Category; 4] = [
    Category::SkyBlock,
    Category::Guild,
    Category::Fun,
    Category::Chips,
];

enum Topic {
    Everything,
    // With the number of the page, from 1 on. A page of the game holds fewer commands than a card.
    Category(Category, usize),
    Command(&'static Definition),
    Config,
    Unknown,
}

const BUTTON: &str = "help:";

// A press on Previous or Next of the private card of a category.
pub(in crate::bridge) struct HelpTurn {
    category: Category,
    card: NonZeroU64,
    action: String,
}

pub(in crate::bridge) fn help_button(id: &str) -> Option<HelpTurn> {
    let mut parts = id.strip_prefix(BUTTON)?.split(':');
    let word = parts.next()?;
    Some(HelpTurn {
        category: (CATEGORIES.into_iter()).find(|category| category_word(*category) == word)?,
        card: parts.next()?.parse().ok()?,
        action: parts.next()?.into(),
    })
}

fn category_word(category: Category) -> String {
    category.name().to_lowercase()
}

pub(super) fn help(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let text = invocation.argument().unwrap_or_default();
    let topic = topic(&text, &core.settings);
    let id = invocation.requester.card();
    if let (Some(id), Topic::Category(_, page)) = (id, &topic) {
        core.private_pages.keep(id, page - 1, now);
    }
    let answer = CommandAnswer::new(core.help_line(&topic), core.help_card(&topic, id));
    core.answer(invocation.requester, answer.private())
}

fn topic(text: &str, settings: &Settings) -> Topic {
    let mut words = text.split_whitespace();
    let word = without_signs(words.next().unwrap_or_default());
    let command = [settings.command_prefix(), "/"]
        .iter()
        .find_map(|start| word.strip_prefix(start));
    let word = command.unwrap_or(word);
    let is_word = |known: &str| known.eq_ignore_ascii_case(word);
    if word.is_empty() {
        return Topic::Everything;
    }
    // !guild has the name of a category, so `!help !guild` explains the command.
    let names_command = command.and_then(find).is_some();
    if let Some(category) = (CATEGORIES.into_iter()).find(|category| is_word(category.name()))
        && !names_command
    {
        let page = (words.next()).and_then(|word| page_number(without_signs(word)));
        return Topic::Category(category, page.unwrap_or(1));
    }
    let first = typed(word).map(|(definition, _)| definition);
    // The name of a command with names of its own for the prefix, such as floor, is only chat.
    if let Some(first) = first.or_else(|| find(word)) {
        let second = (words.next()).and_then(|word| first.with_second_word(without_signs(word)));
        return Topic::Command(second.unwrap_or(first));
    }
    if is_word(CONFIG) {
        Topic::Config
    } else {
        Topic::Unknown
    }
}

impl Core {
    pub(in crate::bridge) fn help_turned(
        &mut self,
        press: Press,
        turn: HelpTurn,
        now: Instant,
    ) -> Vec<Action> {
        let HelpTurn {
            category,
            card,
            action,
        } = turn;
        let shown = self.private_pages.page(card).unwrap_or(0);
        let paging = Paging::of_rows(rows(category, &self.settings), shown);
        let page = paging.turned(&action).unwrap_or(shown);
        self.private_pages.keep(card, page, now);
        let topic = Topic::Category(category, page + 1);
        vec![Action::Respond {
            interaction: press.interaction,
            response: Response::UpdateCard(self.help_card(&topic, Some(card))),
        }]
    }

    // The setting that turns off what the topic names, while it is off, with the title of the topic.
    fn help_switch(&self, topic: &Topic) -> Option<(Key, &'static str)> {
        let off = |definition: &Definition| definition.off_key(&self.settings);
        match topic {
            Topic::Category(category, _) if !category.is_on(&self.settings) => {
                Some((category.commands().find_map(off)?, category.name()))
            }
            Topic::Command(definition) => Some((off(definition)?, definition.title)),
            _ => None,
        }
    }

    fn help_line(&self, topic: &Topic) -> String {
        if let Some((key, _)) = self.help_switch(topic) {
            return Self::off_in_game(key);
        }
        let prefix = self.settings.command_prefix();
        match topic {
            Topic::Everything => {
                let common = COMMON.map(|definition| game_name(definition, prefix));
                let words = (CATEGORIES.into_iter())
                    .filter(|category| category.is_on(&self.settings))
                    .map(|category| category.name().to_lowercase());
                let words: Vec<String> = words
                    .map(|word| format!("{prefix}{} {word}", HELP.name))
                    .collect();
                let (common, words) = (or_list(&common), or_list(&words));
                format!("Try {common}. For more, use {words}.")
            }
            Topic::Category(category, page) => self.category_line(*category, *page),
            Topic::Command(definition) => command_line(definition, prefix),
            Topic::Config => {
                format!("/{CONFIG} on Discord, for officers and admins. Open the settings panel.")
            }
            Topic::Unknown => format!("{UNKNOWN} Try {prefix}{}.", HELP.name),
        }
    }

    // The page of the list, or the last one for a page after it.
    fn category_line(&self, category: Category, page: usize) -> String {
        let prefix = self.settings.command_prefix();
        let names: Vec<String> = (category.commands())
            .filter(|definition| works_in_game(definition) && definition.is_on(&self.settings))
            .map(|definition| game_name(definition, prefix))
            .collect();
        let name = category.name();
        let list =
            |shown: Range<usize>| format!("{name} commands are {}.", and_list(&names[shown]));
        // The number of the next page takes a digit, as no list has ten pages.
        let more = |next: usize| {
            let (help, word) = (HELP.name, name.to_lowercase());
            format!(" For more, use {prefix}{help} {word} {next}.")
        };
        let pages = answer_pages::cut(names.len(), |shown| {
            let rest = if shown.end < names.len() {
                more(2)
            } else {
                String::new()
            };
            GameLine::fits_twice(&(list(shown) + &rest), self.settings.filtered_words())
        });
        let page = page.min(pages.len());
        let line = list(pages[page - 1].clone());
        if page < pages.len() {
            line + &more(page + 1)
        } else {
            line
        }
    }

    // The ID names the card in its buttons.
    fn help_card(&self, topic: &Topic, id: Option<NonZeroU64>) -> Card {
        let settings = &self.settings;
        if let Some((key, title)) = self.help_switch(topic) {
            return failure_card(title, &self.off_on_discord(key));
        }
        let card = |title: &str, text: &str| Card::titled(title, text.trim_end(), GREEN);
        match topic {
            Topic::Everything => everything(settings),
            Topic::Category(category, page) => category_card(*category, *page, id, settings),
            Topic::Command(definition) => card(
                definition.title,
                &command_text(definition, settings.command_prefix()),
            ),
            Topic::Config => card(
                "Config",
                &format!("`/{CONFIG} [area]` · For officers and admins\nOpen the settings panel"),
            ),
            Topic::Unknown => failure_card(HELP.title, &format!("{UNKNOWN} Try /{}.", HELP.name)),
        }
    }
}

// Hypixel's API policy asks to make this clear to the members.
const NOT_AFFILIATED: &str =
    "Hybridge is not affiliated with Hypixel, and Hypixel does not endorse it.";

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

// A name such as !f7 is the first argument already.
fn prefix_arguments(definition: &Definition) -> impl Iterator<Item = &Argument> {
    let named = usize::from(!definition.prefix_names.is_empty());
    let profile = definition.takes_profile.then_some(&PROFILE);
    definition.arguments[named..].iter().chain(profile)
}

// "!f1 to !f7, !m1 to !m7 [player] [profile]"
fn prefix_usage(definition: &Definition, prefix: &str) -> String {
    let arguments =
        prefix_arguments(definition).take_while(|argument| argument.kind.works_with_prefix());
    usage(game_name(definition, prefix), arguments)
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
    let usage = prefix_usage(definition, prefix);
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
    if !has_slash(definition) {
        return format!("`{}`", prefix_usage(definition, prefix));
    }
    let usage = usage(definition.name.into(), definition.arguments.iter());
    match officer_prefix(definition) {
        true => format!("`/{usage}` or `{prefix}{usage}`"),
        false => format!("`/{usage}`"),
    }
}

fn card_short_names(definition: &Definition, prefix: &str) -> Vec<String> {
    (definition.aliases.iter())
        .map(|alias| format!("`{prefix}{alias}`"))
        .collect()
}

fn command_text(definition: &Definition, prefix: &str) -> String {
    let (place, arguments): (_, Vec<&Argument>) = match has_slash(definition) {
        true => ("", definition.arguments.iter().collect()),
        false => (
            ", in the bridge channels",
            prefix_arguments(definition).collect(),
        ),
    };
    let mut text = format!(
        "{} · For {}{place}\n{}\n",
        card_usage(definition, prefix),
        definition.level.members(),
        definition.description
    );
    for argument in arguments {
        text.push_str(&format!("`{}` · {}\n", argument.name, argument.description));
    }
    let short_names = card_short_names(definition, prefix);
    match short_names.as_slice() {
        [] => {}
        [one] => text.push_str(&format!("Short name: {one}")),
        several => text.push_str(&format!("Short names: {}", several.join(", "))),
    }
    text
}

fn category_card(
    category: Category,
    page: usize,
    id: Option<NonZeroU64>,
    settings: &Settings,
) -> Card {
    let rows = rows(category, settings);
    let paging = Paging::of_rows(&rows, page - 1);
    let mut lines = paging.shown(&rows).to_vec();
    lines.extend(paging.line());
    if !category.commands().all(has_slash) {
        let prefix = settings.command_prefix();
        lines.push(format!(
            "-# Commands with `{prefix}` work in the bridge channels."
        ));
    }
    let word = category_word(category);
    let turns =
        id.map(|id| turn_buttons(&paging, |action| format!("{BUTTON}{word}:{id}:{action}")));
    Card {
        buttons: turns.unwrap_or_default(),
        ..Card::titled(category.name(), &lines.join("\n"), GREEN)
    }
}

fn rows(category: Category, settings: &Settings) -> Vec<String> {
    let prefix = settings.command_prefix();
    (category.commands())
        .filter(|definition| definition.is_on(settings))
        .map(|definition| {
            let mut written = card_usage(definition, prefix);
            let short_names = card_short_names(definition, prefix);
            if !short_names.is_empty() {
                written.push_str(&format!(" ({})", short_names.join(", ")));
            }
            format!("{written} · {}", definition.description)
        })
        .collect()
}

// The names only, because a card has no room for the descriptions of all commands.
fn everything(settings: &Settings) -> Card {
    let prefix = settings.command_prefix();
    let group = |title: &str, definitions: &mut dyn Iterator<Item = &'static Definition>| {
        let names = definitions
            .filter(|definition| definition.is_on(settings))
            .map(|definition| match has_slash(definition) {
                true => format!("`/{}`", definition.name),
                false => format!("`{}`", game_name(definition, prefix)),
            });
        Group::new(title, names.collect())
    };
    let help = HELP.name;
    let level = LEVEL.name;
    let guild = Category::Guild.name().to_lowercase();
    let introduction = format!(
        "### {}\n`/{help} {level}` explains one command, and `/{help} {guild}` all commands of a \
         category.\n-# Commands with `{prefix}` work in the bridge channels, and \
         `{prefix}{help} {level}` does too.",
        HELP.title
    );
    let mut groups: Vec<Group> = (CATEGORIES.into_iter())
        .filter(|category| category.is_on(settings))
        .map(|category| group(category.name(), &mut category.commands()))
        .collect();
    for level in [Level::Officer, Level::Admin] {
        let mut commands = all().filter(|definition| definition.level == level);
        groups.push(group(&format!("For {}", level.members()), &mut commands));
    }
    let sections = vec![
        introduction,
        all_names(&groups),
        format!("-# {NOT_AFFILIATED}"),
    ];
    Card::new(GREEN, None, sections, Vec::new())
}

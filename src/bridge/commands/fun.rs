use std::time::{Duration, Instant};

use super::{Argument, Category, Definition, Invocation, Level, Run, Switch};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::{
    Action, Caller, Card, CommandAnswer, Core, Key, PlayerUuid, Settings, in_game,
};

// A number from 0 up to but not including the given one, each with the same chance.
pub type Random = Box<dyn FnMut(u32) -> u32 + Send>;

// The game shows the command as a chat message, which a longer text would split into many lines.
pub(super) const MAX_TEXT: u16 = 200;

pub(super) const fn fun(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        aliases,
        category: Some(Category::Fun),
        arguments,
        switch: Some(Switch {
            key: Key::FunCommands,
            is_on: Settings::fun_commands,
        }),
        ..Definition::new(
            name,
            title,
            description,
            Level::Everyone,
            Duration::from_secs(10),
            Run::Answer(run),
        )
    }
}

pub(super) fn answered(core: &mut Core, invocation: Invocation, rest: &str) -> Vec<Action> {
    answer(core, invocation, AfterName::result(rest), GREEN)
}

// The hint takes what comes before a command's name. Only a slash command gets the card.
pub(super) fn refused(
    core: &mut Core,
    invocation: Invocation,
    hint: impl Fn(&str) -> String,
) -> Vec<Action> {
    let rest = AfterName::refusal(core, hint);
    answer(core, invocation, rest, RED)
}

// The two forms of an answer after the name of its player, which starts every answer. Their bold
// parts come from `bold`.
pub(super) struct AfterName {
    pub(super) line: String,
    pub(super) card: String,
    // A hint and a phrase of the 8ball are no result, so their line has no bold.
    pub(super) has_result: bool,
    // What the small line says after the name, such as "now has 600 chips.". With it, a bridge
    // channel shows the text of the card.
    pub(super) small: Option<String>,
}

impl AfterName {
    pub(super) fn result(rest: &str) -> Self {
        Self {
            line: rest.into(),
            card: rest.into(),
            has_result: true,
            small: None,
        }
    }

    pub(super) fn refusal(core: &Core, hint: impl Fn(&str) -> String) -> Self {
        Self {
            line: hint(core.settings.command_prefix()),
            card: hint("/"),
            has_result: false,
            small: None,
        }
    }
}

pub(super) fn answer(
    core: &mut Core,
    invocation: Invocation,
    rest: AfterName,
    color: u32,
) -> Vec<Action> {
    let name = asker(core, &invocation);
    let player = core.player_of_caller(&invocation.caller);
    let answer = named_answer(&name, player.map(|player| player.uuid), rest, color);
    core.answer(invocation.requester, answer)
}

// The name comes plain. The card starts with the head of the player, and always has the name in
// bold.
pub(super) fn named_answer(
    name: &str,
    player: Option<PlayerUuid>,
    rest: AfterName,
    color: u32,
) -> CommandAnswer {
    let mut text = on_discord(&format!("{}{}", bold(name), rest.card));
    if let Some(small) = &rest.small {
        text.push_str(&format!("\n-# {} {small}", OutsideText::from(name)));
    }
    let card = Card::new(color, player, vec![text.clone()], Vec::new());
    let name = if rest.has_result {
        bold(name)
    } else {
        name.into()
    };
    let answer = CommandAnswer::new(format!("{name}{}", rest.line), card).outside();
    match rest.small {
        Some(_) => answer.posted_as(text),
        None => answer,
    }
}

// A period after a link would become a part of it.
pub(super) fn sentence(text: &str) -> String {
    let link = (text.rsplit(' ').next()).is_some_and(|word| word.contains("://"));
    if text.is_empty() || link || text.ends_with(['.', '!', '?']) {
        text.into()
    } else {
        format!("{text}.")
    }
}

// The member who asked, by the name that guild chat shows for them.
fn asker(core: &Core, invocation: &Invocation) -> String {
    match &invocation.caller {
        Caller::Game(player) => player.name.plain().into(),
        Caller::Discord(_) => in_game::speaker(
            &invocation.display_name,
            &invocation.username,
            core.settings.filtered_words(),
        ),
    }
}

use std::time::{Duration, Instant};

use super::{
    Argument, Category, Definition, GameHelp, Invocation, Kind, Level, OPTIONAL_PLAYER, Run,
    failure_card,
};
use crate::bridge::cards::GREEN;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::inactivity::{LONGEST_REASON, NoticeChange};
use crate::bridge::{Action, Caller, Card, CommandAnswer, Core, Link, Requester};

pub const INACTIVITY: Definition = Definition {
    name: "inactivity",
    aliases: &[],
    title: "Inactivity notice",
    description: "Tell the officers you're away",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[
        Argument {
            name: "duration",
            description: "How long, for example 3 days or 2 weeks",
            max_length: 32,
            required: true,
            kind: Kind::DurationAndRest,
        },
        Argument {
            name: "reason",
            description: "Why you are away",
            max_length: LONGEST_REASON,
            required: false,
            kind: Kind::Text,
        },
    ],
    run: Run::Private(inactivity),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub const BACK: Definition = Definition {
    name: "back",
    aliases: &[],
    title: "Back",
    description: "End your inactivity notice, or as an officer a player's",
    category: Some(Category::Guild),
    game_help: Some(GameHelp {
        arguments: "",
        description: "End your inactivity notice",
    }),
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(back),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[INACTIVITY, BACK];

fn inactivity(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let argument = |index: usize| {
        let text = invocation
            .arguments
            .get(index)
            .map_or("", |text| text.trim());
        text.to_string()
    };
    let (length, reason) = (argument(0), argument(1));
    let link = link_of(core, &invocation.caller);
    let changed = core.set_inactivity(link, &length, &reason, now);
    answer(core, invocation.requester, INACTIVITY.title, changed)
}

fn back(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let link = link_of(core, &invocation.caller);
    let player = invocation.argument();
    let officer = &invocation.display_name;
    let changed = core.end_inactivity(link, player, invocation.level, officer, now);
    answer(core, invocation.requester, BACK.title, changed)
}

fn link_of(core: &Core, caller: &Caller) -> Option<Link> {
    match caller {
        Caller::Discord(member) => core.links.of_discord(*member),
        Caller::Game(author) => core.link_of_uuid(author.uuid),
    }
    .cloned()
}

fn answer(
    core: &mut Core,
    requester: Requester,
    title: &str,
    changed: Result<NoticeChange, String>,
) -> Vec<Action> {
    let (answer, actions) = match changed {
        Ok(changed) => (
            CommandAnswer::new(changed.line, Card::titled(title, &changed.text, GREEN)),
            changed.actions,
        ),
        Err(text) => {
            let card = failure_card(title, &OutsideText::from(&text).to_string());
            (CommandAnswer::new(text, card), Vec::new())
        }
    };
    let mut all = core.answer(requester, answer.private());
    all.extend(actions);
    all
}

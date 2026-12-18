use std::time::{Duration, Instant};

use super::{
    Argument, Definition, Invocation, Kind, Level, OPTIONAL_PLAYER, Run, failure_embed,
    result_embed,
};
use crate::bridge::embeds::GREEN;
use crate::bridge::inactivity::NoticeChange;
use crate::bridge::{Action, Caller, Core, Link, Requester, Response, durations};

pub const INACTIVITY: Definition = Definition {
    name: "inactivity",
    aliases: &[],
    title: "Inactivity notice",
    description: "Tell the officers that you are away, for how long, and why",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[
        Argument {
            name: "duration",
            description: "How long, for example 3 days or 2 weeks",
            max_length: 32,
            required: true,
            kind: Kind::Text,
        },
        Argument {
            name: "reason",
            description: "Why you are away",
            max_length: 100,
            required: false,
            kind: Kind::Text,
        },
    ],
    run: Run::Private(inactivity),
};

pub const BACK: Definition = Definition {
    name: "back",
    aliases: &[],
    title: "Back",
    description: "End your inactivity notice, or as an officer a player's notice",
    level: Level::Everyone,
    cooldown: Duration::ZERO,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Private(back),
};

pub(super) const COMMANDS: &[Definition] = &[INACTIVITY, BACK];

fn inactivity(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let (length, reason) = match invocation.requester {
        Requester::Game(_) => split(&invocation.argument().unwrap_or_default()),
        Requester::Slash(..) => {
            let argument = |index: usize| {
                let text = invocation
                    .arguments
                    .get(index)
                    .map_or("", |text| text.trim());
                text.to_string()
            };
            (argument(0), argument(1))
        }
    };
    let link = link_of(core, &invocation.caller);
    let changed = core.set_inactivity(link, &length, &reason, now);
    answer(core, invocation.requester, INACTIVITY.title, changed, now)
}

fn back(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let link = link_of(core, &invocation.caller);
    let player = invocation.argument();
    let changed = core.end_inactivity(link, player, invocation.level, &invocation.display_name);
    answer(core, invocation.requester, BACK.title, changed, now)
}

fn link_of(core: &Core, caller: &Caller) -> Option<Link> {
    match caller {
        Caller::Discord(member) => core.links.of_discord(*member),
        Caller::Game(name) => core.link_of_player(name),
    }
    .cloned()
}

// In the game, the longest start of the text that reads as a duration is the duration, and
// the rest is the reason.
fn split(text: &str) -> (String, String) {
    let words: Vec<&str> = text.split_whitespace().collect();
    (1..=words.len())
        .rev()
        .find(|&count| durations::parse(&words[..count].join(" ")).is_some())
        .map_or((text.into(), String::new()), |count| {
            (words[..count].join(" "), words[count..].join(" "))
        })
}

fn answer(
    core: &mut Core,
    requester: Requester,
    title: &str,
    changed: Result<NoticeChange, String>,
    now: Instant,
) -> Vec<Action> {
    match (requester, changed) {
        (Requester::Game(chat), Ok(changed)) => {
            let mut actions = core.reply_in_game(chat, changed.line, now);
            actions.extend(changed.actions);
            actions
        }
        (Requester::Game(chat), Err(text)) => core.reply_in_game(chat, text, now),
        (Requester::Slash(interaction, _), changed) => {
            let (embed, actions) = match changed {
                Ok(changed) => (result_embed(title, &changed.text, GREEN), changed.actions),
                Err(text) => (failure_embed(title, &text), Vec::new()),
            };
            let mut all = vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed,
                    ephemeral: true,
                },
            }];
            all.extend(actions);
            all
        }
    }
}

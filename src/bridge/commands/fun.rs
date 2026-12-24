use std::time::{Duration, Instant};

use super::{Argument, Definition, Invocation, Kind, Level, Run, Switch};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::repeated_text::RepeatedText;
use crate::bridge::{Action, Caller, Card, CommandAnswer, Core, Key, Settings, in_game};

// A number from 0 up to but not including the given one, each with the same chance.
pub type Random = Box<dyn FnMut(u32) -> u32 + Send>;

// The game shows the command as a chat message, which a longer text would split into many lines.
const MAX_TEXT: u16 = 200;

const fn fun(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        name,
        aliases,
        title,
        description,
        level: Level::Everyone,
        cooldown: Duration::from_secs(10),
        arguments,
        run: Run::Answer(run),
        limit: None,
        approval: None,
        link_hint: false,
        always_in_game: false,
        grantable: false,
        switch: Some(Switch {
            key: Key::FunCommands,
            is_on: Settings::fun_commands,
        }),
    }
}

pub(super) const COMMANDS: &[Definition] = &[
    fun(
        "8ball",
        &["8b"],
        "8ball",
        "Ask the magic 8ball a question",
        &[Argument {
            name: "question",
            description: "A yes or no question",
            max_length: MAX_TEXT,
            required: true,
            kind: Kind::Rest,
        }],
        eight_ball,
    ),
    fun(
        "coinflip",
        &["cf", "coin"],
        "Coinflip",
        "Flip a coin",
        &[],
        coinflip,
    ),
    fun(
        "dice",
        &["roll"],
        "Dice",
        "Roll SkyBlock's Archfiend Dice, just for show",
        &[Argument {
            name: "kind",
            description: "The normal dice or the High Class one",
            max_length: 16,
            required: false,
            kind: Kind::Choice(&["normal", "high"]),
        }],
        dice,
    ),
    fun(
        "pick",
        &["choose"],
        "Pick",
        "Let the bridge pick one of your options",
        &[Argument {
            name: "options",
            description: "Two or more, with commas or spaces between them",
            max_length: MAX_TEXT,
            required: true,
            kind: Kind::Rest,
        }],
        pick,
    ),
];

const ANSWERS: [&str; 12] = [
    "RNGesus says yes",
    "yep, easy",
    "I'd bet my purse on it",
    "it's basically guaranteed",
    "signs point to yes",
    "RNGesus says no",
    "not with your luck",
    "you'll drop a Handle first",
    "not a chance",
    "RNGesus left you on read",
    "ask me after one more run",
    "I was AFK, ask again",
];

fn eight_ball(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if invocation
        .argument()
        .is_none_or(|text| text.trim().is_empty())
    {
        let hint = |prefix: &str| {
            format!(", ask me something first, like {prefix}8ball Will I drop a Handle today?")
        };
        return refused(core, invocation, hint, now);
    }
    let answer = ANSWERS[(core.random)(ANSWERS.len() as u32) as usize];
    answered(core, invocation, &format!(", {answer}."), now)
}

fn coinflip(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let side = if (core.random)(2) == 0 {
        "heads"
    } else {
        "tails"
    };
    answered(core, invocation, &format!(" flipped {side}."), now)
}

// SkyBlock tries the 7 first, then the 6, and then the others with equal chances. The numbers are
// from https://hypixelskyblock.minecraft.wiki/w/Archfiend_Dice and
// https://hypixelskyblock.minecraft.wiki/w/High_Class_Archfiend_Dice, read on 2026-12-23.
struct Dice {
    name: &'static str,
    // The 7 and the 6 each come once in this many tries.
    seven: u32,
    six: u32,
    six_prize: &'static str,
    // What a 1 to a 5 does.
    health: [i32; 5],
}

const ARCHFIEND: Dice = Dice {
    name: "Archfiend Dice",
    seven: 6_666,
    six: 24,
    six_prize: "15M coins",
    health: [-120, -80, -40, 40, 80],
};

const HIGH_CLASS: Dice = Dice {
    name: "High Class Archfiend Dice",
    seven: 666,
    six: 16,
    six_prize: "100M coins",
    health: [-300, -200, -100, 100, 200],
};

fn dice(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let dice = match invocation.argument().as_deref().map(str::trim) {
        None | Some("") => ARCHFIEND,
        Some(kind) if kind.eq_ignore_ascii_case("normal") => ARCHFIEND,
        Some(kind) if kind.eq_ignore_ascii_case("high") => HIGH_CLASS,
        Some(_) => {
            let hint = |prefix: &str| format!(", roll with {prefix}dice or {prefix}dice high.");
            return refused(core, invocation, hint, now);
        }
    };
    let random = &mut core.random;
    let rolled = if random(dice.seven) == 0 {
        format!("7 on the {} and won an Archfiend Dye!", dice.name)
    } else if random(dice.six) == 0 {
        format!("6 on the {} and won {}!", dice.name, dice.six_prize)
    } else {
        let side = random(5);
        let health = dice.health[side as usize];
        format!("{} on the {}, {health:+} health.", side + 1, dice.name)
    };
    answered(core, invocation, &format!(" rolled a {rolled}"), now)
}

fn pick(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let typed = invocation.argument().unwrap_or_default();
    let options: Vec<&str> = if typed.contains(',') {
        typed.split(',').map(str::trim).collect()
    } else {
        typed.split_whitespace().collect()
    };
    let filtered = core.settings.filtered_words();
    let mut options: Vec<RepeatedText> = (options.into_iter())
        .map(|option| RepeatedText::new(option, &invocation.names, filtered))
        .filter(|option| !option.is_empty())
        .collect();
    if options.len() < 2 {
        let hint = |prefix: &str| {
            format!(
                ", give me at least two things to pick from, like {prefix}pick Dungeons, Slayer."
            )
        };
        return refused(core, invocation, hint, now);
    }
    let picked = options.swap_remove((core.random)(options.len() as u32) as usize);
    let line: String = std::iter::once(sentence(&picked.words))
        .filter(|words| !words.is_empty())
        .chain(picked.links)
        .map(|part| format!(" {part}"))
        .collect();
    let rest = AfterName {
        line: format!(", I pick{line}"),
        card: format!(", I pick {}", sentence(&picked.shown)),
    };
    answer(core, invocation, rest, GREEN, now)
}

// A period after a link would become a part of it.
fn sentence(text: &str) -> String {
    let link = (text.rsplit(' ').next()).is_some_and(|word| word.contains("://"));
    if text.is_empty() || link || text.ends_with(['.', '!', '?']) {
        text.into()
    } else {
        format!("{text}.")
    }
}

fn answered(core: &mut Core, invocation: Invocation, rest: &str, now: Instant) -> Vec<Action> {
    answer(core, invocation, rest.into(), GREEN, now)
}

// The hint takes what comes before a command's name. Only a slash command gets the card.
fn refused(
    core: &mut Core,
    invocation: Invocation,
    hint: impl Fn(&str) -> String,
    now: Instant,
) -> Vec<Action> {
    let rest = AfterName {
        line: hint(core.settings.command_prefix()),
        card: hint("/"),
    };
    answer(core, invocation, rest, RED, now)
}

// The two forms of an answer after the name of the member who asked, which starts every answer.
struct AfterName {
    line: String,
    card: String,
}

impl From<&str> for AfterName {
    fn from(text: &str) -> Self {
        Self {
            line: text.into(),
            card: text.into(),
        }
    }
}

fn answer(
    core: &mut Core,
    invocation: Invocation,
    rest: AfterName,
    color: u32,
    now: Instant,
) -> Vec<Action> {
    let name = asker(core, &invocation);
    let shown = OutsideText::from(format!("{name}{}", rest.card)).to_string();
    let card = Card::titled(invocation.definition.title, &shown, color);
    let answer = CommandAnswer::new(format!("{name}{}", rest.line), card).outside();
    core.answer(invocation.requester, answer, now)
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

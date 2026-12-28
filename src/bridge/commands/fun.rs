use std::time::{Duration, Instant};

use super::dice_stats::{DICE_STATS, DICE_TOP, rolls};
use super::{Argument, Category, Definition, Invocation, Kind, Level, Run, Switch};
use crate::bridge::answer_style::{ordinal, shortened, thousands};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::dice::{Counted, Dice};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::repeated_text::RepeatedText;
use crate::bridge::{Action, Caller, Card, CommandAnswer, Core, Key, Settings, in_game};

// A number from 0 up to but not including the given one, each with the same chance.
pub type Random = Box<dyn FnMut(u32) -> u32 + Send>;

// The game shows the command as a chat message, which a longer text would split into many lines.
const MAX_TEXT: u16 = 200;

pub(super) const fn fun(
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
        category: Some(Category::Fun),
        game_help: None,
        level: Level::Everyone,
        cooldown: Duration::from_secs(10),
        arguments,
        run: Run::Answer(run),
        limit: None,
        approval: None,
        link_hint: false,
        always_in_game: false,
        grantable: false,
        prefix_names: &[],
        second_words: &[],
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
    Definition {
        second_words: &[("stats", &DICE_STATS), ("top", &DICE_TOP)],
        ..fun(
            "dice",
            &["roll"],
            "Dice",
            "Roll SkyBlock's Archfiend Dice",
            &[Argument {
                name: "kind",
                description: "The normal dice or the High Class one",
                max_length: 16,
                required: false,
                kind: Kind::Choice(&["normal", "high"]),
            }],
            dice,
        )
    },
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

fn eight_ball(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    if invocation
        .argument()
        .is_none_or(|text| text.trim().is_empty())
    {
        let hint = |prefix: &str| {
            format!(", ask me something first, like {prefix}8ball Will I drop a Handle today?")
        };
        return refused(core, invocation, hint);
    }
    let answer = ANSWERS[(core.random)(ANSWERS.len() as u32) as usize];
    let line = format!(", {answer}.");
    let rest = AfterName {
        card: line.clone(),
        line,
        has_result: false,
    };
    self::answer(core, invocation, rest, GREEN)
}

fn coinflip(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let side = if (core.random)(2) == 0 {
        "heads"
    } else {
        "tails"
    };
    answered(core, invocation, &format!(" flipped {}.", bold(side)))
}

fn dice(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let kind = invocation.argument().unwrap_or_default();
    let dice = match kind.trim() {
        "" => Some(Dice::Normal),
        kind => Dice::from_name(kind),
    };
    let Some(dice) = dice else {
        // Only the prefix takes the stats and the board as words after dice.
        let hint = |prefix: &str| {
            let space = if prefix == "/" { "" } else { " " };
            format!(
                ", roll with {prefix}dice or {prefix}dice high, or see {prefix}dice{space}stats \
                 and {prefix}dice{space}top."
            )
        };
        return refused(core, invocation, hint);
    };
    let rules = dice.rules();
    let random = &mut core.random;
    let side = if random(rules.seven) == 0 {
        7
    } else if random(rules.six) == 0 {
        6
    } else {
        random(5) + 1
    };
    let roller = match &invocation.caller {
        Caller::Game(player) => Some(player.uuid),
        Caller::Discord(member) => core.links.of_discord(*member).map(|link| link.uuid),
    };
    let counted = roller.map(|uuid| core.count_roll(uuid, dice, side));
    let result = match rules.health.get(side as usize - 1) {
        Some(health) => format!(", {} health.", bold(format!("{health:+}"))),
        None => {
            let won = match (side, &counted) {
                (6, _) => {
                    let coins = bold(shortened(rules.prize.unsigned_abs()));
                    let how = counted.as_ref().map(how_the_6_came).unwrap_or_default();
                    format!("{coins} coins{how}")
                }
                (_, Some(counted)) => dye_won(counted),
                (_, None) => format!("an {}", bold("Archfiend Dye")),
            };
            let lead = match &counted {
                Some(counted) if counted.takes_the_lead => ", and now leads the dice board",
                _ => "",
            };
            format!(" and won {won}{lead}!")
        }
    };
    let rolled = format!(" rolled a {} on the {}{result}", bold(side), rules.name);
    let mut actions: Vec<Action> = counted.map(|counted| counted.save).into_iter().collect();
    actions.extend(answered(core, invocation, &rolled));
    actions
}

// The first win of a streak has no text of its own.
fn win_streak(counted: &Counted) -> Option<String> {
    match counted.on_this_dice.win_streak {
        0 | 1 => None,
        2 => Some(", back-to-back".into()),
        3 => Some(", back-to-back-to-back".into()),
        wins => Some(format!(", {} in a row", thousands(wins.into()))),
    }
}

fn how_the_6_came(counted: &Counted) -> String {
    if let Some(streak) = win_streak(counted) {
        streak
    } else if counted.on_both.rolls == 1 {
        ", on their first roll ever".into()
    } else if counted.on_this_dice.rolls == 1 {
        ", on their first try".into()
    } else {
        format!(", after {} without one", rolls(counted.dry.into()))
    }
}

fn dye_won(counted: &Counted) -> String {
    let totals = &counted.on_both;
    let place = match totals.sevens {
        1 => "first".into(),
        dyes => ordinal(dyes),
    };
    let when = match totals.rolls {
        1 => "on their first roll ever".into(),
        count => format!("after {}", rolls(count)),
    };
    let streak = win_streak(counted).unwrap_or_default();
    format!("their {place} {} {when}{streak}", bold("Archfiend Dye"))
}

fn pick(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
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
        return refused(core, invocation, hint);
    }
    let picked = options.swap_remove((core.random)(options.len() as u32) as usize);
    // The period and a link stay outside the bold.
    let words = sentence(&picked.words);
    let end = &words[picked.words.len()..];
    let words = match picked.words.as_str() {
        "" => String::new(),
        picked => format!("{}{end}", bold(picked)),
    };
    let line: String = std::iter::once(words)
        .filter(|words| !words.is_empty())
        .chain(picked.links)
        .map(|part| format!(" {part}"))
        .collect();
    let rest = AfterName {
        line: format!(", I pick{line}"),
        card: format!(", I pick {}", sentence(&picked.shown)),
        has_result: true,
    };
    answer(core, invocation, rest, GREEN)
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

fn answered(core: &mut Core, invocation: Invocation, rest: &str) -> Vec<Action> {
    let rest = AfterName {
        line: rest.into(),
        card: without_bold(rest),
        has_result: true,
    };
    answer(core, invocation, rest, GREEN)
}

// The hint takes what comes before a command's name. Only a slash command gets the card.
fn refused(core: &mut Core, invocation: Invocation, hint: impl Fn(&str) -> String) -> Vec<Action> {
    let rest = AfterName {
        line: hint(core.settings.command_prefix()),
        card: hint("/"),
        has_result: false,
    };
    answer(core, invocation, rest, RED)
}

// The two forms of an answer after the name of the member who asked, which starts every answer.
struct AfterName {
    line: String,
    card: String,
    // A hint and a phrase of the 8ball are no result, so their line has no bold.
    has_result: bool,
}

fn answer(core: &mut Core, invocation: Invocation, rest: AfterName, color: u32) -> Vec<Action> {
    let name = asker(core, &invocation);
    let shown = OutsideText::from(format!("{name}{}", rest.card)).to_string();
    let card = Card::titled(invocation.definition.title, &shown, color);
    let name = if rest.has_result { bold(name) } else { name };
    let answer = CommandAnswer::new(format!("{name}{}", rest.line), card).outside();
    core.answer(invocation.requester, answer)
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

use std::time::{Duration, Instant};

use super::boo::BOO;
use super::{Category, Definition, Invocation, Level, PLAYER, Run, valid_player_name};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::directory::{INVALID_NAME, Player};
use crate::bridge::guild_commands::{GuildCommand, Outcome, ReplyLine};
use crate::bridge::in_game::GameLine;
use crate::bridge::mentions::NamedCommand;
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub const BOOP: Definition = Definition {
    aliases: &["bp"],
    ..greeting(
        "boop",
        "Boop",
        "Make the bridge account boop a player",
        |core, invocation, now| greet(core, &BOOP_GREETING, invocation, now),
    )
};

static BOOP_GREETING: Greeting = Greeting {
    definition: &BOOP,
    out_of_season: None,
};

// A private message with a fixed text that Hypixel sends for a command, such as `/boop`. The name
// and the title of the definition are the words of its texts, such as "boop" and "Booped".
pub(in crate::bridge) struct Greeting {
    pub(super) definition: &'static Definition,
    // Hypixel's refusal outside the season of the command, which names no command and no player.
    pub(super) out_of_season: Option<&'static str>,
}

pub(super) const fn greeting(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        category: Some(Category::Guild),
        arguments: &[PLAYER],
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

// Hypixel can count boops and boos together, so each keeps the gap to the last one of both.
const KINDS: [&str; 2] = [BOOP.name, BOO.name];

// Hypixel refuses a boop that comes less than about 5 seconds after the account's last one, also
// one of another player.
const GAP: Duration = Duration::from_secs(5);

pub(super) fn greet(
    core: &mut Core,
    greeting: &'static Greeting,
    invocation: Invocation,
    now: Instant,
) -> Vec<Action> {
    let mentioned = invocation.mentioned.as_ref().map(|player| player.uuid);
    let player = match invocation.argument() {
        None => Err(format!(
            "Name a player, for example {}{} PolarBlunk.",
            core.settings.command_prefix(),
            greeting.definition.name
        )),
        Some(player) if mentioned.is_none() && !valid_player_name(&player) => {
            Err(INVALID_NAME.into())
        }
        Some(player) => core.can_greet(now).map(|()| player),
    };
    let requester = invocation.requester;
    let player = match player {
        Ok(player) => player,
        Err(text) => return core.greeting_answered(greeting, requester, Outcome::Failed(text)),
    };
    match mentioned {
        Some(uuid) => {
            core.with_current_name(uuid, NamedCommand::Greeting(greeting, requester), now)
        }
        None => core.send_greeting(greeting, requester, player),
    }
}

// With the player as the member wrote the name.
struct SentGreeting {
    greeting: &'static Greeting,
    player: String,
    requester: Requester,
}

impl GuildCommand for SentGreeting {
    fn kind(&self) -> &'static str {
        self.greeting.definition.name
    }

    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        read(self.greeting, &self.player, &line.line.text)
    }

    fn about(&self) -> Option<&str> {
        Some(&self.player)
    }

    // A boop is the same private message each time.
    fn repeat_refusal(&self) -> Option<String> {
        let word = self.greeting.definition.name;
        Some(format!(
            "Hypixel refuses two {word}s in a row. Try again in a few minutes."
        ))
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        core.greeting_answered(self.greeting, self.requester, outcome)
    }
}

const COOLDOWN: &str = "This command is on cooldown!";

// Hypixel's refusals of a boop or a boo, and the words for each.
const REFUSALS: [(&str, &str); 4] = [
    (COOLDOWN, COOLDOWN),
    (
        "That player is not online!",
        "{player} is not online. {Boop} them when they are.",
    ),
    (
        "Can't find a player by the name of",
        "No player is named {player}. Check the spelling.",
    ),
    (
        "You cannot message this player.",
        "{player} takes no messages, so a {boop} cannot reach them.",
    ),
];

// The first line of a Hypixel mute names its reason, so a later line shows the mute. That a guild
// mute does not refuse a boop is inferred.
const HYPIXEL_MUTE: &str = "Your mute will expire in ";

// Hypixel shows a boop that went out as a private message from the bridge account.
fn read(greeting: &Greeting, player: &str, line: &str) -> Option<Outcome> {
    let (word, title) = (greeting.definition.name, greeting.definition.title);
    if line
        .lines()
        .any(|part| part.trim().starts_with(HYPIXEL_MUTE))
    {
        return Some(Outcome::Failed(format!(
            "The bridge account is muted, so it can't {word} anyone right now."
        )));
    }
    let line = line.trim();
    if let Some(named) = line
        .strip_prefix("To ")
        .and_then(|rest| rest.strip_suffix(&format!(": {title}!")))
    {
        let name = named.rsplit(' ').next()?;
        return name
            .eq_ignore_ascii_case(player)
            .then(|| Outcome::Answered(format!("{title}ed {name}.")));
    }
    if (greeting.out_of_season).is_some_and(|refusal| line == refusal) {
        return Some(Outcome::Failed(line.into()));
    }
    REFUSALS
        .iter()
        .find(|(start, _)| line.starts_with(start))
        .map(|(_, words)| {
            let words = words.replace("{boop}", word).replace("{Boop}", title);
            Outcome::Failed(words.replace("{player}", player))
        })
}

impl Core {
    fn can_greet(&self, now: Instant) -> Result<(), String> {
        if !self.connections.minecraft() {
            return Err(NOT_CONNECTED.into());
        }
        if KINDS
            .iter()
            .any(|kind| self.runner.waits_or_went_out_within(kind, GAP, now))
        {
            return Err(COOLDOWN.into());
        }
        Ok(())
    }

    // Another boop can go out during the wait for the name, so the gap counts again.
    pub(in crate::bridge) fn greet_mentioned(
        &mut self,
        greeting: &'static Greeting,
        requester: Requester,
        player: Result<Player, String>,
        now: Instant,
    ) -> Vec<Action> {
        let player = player.and_then(|player| self.can_greet(now).map(|()| player));
        match player {
            Ok(player) => self.send_greeting(greeting, requester, player.name.plain().into()),
            Err(text) => self.greeting_answered(greeting, requester, Outcome::Failed(text)),
        }
    }

    fn send_greeting(
        &mut self,
        greeting: &'static Greeting,
        requester: Requester,
        player: String,
    ) -> Vec<Action> {
        let (wait, requester) = requester.waits(false);
        let line = GameLine::checked(format!("{} {player}", greeting.definition.name));
        self.run_in_game(
            line,
            SentGreeting {
                greeting,
                player,
                requester,
            },
        );
        wait.into_iter().collect()
    }

    fn greeting_answered(
        &mut self,
        greeting: &Greeting,
        requester: Requester,
        outcome: Outcome,
    ) -> Vec<Action> {
        let failed = matches!(outcome, Outcome::Failed(_) | Outcome::Forbidden(_));
        let (text, color) = outcome.reply();
        let shown = text.to_string();
        let card = if failed {
            self.command_refusal(greeting.definition, &shown)
        } else {
            Card::titled(greeting.definition.title, &shown, color)
        };
        self.answer(requester, CommandAnswer::new(text.plain().into(), card))
    }
}

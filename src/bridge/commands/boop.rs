use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run, valid_player_name};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::runner::{GuildCommand, Outcome, ReplyLine};
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub const BOOP: Definition = Definition {
    name: "boop",
    aliases: &["bp"],
    title: "Boop",
    description: "Make the bridge account boop a player",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[PLAYER],
    run: Run::Answer(boop),
    limit: None,
    approval: None,
    link_hint: false,
    grantable: false,
};

pub(super) const COMMANDS: &[Definition] = &[BOOP];

fn boop(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = match invocation.argument() {
        None => Err(format!(
            "Name a player, for example {}boop PolarBlunk.",
            core.settings.command_prefix()
        )),
        Some(player) if !valid_player_name(&player) => {
            Err("That is not a valid player name.".into())
        }
        Some(_) if !core.connections.minecraft() => Err(NOT_CONNECTED.into()),
        Some(player) => Ok(player),
    };
    let requester = invocation.requester;
    let player = match player {
        Ok(player) => player,
        Err(text) => return core.boop_answered(requester, Outcome::Failed(text), now),
    };
    let (wait, requester) = requester.waits(false);
    core.run_in_game(format!("boop {player}"), Boop { player, requester });
    wait.into_iter().collect()
}

// A boop, with the player as the member wrote the name.
struct Boop {
    player: String,
    requester: Requester,
}

impl GuildCommand for Boop {
    fn kind(&self) -> &'static str {
        "boop"
    }

    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        read(&self.player, &line.line.text)
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        core.boop_answered(self.requester, outcome, now)
    }
}

// Hypixel's refusals of a boop, and the plain words for each.
const REFUSALS: [(&str, &str); 6] = [
    (
        "That player is not online!",
        "{player} is not online. Boop them when they are.",
    ),
    (
        "Can't find a player by the name of",
        "No player is named {player}. Check the spelling.",
    ),
    (
        "You cannot message this player.",
        "{player} takes no messages, so a boop cannot reach them.",
    ),
    (
        "You are sending commands too fast!",
        "Hypixel got commands too fast. Try again in a few seconds.",
    ),
    (
        "You are sending too many commands!",
        "Hypixel got commands too fast. Try again in a few seconds.",
    ),
    (
        "Blocked excessive spam!",
        "Hypixel got messages too fast. Try again in a few seconds.",
    ),
];

// Hypixel shows a boop that went out as a private message from the bridge account.
fn read(player: &str, line: &str) -> Option<Outcome> {
    let line = line.trim();
    if let Some(named) = line
        .strip_prefix("To ")
        .and_then(|rest| rest.strip_suffix(": Boop!"))
    {
        let name = named.rsplit(' ').next()?;
        return name
            .eq_ignore_ascii_case(player)
            .then(|| Outcome::Answered(format!("Booped {name}.")));
    }
    REFUSALS
        .iter()
        .find(|(start, _)| line.starts_with(start))
        .map(|(_, plain)| Outcome::Failed(plain.replace("{player}", player)))
}

impl Core {
    fn boop_answered(
        &mut self,
        requester: Requester,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<Action> {
        let (text, color) = outcome.reply();
        let card = Card::titled(BOOP.title, &text.to_string(), color);
        self.answer(
            requester,
            CommandAnswer::new(text.plain().into(), card),
            now,
        )
    }
}

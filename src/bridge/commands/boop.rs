use std::time::{Duration, Instant};

use super::{Category, Definition, Invocation, Level, PLAYER, Run, valid_player_name};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::directory::INVALID_NAME;
use crate::bridge::guild_commands::{GuildCommand, Outcome, ReplyLine};
use crate::bridge::in_game::GameLine;
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub const BOOP: Definition = Definition {
    aliases: &["bp"],
    category: Some(Category::Guild),
    arguments: &[PLAYER],
    ..Definition::new(
        "boop",
        "Boop",
        "Make the bridge account boop a player",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Answer(boop),
    )
};

const KIND: &str = "boop";

// Hypixel refuses a boop that comes less than about 5 seconds after the account's last one, also
// one of another player.
const GAP: Duration = Duration::from_secs(5);

fn boop(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let player = match invocation.argument() {
        None => Err(format!(
            "Name a player, for example {}boop PolarBlunk.",
            core.settings.command_prefix()
        )),
        Some(player) if !valid_player_name(&player) => Err(INVALID_NAME.into()),
        Some(_) if !core.connections.minecraft() => Err(NOT_CONNECTED.into()),
        Some(_) if core.runner.waits_or_went_out_within(KIND, GAP, now) => Err(TOO_SOON.into()),
        Some(player) => Ok(player),
    };
    let requester = invocation.requester;
    let player = match player {
        Ok(player) => player,
        Err(text) => return core.boop_answered(requester, Outcome::Failed(text)),
    };
    let (wait, requester) = requester.waits(false);
    let line = GameLine::checked(format!("boop {player}"));
    core.run_in_game(line, Boop { player, requester });
    wait.into_iter().collect()
}

// A boop, with the player as the member wrote the name.
struct Boop {
    player: String,
    requester: Requester,
}

impl GuildCommand for Boop {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn read(&self, line: &ReplyLine) -> Option<Outcome> {
        read(&self.player, &line.line.text)
    }

    // A boop is the same private message each time.
    fn repeat_refusal(&self) -> Option<&'static str> {
        Some("Hypixel refuses two boops in a row. Try again in a few minutes.")
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        core.boop_answered(self.requester, outcome)
    }
}

const TOO_SOON: &str = "Someone was booped a moment ago. Try again in a few seconds.";

// Hypixel's refusals of a boop, and the plain words for each.
const REFUSALS: [(&str, &str); 4] = [
    ("This command is on cooldown!", TOO_SOON),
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
];

// The first line of a Hypixel mute names its reason, so a later line shows the mute. That a guild
// mute does not refuse a boop is inferred.
const HYPIXEL_MUTE: &str = "Your mute will expire in ";
const ACCOUNT_MUTED: &str = "The bridge account is muted, so it can't boop anyone right now.";

// Hypixel shows a boop that went out as a private message from the bridge account.
fn read(player: &str, line: &str) -> Option<Outcome> {
    if line
        .lines()
        .any(|part| part.trim().starts_with(HYPIXEL_MUTE))
    {
        return Some(Outcome::Failed(ACCOUNT_MUTED.into()));
    }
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
    fn boop_answered(&mut self, requester: Requester, outcome: Outcome) -> Vec<Action> {
        let (text, color) = outcome.reply();
        let card = Card::titled(BOOP.title, &text.to_string(), color);
        self.answer(requester, CommandAnswer::new(text.plain().into(), card))
    }
}

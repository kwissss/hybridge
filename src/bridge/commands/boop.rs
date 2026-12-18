use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, PLAYER, Run, result_embed, valid_player_name};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::runner::{Outcome, Owner, Reader};
use crate::bridge::{Action, Core, Requester, Response};

pub const BOOP: Definition = Definition {
    name: "boop",
    aliases: &["bp"],
    title: "Boop",
    description: "Make the bridge account boop a player",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[PLAYER],
    run: Run::Answer(boop),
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
        Err(text) => return core.boop_reply(requester, Outcome::Failed(text), false, now),
    };
    let mut actions = Vec::new();
    if let Requester::Slash(interaction, _) = &requester {
        actions.push(Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: false },
        });
    }
    core.run_in_game(
        format!("boop {player}"),
        Reader::Boop(player),
        Owner::Boop(requester),
    );
    actions
}

// Hypixel's refusals of a boop, and the plain words for each.
const REFUSALS: [(&str, &str); 4] = [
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
];

// Hypixel shows a boop that went out as a private message from the bridge account.
pub(in crate::bridge) fn read(player: &str, line: &str) -> Option<Outcome> {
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
    pub(in crate::bridge) fn boop_answered(
        &mut self,
        requester: Requester,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<Action> {
        self.boop_reply(requester, outcome, true, now)
    }

    // A deferred slash command already has its first response, so the answer edits it.
    fn boop_reply(
        &mut self,
        requester: Requester,
        outcome: Outcome,
        deferred: bool,
        now: Instant,
    ) -> Vec<Action> {
        let (text, color) = outcome.reply();
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text, now),
            Requester::Slash(interaction, chat) => {
                let embed = result_embed(BOOP.title, &text, color);
                self.answer_in_game(chat, text);
                vec![if deferred {
                    Action::EditResponse {
                        token: interaction.token,
                        embed,
                    }
                } else {
                    Action::Respond {
                        interaction,
                        response: Response::Embed {
                            embed,
                            ephemeral: false,
                        },
                    }
                }]
            }
        }
    }
}

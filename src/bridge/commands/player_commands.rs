use std::time::Instant;

use super::{Definition, Invocation};
use crate::bridge::directory::{Player, Unknown, Waiting};
use crate::bridge::lookup_answers::{Lookup, NO_API_KEY};
use crate::bridge::other_counts::AchievementCount;
use crate::bridge::requester::Caller;
use crate::bridge::{Action, Cause, Core, PlayerUuid, Requester};

// The player of a command: the caller, or a name that goes through the player directory.
pub(in crate::bridge) enum AskedPlayer {
    Known(Player),
    Named(String),
}

// What a command about a player does once the player is known.
pub(in crate::bridge) enum PlayerCommand {
    Lookup(Lookup),
    Coleweight,
    // With whoever asked, as the audit entry of a promotion names them.
    NextRank(Caller),
    Requirements { for_officer: bool },
    DiceStats,
    Balance,
    // The player of the command gets the chips.
    Pay { from: Player, chips: u64 },
    Seen,
    GuildOf,
    GuildExperience,
    AchievementCount(AchievementCount),
    // With the name of the profile, or None for the selected one.
    Networth(Option<&'static str>),
    Bingo,
}

pub(in crate::bridge) struct PendingCommand {
    definition: &'static Definition,
    requester: Requester,
    command: PlayerCommand,
    cause: Cause,
}

#[derive(Default)]
pub(in crate::bridge) struct PlayerCommands {
    // One list for all these commands, so those that wait for one name go on in the order of the
    // questions.
    pub(in crate::bridge) finding: Waiting<PendingCommand>,
    // The questions of !gexp that wait for the guild data.
    pub(super) experience_asked: Vec<(Requester, Player)>,
}

impl PlayerCommands {
    // Whether a payment of this player still waits for the name of the player who gets it.
    pub(super) fn payment_waits(&self, payer: PlayerUuid) -> bool {
        self.finding.any(|pending| {
            matches!(&pending.command, PlayerCommand::Pay { from, .. } if from.uuid == payer)
        })
    }
}

impl Core {
    // Without a name, or with the word me, the player is the caller. No Minecraft name of today is
    // that short. Err for a caller without a link.
    pub(in crate::bridge) fn asked_player(
        &self,
        definition: &Definition,
        invocation: &Invocation,
    ) -> Result<AskedPlayer, String> {
        match invocation.named_player() {
            Some(AskedPlayer::Named(name)) if name.eq_ignore_ascii_case("me") => {}
            Some(asked) => return Ok(asked),
            None => {}
        }
        let caller = self.player_of_caller(&invocation.caller);
        caller.map(AskedPlayer::Known).ok_or_else(|| {
            let mut arguments = definition.arguments.iter();
            let item = if arguments.any(|argument| argument.name == "item") {
                " Mithril"
            } else {
                ""
            };
            format!(
                "Name a player, for example {} PolarBlunk{item}, or link your Minecraft account with /link.",
                super::example(definition, self.settings.command_prefix())
            )
        })
    }

    // None for a member without a link.
    pub(in crate::bridge) fn player_of_caller(&self, caller: &Caller) -> Option<Player> {
        match caller {
            // In the game, the author's lookup already found the author.
            Caller::Game(author) => Some(author.clone()),
            Caller::Discord(member) => {
                (self.links.of_discord(*member)).map(|link| self.player_of_link(link))
            }
        }
    }

    // A key would not help a member who still has to name a player, so that refusal comes first.
    pub(in crate::bridge) fn start_player_command(
        &mut self,
        definition: &'static Definition,
        invocation: Invocation,
        command: PlayerCommand,
        needs_key: bool,
        now: Instant,
    ) -> Vec<Action> {
        let asked = self.asked_player(definition, &invocation);
        let requester = invocation.requester;
        let cause = Cause::command(definition, &invocation.caller);
        let asked = match asked {
            Ok(asked) => asked,
            Err(text) => return self.lookup_failure(definition, requester, text),
        };
        if needs_key && !self.settings.lookups() {
            return self.lookup_failure(definition, requester, NO_API_KEY.into());
        }
        self.run_player_command(definition, requester, asked, command, cause, now)
    }

    // Only for a command that has made its own checks, because this defers a slash command.
    pub(in crate::bridge) fn run_player_command(
        &mut self,
        definition: &'static Definition,
        requester: Requester,
        asked: AskedPlayer,
        command: PlayerCommand,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let (wait, requester) = requester.waits(false);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(match asked {
            AskedPlayer::Known(player) => self.player_known(requester, command, player, cause, now),
            AskedPlayer::Named(name) => {
                let pending = PendingCommand {
                    definition,
                    requester,
                    command,
                    cause,
                };
                self.player_commands.finding.push(&name, pending);
                self.find_uuid(&name, now)
            }
        });
        actions
    }

    pub(in crate::bridge) fn command_player_found(
        &mut self,
        pending: PendingCommand,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let PendingCommand {
            definition,
            requester,
            command,
            cause,
        } = pending;
        match found {
            Ok(player) => self.player_known(requester, command, player, cause, now),
            Err(unknown) => {
                self.lookup_failure(definition, requester, unknown.text().plain().into())
            }
        }
    }

    fn player_known(
        &mut self,
        requester: Requester,
        command: PlayerCommand,
        player: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        match command {
            PlayerCommand::Lookup(lookup) => self.look_up(requester, lookup, player, cause, now),
            PlayerCommand::Coleweight => self.coleweight_of(requester, player, now),
            PlayerCommand::NextRank(by) => self.next_rank_of(requester, player, by, now),
            PlayerCommand::Requirements { for_officer } => {
                self.requirements_of(requester, player, for_officer, cause, now)
            }
            PlayerCommand::DiceStats => self.dice_stats_of(requester, &player),
            PlayerCommand::Balance => self.balance_of(requester, &player),
            PlayerCommand::Pay { from, chips } => self.pay_player(requester, &from, &player, chips),
            PlayerCommand::Seen => self.seen_of(requester, player, cause, now),
            PlayerCommand::GuildOf => self.guild_of_player(requester, player, cause, now),
            PlayerCommand::GuildExperience => {
                self.guild_experience_of(requester, player, cause, now)
            }
            PlayerCommand::AchievementCount(count) => {
                self.ask_achievement_count(requester, count, player, cause, now)
            }
            PlayerCommand::Networth(profile) => {
                self.networth_of(requester, player, profile, cause, now)
            }
            PlayerCommand::Bingo => self.bingo_of(requester, player, cause, now),
        }
    }
}

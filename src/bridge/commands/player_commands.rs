use std::time::Instant;

use super::garden::Crop;
use super::{Definition, Invocation};
use crate::bridge::directory::{Player, Unknown, Waiting};
use crate::bridge::lookup_answers::{AskedPlayer, Lookup, NO_API_KEY};
use crate::bridge::requester::Caller;
use crate::bridge::{Action, Cause, Core, PlayerUuid, Requester};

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
    Commissions,
    // As for the networth.
    Nucleus(Option<&'static str>),
    // With the name of the profile, or None for the selected one.
    Networth(Option<&'static str>),
    // As for the networth.
    Museum(Option<&'static str>),
    // With the name of the profile, and a crop.
    Garden(Option<&'static str>, Option<&'static Crop>),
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
            PlayerCommand::Commissions => self.commissions_of(requester, player, cause, now),
            PlayerCommand::Nucleus(profile) => {
                self.nucleus_of(requester, player, profile, cause, now)
            }
            PlayerCommand::Networth(profile) => {
                self.networth_of(requester, player, profile, cause, now)
            }
            PlayerCommand::Garden(profile, crop) => {
                self.garden_of(requester, player, (profile, crop), cause, now)
            }
            PlayerCommand::Bingo => self.bingo_of(requester, player, cause, now),
            PlayerCommand::Museum(profile) => {
                self.museum_of(requester, player, profile, cause, now)
            }
        }
    }
}

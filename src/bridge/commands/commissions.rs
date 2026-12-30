use std::time::Instant;

use super::Definition;
use super::failed_reads::FailedReads;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::lookups::{Question, Read};
use crate::bridge::player_api::Achievements;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, CommandAnswer, Core, PlayerUuid, Requester};

pub const COMMISSIONS: Definition = Definition {
    // Hypixel counts the commissions of all the player's profiles together.
    takes_profile: false,
    ..lookup(
        "commissions",
        &["comms", "commission", "comm"],
        "Commissions",
        "Show how many mining commissions a player did",
        |core, invocation, now| {
            let command = PlayerCommand::Commissions;
            core.start_player_command(&COMMISSIONS, invocation, command, true, now)
        },
    )
};

#[derive(Default)]
pub(in crate::bridge) struct CommissionsCommands {
    asking: Asking<(Requester, ShownName)>,
    failed: FailedReads<PlayerUuid>,
}

impl Core {
    pub(super) fn commissions_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let question = Question::Achievements(uuid);
        // Another feature reads the same data, so a good answer can come after the failed one.
        if let Some(text) = self.commissions_commands.failed.get(&uuid, now)
            && self.lookups.kept(&question, now).is_none()
        {
            return self.lookup_failure(&COMMISSIONS, requester, text.into());
        }
        (self.commissions_commands.asking).push(uuid, (requester, name));
        self.ask_hypixel(question, cause, now)
    }

    pub(in crate::bridge) fn commissions_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Achievements>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if let Err(text) = read {
            self.commissions_commands.failed.insert(uuid, text, now);
        }
        let mut actions = Vec::new();
        for (requester, name) in self.commissions_commands.asking.collect(uuid) {
            actions.extend(match read {
                Ok(read) => {
                    let answer =
                        CommandAnswer::in_game(commissions_line(&name, read.found.commissions));
                    let at = self.old_read(read.at, now);
                    self.answer(requester, answer.read_at(at))
                }
                Err(text) => self.lookup_failure(&COMMISSIONS, requester, text.clone()),
            });
        }
        actions
    }
}

fn commissions_line(name: &ShownName, count: u64) -> String {
    let player = name.plain();
    if count == 0 {
        return format!("{player} has done no mining commissions.");
    }
    let commissions = noun(count, "mining commission", "mining commissions");
    format!(
        "{} has done {} {commissions}.",
        bold(player),
        bold(thousands(count))
    )
}

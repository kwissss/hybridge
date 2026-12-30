use std::collections::HashMap;
use std::time::Instant;

use super::Definition;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::seen::FAILURE_COUNTS;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::lookups::{Question, Read};
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, CommandAnswer, Core, PlayerUuid, Requester};

pub const COMMISSIONS: Definition = Definition {
    // Hypixel counts the commissions of all the player's profiles together.
    takes_profile: false,
    ..lookup(
        "commissions",
        &["comms"],
        "Commissions",
        "Show how many commissions a player did",
        |core, invocation, now| {
            let command = PlayerCommand::Commissions;
            core.start_player_command(&COMMISSIONS, invocation, command, true, now)
        },
    )
};

#[derive(Default)]
pub(in crate::bridge) struct CommissionsCommands {
    asking: Asking<(Requester, ShownName)>,
    // Any member can cause a read, and the lookups keep only a good answer.
    failures: HashMap<PlayerUuid, (Instant, String)>,
}

impl Core {
    pub(super) fn commissions_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let question = Question::Commissions(uuid);
        // Another feature reads the same data, so a good answer can come after the failed one.
        if let Some((at, text)) = self.commissions_commands.failures.get(&uuid)
            && now.duration_since(*at) < FAILURE_COUNTS
            && self.lookups.kept(&question, now).is_none()
        {
            return self.lookup_failure(&COMMISSIONS, requester, text.clone());
        }
        (self.commissions_commands.asking).push(uuid, (requester, name));
        self.ask_hypixel(question, cause, now)
    }

    pub(in crate::bridge) fn commissions_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<u64>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let failures = &mut self.commissions_commands.failures;
        failures.retain(|_, (at, _)| now.duration_since(*at) < FAILURE_COUNTS);
        if let Err(text) = read {
            failures.insert(uuid, (now, text.clone()));
        }
        let mut actions = Vec::new();
        for (requester, name) in self.commissions_commands.asking.collect(uuid) {
            actions.extend(match read {
                Ok(read) => {
                    let answer = CommandAnswer::in_game(commissions_line(&name, read.found));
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
        return format!("{player} has done no commissions.");
    }
    let commissions = noun(count, "commission", "commissions");
    format!(
        "{} has done {} {commissions}.",
        bold(player),
        bold(thousands(count))
    )
}

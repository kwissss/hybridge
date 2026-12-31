use std::time::Instant;

use super::Definition;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use crate::bridge::answer_style::noun;
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::data_ages::or_old;
use crate::bridge::directory::Player;
use crate::bridge::gains::{Count, Records};
use crate::bridge::lookup_answers::OtherCount;
use crate::bridge::player_api::{Achievements, achievements_of};
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, Core, PlayerUuid, Requester};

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
}

impl Core {
    pub(super) fn commissions_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        (self.lookup_commands.commissions.asking).push(uuid, (requester, name));
        self.ask_hypixel(Question::Achievements(uuid), cause, now)
    }

    pub(in crate::bridge) fn commissions_read(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Achievements>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, name) in self.lookup_commands.commissions.asking.collect(uuid) {
            actions.extend(match or_old(read) {
                Ok((found, time)) => {
                    let age = self.data_age(time, now);
                    let data = OtherCount {
                        player: uuid,
                        number: found.commissions,
                        records: Records::Player(uuid),
                        read_at: time.at,
                        age,
                    };
                    let earlier = |record: &str| achievements_of(record).ok()?.commissions;
                    let line = move |count| Ok(commissions_line(&name, count));
                    self.answer_other_count(requester, &COMMISSIONS, data, earlier, now, line)
                }
                Err(text) => self.lookup_failure(&COMMISSIONS, requester, text.into()),
            });
        }
        actions
    }
}

fn commissions_line(name: &ShownName, count: Count) -> String {
    let player = name.plain();
    if count.number == 0 {
        return format!("{player} has done no mining commissions.");
    }
    let commissions = noun(count.number, "mining commission", "mining commissions");
    format!("{} has done {} {commissions}.", bold(player), count.bold())
}

use std::time::Instant;

use serde_json::Value;

use super::Definition;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::data_ages::or_old;
use crate::bridge::directory::Player;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::player_api::Achievements;
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::{Action, Cause, Core, PlayerUuid, Requester};

pub const NUCLEUS: Definition = lookup(
    "nucleus",
    &["nuc"],
    "Crystal Nucleus",
    "Show a player's Crystal Nucleus runs and Mines of Divan treasures",
    |core, invocation, now| {
        let command = PlayerCommand::Nucleus(invocation.profile);
        core.start_player_command(&NUCLEUS, invocation, command, true, now)
    },
);

struct Ask {
    requester: Requester,
    player: Player,
    // Its name, or None for the selected one.
    profile: Option<&'static str>,
    cause: Cause,
}

#[derive(Default)]
pub(in crate::bridge) struct NucleusCommands {
    asking: Asking<Ask>,
}

impl Core {
    // The treasures come first, and then the profile, whose answer ends the command.
    pub(super) fn nucleus_of(
        &mut self,
        requester: Requester,
        player: Player,
        profile: Option<&'static str>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let uuid = player.uuid;
        let ask = Ask {
            requester,
            player,
            profile,
            cause: cause.clone(),
        };
        self.lookup_commands.nucleus.asking.push(uuid, ask);
        self.ask_hypixel(Question::Achievements(uuid), cause, now)
    }

    // Without the treasures, the answer still has the runs.
    pub(in crate::bridge) fn nucleus_read(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Achievements>,
        now: Instant,
    ) -> Vec<Action> {
        let read = or_old(read).ok();
        let treasures = read.map_or(0, |(found, _)| found.divan_treasures);
        let read_at = read.map(|(_, time)| time).filter(|_| treasures > 0);
        let mut actions = Vec::new();
        for ask in self.lookup_commands.nucleus.asking.collect(uuid) {
            let answer = move |profile: &MemberProfile, [runs]: [Count; 1]| {
                nucleus_answer(profile, runs, treasures)
            };
            let lookup = Lookup::with_gains(&NUCLEUS, nucleus_numbers, answer)
                .with_profile(ask.profile)
                .with_other_data_at(read_at);
            actions.extend(self.look_up(ask.requester, lookup, ask.player, ask.cause, now));
        }
        actions
    }
}

// Each run places all of these. Hypixel's own count of the runs stops at 50.
const CRYSTALS: [&str; 5] = [
    "jade_crystal",
    "amber_crystal",
    "amethyst_crystal",
    "sapphire_crystal",
    "topaz_crystal",
];

fn nucleus_numbers(member: &Value) -> [Option<u64>; 1] {
    let crystals = &member["mining_core"]["crystals"];
    let placed = CRYSTALS.map(|crystal| experience(&crystals[crystal]["total_placed"]));
    let runs = placed.into_iter().fold(u64::MAX, u64::min);
    [crystals.is_object().then_some(runs)]
}

fn nucleus_answer(profile: &MemberProfile, runs: Count, treasures: u64) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    if runs.number == 0 && treasures == 0 {
        return Ok(format!(
            "No Crystal Nucleus runs found for {player} ({name})."
        ));
    }
    let mut line = format!(
        "{} ({name}) {} Crystal Nucleus {}",
        bold(player),
        runs.bold(),
        noun(runs.number, "run", "runs")
    );
    if treasures > 0 {
        let treasures_noun = noun(treasures, "treasure", "treasures");
        line.push_str(&format!(
            ", {} Mines of Divan {treasures_noun} on all profiles",
            bold(thousands(treasures))
        ));
    }
    Ok(line)
}

use std::time::Instant;

use super::Definition;
use super::failed_reads::FailedReads;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use crate::bridge::answer_style::{self, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::lookups::{Question, Read};
use crate::bridge::player_api::Achievements;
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
    failed: FailedReads<PlayerUuid>,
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
        let question = Question::Achievements(uuid);
        let ask = Ask {
            requester,
            player,
            profile,
            cause: cause.clone(),
        };
        self.nucleus_commands.asking.push(uuid, ask);
        if self.nucleus_commands.failed.get(&uuid, now).is_some()
            && self.lookups.kept(&question, now).is_none()
        {
            return self.nucleus_profiles(uuid, None, now);
        }
        self.ask_hypixel(question, cause, now)
    }

    pub(in crate::bridge) fn nucleus_read(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Achievements>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if let Err(text) = read {
            self.nucleus_commands.failed.insert(uuid, text, now);
        }
        self.nucleus_profiles(uuid, read.as_ref().ok(), now)
    }

    // Without the treasures, the answer still has the runs.
    fn nucleus_profiles(
        &mut self,
        uuid: PlayerUuid,
        read: Option<&Read<Achievements>>,
        now: Instant,
    ) -> Vec<Action> {
        let treasures = read.map_or(0, |read| read.found.divan_treasures);
        let read_at = (treasures > 0).then(|| read.map(|read| read.at)).flatten();
        let mut actions = Vec::new();
        for ask in self.nucleus_commands.asking.collect(uuid) {
            let lookup = Lookup::line(&NUCLEUS, move |profile| nucleus_answer(profile, treasures))
                .with_profile(ask.profile)
                .with_other_read(read_at);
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

fn nucleus_answer(profile: &MemberProfile, treasures: u64) -> Answer {
    let (player, name) = (&profile.player, &profile.profile);
    let crystals = &profile.member["mining_core"]["crystals"];
    let placed = CRYSTALS.map(|crystal| experience(&crystals[crystal]["total_placed"]));
    let runs = placed.into_iter().fold(u64::MAX, u64::min);
    if runs == 0 && treasures == 0 {
        return Ok(format!(
            "No Crystal Nucleus runs found for {player} ({name})."
        ));
    }
    let noun = if runs == 1 { "run" } else { "runs" };
    let mut line = format!(
        "{} ({name}) {} Crystal Nucleus {noun}",
        bold(player),
        bold(thousands(runs))
    );
    if treasures > 0 {
        let treasures_noun = answer_style::noun(treasures, "treasure", "treasures");
        line.push_str(&format!(
            ", {} Mines of Divan {treasures_noun} on all profiles",
            bold(thousands(treasures))
        ));
    }
    Ok(line)
}

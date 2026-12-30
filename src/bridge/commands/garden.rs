use std::collections::HashMap;
use std::time::Instant;

use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::seen::FAILURE_COUNTS;
use super::skyblock::level_of;
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::fetches::unavailable;
use crate::bridge::lookup_answers::{asked_profile, failure, needed};
use crate::bridge::lookups::{Question, Read};
use crate::bridge::player_api::{ActiveProfiles, Garden};
use crate::bridge::{Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, ProfileId, Requester};

pub const GARDEN: Definition = lookup(
    "garden",
    &[],
    "Garden",
    "Show a player's Garden level and visitors",
    garden,
);

// The total XP for the levels 2 to 15, from the wiki page The Garden/Leveling Rewards.
const LEVEL_XP: [u64; 14] = [
    70, 140, 280, 520, 1_120, 2_620, 4_620, 7_120, 10_120, 20_120, 30_120, 40_120, 50_120, 60_120,
];
// The game stops at level 15. Each level above it costs as much as each of the last five.
const XP_ABOVE: u64 = 10_000;

// A command that waits for the profiles of the player.
struct ProfileAsk {
    requester: Requester,
    // As Mojang writes the name.
    player: String,
    // Its name, or None for the selected one.
    profile: Option<&'static str>,
    cause: Cause,
}

struct WaitsForGarden {
    uuid: PlayerUuid,
    id: ProfileId,
    requester: Requester,
    player: String,
    profile: String,
    // The time of the profiles.
    read_at: Instant,
}

#[derive(Default)]
pub(in crate::bridge) struct GardenCommands {
    asking: Asking<ProfileAsk>,
    waiting: Vec<WaitsForGarden>,
    // The last failed read of each Garden, with its text. Any member can cause a read, so it counts
    // for a while.
    failed: HashMap<ProfileId, (Instant, String)>,
}

fn garden(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let command = PlayerCommand::Garden(invocation.profile);
    core.start_player_command(&GARDEN, invocation, command, true, now)
}

fn level(experience: u64) -> u64 {
    let above = experience.saturating_sub(LEVEL_XP[LEVEL_XP.len() - 1]) / XP_ABOVE;
    1 + level_of(experience, &LEVEL_XP) as u64 + above
}

fn garden_answer(player: &str, profile: &str, garden: Option<&Garden>) -> String {
    let Some(garden) = garden else {
        return format!("{player} ({profile}) has no Garden.");
    };
    format!(
        "{} ({profile}) Garden level {}, {} {} served, {} of them unique.",
        bold(player),
        bold(thousands(level(garden.experience))),
        bold(thousands(garden.visitors)),
        noun(garden.visitors, "visitor", "visitors"),
        bold(thousands(garden.unique_visitors)),
    )
}

impl Core {
    pub(super) fn garden_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        profile: Option<&'static str>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let ask = ProfileAsk {
            requester,
            player: name.plain().to_string(),
            profile,
            cause: cause.clone(),
        };
        self.garden_commands.asking.push(uuid, ask);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(in crate::bridge) fn garden_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<ActiveProfiles>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for ask in self.garden_commands.asking.collect(uuid) {
            let read_at = read.as_ref().map_or(now, |read| read.at);
            let found = needed(read, &ask.player)
                .and_then(|active| asked_profile(active, &ask.player, ask.profile));
            actions.extend(match found {
                Ok(found) => match found.id {
                    Some(id) => {
                        self.garden_commands.waiting.push(WaitsForGarden {
                            uuid,
                            id,
                            requester: ask.requester,
                            player: ask.player,
                            profile: found.name.clone(),
                            read_at,
                        });
                        self.ask_garden(uuid, id, ask.cause, now)
                    }
                    None => {
                        let text = unavailable(&Fetch::Profiles(uuid));
                        self.lookup_failure(&GARDEN, ask.requester, text)
                    }
                },
                Err(text) => {
                    let at = self.old_read(read_at, now);
                    self.answer(ask.requester, failure(&GARDEN, text).read_at(at))
                }
            });
        }
        actions
    }

    fn ask_garden(
        &mut self,
        uuid: PlayerUuid,
        id: ProfileId,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        if let Some((at, text)) = self.garden_commands.failed.get(&id)
            && now.duration_since(*at) < FAILURE_COUNTS
        {
            let failed = Err(text.clone());
            return self.answer_garden(uuid, id, &failed, now);
        }
        self.ask_hypixel(Question::Garden(uuid, id), cause, now)
    }

    pub(in crate::bridge) fn garden_read(
        &mut self,
        uuid: PlayerUuid,
        id: ProfileId,
        read: Result<Read<Option<Garden>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        if let Err(text) = &read {
            let failed = &mut self.garden_commands.failed;
            failed.retain(|_, (at, _)| now.duration_since(*at) < FAILURE_COUNTS);
            failed.insert(id, (now, text.clone()));
        }
        self.answer_garden(uuid, id, &read, now)
    }

    fn answer_garden(
        &mut self,
        uuid: PlayerUuid,
        id: ProfileId,
        read: &Result<Read<Option<Garden>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let waiting: Vec<WaitsForGarden> = (self.garden_commands.waiting)
            .extract_if(.., |one| one.uuid == uuid && one.id == id)
            .collect();
        let mut actions = Vec::new();
        for one in waiting {
            actions.extend(match read {
                Ok(read) => {
                    let line = garden_answer(&one.player, &one.profile, read.found.as_ref());
                    let at = self.old_read(one.read_at.min(read.at), now);
                    self.answer(one.requester, CommandAnswer::in_game(line).read_at(at))
                }
                Err(text) => self.lookup_failure(&GARDEN, one.requester, text.clone()),
            });
        }
        actions
    }
}

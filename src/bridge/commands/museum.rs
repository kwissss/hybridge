use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use super::skyblock::{Answer, api_off, experience};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, shortened, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::fetches::unavailable;
use crate::bridge::lookup_answers::{asked_profile, failure, needed};
use crate::bridge::lookups::{Question, Read};
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::{Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, ProfileId, Requester};

pub const MUSEUM: Definition = lookup(
    "museum",
    &[],
    "Museum",
    "Show how many items a player donated to the museum, and their value",
    museum,
);

// Any member can cause a read, so a failed one stops the next one for this long.
const FAILED_PAUSE: Duration = Duration::from_secs(60);

// A command that waits for the profile.
struct ProfileAsk {
    requester: Requester,
    // As Mojang writes the name.
    player: String,
    // Its name, or None for the selected one.
    profile: Option<&'static str>,
    cause: Cause,
}

// A command that waits for the museum of the profile.
struct MuseumAsk {
    requester: Requester,
    player: String,
    profile: String,
    profile_id: ProfileId,
    read_at: Instant,
}

#[derive(Default)]
pub(in crate::bridge) struct Museums {
    profile_asks: Asking<ProfileAsk>,
    museum_asks: Asking<MuseumAsk>,
    // The networth reads the same museums, so the pause counts for both.
    failed: HashMap<ProfileId, Instant>,
}

impl Museums {
    pub(in crate::bridge) fn pauses(&self, profile: ProfileId, now: Instant) -> bool {
        (self.failed.get(&profile)).is_some_and(|at| now.duration_since(*at) < FAILED_PAUSE)
    }

    pub(in crate::bridge) fn read_failed(&mut self, profile: ProfileId, now: Instant) {
        (self.failed).retain(|_, at| now.duration_since(*at) < FAILED_PAUSE);
        self.failed.insert(profile, now);
    }
}

fn museum(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let command = PlayerCommand::Museum(invocation.profile);
    core.start_player_command(&MUSEUM, invocation, command, true, now)
}

fn museum_answer(player: &str, profile: &str, museum: Option<&Value>) -> Answer {
    let museum = museum.ok_or_else(|| api_off("Museum", player, profile))?;
    let items = museum["items"].as_object().map_or(0, |items| items.len()) as u64;
    if items == 0 {
        return Ok(format!(
            "{player} ({profile}) has donated no items to the museum."
        ));
    }
    Ok(format!(
        "{} ({profile}) donated {} {} to the museum, worth {}.",
        bold(player),
        bold(thousands(items)),
        noun(items, "item", "items"),
        bold(shortened(experience(&museum["value"]))),
    ))
}

impl Core {
    pub(super) fn museum_of(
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
        self.museums.profile_asks.push(uuid, ask);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(in crate::bridge) fn museum_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<ActiveProfiles>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let read_at = read.as_ref().map_or(now, |read| read.at);
        let mut actions = Vec::new();
        for ask in self.museums.profile_asks.collect(uuid) {
            let found = needed(read, &ask.player)
                .and_then(|active| asked_profile(active, &ask.player, ask.profile));
            let found = match found {
                Ok(found) => found,
                Err(text) => {
                    let answer = failure(&MUSEUM, text).read_at(self.old_read(read_at, now));
                    actions.extend(self.answer(ask.requester, answer));
                    continue;
                }
            };
            let readable = found.id.filter(|id| !self.museums.pauses(*id, now));
            let Some(profile_id) = readable else {
                let text = unavailable(&Fetch::Profiles(uuid));
                actions.extend(self.lookup_failure(&MUSEUM, ask.requester, text));
                continue;
            };
            let waiting = MuseumAsk {
                requester: ask.requester,
                player: ask.player,
                profile: found.name.clone(),
                profile_id,
                read_at,
            };
            self.museums.museum_asks.push(uuid, waiting);
            actions.extend(self.ask_hypixel(Question::Museum(uuid, profile_id), ask.cause, now));
        }
        actions
    }

    pub(in crate::bridge) fn museum_read(
        &mut self,
        uuid: PlayerUuid,
        profile: ProfileId,
        read: &Result<Read<Option<Value>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for ask in self.museums.museum_asks.collect(uuid) {
            if ask.profile_id != profile {
                self.museums.museum_asks.push(uuid, ask);
                continue;
            }
            let answer = match read {
                Ok(read) => {
                    let found = read.found.as_ref();
                    museum_answer(&ask.player, &ask.profile, found)
                        .map_or_else(|text| failure(&MUSEUM, text), CommandAnswer::in_game)
                        .read_at(self.old_read(ask.read_at.min(read.at), now))
                }
                Err(text) => failure(&MUSEUM, text.clone()),
            };
            actions.extend(self.answer(ask.requester, answer));
        }
        actions
    }
}

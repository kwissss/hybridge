use std::time::Instant;

use serde_json::Value;

use super::failed_reads::FailedReads;
use super::player_commands::PlayerCommand;
use super::profile_asks::{FoundProfile, ProfileAsk};
use super::profile_lookups::lookup;
use super::skyblock::{Answer, api_off, experience};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, shortened, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::fetches::unavailable;
use crate::bridge::lookup_answers::failure;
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

#[derive(Default)]
pub(in crate::bridge) struct Museums {
    profile_asks: Asking<ProfileAsk>,
    museum_asks: Asking<FoundProfile>,
    // The networth reads the same museums, so the pause counts for both.
    failed: FailedReads<ProfileId>,
}

impl Museums {
    pub(in crate::bridge) fn pauses(&self, profile: ProfileId, now: Instant) -> bool {
        self.failed.get(&profile, now).is_some()
    }

    pub(in crate::bridge) fn read_failed(&mut self, profile: ProfileId, text: &str, now: Instant) {
        self.failed.insert(profile, text, now);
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
        let ask = ProfileAsk::new(requester, &name, profile, cause.clone());
        self.museums.profile_asks.push(uuid, ask);
        self.ask_hypixel(Question::Profile(uuid), cause, now)
    }

    pub(in crate::bridge) fn museum_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<ActiveProfiles>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for ask in self.museums.profile_asks.collect(uuid) {
            let (found, cause) = match self.found_profile(&MUSEUM, uuid, ask, read, now) {
                Ok(found) => found,
                Err(answer) => {
                    actions.extend(answer);
                    continue;
                }
            };
            let id = found.id;
            if self.museums.pauses(id, now) {
                let text = unavailable(&Fetch::Museum(id));
                actions.extend(self.lookup_failure(&MUSEUM, found.requester, text));
                continue;
            }
            self.museums.museum_asks.push(uuid, found);
            actions.extend(self.ask_hypixel(Question::Museum(uuid, id), cause, now));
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
        let asks = (self.museums.museum_asks).collect_if(uuid, |ask| ask.id == profile);
        for ask in asks {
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

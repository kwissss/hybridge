use std::time::Instant;

use serde_json::Value;

use super::player_commands::PlayerCommand;
use super::profile_asks::{FoundProfile, ProfileAsk};
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, shortened, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::data_ages::or_old;
use crate::bridge::directory::Player;
use crate::bridge::lookup_answers::failure;
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::{Action, Cause, CommandAnswer, Core, PlayerUuid, ProfileId, Requester};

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
}

fn museum(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let command = PlayerCommand::Museum(invocation.profile);
    core.start_player_command(&MUSEUM, invocation, command, true, now)
}

fn museum_answer(player: &str, profile: &str, museum: Option<&Value>) -> Answer {
    let museum = museum.ok_or_else(|| {
        format!("No museum found for {player} ({profile}). They never used it, or its API is off.")
    })?;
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
        read: &PlayerRead<Option<ActiveProfiles>>,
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
            self.museums.museum_asks.push(uuid, found);
            actions.extend(self.ask_hypixel(Question::Museum(uuid, id), cause, now));
        }
        actions
    }

    pub(in crate::bridge) fn museum_read(
        &mut self,
        uuid: PlayerUuid,
        profile: ProfileId,
        read: &PlayerRead<Option<Value>>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let asks = (self.museums.museum_asks).collect_if(uuid, |ask| ask.id == profile);
        for ask in asks {
            let answer = match or_old(read) {
                Ok((found, time)) => museum_answer(&ask.player, &ask.profile, found.as_ref())
                    .map_or_else(|text| failure(&MUSEUM, text), CommandAnswer::in_game)
                    .read_at(self.data_age(ask.read_at.older(time), now)),
                Err(text) => failure(&MUSEUM, text.into()),
            };
            actions.extend(self.answer(ask.requester, answer));
        }
        actions
    }
}

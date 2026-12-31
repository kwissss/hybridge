use std::time::Instant;

use serde_json::Value;

use super::player_commands::PlayerCommand;
use super::profile_asks::{FoundProfile, ProfileAsk};
use super::profile_lookups::lookup;
use super::skyblock::{Answer, experience};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{noun, shortened};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::data_ages::or_old;
use crate::bridge::directory::Player;
use crate::bridge::gains::{Count, NumbersNow, Records};
use crate::bridge::player_api::{ActiveProfiles, museums_of};
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::{Action, Cause, Core, PlayerUuid, ProfileId, Requester};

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

fn donated_items(museum: &Value) -> Option<u64> {
    (museum["items"].as_object()).map(|items| items.len() as u64)
}

// The value is None without a museum.
fn museum_answer(player: &str, profile: &str, value: Option<u64>, items: Count) -> Answer {
    let value = value.ok_or_else(|| {
        format!("No museum found for {player} ({profile}). They never used it, or its API is off.")
    })?;
    if items.number == 0 {
        return Ok(format!(
            "{player} ({profile}) has donated no items to the museum."
        ));
    }
    Ok(format!(
        "{} ({profile}) donated {} {} to the museum, worth {}.",
        bold(player),
        items.bold(),
        noun(items.number, "item", "items"),
        bold(shortened(value)),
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
            let (found, time) = match or_old(read) {
                Ok(read) => read,
                Err(text) => {
                    actions.extend(self.lookup_failure(&MUSEUM, ask.requester, text.into()));
                    continue;
                }
            };
            let age = self.data_age(ask.read_at.older(time), now);
            let shown = NumbersNow {
                player: uuid,
                numbers: vec![found.as_ref().and_then(donated_items)],
                falls: false,
                records: Some(Records::Museum(profile)),
                read_at: time.at,
            };
            let earlier = move |record: &str| {
                let museums = museums_of(record)?;
                Some(vec![donated_items(museums.get(uuid.as_str())?)])
            };
            let value = (found.as_ref()).map(|museum| experience(&museum["value"]));
            actions.extend(
                self.with_earlier(shown, earlier, now, move |core, counts, _| {
                    core.answer_line_with_gains(ask.requester, &MUSEUM, age, counts, |counts| {
                        museum_answer(&ask.player, &ask.profile, value, counts[0])
                    })
                }),
            );
        }
        actions
    }
}

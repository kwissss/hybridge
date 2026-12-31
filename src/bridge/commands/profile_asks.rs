use std::time::Instant;

use super::Definition;
use crate::bridge::fetches::unavailable;
use crate::bridge::lookup_answers::{asked_profile, failure, needed};
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::questions::Read;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, Core, Fetch, PlayerUuid, ProfileId, Requester};

// A command that waits for the player's profiles, because its own request needs the ID of one.
pub(super) struct ProfileAsk {
    requester: Requester,
    // As Mojang writes the name.
    player: String,
    // Its name, or None for the selected one.
    profile: Option<&'static str>,
    cause: Cause,
}

// The same command, which now waits for the data of the profile.
pub(super) struct FoundProfile {
    pub requester: Requester,
    pub player: String,
    pub profile: String,
    pub id: ProfileId,
    // The time of the profiles.
    pub read_at: Instant,
}

impl ProfileAsk {
    pub fn new(
        requester: Requester,
        name: &ShownName,
        profile: Option<&'static str>,
        cause: Cause,
    ) -> Self {
        Self {
            requester,
            player: name.plain().to_string(),
            profile,
            cause,
        }
    }
}

impl Core {
    // The profile with the cause of the next request, or the answer that says why there is none.
    pub(super) fn found_profile(
        &mut self,
        command: &'static Definition,
        uuid: PlayerUuid,
        ask: ProfileAsk,
        read: &Result<Read<Option<ActiveProfiles>>, String>,
        now: Instant,
    ) -> Result<(FoundProfile, Cause), Vec<Action>> {
        let read_at = read.as_ref().map_or(now, |read| read.at);
        let found = needed(read, &ask.player)
            .and_then(|active| asked_profile(active, &ask.player, ask.profile));
        let found = match found {
            Ok(found) => found,
            Err(text) => {
                let answer = failure(command, text).read_at(self.old_read(read_at, now));
                return Err(self.answer(ask.requester, answer));
            }
        };
        let Some(id) = found.id else {
            let text = unavailable(&Fetch::Profiles(uuid));
            return Err(self.lookup_failure(command, ask.requester, text));
        };
        let found = FoundProfile {
            requester: ask.requester,
            player: ask.player,
            profile: found.name.clone(),
            id,
            read_at,
        };
        Ok((found, ask.cause))
    }
}

// The lookups whose line counts something that the player's profiles do not have, such as the
// items in the museum.
use std::sync::Arc;
use std::time::Instant;

use serde_json::Value;

use super::asking::Asking;
use super::commands::Definition;
use super::commands::skyblock::Answer;
use super::data_ages::{DataTime, or_old};
use super::directory::Player;
use super::gains::{Count, NumbersNow, Records};
use super::player_api::{Achievements, Garden, achievements_of, garden_of, museums_of};
use super::questions::{PlayerRead, Question};
use super::{Action, Cause, Core, PlayerUuid, ProfileId, Requester};

type NumberOf<T> = dyn Fn(&T) -> Option<u64> + Send + Sync;
type LineOf = dyn Fn(Count) -> Answer + Send;
type LineFrom<T> = dyn FnOnce(&T) -> Box<LineOf> + Send;

pub(super) struct OtherCount<T> {
    // One reader takes the number from the answer and from the records, so both count alike.
    number: Arc<NumberOf<T>>,
    // Takes what the line shows beside the number, because the line waits for the gain and the data
    // does not. A museum is too large for a copy.
    line: Box<LineFrom<T>>,
}

impl<T> OtherCount<T> {
    pub fn new<L: Fn(Count) -> Answer + Send + 'static>(
        number: impl Fn(&T) -> Option<u64> + Send + Sync + 'static,
        line: impl FnOnce(&T) -> L + Send + 'static,
    ) -> Self {
        Self {
            number: Arc::new(number),
            line: Box::new(|found| Box::new(line(found))),
        }
    }
}

// Of data that Hypixel gives by the ID of a profile. None for a profile without it.
pub(super) enum ProfileCount {
    Museum(OtherCount<Option<Value>>),
    Garden(OtherCount<Option<Garden>>),
}

// Of what Hypixel counts for a player over all their profiles.
pub(super) struct AchievementCount {
    pub definition: &'static Definition,
    // It gets the name of the player.
    pub count: Box<dyn FnOnce(String) -> OtherCount<Achievements> + Send>,
}

// The profile whose data a lookup asks for, and when Hypixel gave the profiles.
#[derive(Clone, Copy)]
pub(super) struct AskedProfile {
    pub player: PlayerUuid,
    pub id: ProfileId,
    pub read_at: DataTime,
}

struct WaitingCount<T> {
    requester: Requester,
    definition: &'static Definition,
    // None for data of all the player's profiles together.
    profile: Option<AskedProfile>,
    count: OtherCount<T>,
}

impl<T> WaitingCount<T> {
    fn is_of(&self, id: ProfileId) -> bool {
        self.profile.is_some_and(|profile| profile.id == id)
    }
}

#[derive(Default)]
pub(super) struct OtherCounts {
    museums: Asking<WaitingCount<Option<Value>>>,
    gardens: Asking<WaitingCount<Option<Garden>>>,
    achievements: Asking<WaitingCount<Achievements>>,
}

impl Core {
    pub(super) fn ask_profile_count(
        &mut self,
        requester: Requester,
        definition: &'static Definition,
        profile: AskedProfile,
        count: ProfileCount,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let AskedProfile { player, id, .. } = profile;
        let waits = &mut self.lookup_commands.other_counts;
        let profile = Some(profile);
        let question = match count {
            ProfileCount::Museum(count) => {
                let waiting = WaitingCount {
                    requester,
                    definition,
                    profile,
                    count,
                };
                waits.museums.push(player, waiting);
                Question::Museum(player, id)
            }
            ProfileCount::Garden(count) => {
                let waiting = WaitingCount {
                    requester,
                    definition,
                    profile,
                    count,
                };
                waits.gardens.push(player, waiting);
                Question::Garden(player, id)
            }
        };
        self.ask_hypixel(question, cause, now)
    }

    pub(super) fn ask_achievement_count(
        &mut self,
        requester: Requester,
        AchievementCount { definition, count }: AchievementCount,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let waiting = WaitingCount {
            requester,
            definition,
            profile: None,
            count: count(name.plain().to_string()),
        };
        (self.lookup_commands.other_counts.achievements).push(uuid, waiting);
        self.ask_hypixel(Question::Achievements(uuid), cause, now)
    }

    pub(super) fn museum_read(
        &mut self,
        uuid: PlayerUuid,
        id: ProfileId,
        read: &PlayerRead<Option<Value>>,
        now: Instant,
    ) -> Vec<Action> {
        let museums = &mut self.lookup_commands.other_counts.museums;
        let waiting = museums.collect_if(uuid, |one| one.is_of(id));
        let museum = move |record: &str| Some(museums_of(record)?.remove(uuid.as_str()));
        self.answer_counts(waiting, uuid, read, Records::Museum(id), museum, now)
    }

    pub(super) fn garden_read(
        &mut self,
        uuid: PlayerUuid,
        id: ProfileId,
        read: &PlayerRead<Option<Garden>>,
        now: Instant,
    ) -> Vec<Action> {
        let gardens = &mut self.lookup_commands.other_counts.gardens;
        let waiting = gardens.collect_if(uuid, |one| one.is_of(id));
        let garden = |record: &str| garden_of(record).ok();
        self.answer_counts(waiting, uuid, read, Records::Garden(id), garden, now)
    }

    pub(super) fn achievement_counts_read(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Achievements>,
        now: Instant,
    ) -> Vec<Action> {
        let waiting = (self.lookup_commands.other_counts.achievements).collect(uuid);
        let achievements = |record: &str| achievements_of(record).ok();
        self.answer_counts(
            waiting,
            uuid,
            read,
            Records::Player(uuid),
            achievements,
            now,
        )
    }

    fn answer_counts<T: 'static>(
        &mut self,
        waiting: Vec<WaitingCount<T>>,
        player: PlayerUuid,
        read: &PlayerRead<T>,
        records: Records,
        of_record: impl Fn(&str) -> Option<T> + Copy + Send + Sync + 'static,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for one in waiting {
            let WaitingCount {
                requester,
                definition,
                profile,
                count: OtherCount { number, line },
            } = one;
            let (found, time) = match or_old(read) {
                Ok(read) => read,
                Err(text) => {
                    actions.extend(self.lookup_failure(definition, requester, text.into()));
                    continue;
                }
            };
            let age = self.data_age(time.with(profile.map(|profile| profile.read_at)), now);
            let shown = NumbersNow {
                player,
                numbers: vec![number(found)],
                falls: false,
                records: Some(records),
                read_at: time.at,
            };
            let earlier = move |record: &str| Some(vec![number(&of_record(record)?)]);
            let line = line(found);
            actions.extend(
                self.with_earlier(shown, earlier, now, move |core, counts, _| {
                    core.answer_line_with_gains(
                        requester,
                        definition,
                        age,
                        counts,
                        None,
                        |[count]| line(count),
                    )
                }),
            );
        }
        actions
    }
}

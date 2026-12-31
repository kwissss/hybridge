// While a limit of Hypixel or Mojang holds requests back for long, the people who wait for them get
// a failure at once, and everything else waits until the limit ends.
use std::time::{Duration, Instant};

use super::answer_style::duration;
use super::directory::{Announcement, Missing};
use super::fetches::Fetch;
use super::hypixel_answers::Told;
use super::questions::Question;
use super::{Action, Core, PlayerUuid};

pub(super) fn limited(source: &str, rest: Duration) -> String {
    let seconds = rest.as_secs() + u64::from(rest.subsec_nanos() > 0);
    let wait = duration(Duration::from_secs(seconds));
    format!("{source} limits the bridge right now. Try again in {wait}.")
}

impl Core {
    // Whether a long limit holds back a new request for the question.
    pub(super) fn is_limited(&self, question: &Question, now: Instant) -> bool {
        (self.key_for(question)).is_some_and(|key| self.fetches.long_pause(key, now).is_some())
    }

    // An answer can ask for the next thing, which the limit holds back too.
    pub(super) fn answer_during_limits(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Some((fetch, rest)) =
            (self.fetches.held_back(now).into_iter()).find(|(fetch, _)| self.a_person_needs(fetch))
        {
            actions.extend(match fetch {
                Fetch::UuidOfName(name) => self.name_limited(name, rest, now),
                Fetch::NameOfUuid(uuid) => self.uuid_limited(uuid, rest, now),
                fetch => self.hypixel_limited(&fetch, rest, now),
            });
        }
        actions
    }

    fn a_person_needs(&self, fetch: &Fetch) -> bool {
        match fetch {
            Fetch::UuidOfName(name) => self.a_person_waits_for(name),
            Fetch::NameOfUuid(uuid) => {
                self.moderation
                    .naming
                    .iter()
                    .any(|(asked, _)| asked == uuid)
                    || self.guild_waits_for_name(*uuid)
            }
            fetch => self.lookups.a_person_waits(fetch),
        }
    }

    fn name_limited(&mut self, name: String, rest: Duration, now: Instant) -> Vec<Action> {
        let somebody_waits = self.a_line_waits_for(&name);
        let missing = Missing::Limited(rest);
        self.fetches
            .people_left(&Fetch::UuidOfName(name.clone()), somebody_waits);
        let mut actions = self.mojang_named(&name, &Err(missing), now);
        let answer = Err(missing);
        actions.extend(self.announce_to_people(&Announcement { name, answer }, now));
        actions
    }

    // Everything else that asks for the name of a UUID does so in the background.
    fn uuid_limited(&mut self, uuid: PlayerUuid, rest: Duration, now: Instant) -> Vec<Action> {
        self.fetches.people_left(&Fetch::NameOfUuid(uuid), false);
        let mut actions = self.guild_master_limited(uuid, now);
        actions.extend(self.mojang_named_uuid(uuid, Some(Missing::Limited(rest)), now));
        actions
    }

    fn hypixel_limited(&mut self, fetch: &Fetch, rest: Duration, now: Instant) -> Vec<Action> {
        let text = limited("Hypixel", rest);
        let answers = self.lookups.answer_people(fetch, &text, now);
        let somebody_waits = self.lookups.waited_for(fetch);
        self.fetches.people_left(fetch, somebody_waits);
        if matches!(fetch, Fetch::Guild(_)) && !self.fetches.already_asked(fetch) {
            self.guild_data.read_dropped();
        }
        (answers.into_iter())
            .flat_map(|answer| self.hypixel_answered(answer, Told::People, now))
            .collect()
    }
}

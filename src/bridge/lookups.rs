use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::failed_reads::FailedReads;
use super::fetches::{Fetch, Fetched, unavailable};
use super::guild_api::guild_of;
use super::hypixel_keys::KeyState;
use super::kept_answers::KeptAnswers;
use super::outside_refusals::OutsideRefusals;
use super::questions::{Answer, Question};
use super::{ByKey, Cause, HypixelKey};

// Hypixel's API policy recommends to cache the data about a player for at least a few hours, and
// data in general for a reasonable time that depends on its nature. The bridge never reads a player
// on a schedule, so an answer counts for an hour, and a new level or another profile still shows soon.
pub const PLAYER_TTL: Duration = Duration::from_secs(3600);

// Hypixel's API policy asks for one read of the guild for each sync of the roles, and names no time.
// Within an hour, all questions about the guild share one read, however often members ask, and a new
// join date or a new rank still shows on the same day.
pub(super) const GUILD_TTL: Duration = Duration::from_secs(3600);

// The causes that Hypixel gives with a 403.
const INVALID_KEY: &str = "Invalid API key";
pub(super) const OUTSIDE_GUILD: &str = "Target is outside this key's guild";

pub(super) const ONLY_MEMBERS: &str = "The bridge's Guild key reads only guild members. The person who hosts the bridge can set an API key too.";

pub(super) enum Outcome {
    // For the fetch queue, which sends it once Hypixel's rate policy lets it go.
    Fetch(KeyedFetch),
    Answer(Box<Answer>),
    // A new answer about a player that somebody asked for, with its body.
    PlayerRead(Fetch, String),
    Alert(String),
    // Hypixel refused the fetch with the Guild key for this reason, but not the key itself.
    Refused(Fetch, String),
    // The Guild key does not read the player of this question.
    Outside(Question, Cause),
}

// A fetch that carries a key. Only this module makes one, after it kept the cause of the fetch, so a
// feature cannot send such a fetch without a cause.
pub(super) struct KeyedFetch {
    fetch: Fetch,
    key: HypixelKey,
}

impl KeyedFetch {
    pub fn into_parts(self) -> (Fetch, HypixelKey) {
        (self.fetch, self.key)
    }
}

#[derive(Default)]
pub struct Lookups {
    pub keys: ByKey<KeyState>,
    // The Guild key does not read the guild of the bridge account. Not a KeyState, because a good
    // answer about a player sets that to Working.
    pub guild_key_elsewhere: bool,
    cache: KeptAnswers,
    // Only the reads for a question that pauses.
    failed_reads: FailedReads,
    pub(super) outside_refusals: OutsideRefusals,
    // The fetches that wait for their answer.
    waiting: HashMap<Fetch, OpenFetch>,
}

struct OpenFetch {
    // The questions that the fetch answers, each with what asked it. A key check answers none.
    asked: Vec<(Question, Cause)>,
    // It stays through each try of the fetch.
    cause: Cause,
}

impl OpenFetch {
    // The same question of several people once, because its answer goes to all of them.
    fn questions(&self) -> Vec<Question> {
        questions_in(&self.asked)
    }
}

fn questions_in(asked: &[(Question, Cause)]) -> Vec<Question> {
    let mut questions: Vec<Question> = Vec::new();
    for (question, _) in asked {
        if !questions.contains(question) {
            questions.push(question.clone());
        }
    }
    questions
}

impl Lookups {
    // The key is None when none of those that are set reads the player. A kept answer and a fetch
    // that is on its way count whatever their key is.
    pub fn ask(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Outcome> {
        let fetch = question.fetch();
        // Without a key, a later try fails too, so the answer names the missing key.
        if key.is_some()
            && question.pauses()
            && !self.waiting.contains_key(&fetch)
            && self.failed_reads.counts(&fetch, now)
        {
            return self.failed(&[question], &unavailable(&fetch), now);
        }
        self.ask_despite_failure(question, key, cause, now)
    }

    // Sends a request also within the minute after a failed read.
    pub fn ask_despite_failure(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Outcome> {
        if let Some(kept) = self.kept(&question, now) {
            return vec![answered(kept)];
        }
        self.request(question, key, cause, now)
    }

    // Sends a request, unless the key pauses. A kept answer counts until a good read replaces it.
    pub fn ask_again(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Outcome> {
        if key.is_none() {
            return self.ask_despite_failure(question, key, cause, now);
        }
        self.request(question, key, cause, now)
    }

    fn kept(&self, question: &Question, now: Instant) -> Option<Answer> {
        // The kept answer of a Discord name holds a logout too, but the player can have logged out
        // again since.
        if matches!(question, Question::LastLogout(_)) {
            return None;
        }
        let fetch = question.fetch();
        let (body, at) = self.cache.get(&fetch, now)?;
        let text = unavailable(&fetch);
        Some((question.clone()).answer(Some((&body, at)), || None, &text))
    }

    // The kept answers that still count, and a failure with the text for the other questions, which
    // holds the old answer where one may stand in.
    fn failed(&self, questions: &[Question], text: &str, now: Instant) -> Vec<Outcome> {
        (questions.iter())
            .map(|asked| {
                let old = || self.cache.old(&asked.fetch(), now);
                let failed = || asked.clone().answer(None, old, text);
                answered(self.kept(asked, now).unwrap_or_else(failed))
            })
            .collect()
    }

    fn read_failed(&mut self, fetch: Fetch, questions: &[Question], now: Instant) -> Vec<Outcome> {
        let text = unavailable(&fetch);
        self.pause(fetch, questions, now);
        self.failed(questions, &text, now)
    }

    fn pause(&mut self, fetch: Fetch, questions: &[Question], now: Instant) {
        if questions.iter().any(Question::pauses) {
            self.failed_reads.insert(fetch, now);
        }
    }

    fn request(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        cause: Cause,
        now: Instant,
    ) -> Vec<Outcome> {
        let fetch = question.fetch();
        let waits = self.waiting.contains_key(&fetch);
        let key = match key {
            Some(key) if !waits && self.keys.of(key).paused(now) => {
                return self.failed(&[question], &key.rejected_text(), now);
            }
            Some(key) => key,
            None if waits => HypixelKey::Guild,
            // Old data would look as if a later question could get new data.
            None => return vec![answered(question.answer(None, || None, ONLY_MEMBERS))],
        };
        let asked = (question, cause.clone());
        let waiting = &mut self.wait_for(fetch.clone(), cause).asked;
        if !waiting.contains(&asked) {
            waiting.push(asked);
        }
        vec![Outcome::Fetch(KeyedFetch { fetch, key })]
    }

    // The first person who asks stays the cause, also of a fetch that began without a person.
    fn wait_for(&mut self, fetch: Fetch, cause: Cause) -> &mut OpenFetch {
        let waiting = self.waiting.entry(fetch).or_insert_with(|| OpenFetch {
            asked: Vec::new(),
            cause: cause.clone(),
        });
        if waiting.cause.asked_by().is_none() {
            waiting.cause = cause;
        }
        waiting
    }

    // What asked for a fetch that waits for its answer.
    pub fn cause_of(&self, fetch: &Fetch) -> Option<&Cause> {
        self.waiting.get(fetch).map(|waiting| &waiting.cause)
    }

    // A check while one waits for its answer sends no second one.
    pub fn check_key(&mut self, key: HypixelKey, cause: Cause) -> Vec<Outcome> {
        let waits = self.checks_key(key);
        self.wait_for(key.check(), cause);
        if waits {
            return vec![];
        }
        let fetch = key.check();
        vec![Outcome::Fetch(KeyedFetch { fetch, key })]
    }

    pub fn checks_key(&self, key: HypixelKey) -> bool {
        self.waiting.contains_key(&key.check())
    }

    // The key is the one that the request carried.
    pub fn fetched(&mut self, fetched: Fetched, key: HypixelKey, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let waiting = self.waiting.remove(&fetch);
        let questions = (waiting.as_ref()).map_or(Vec::new(), OpenFetch::questions);
        let response = match result {
            Ok(response) => response,
            Err(_) => return self.read_failed(fetch, &questions, now),
        };
        match response.status {
            _ if response.answers(&fetch) => {
                let asked_by = waiting.and_then(|waiting| waiting.cause.asked_by());
                let read = (asked_by.is_some() && fetch.reads_player_data()).then(|| fetch.clone());
                *self.keys.of_mut(key) = KeyState::Working;
                if self.guild_key_elsewhere
                    && key == HypixelKey::Guild
                    && matches!(fetch, Fetch::Guild(_))
                    && matches!(guild_of(&response.body), Ok(Some(_)))
                {
                    self.guild_key_elsewhere = false;
                }
                self.cache.drop_expired(now);
                // Two members of a co-op can ask for the same museum, which is kept once.
                let ttl = (questions.iter()).find_map(|asked| asked.counts_for(&response.body));
                let text = unavailable(&fetch);
                // Before the new body replaces the old one.
                let mut outcomes: Vec<Outcome> = (questions.iter())
                    .map(|asked| {
                        let kept = (ttl.is_none()).then(|| self.kept(asked, now)).flatten();
                        let new = Some((response.body.as_str(), now));
                        let old = || self.cache.old(&fetch, now);
                        answered(kept.unwrap_or_else(|| asked.clone().answer(new, old, &text)))
                    })
                    .collect();
                match ttl {
                    Some(ttl) => self.cache.keep(fetch, &response.body, now, ttl),
                    None => self.pause(fetch, &questions, now),
                }
                // Ahead of the answers, so the history gets the read before anything that they cause.
                if let Some(fetch) = read {
                    outcomes.insert(0, Outcome::PlayerRead(fetch, response.body));
                }
                outcomes
            }
            403 => {
                let reason = refusal_reason(&response.body);
                if key == HypixelKey::Guild && reason != INVALID_KEY {
                    self.keys.guild = KeyState::Working;
                    if reason == OUTSIDE_GUILD
                        && !matches!(fetch, Fetch::Guild(_) | Fetch::GuildKeyCheck)
                    {
                        for player in questions.iter().filter_map(Question::player) {
                            self.outside_refusals.insert(player, now);
                        }
                        return (waiting.into_iter())
                            .flat_map(|waiting| waiting.asked)
                            .map(|(asked, cause)| Outcome::Outside(asked, cause))
                            .collect();
                    }
                    let mut outcomes = vec![Outcome::Refused(fetch.clone(), reason)];
                    outcomes.extend(self.read_failed(fetch, &questions, now));
                    return outcomes;
                }
                // One alert for each time the key stops working, not one for each lookup.
                let state = self.keys.of_mut(key);
                let mut outcomes = Vec::new();
                if !matches!(state, KeyState::Rejected { .. }) {
                    outcomes.push(Outcome::Alert(format!(
                        "The Hypixel API refuses the {}, so lookups fail. Hypixel says: {reason}",
                        key.label()
                    )));
                }
                *state = KeyState::rejected(now);
                outcomes.extend(self.failed(&questions, &key.rejected_text(), now));
                outcomes
            }
            _ => self.read_failed(fetch, &questions, now),
        }
    }

    pub fn is_asking(&self, question: &Question) -> bool {
        (self.waiting.get(&question.fetch()))
            .is_some_and(|waiting| waiting.asked.iter().any(|(asked, _)| asked == question))
    }

    pub fn a_person_waits(&self, fetch: &Fetch) -> bool {
        (self.waiting.get(fetch)).is_some_and(|waiting| {
            waiting
                .asked
                .iter()
                .any(|(_, cause)| cause.answers_a_person())
        })
    }

    // A limit holds the fetch back, so the people behind it get a failure with the text, and the
    // other questions wait on. It is no failed read, so it pauses nothing. A kept answer did not
    // help whoever waits here, so only an old one stands in.
    pub fn answer_people(&mut self, fetch: &Fetch, text: &str, now: Instant) -> Vec<Answer> {
        let Some(waiting) = self.waiting.get_mut(fetch) else {
            return vec![];
        };
        let people: Vec<_> = (waiting.asked)
            .extract_if(.., |(_, cause)| cause.answers_a_person())
            .collect();
        let causes = || waiting.asked.iter().map(|(_, cause)| cause);
        match causes()
            .find(|cause| cause.asked_by().is_some())
            .or(causes().next())
        {
            Some(cause) => waiting.cause = cause.clone(),
            None => {
                self.waiting.remove(fetch);
            }
        }
        (questions_in(&people).into_iter())
            .map(|asked| asked.answer(None, || self.cache.old(fetch, now), text))
            .collect()
    }

    // The role sync asks in the background, so a read that only it needs counts as one that nobody
    // waits for.
    pub fn waited_for(&self, fetch: &Fetch) -> bool {
        (self.waiting.get(fetch)).is_some_and(|waiting| {
            waiting
                .asked
                .iter()
                .any(|(_, cause)| *cause != Cause::RoleSync)
        })
    }

    // The next question about the guild sends a request.
    pub fn forget_guild(&mut self) {
        self.cache.forget_guild();
    }
}

fn answered(answer: Answer) -> Outcome {
    Outcome::Answer(Box::new(answer))
}

fn refusal_reason(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::failed_reads::FailedReads;
use super::fetches::{Fetch, Fetched, unavailable};
use super::guild_api::{NamedGuild, PlayerGuild, guild_of, named_guild_of, player_guild_of};
use super::guild_data::GuildRead;
use super::hypixel_keys::KeyState;
use super::kept_answers::KeptAnswers;
use super::online_status::{LastLogout, Session};
use super::player_api::{
    Achievements, ActiveProfiles, Garden, Profiles, achievements_of, discord_name_of, garden_of,
    museums_of, profiles_of,
};
use super::{ByKey, Cause, HypixelKey, PlayerUuid, ProfileId};

// Hypixel's API policy recommends to cache the data about a player for at least a few hours, and
// data in general for a reasonable time that depends on its nature. The bridge never reads a player
// on a schedule, so it keeps the data for an hour, and a new level or another profile still shows
// soon.
pub(super) const PLAYER_TTL: Duration = Duration::from_secs(3600);

// Hypixel's API policy asks for one read of the guild for each sync of the roles, and names no time.
// Within an hour, all questions about the guild share one read, however often members ask, and a new
// join date or a new rank still shows on the same day.
pub(super) const GUILD_TTL: Duration = Duration::from_secs(3600);

// The causes that Hypixel gives with a 403.
const INVALID_KEY: &str = "Invalid API key";
pub(super) const OUTSIDE_GUILD: &str = "Target is outside this key's guild";

pub(super) const ONLY_MEMBERS: &str =
    "The bridge's Guild key reads only guild members. Ask an admin to set an API key too.";

// What a feature asks the Hypixel API about a player.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Question {
    // The player's SkyBlock profiles.
    Profile(PlayerUuid),
    // The Discord username that the player's Hypixel profile names.
    DiscordName(PlayerUuid),
    // The guild of the bridge account, with its UUID.
    Guild(PlayerUuid),
    // The guild of any player. The answer changes nothing that the bridge knows of its own guild.
    GuildOf(PlayerUuid),
    // Any guild, by the name that a member typed.
    GuildByName(String),
    // Whether the player is online, and where.
    Session(PlayerUuid),
    LastLogout(PlayerUuid),
    // What Hypixel counts for the player over all profiles.
    Achievements(PlayerUuid),
    // What the player donated to the museum of the SkyBlock profile.
    Museum(PlayerUuid, ProfileId),
    // The Garden of the SkyBlock profile, which a co-op shares.
    Garden(PlayerUuid, ProfileId),
}

// What the API said about a player.
#[derive(Clone)]
pub(super) struct Read<T> {
    pub found: T,
    // When the API gave it, also for an answer from the cache.
    pub at: Instant,
}

// The Hypixel API's answer to a question, Err when it did not answer.
pub(super) enum Answer {
    // None when the player has no SkyBlock profile.
    Profile(PlayerUuid, Result<Read<Option<ActiveProfiles>>, String>),
    // None when the Hypixel profile names no Discord account.
    DiscordName(PlayerUuid, Result<Read<Option<String>>, String>),
    Guild(Result<GuildRead, String>),
    // None when the player is in no guild.
    GuildOf(PlayerUuid, Result<Option<PlayerGuild>, String>),
    // None when no guild has the name.
    GuildByName(String, Result<Option<NamedGuild>, String>),
    Session(PlayerUuid, Result<Session, String>),
    LastLogout(PlayerUuid, Result<LastLogout, String>),
    Achievements(PlayerUuid, Result<Read<Achievements>, String>),
    // None when the player hides the museum or never used it, which Hypixel does not tell apart.
    Museum(PlayerUuid, ProfileId, Result<Read<Option<Value>>, String>),
    // None when the profile has no Garden.
    Garden(PlayerUuid, ProfileId, Result<Read<Option<Garden>>, String>),
}

impl Question {
    // Whose data the answer holds. None for a guild that the question names itself.
    pub fn player(&self) -> Option<PlayerUuid> {
        match *self {
            Question::Guild(_) | Question::GuildByName(_) => None,
            Question::Profile(uuid)
            | Question::DiscordName(uuid)
            | Question::Session(uuid)
            | Question::LastLogout(uuid)
            | Question::Achievements(uuid)
            | Question::GuildOf(uuid)
            | Question::Museum(uuid, _)
            | Question::Garden(uuid, _) => Some(uuid),
        }
    }

    fn fetch(&self) -> Fetch {
        match *self {
            Question::Profile(uuid) => Fetch::Profiles(uuid),
            Question::DiscordName(uuid)
            | Question::LastLogout(uuid)
            | Question::Achievements(uuid) => Fetch::Player(uuid),
            Question::Guild(uuid) => Fetch::Guild(uuid),
            Question::GuildOf(uuid) => Fetch::GuildOf(uuid),
            Question::GuildByName(ref name) => Fetch::GuildByName(name.clone()),
            Question::Session(uuid) => Fetch::OnlineStatus(uuid),
            Question::Museum(_, profile) => Fetch::Museum(profile),
            Question::Garden(_, profile) => Fetch::Garden(profile),
        }
    }

    fn failed(self, text: String) -> Answer {
        match self {
            Question::Profile(uuid) => Answer::Profile(uuid, Err(text)),
            Question::DiscordName(uuid) => Answer::DiscordName(uuid, Err(text)),
            Question::Guild(_) => Answer::Guild(Err(text)),
            Question::GuildOf(uuid) => Answer::GuildOf(uuid, Err(text)),
            Question::GuildByName(name) => Answer::GuildByName(name, Err(text)),
            Question::Session(uuid) => Answer::Session(uuid, Err(text)),
            Question::LastLogout(uuid) => Answer::LastLogout(uuid, Err(text)),
            Question::Achievements(uuid) => Answer::Achievements(uuid, Err(text)),
            Question::Museum(uuid, profile) => Answer::Museum(uuid, profile, Err(text)),
            Question::Garden(uuid, profile) => Answer::Garden(uuid, profile, Err(text)),
        }
    }

    // The API gave the body at this time.
    fn answer(self, body: &str, at: Instant) -> Answer {
        let text = unavailable(&self.fetch());
        match self {
            Question::Profile(uuid) => {
                let found = match profiles_of(body, uuid) {
                    Profiles::NotAList => Err(text),
                    Profiles::NoProfile => Ok(None),
                    Profiles::Found(profile) => Ok(Some(*profile)),
                };
                Answer::Profile(uuid, found.map(|found| Read { found, at }))
            }
            Question::DiscordName(uuid) => Answer::DiscordName(
                uuid,
                discord_name_of(body)
                    .map(|found| Read { found, at })
                    .map_err(|()| text),
            ),
            Question::Guild(_) => Answer::Guild(
                guild_of(body)
                    .map(|guild| GuildRead { guild, at })
                    .map_err(|()| text),
            ),
            Question::GuildOf(uuid) => {
                Answer::GuildOf(uuid, player_guild_of(body, uuid).map_err(|()| text))
            }
            Question::GuildByName(name) => {
                Answer::GuildByName(name, named_guild_of(body).map_err(|()| text))
            }
            Question::Session(uuid) => Answer::Session(uuid, Session::read(body).ok_or(text)),
            Question::LastLogout(uuid) => {
                Answer::LastLogout(uuid, LastLogout::read(body).ok_or(text))
            }
            Question::Achievements(uuid) => {
                let found = achievements_of(body).map(|found| Read { found, at });
                Answer::Achievements(uuid, found.map_err(|()| text))
            }
            Question::Museum(uuid, profile) => Answer::Museum(
                uuid,
                profile,
                museums_of(body)
                    .map(|mut museums| Read {
                        found: museums.remove(uuid.as_str()),
                        at,
                    })
                    .ok_or(text),
            ),
            Question::Garden(uuid, profile) => {
                let found = garden_of(body).map(|found| Read { found, at });
                Answer::Garden(uuid, profile, found.map_err(|()| text))
            }
        }
    }

    // Whether a failed read holds back the next one. The features that ask the other questions have
    // rules of their own.
    fn pauses(&self) -> bool {
        matches!(
            self,
            Question::Profile(_)
                | Question::Achievements(_)
                | Question::Museum(..)
                | Question::Garden(..)
        )
    }

    // How long the cache keeps the body. None for one that cannot answer the question.
    fn counts_for(&self, body: &str) -> Option<Duration> {
        let (ttl, usable) = match *self {
            Question::Profile(uuid) => (
                PLAYER_TTL,
                !matches!(profiles_of(body, uuid), Profiles::NotAList),
            ),
            Question::DiscordName(_) => (PLAYER_TTL, discord_name_of(body).is_ok()),
            Question::Achievements(_) => (PLAYER_TTL, achievements_of(body).is_ok()),
            Question::Museum(..) => (PLAYER_TTL, museums_of(body).is_some()),
            Question::Garden(..) => (PLAYER_TTL, garden_of(body).is_ok()),
            Question::Guild(_) => (GUILD_TTL, guild_of(body).is_ok()),
            // The command keeps its own answer for 15 minutes, and a failed one for 60 seconds.
            Question::Session(_)
            | Question::LastLogout(_)
            | Question::GuildOf(_)
            | Question::GuildByName(_) => return None,
        };
        usable.then_some(ttl)
    }
}

pub(super) enum Outcome {
    // For the fetch queue, which sends it once Hypixel's rate policy lets it go.
    Fetch(KeyedFetch),
    Answer(Box<Answer>),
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
    // The fetches that wait for their answer.
    waiting: HashMap<Fetch, OpenFetch>,
}

struct OpenFetch {
    // The questions that the fetch answers. A key check answers none.
    questions: Vec<Question>,
    // It stays through each try of the fetch.
    cause: Cause,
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
        if question.pauses()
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
            return vec![kept];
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

    fn kept(&self, question: &Question, now: Instant) -> Option<Outcome> {
        // The kept answer of a Discord name holds a logout too, but the player can have logged out
        // again since.
        if matches!(question, Question::LastLogout(_)) {
            return None;
        }
        let (body, at) = self.cache.get(&question.fetch(), now)?;
        let answer = question.clone().answer(&body, at);
        Some(Outcome::Answer(Box::new(answer)))
    }

    // The kept answers that still count, and a failure with the text for the other questions.
    fn failed(&self, questions: &[Question], text: &str, now: Instant) -> Vec<Outcome> {
        (questions.iter())
            .map(|asked| {
                let failed = || Outcome::Answer(Box::new(asked.clone().failed(text.into())));
                self.kept(asked, now).unwrap_or_else(failed)
            })
            .collect()
    }

    // Hypixel did not answer the request for these questions.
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
            None => return self.failed(&[question], ONLY_MEMBERS, now),
        };
        let questions = &mut self.wait_for(fetch.clone(), cause).questions;
        if !questions.contains(&question) {
            questions.push(question);
        }
        vec![Outcome::Fetch(KeyedFetch { fetch, key })]
    }

    // The first person who asks stays the cause, also of a fetch that began without a person.
    fn wait_for(&mut self, fetch: Fetch, cause: Cause) -> &mut OpenFetch {
        let waiting = self.waiting.entry(fetch).or_insert_with(|| OpenFetch {
            questions: Vec::new(),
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
        let waits = self.waiting.contains_key(&key.check());
        self.wait_for(key.check(), cause);
        if waits {
            return vec![];
        }
        let fetch = key.check();
        vec![Outcome::Fetch(KeyedFetch { fetch, key })]
    }

    // The key is the one that the request carried.
    pub fn fetched(&mut self, fetched: Fetched, key: HypixelKey, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let waiting = self.waiting.remove(&fetch);
        let questions: Vec<Question> = (waiting.iter())
            .flat_map(|waiting| waiting.questions.clone())
            .collect();
        let response = match result {
            Ok(response) => response,
            Err(_) => return self.read_failed(fetch, &questions, now),
        };
        match response.status {
            _ if response.answers(&fetch) => {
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
                match ttl {
                    Some(ttl) => self.cache.keep(fetch, &response.body, now, ttl),
                    None => self.pause(fetch, &questions, now),
                }
                (questions.into_iter())
                    .map(|asked| {
                        let kept = (ttl.is_none()).then(|| self.kept(&asked, now)).flatten();
                        let new = || Outcome::Answer(Box::new(asked.answer(&response.body, now)));
                        kept.unwrap_or_else(new)
                    })
                    .collect()
            }
            403 => {
                let reason = refusal_reason(&response.body);
                if key == HypixelKey::Guild && reason != INVALID_KEY {
                    self.keys.guild = KeyState::Working;
                    if reason == OUTSIDE_GUILD
                        && !matches!(fetch, Fetch::Guild(_) | Fetch::GuildKeyCheck)
                    {
                        let outside = |OpenFetch { questions, cause }| {
                            (questions.into_iter())
                                .map(move |asked| Outcome::Outside(asked, cause.clone()))
                        };
                        return waiting.into_iter().flat_map(outside).collect();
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
            .is_some_and(|waiting| waiting.questions.contains(question))
    }

    // The next question about the guild sends a request.
    pub fn forget_guild(&mut self) {
        self.cache.forget_guild();
    }
}

fn refusal_reason(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

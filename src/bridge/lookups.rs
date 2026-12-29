use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde_json::{Map, Value};

use super::commands::level::skyblock_level;
use super::fetches::{Fetch, Fetched, unavailable};
use super::guild_api::guild_of;
use super::guild_data::GuildRead;
use super::hypixel_keys::KeyState;
use super::online_status::{LastLogout, Session};
use super::{ByKey, HypixelKey, PlayerUuid, ProfileId};

// Hypixel's API policy asks to cache the data about a player for at least a few hours. A new level
// or another profile shows after this long.
pub(super) const PLAYER_TTL: Duration = Duration::from_secs(3 * 3600);

// Of the compressed answers about players. The pod has 128 MiB in all, and one answer has 2 MB on
// average and up to 5 before the compression. The profiles of one player, measured on 2026-12-29,
// took 1.06 MB after it, so 15 of that size fit.
const KEPT_BYTES: usize = 16 << 20;

// Hypixel's API policy asks for one read of the guild for each sync of the roles, and names no time.
// Within an hour, all questions about the guild share one read, however often members ask, and a new
// join date or a new rank still shows on the same day.
pub(super) const GUILD_TTL: Duration = Duration::from_secs(3600);

// The causes that Hypixel gives with a 403.
const INVALID_KEY: &str = "Invalid API key";
const OUTSIDE_GUILD: &str = "Target is outside this key's guild";

const ONLY_MEMBERS: &str =
    "The bridge's Guild key reads only guild members. Ask an admin to set an API key too.";

// What a feature asks the Hypixel API about a player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Question {
    // The player's selected SkyBlock profile, and their best level.
    Profile(PlayerUuid),
    // The Discord username that the player's Hypixel profile names.
    DiscordName(PlayerUuid),
    // The player's guild.
    Guild(PlayerUuid),
    // Whether the player is online, and where.
    Session(PlayerUuid),
    LastLogout(PlayerUuid),
    // What the player donated to the museum of the SkyBlock profile.
    Museum(PlayerUuid, ProfileId),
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
    Profile(PlayerUuid, Result<Read<Option<Profile>>, String>),
    // None when the Hypixel profile names no Discord account.
    DiscordName(PlayerUuid, Result<Read<Option<String>>, String>),
    Guild(Result<GuildRead, String>),
    Session(PlayerUuid, Result<Session, String>),
    LastLogout(PlayerUuid, Result<LastLogout, String>),
    // None when the player hides the museum or never used it, which Hypixel does not tell apart.
    Museum(PlayerUuid, Result<Read<Option<Value>>, String>),
}

// What a lookup of a player needs of another member of their co-op.
#[derive(Clone)]
pub struct OtherMember {
    // Null where Hypixel gives none, such as for a member who left.
    pub collection: Value,
    pub unlocked_collection_tiers: Value,
}

// A player's data on their selected SkyBlock profile, and their best level.
pub(super) struct Profile {
    // The profile's name, such as Apple.
    pub name: String,
    // None for an answer without a valid one.
    pub id: Option<ProfileId>,
    // The member's object in Hypixel's profile, which each reader takes its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    pub others: Vec<OtherMember>,
    // The highest SkyBlock level among the player's active profiles, for each check of a level.
    // The selected profile can be a new or a Bingo one.
    pub best_level: u64,
    // The member's object in the profile that has the best level.
    pub best_member: Value,
}

impl Question {
    // Whose data the answer holds. None for the guild.
    pub fn player(self) -> Option<PlayerUuid> {
        match self {
            Question::Guild(_) => None,
            Question::Profile(uuid)
            | Question::DiscordName(uuid)
            | Question::Session(uuid)
            | Question::LastLogout(uuid)
            | Question::Museum(uuid, _) => Some(uuid),
        }
    }

    fn fetch(self) -> Fetch {
        match self {
            Question::Profile(uuid) => Fetch::Profiles(uuid),
            Question::DiscordName(uuid) | Question::LastLogout(uuid) => Fetch::Player(uuid),
            Question::Guild(uuid) => Fetch::Guild(uuid),
            Question::Session(uuid) => Fetch::OnlineStatus(uuid),
            Question::Museum(_, profile) => Fetch::Museum(profile),
        }
    }

    fn failed(self, text: String) -> Answer {
        match self {
            Question::Profile(uuid) => Answer::Profile(uuid, Err(text)),
            Question::DiscordName(uuid) => Answer::DiscordName(uuid, Err(text)),
            Question::Guild(_) => Answer::Guild(Err(text)),
            Question::Session(uuid) => Answer::Session(uuid, Err(text)),
            Question::LastLogout(uuid) => Answer::LastLogout(uuid, Err(text)),
            Question::Museum(uuid, _) => Answer::Museum(uuid, Err(text)),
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
            Question::Session(uuid) => Answer::Session(uuid, Session::read(body).ok_or(text)),
            Question::LastLogout(uuid) => {
                Answer::LastLogout(uuid, LastLogout::read(body).ok_or(text))
            }
            Question::Museum(uuid, _) => Answer::Museum(
                uuid,
                museums_of(body)
                    .map(|mut museums| Read {
                        found: museums.remove(uuid.as_str()),
                        at,
                    })
                    .ok_or(text),
            ),
        }
    }

    // How long the cache keeps the body. None for one that cannot answer the question, so the next
    // lookup asks again.
    fn counts_for(self, body: &str) -> Option<Duration> {
        let (ttl, usable) = match self {
            Question::Profile(uuid) => (
                PLAYER_TTL,
                !matches!(profiles_of(body, uuid), Profiles::NotAList),
            ),
            Question::DiscordName(_) => (PLAYER_TTL, discord_name_of(body).is_ok()),
            Question::Museum(..) => (PLAYER_TTL, museums_of(body).is_some()),
            Question::Guild(_) => (GUILD_TTL, guild_of(body).is_ok()),
            // The command keeps its own answer for a minute, also a failed one.
            Question::Session(_) | Question::LastLogout(_) => return None,
        };
        usable.then_some(ttl)
    }
}

pub(super) enum Outcome {
    // For the fetch queue, which sends it once Hypixel's rate policy lets it go.
    Fetch(Fetch, HypixelKey),
    Answer(Box<Answer>),
    Alert(String),
    // Hypixel refused the fetch with the Guild key for this cause, but not the key itself.
    Refused(Fetch, String),
    // The Guild key does not read the player of this question.
    Outside(Question),
}

// A feature's entries that wait for a Hypixel answer about a UUID.
pub(super) struct Asking<T>(Vec<(PlayerUuid, T)>);

impl<T> Default for Asking<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Asking<T> {
    // Before ask_hypixel, which answers a cached question at once.
    pub fn push(&mut self, uuid: PlayerUuid, entry: T) {
        self.0.push((uuid, entry));
    }

    pub fn has(&self, uuid: PlayerUuid) -> bool {
        self.0.iter().any(|(asked, _)| *asked == uuid)
    }

    pub fn collect(&mut self, uuid: PlayerUuid) -> Vec<T> {
        self.0
            .extract_if(.., |(asked, _)| *asked == uuid)
            .map(|(_, entry)| entry)
            .collect()
    }

    pub fn extract_if(&mut self, mut ends: impl FnMut(&T) -> bool) -> impl Iterator<Item = T> {
        self.0
            .extract_if(.., move |(_, entry)| ends(entry))
            .map(|(_, entry)| entry)
    }

    pub fn entries(&mut self) -> impl Iterator<Item = &mut T> {
        self.0.iter_mut().map(|(_, entry)| entry)
    }
}

#[derive(Default)]
pub struct Lookups {
    pub keys: ByKey<KeyState>,
    cache: HashMap<Fetch, Cached>,
    // The fetches on their way, each with the questions that it answers. A key check answers none.
    waiting: HashMap<Fetch, Vec<Question>>,
}

struct Cached {
    at: Instant,
    expires: Instant,
    // Compressed.
    body: Vec<u8>,
}

enum Profiles {
    NotAList,
    NoProfile,
    Found(Box<Profile>),
}

impl Lookups {
    // The key is None when none of those that are set reads the player. A kept answer and a fetch
    // that is on its way count whatever their key is.
    pub fn ask(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        now: Instant,
    ) -> Vec<Outcome> {
        if let Some(kept) = self.kept(question, now) {
            return vec![kept];
        }
        self.request(question, key)
    }

    // Sends a request. A kept answer counts until a good read replaces it.
    pub fn ask_again(
        &mut self,
        question: Question,
        key: Option<HypixelKey>,
        now: Instant,
    ) -> Vec<Outcome> {
        if key.is_none() {
            return self.ask(question, key, now);
        }
        self.request(question, key)
    }

    fn kept(&self, question: Question, now: Instant) -> Option<Outcome> {
        // The kept answer of a Discord name holds a logout too, which can be hours old.
        if matches!(question, Question::LastLogout(_)) {
            return None;
        }
        let cached = (self.cache.get(&question.fetch())).filter(|cached| now < cached.expires)?;
        let answer = question.answer(&decompressed(&cached.body), cached.at);
        Some(Outcome::Answer(Box::new(answer)))
    }

    fn request(&mut self, question: Question, key: Option<HypixelKey>) -> Vec<Outcome> {
        let fetch = question.fetch();
        let key = match key {
            Some(key) => key,
            None if self.waiting.contains_key(&fetch) => HypixelKey::Guild,
            None => {
                let failed = question.failed(ONLY_MEMBERS.into());
                return vec![Outcome::Answer(Box::new(failed))];
            }
        };
        let questions = self.waiting.entry(fetch.clone()).or_default();
        if !questions.contains(&question) {
            questions.push(question);
        }
        vec![Outcome::Fetch(fetch, key)]
    }

    // A check while one waits for its answer changes nothing.
    pub fn check_key(&mut self, key: HypixelKey) -> Vec<Outcome> {
        if self.waiting.insert(key.check(), vec![]).is_some() {
            return vec![];
        }
        vec![Outcome::Fetch(key.check(), key)]
    }

    // The key is the one that the request carried.
    pub fn fetched(&mut self, fetched: Fetched, key: HypixelKey, now: Instant) -> Vec<Outcome> {
        let Fetched { fetch, result } = fetched;
        let questions = self.waiting.remove(&fetch).unwrap_or_default();
        let failed: Vec<Outcome> = (questions.iter())
            .map(|&asked| {
                let failed = || Outcome::Answer(Box::new(asked.failed(unavailable(&fetch))));
                self.kept(asked, now).unwrap_or_else(failed)
            })
            .collect();
        let response = match result {
            Ok(response) => response,
            Err(_) => return failed,
        };
        match response.status {
            200 => {
                *self.keys.of_mut(key) = KeyState::Working;
                self.cache.retain(|_, cached| now < cached.expires);
                // Two members of a co-op can ask for the same museum, which is kept once.
                let ttl = (questions.iter()).find_map(|asked| asked.counts_for(&response.body));
                if let Some(ttl) = ttl {
                    self.keep(fetch, &response.body, now, ttl);
                }
                (questions.into_iter())
                    .map(|asked| {
                        let kept = (ttl.is_none()).then(|| self.kept(asked, now)).flatten();
                        let new = || Outcome::Answer(Box::new(asked.answer(&response.body, now)));
                        kept.unwrap_or_else(new)
                    })
                    .collect()
            }
            403 => {
                let cause = cause(&response.body);
                if key == HypixelKey::Guild && cause != INVALID_KEY {
                    self.keys.guild = KeyState::Working;
                    if cause == OUTSIDE_GUILD
                        && !matches!(fetch, Fetch::Guild(_) | Fetch::GuildKeyCheck)
                    {
                        return questions.into_iter().map(Outcome::Outside).collect();
                    }
                    let mut outcomes = vec![Outcome::Refused(fetch, cause)];
                    outcomes.extend(failed);
                    return outcomes;
                }
                // One alert for each time the key stops working, not one for each lookup.
                let state = self.keys.of_mut(key);
                let mut outcomes = Vec::new();
                if *state != KeyState::Rejected {
                    outcomes.push(Outcome::Alert(format!(
                        "The Hypixel API refuses the {}, so lookups fail. Hypixel says: {cause}",
                        key.label()
                    )));
                }
                *state = KeyState::Rejected;
                outcomes.extend(failed);
                outcomes
            }
            _ => failed,
        }
    }

    pub fn is_asking(&self, question: Question) -> bool {
        (self.waiting.get(&question.fetch())).is_some_and(|asked| asked.contains(&question))
    }

    // The next question about the guild sends a request.
    pub fn forget_guild(&mut self) {
        (self.cache).retain(|fetch, _| !matches!(fetch, Fetch::Guild(_)));
    }

    // The oldest answers go first. A new one that is too large alone still counts for its time. The
    // guild's answer stays, because it is what limits the reads of the guild.
    fn make_room(&mut self, bytes: usize) {
        let about_player = |(fetch, _): &(&Fetch, &Cached)| !matches!(fetch, Fetch::Guild(_));
        let mut kept: usize = (self.cache.iter().filter(about_player))
            .map(|(_, cached)| cached.body.len())
            .sum();
        while kept + bytes > KEPT_BYTES
            && let Some(oldest) = (self.cache.iter().filter(about_player))
                .min_by_key(|(_, cached)| cached.at)
                .map(|(fetch, _)| fetch.clone())
        {
            let gone = self.cache.remove(&oldest);
            kept -= gone.map_or(0, |cached| cached.body.len());
        }
    }

    fn keep(&mut self, fetch: Fetch, body: &str, now: Instant, ttl: Duration) {
        let cached = Cached {
            at: now,
            expires: now + ttl,
            body: compressed(body),
        };
        self.make_room(cached.body.len());
        self.cache.insert(fetch, cached);
    }
}

// The core waits for this, so the speed counts more than the last few percent of the size.
fn compressed(body: &str) -> Vec<u8> {
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::fast());
    zlib.write_all(body.as_bytes())
        .expect("writing to a Vec does not fail");
    zlib.finish().expect("writing to a Vec does not fail")
}

fn decompressed(body: &[u8]) -> String {
    let mut text = String::new();
    ZlibDecoder::new(body)
        .read_to_string(&mut text)
        .expect("the cache holds what compressed gave");
    text
}

fn cause(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|json| json["cause"].as_str().map(String::from))
        .unwrap_or_else(|| "no reason".into())
}

// The Discord name on a Hypixel profile, or Err for a body that is no answer.
fn discord_name_of(body: &str) -> Result<Option<String>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let named = json["player"]["socialMedia"]["links"]["DISCORD"].as_str();
    Ok(named.map(String::from))
}

// The museum of each member of a profile, by the member's UUID.
fn museums_of(body: &str) -> Option<Map<String, Value>> {
    let mut json: Value = serde_json::from_str(body).ok()?;
    let museums = json.get_mut("members")?.take();
    (json["success"] == Value::Bool(true))
        .then_some(museums)
        .and_then(|museums| match museums {
            Value::Object(museums) => Some(museums),
            _ => None,
        })
}

fn profiles_of(body: &str, uuid: PlayerUuid) -> Profiles {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Profiles::NotAList;
    };
    let profiles = match &json["profiles"] {
        _ if json["success"] != Value::Bool(true) => return Profiles::NotAList,
        Value::Null => return Profiles::NoProfile,
        Value::Array(profiles) => profiles,
        _ => return Profiles::NotAList,
    };
    // A member who left a co-op keeps a deleted member profile.
    let active = profiles.iter().filter(|profile| {
        let member = &profile["members"][uuid.as_str()];
        member.is_object() && member["profile"]["deletion_notice"].is_null()
    });
    let profile = active
        .clone()
        .find(|profile| profile["selected"] == Value::Bool(true))
        .or_else(|| active.clone().next());
    let Some(profile) = profile else {
        return Profiles::NoProfile;
    };
    let member_of = |profile: &Value| profile["members"][uuid.as_str()].clone();
    // Of two profiles with the same level, the one that the lookup commands read counts.
    let best = active
        .map(|other| {
            let level = skyblock_level(&other["members"][uuid.as_str()]);
            (level, std::ptr::eq(other, profile), other)
        })
        .max_by_key(|(level, looked_up, _)| (*level, *looked_up));
    let (best_level, _, best) = best.unwrap_or((0, true, profile));
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found(Box::new(Profile {
        name: name.to_string(),
        id: profile["profile_id"].as_str().and_then(ProfileId::parse),
        member: member_of(profile),
        bank: profile["banking"]["balance"]
            .as_f64()
            .map(|balance| balance as u64),
        others: (profile["members"].as_object().into_iter().flatten())
            .filter(|(member, _)| *member != uuid.as_str())
            .map(|(_, member)| OtherMember {
                collection: member["collection"].clone(),
                unlocked_collection_tiers: member["player_data"]["unlocked_coll_tiers"].clone(),
            })
            .collect(),
        best_level,
        best_member: member_of(best),
    }))
}

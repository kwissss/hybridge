use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::fetch_queue::{Fetch, Fetched, unavailable};
use super::{Action, Core, Part, Post, Response};

// Mojang lets another player take a changed name only after 37 days, so a stored answer
// never points at the wrong player.
const FRESH: Duration = Duration::from_secs(14 * 24 * 3600);

// A player's name and UUID as Mojang last gave them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerName {
    pub uuid: String,
    pub name: String,
    pub at: SystemTime,
}

// A player's UUID with the name that the player directory knows.
pub(super) struct Player {
    pub uuid: String,
    pub name: String,
}

// What the player directory tells the features once a name has a UUID, or has none.
pub(super) struct Announcement {
    // In lowercase.
    pub name: String,
    pub answer: Result<Player, Missing>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Missing {
    Invalid,
    NoPlayer,
    Unavailable,
}

impl Missing {
    pub fn text(self, asked: &str) -> String {
        match self {
            Missing::Invalid => "That is not a valid player name.".into(),
            Missing::NoPlayer => format!("No player is named {asked}."),
            Missing::Unavailable => unavailable(&Fetch::Uuid(asked.into())),
        }
    }

    // Mojang says that no player has the name, or the name cannot be one.
    pub fn no_player(self) -> bool {
        self != Missing::Unavailable
    }
}

impl Announcement {
    // The name as the directory knows it, with the UUID. Without a UUID, the name as asked.
    pub fn answer_for(&self, asked: String) -> (String, Result<String, Missing>) {
        match &self.answer {
            Ok(player) => (player.name.clone(), Ok(player.uuid.clone())),
            Err(missing) => (asked, Err(*missing)),
        }
    }

    pub fn names(&self, asked: &str) -> bool {
        self.name.eq_ignore_ascii_case(asked)
    }
}

// A feature's entries that wait for the UUID of a name.
pub(super) struct Waiting<T>(Vec<(String, T)>);

impl<T> Default for Waiting<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Waiting<T> {
    // Before find_uuid, which announces a known name at once.
    pub fn push(&mut self, name: &str, entry: T) {
        self.0.push((name.into(), entry));
    }

    // Takes the entries that waited for the announced name, in the order they came.
    pub fn collect(
        &mut self,
        announcement: &Announcement,
    ) -> Vec<(T, String, Result<String, Missing>)> {
        self.0
            .extract_if(.., |(name, _)| announcement.names(name))
            .map(|(name, entry)| {
                let (player, uuid) = announcement.answer_for(name);
                (entry, player, uuid)
            })
            .collect()
    }
}

#[derive(Default)]
pub(super) struct Directory {
    // Mojang's fresh answers, by UUID.
    answers: HashMap<String, PlayerName>,
}

impl Directory {
    pub fn new(answers: Vec<PlayerName>) -> Self {
        Self {
            answers: answers
                .into_iter()
                .map(|answer| (answer.uuid.clone(), answer))
                .collect(),
        }
    }
}

// Only such a name goes into a URL or a guild command.
pub fn valid_player_name(name: &str) -> bool {
    (1..=16).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn valid_uuid(uuid: &str) -> bool {
    uuid.len() == 32 && uuid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Core {
    // The names that the bridge knows come before Mojang's answers. Returns the UUID and the
    // name as the source writes it.
    pub(super) fn known_player(&self, player: &str) -> Option<(&str, &str)> {
        if let Some(row) = self.last_seen.row_of(player) {
            return Some((&row.uuid, &row.name));
        }
        self.directory
            .answers
            .values()
            .find(|answer| answer.name.eq_ignore_ascii_case(player))
            .map(|answer| (answer.uuid.as_str(), answer.name.as_str()))
    }

    // Mojang's answers also name players outside the guild, so they are no member names.
    pub(super) fn member_names(&self) -> Vec<&str> {
        if self.roster_known() {
            self.roster_members()
                .map(|(name, _)| name.as_str())
                .collect()
        } else {
            self.last_seen.names().collect()
        }
    }

    pub(super) fn uuid_of(&self, player: &str) -> Option<&str> {
        self.known_player(player).map(|(uuid, _)| uuid)
    }

    pub(super) fn name_of(&self, uuid: &str) -> Option<&str> {
        self.last_seen.name_of(uuid).or_else(|| {
            let answer = self.directory.answers.get(uuid)?;
            Some(answer.name.as_str())
        })
    }

    // The answer comes as an announcement, at once when the directory knows the name.
    pub(super) fn find_uuid(&mut self, player: &str, now: Instant) -> Vec<Action> {
        let name = player.to_ascii_lowercase();
        let answer = match self.known_player(player) {
            Some((uuid, name)) => Ok(Player {
                uuid: uuid.into(),
                name: name.into(),
            }),
            None if !valid_player_name(player) => Err(Missing::Invalid),
            None => return self.fetch(Fetch::Uuid(name), now),
        };
        self.announce(&Announcement { name, answer }, now)
    }

    // Nobody waits for the answer. It shows on the pages that name members.
    pub(super) fn find_name(&mut self, uuid: &str, now: Instant) -> Vec<Action> {
        if self.name_of(uuid).is_some() || !valid_uuid(uuid) {
            return vec![];
        }
        self.fetch(Fetch::Name(uuid.into()), now)
    }

    pub(super) fn directory_tick(&mut self, now: Instant) {
        let wall = self.wall_time(now);
        self.directory
            .answers
            .retain(|_, answer| wall.duration_since(answer.at).unwrap_or_default() < FRESH);
    }

    pub(super) fn directory_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let Fetched { fetch, result } = fetched;
        // None when Mojang did not answer, and Some(None) when no player has the name.
        let answer = result.ok().and_then(|response| match response.status {
            200 => player_of(&response.body).map(Some),
            404 => Some(None),
            _ => None,
        });
        let mut actions = Vec::new();
        if let Some(Some((uuid, name))) = &answer {
            let answer = PlayerName {
                uuid: uuid.clone(),
                name: name.clone(),
                at: self.wall_time(now),
            };
            let answers = &mut self.directory.answers;
            answers.retain(|_, other| !other.name.eq_ignore_ascii_case(name));
            answers.insert(uuid.clone(), answer);
            let mut answers: Vec<PlayerName> = answers.values().cloned().collect();
            answers.sort_by(|a, b| a.uuid.cmp(&b.uuid));
            actions.push(Action::Save(Part::PlayerNames(answers)));
        }
        let answer = match answer {
            Some(Some((uuid, name))) => Ok(Player { uuid, name }),
            Some(None) => Err(Missing::NoPlayer),
            None => Err(Missing::Unavailable),
        };
        actions.extend(match (fetch, answer) {
            (Fetch::Uuid(name), answer) => self.announce(&Announcement { name, answer }, now),
            (_, Ok(_)) => self.name_announced(),
            (_, Err(_)) => vec![],
        });
        actions
    }

    // The adapter downloads a head by UUID, so a known UUID spares it a Mojang request.
    pub(super) fn head_uuids(&self, actions: &mut [Action]) {
        for action in actions {
            let card = match action {
                Action::PostCard { card, .. }
                | Action::Post {
                    post: Post::Card { card, .. } | Post::Dm { card, .. },
                    ..
                }
                | Action::DirectMessage { card, .. }
                | Action::EditMessage { card, .. }
                | Action::Respond {
                    response: Response::UpdateCard(card) | Response::PrivateCard(card),
                    ..
                } => card,
                _ => continue,
            };
            card.head_uuid = card
                .head
                .as_deref()
                .and_then(|player| self.uuid_of(player))
                .map(String::from);
        }
    }
}

pub fn player_of(body: &str) -> Option<(String, String)> {
    let json: Value = serde_json::from_str(body).ok()?;
    let uuid = json["id"].as_str()?;
    let name = json["name"].as_str()?;
    (uuid.len() == 32 && uuid.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| (uuid.to_ascii_lowercase(), name.to_string()))
}

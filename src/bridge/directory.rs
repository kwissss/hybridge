use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::discord_text::OutsideText;
use super::fetches::{Fetch, Fetched, unavailable};
use super::member_list::Membership;
use super::request_limits::limited;
use super::shown_name::ShownName;
use super::{Action, Core, NamedPlayer, Part, PlayerUuid, RowChanges};

// Mojang lets another player take a changed name only after 37 days, so a stored answer
// never points at the wrong player.
const FRESH: Duration = Duration::from_secs(14 * 24 * 3600);
// The member list, which also asks Mojang about a changed name, is read this often too.
const NAME_CHECK_PAUSE: Duration = Duration::from_secs(6 * 3600);

// A player's name and UUID as Mojang, or a chat line of the player, last gave them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerName {
    pub uuid: PlayerUuid,
    pub name: String,
    pub at: SystemTime,
}

// A player's UUID with the name that the player directory knows.
#[derive(Clone)]
pub(super) struct Player {
    pub uuid: PlayerUuid,
    pub name: ShownName,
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
    // Mojang limits the bridge for this long.
    Limited(Duration),
}

impl Missing {
    pub fn text(self, asked: &str) -> String {
        match self {
            Missing::Invalid => INVALID_NAME.into(),
            Missing::NoPlayer => format!("No player is named {asked}."),
            Missing::Unavailable => unavailable(&Fetch::UuidOfName(asked.into())),
            Missing::Limited(rest) => limited("Mojang", rest),
        }
    }
}

// A name that the player directory found no UUID for.
#[derive(Clone)]
pub(super) struct Unknown {
    // As asked.
    pub name: String,
    pub missing: Missing,
}

impl Unknown {
    pub fn text(&self) -> OutsideText {
        self.missing.text(&self.name).into()
    }
}

impl Announcement {
    pub fn answer_for(&self, asked: String) -> Result<Player, Unknown> {
        match &self.answer {
            Ok(player) => Ok(player.clone()),
            Err(missing) => Err(Unknown {
                name: asked,
                missing: *missing,
            }),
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

    // An entry that still waits after find_uuid.
    pub fn find_mut(&mut self, matches: impl Fn(&T) -> bool) -> Option<&mut T> {
        (self.0.iter_mut())
            .map(|(_, entry)| entry)
            .find(|entry| matches(entry))
    }

    pub fn has(&self, name: &str, matches: impl Fn(&T) -> bool) -> bool {
        (self.0.iter()).any(|(asked, entry)| asked.eq_ignore_ascii_case(name) && matches(entry))
    }

    pub fn any(&self, matches: impl Fn(&T) -> bool) -> bool {
        self.0.iter().any(|(_, entry)| matches(entry))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn named(&mut self, name: &str) -> impl Iterator<Item = &mut T> {
        (self.0.iter_mut())
            .filter(move |(asked, _)| asked.eq_ignore_ascii_case(name))
            .map(|(_, entry)| entry)
    }

    pub fn collect(&mut self, announcement: &Announcement) -> Vec<(T, Result<Player, Unknown>)> {
        self.collect_if(announcement, |_| true)
    }

    pub fn collect_if(
        &mut self,
        announcement: &Announcement,
        wanted: impl Fn(&T) -> bool,
    ) -> Vec<(T, Result<Player, Unknown>)> {
        self.0
            .extract_if(.., |(name, entry)| {
                announcement.names(name) && wanted(entry)
            })
            .map(|(name, entry)| (entry, announcement.answer_for(name)))
            .collect()
    }
}

#[derive(Default)]
pub(super) struct Directory {
    // The last name that Mojang or a chat line gave for each UUID, which shows however old it is.
    names: HashMap<PlayerUuid, PlayerName>,
    // An answer from before this time names the UUID but finds no UUID for the name.
    fresh_since: Option<SystemTime>,
    // When a chat line with another name than the kept one last asked Mojang for the name.
    checked_in_chat: HashMap<PlayerUuid, Instant>,
}

impl Directory {
    pub fn new(names: Vec<PlayerName>) -> Self {
        Self {
            names: names
                .into_iter()
                .map(|answer| (answer.uuid, answer))
                .collect(),
            fresh_since: None,
            checked_in_chat: HashMap::new(),
        }
    }

    pub fn name_of(&self, uuid: PlayerUuid) -> Option<&str> {
        self.names.get(&uuid).map(|answer| answer.name.as_str())
    }

    pub(super) fn named_since(&self, uuid: PlayerUuid, since: SystemTime) -> bool {
        self.names
            .get(&uuid)
            .is_some_and(|answer| answer.at >= since)
    }

    // A last seen time does not count here, unlike in `known_player`.
    pub(super) fn has_fresh_name(&self, uuid: PlayerUuid) -> bool {
        (self.names.get(&uuid)).is_some_and(|answer| self.fresh(answer))
    }

    fn fresh(&self, answer: &PlayerName) -> bool {
        self.fresh_since.is_none_or(|since| answer.at >= since)
    }
}

pub const INVALID_NAME: &str = "That is not a valid player name.";

// Only such a name goes into a URL or a guild command.
pub fn valid_player_name(name: &str) -> bool {
    (1..=16).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

impl Core {
    // The newest answer for the name decides. A guild member's name finds the UUID however old
    // the answer is, because the member list shows a new name, whose check asks Mojang again.
    // Returns the UUID and the name as Mojang writes it. The login names the bridge account.
    pub(super) fn known_player(&self, player: &str) -> Option<(PlayerUuid, &str)> {
        if let Some(account) = self.bridge_account_player()
            && account.1.eq_ignore_ascii_case(player)
        {
            return Some(account);
        }
        self.directory
            .names
            .values()
            .filter(|answer| answer.name.eq_ignore_ascii_case(player))
            .max_by_key(|answer| answer.at)
            .filter(|answer| {
                self.directory.fresh(answer)
                    || self.last_seen.has(answer.uuid)
                    || self.last_seen.first_listed.has(answer.uuid)
            })
            .map(|answer| (answer.uuid, answer.name.as_str()))
    }

    // Mojang's answers also name players outside the guild, so they are no member names.
    pub(super) fn member_names(&self) -> Vec<String> {
        if self.member_list_known() {
            self.listed_members()
                .into_iter()
                .map(|member| member.name.plain().to_string())
                .collect()
        } else {
            self.last_seen
                .uuids()
                .filter_map(|uuid| self.directory.name_of(uuid))
                .map(str::to_string)
                .collect()
        }
    }

    pub(super) fn uuid_of(&self, player: &str) -> Option<PlayerUuid> {
        self.known_player(player).map(|(uuid, _)| uuid)
    }

    pub(super) fn name_of(&self, uuid: PlayerUuid) -> Option<&str> {
        match self.bridge_account_player() {
            Some((account, name)) if account == uuid => Some(name),
            _ => self.directory.name_of(uuid),
        }
    }

    fn bridge_account_player(&self) -> Option<(PlayerUuid, &str)> {
        Some((
            self.bridge_account.uuid()?,
            self.bridge_account.name()?.plain(),
        ))
    }

    // A UUID that the directory cannot name yet shows as itself, until find_name names it.
    pub(super) fn shown_name(&self, uuid: &PlayerUuid) -> ShownName {
        ShownName::new(self.name_of(*uuid).unwrap_or(uuid.as_str()))
    }

    // The answer comes as an announcement, at once when the directory knows the name.
    pub(super) fn find_uuid(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.look_up_uuid(player, false, now)
    }

    // For a name that nobody waits for, so the lookups that somebody waits for go first.
    pub(super) fn find_uuid_in_background(&mut self, player: &str, now: Instant) -> Vec<Action> {
        self.look_up_uuid(player, true, now)
    }

    fn look_up_uuid(&mut self, player: &str, background: bool, now: Instant) -> Vec<Action> {
        let name = player.to_ascii_lowercase();
        let answer = match self.known_player(player) {
            Some((uuid, name)) => Ok(Player {
                uuid,
                name: ShownName::new(name),
            }),
            None if !valid_player_name(player) => Err(Missing::Invalid),
            None if background => {
                self.fetch_in_background(Fetch::UuidOfName(name));
                return vec![];
            }
            None => return self.fetch(Fetch::UuidOfName(name), now),
        };
        self.announce(&Announcement { name, answer }, now)
    }

    // Nobody waits for the answer. It shows on the pages that name members.
    pub(super) fn find_name(&mut self, uuid: PlayerUuid) {
        if self.name_of(uuid).is_none() {
            self.fetch_in_background(Fetch::NameOfUuid(uuid));
        }
    }

    // Hypixel gave both with a chat line. It shows the name from the player's last login, which can
    // be older than Mojang's answer, so another name than the kept one counts only once Mojang
    // gives it. Until the player logs in again, every line can show the old name, so Mojang gets
    // one request in each pause, whatever it answers.
    pub(super) fn named_in_chat(
        &mut self,
        uuid: PlayerUuid,
        name: &str,
        now: Instant,
    ) -> Vec<Action> {
        if self.uuid_of(name) == Some(uuid) {
            return vec![];
        }
        if (self.name_of(uuid)).is_some_and(|kept| !kept.eq_ignore_ascii_case(name)) {
            let checked = &mut self.directory.checked_in_chat;
            checked.retain(|_, at| now.duration_since(*at) < NAME_CHECK_PAUSE);
            if let Entry::Vacant(entry) = checked.entry(uuid) {
                entry.insert(now);
                self.fetch_in_background(Fetch::NameOfUuid(uuid));
            }
            return vec![];
        }
        let lookup = Fetch::UuidOfName(name.to_ascii_lowercase());
        self.directory_answer(lookup, Ok((uuid, name.into())), now)
    }

    pub(super) fn directory_tick(&mut self, now: Instant) {
        let wall = self.wall_time(now);
        self.directory.fresh_since = wall.checked_sub(FRESH);
    }

    // At the start, a stale name that no link, ban, mute, kick, last seen time, first listed time,
    // dice stats, chips, or competition shows goes, so the names do not grow without end. A page
    // that still needs a name gets it back through find_name.
    pub(super) fn forget_unused_names(&mut self) -> Vec<Action> {
        let shown: HashSet<PlayerUuid> = (self.links.all().iter())
            .chain(&self.link_notices.waiting)
            .map(|link| link.uuid)
            .chain(self.bans.all().iter().map(|ban| ban.uuid))
            .chain(self.mutes.uuids())
            .chain(self.last_seen.uuids())
            .chain(self.last_seen.first_listed.uuids())
            .chain(self.kicker_uuids())
            .chain(self.dice_stats.uuids())
            .chain(self.chips.uuids())
            .chain(self.competitions.uuids())
            .collect();
        let directory = &mut self.directory;
        let fresh_since = directory.fresh_since;
        let removed = (directory.names)
            .extract_if(|uuid, answer| {
                !shown.contains(uuid) && fresh_since.is_some_and(|since| answer.at < since)
            })
            .map(|(uuid, _)| uuid)
            .collect();
        RowChanges::removed(removed, Part::PlayerNames)
    }

    // A new name for the UUID of a guild member is a name change, wherever Mojang gave it.
    pub(super) fn directory_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let Fetched { fetch, result } = fetched;
        let response = result.ok();
        if let Fetch::UuidsOfNames(names) = fetch {
            let players = (response.filter(|response| response.status == 200))
                .and_then(|response| players_of(&response.body));
            let mut actions = Vec::new();
            for name in names {
                let answer = match &players {
                    Some(players) => (players.iter())
                        .find(|(_, found)| found.eq_ignore_ascii_case(&name))
                        .cloned()
                        .ok_or(Missing::NoPlayer),
                    None => Err(Missing::Unavailable),
                };
                actions.extend(self.name_fetched(name, answer, now));
            }
            return actions;
        }
        let answer = match response {
            Some(response) if response.status == 200 => {
                player_of(&response.body).ok_or(Missing::Unavailable)
            }
            Some(response) if response.status == 404 => Err(Missing::NoPlayer),
            _ => Err(Missing::Unavailable),
        };
        // The asked name can be any word that a member typed, so only Mojang's answer names the
        // player. The other lookups name the UUID that they asked for.
        if let (Fetch::UuidOfName(_), Ok((uuid, name))) = (&fetch, &answer) {
            self.trace.player = Some(NamedPlayer {
                uuid: Some(*uuid),
                name: Some(name.clone()),
            });
        }
        match fetch {
            Fetch::UuidOfName(name) => self.name_fetched(name, answer, now),
            Fetch::NameOfUuid(uuid) => {
                let missing = answer.as_ref().err().copied();
                let mut actions = self.directory_answer(fetch, answer, now);
                actions.extend(self.mojang_named_uuid(uuid, missing, now));
                actions
            }
            fetch => self.directory_answer(fetch, answer, now),
        }
    }

    fn name_fetched(
        &mut self,
        name: String,
        answer: Result<(PlayerUuid, String), Missing>,
        now: Instant,
    ) -> Vec<Action> {
        let found = answer.clone();
        let mut actions = self.directory_answer(Fetch::UuidOfName(name.clone()), answer, now);
        actions.extend(self.mojang_named(&name, &found, now));
        actions
    }

    fn directory_answer(
        &mut self,
        fetch: Fetch,
        answer: Result<(PlayerUuid, String), Missing>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Ok((uuid, name)) = &answer {
            let answer = PlayerName {
                uuid: *uuid,
                name: name.clone(),
                at: self.wall_time(now),
            };
            let before = self.directory.names.insert(*uuid, answer.clone());
            actions.push(Action::Save(Part::PlayerNames(RowChanges {
                written: vec![answer],
                removed: vec![],
            })));
            if let Some(before) = before.filter(|before| !before.name.eq_ignore_ascii_case(name)) {
                // The UUID of a pending name joins the member list only after this answer. A list
                // from before the rename holds the old name, which another member can have had
                // since, so it shows nothing about a player whom the guild did not see.
                if self.last_seen.has(*uuid)
                    || self.membership(*uuid) == Membership::In
                    || self.member_list_pending(name)
                    || (self.member_list_has_old_name(&before.name)
                        && self.notifications.show_as_member(name))
                {
                    actions.extend(self.name_changed(*uuid, &before.name, name));
                }
                // The new name can be from a login that the bridge could not match to the player.
                actions.extend(self.end_first_listed(*uuid));
                let player = Player {
                    uuid: *uuid,
                    name: ShownName::new(name),
                };
                actions.extend(self.name_announced(&player, now));
            }
        }
        let answer = answer.map(|(uuid, name)| Player {
            uuid,
            name: ShownName::new(&name),
        });
        actions.extend(match (fetch, answer) {
            (Fetch::UuidOfName(name), answer) => self.announce(&Announcement { name, answer }, now),
            (_, Ok(player)) => self.name_announced(&player, now),
            (_, Err(_)) => vec![],
        });
        actions
    }
}

fn player_of(body: &str) -> Option<(PlayerUuid, String)> {
    player_in(&serde_json::from_str(body).ok()?)
}

fn players_of(body: &str) -> Option<Vec<(PlayerUuid, String)>> {
    let json: Value = serde_json::from_str(body).ok()?;
    json.as_array()?.iter().map(player_in).collect()
}

fn player_in(json: &Value) -> Option<(PlayerUuid, String)> {
    let uuid = PlayerUuid::parse(&json["id"].as_str()?.to_ascii_lowercase())?;
    Some((uuid, json["name"].as_str()?.to_string()))
}

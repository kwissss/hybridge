use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::bans::BanRequest;
use super::chat_line::Chat;
use super::commands::valid_player_name;
use super::lookups::{Waiter, player_of, unavailable};
use super::panel_pages::Area;
use super::{Action, Core, Fetch, Fetched, Interaction, Kick, Part, Requester, Response};

// Mojang lets another player take a changed name only after 37 days, so a stored answer
// never points at the wrong player.
const FRESH: Duration = Duration::from_secs(14 * 24 * 3600);
// Mojang publishes no rate limit, and its responses show none. Community documentation gives
// 200 requests in 2 minutes, so the directory sends at most 5 in 5 seconds: 120 in 2 minutes.
const BURST: usize = 5;
const WINDOW: Duration = Duration::from_secs(5);

// A player's name and UUID as Mojang last gave them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerName {
    pub uuid: String,
    pub name: String,
    pub at: SystemTime,
}

// What the bridge does with a player's UUID once the player directory finds it.
pub enum UuidUse {
    // The player was in the game at this time, and is in it now or not.
    Seen {
        at: SystemTime,
        online: bool,
    },
    // The player left the guild at this time.
    Left {
        at: SystemTime,
        kick: Option<Kick>,
    },
    // A member in a full member list, who may have a last seen row under an old name.
    Listed,
    // A guild notification about a member whom the directory did not know, so their link's
    // roles wait for the UUID.
    Rostered,
    Ban(BanRequest),
    Unban {
        officer: NonZeroU64,
        interaction: Interaction,
    },
    // A join request, which a banned player makes without an Accept button.
    JoinRequest,
    // The player joined the guild, which a banned player must leave, and which ends an offer.
    Joined(SystemTime),
    // The player joined the guild at this time, and the join needs no other check.
    JoinDate(SystemTime),
    // A Hypixel fetch, which goes by UUID.
    Hypixel(Waiter),
    // The sender of a link code, whose /link reply waits for the link.
    LinkCode {
        member: NonZeroU64,
        token: String,
        chat: Chat,
    },
    // A /forcelink, whose reply was deferred.
    ForceLink {
        admin: NonZeroU64,
        member: NonZeroU64,
        token: String,
    },
    // An unlink by player name.
    Unlink(Requester),
    // A game mute until this time, or None for an unmute.
    Mute(Option<Instant>),
    // A row from before it held the UUID.
    Stored,
}

// Why the player directory has no UUID for a name.
pub(super) struct Missing {
    pub text: String,
    // Mojang says that no player has the name, or the name cannot be one.
    pub no_player: bool,
}

#[derive(Default)]
pub(super) struct Directory {
    // Mojang's fresh answers, by UUID.
    answers: HashMap<String, PlayerName>,
    // Each Mojang request on its way or held, with who waits for it under the name they asked.
    waiting: HashMap<Fetch, Vec<(String, UuidUse)>>,
    // A member may wait for a UUID, so the UUIDs go before the names, which nobody waits for.
    held: VecDeque<Fetch>,
    sent: VecDeque<Instant>,
}

impl Directory {
    pub fn new(answers: Vec<PlayerName>) -> Self {
        Self {
            answers: answers
                .into_iter()
                .map(|answer| (answer.uuid.clone(), answer))
                .collect(),
            ..Self::default()
        }
    }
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

    pub(super) fn find_uuid(
        &mut self,
        player: &str,
        purpose: UuidUse,
        now: Instant,
    ) -> Vec<Action> {
        if let Some((uuid, name)) = self.known_player(player) {
            let (uuid, name) = (uuid.to_string(), name.to_string());
            return self.uuid_found(purpose, name, Ok(uuid), now);
        }
        if !valid_player_name(player) {
            let missing = Missing {
                text: "That is not a valid player name.".into(),
                no_player: true,
            };
            return self.uuid_found(purpose, player.into(), Err(missing), now);
        }
        let fetch = Fetch::Uuid(player.to_ascii_lowercase());
        self.ask_mojang(fetch, Some((player.into(), purpose)), now)
    }

    // Nobody waits for the answer. It shows on the pages that name members.
    pub(super) fn find_name(&mut self, uuid: &str, now: Instant) -> Vec<Action> {
        if self.name_of(uuid).is_some() || !valid_uuid(uuid) {
            return vec![];
        }
        self.ask_mojang(Fetch::Name(uuid.into()), None, now)
    }

    fn ask_mojang(
        &mut self,
        fetch: Fetch,
        waiter: Option<(String, UuidUse)>,
        now: Instant,
    ) -> Vec<Action> {
        let directory = &mut self.directory;
        let asked = directory.waiting.contains_key(&fetch);
        directory
            .waiting
            .entry(fetch.clone())
            .or_default()
            .extend(waiter);
        if !asked {
            let at = match fetch {
                Fetch::Name(_) => directory.held.len(),
                _ => directory
                    .held
                    .iter()
                    .position(|held| matches!(held, Fetch::Name(_)))
                    .unwrap_or(directory.held.len()),
            };
            directory.held.insert(at, fetch);
        }
        self.directory_tick(now)
    }

    pub(super) fn directory_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let directory = &mut self.directory;
        directory
            .answers
            .retain(|_, answer| wall.duration_since(answer.at).unwrap_or_default() < FRESH);
        while directory
            .sent
            .front()
            .is_some_and(|at| now.duration_since(*at) >= WINDOW)
        {
            directory.sent.pop_front();
        }
        let mut actions = Vec::new();
        while directory.sent.len() < BURST
            && let Some(fetch) = directory.held.pop_front()
        {
            directory.sent.push_back(now);
            actions.push(Action::Fetch(fetch));
        }
        actions
    }

    pub(super) fn directory_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let Fetched { fetch, result } = fetched;
        let waiters = self.directory.waiting.remove(&fetch).unwrap_or_default();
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
            if matches!(fetch, Fetch::Name(_)) {
                actions
                    .extend(self.redraw_panels(|area| matches!(area, Area::Members | Area::Purge)));
            }
        }
        for (player, purpose) in waiters {
            let (player, uuid) = match &answer {
                Some(Some((uuid, name))) => (name.clone(), Ok(uuid.clone())),
                Some(None) => {
                    let text = format!("No player is named {player}.");
                    (
                        player,
                        Err(Missing {
                            text,
                            no_player: true,
                        }),
                    )
                }
                None => {
                    let text = unavailable(&fetch);
                    (
                        player,
                        Err(Missing {
                            text,
                            no_player: false,
                        }),
                    )
                }
            };
            actions.extend(self.uuid_found(purpose, player, uuid, now));
        }
        actions.extend(self.directory_tick(now));
        actions
    }

    // On success, the player is the name as the directory knows it.
    fn uuid_found(
        &mut self,
        purpose: UuidUse,
        player: String,
        uuid: Result<String, Missing>,
        now: Instant,
    ) -> Vec<Action> {
        if matches!(purpose, UuidUse::Stored) {
            return self.stored_found(&player, uuid, now);
        }
        let uuid = uuid.map_err(|missing| missing.text);
        match (purpose, uuid) {
            (UuidUse::Seen { at, online }, Ok(uuid)) => self.seen_found(player, uuid, at, online),
            (UuidUse::Left { at, kick }, Ok(uuid)) => {
                let mut actions = self.left_found(uuid.clone());
                actions.extend(self.departed(uuid, player, at, kick));
                actions
            }
            (UuidUse::Listed, uuid) => self.listed_found(player, uuid),
            (UuidUse::Rostered, uuid) => self.rostered_found(uuid),
            // Mojang cannot always name a player, and last seen times and join dates do without them.
            (UuidUse::Seen { .. } | UuidUse::Left { .. } | UuidUse::JoinDate(_), Err(_)) => vec![],
            (UuidUse::JoinDate(at), Ok(uuid)) => self.joined_by_uuid(&uuid, at, now),
            (UuidUse::Ban(request), uuid) => self.ban_found(request, &player, uuid, now),
            (
                UuidUse::Unban {
                    officer,
                    interaction,
                },
                uuid,
            ) => self.unban_found(officer, interaction.token, &player, uuid),
            (UuidUse::JoinRequest, uuid) => self.join_request_checked(&player, uuid, now),
            (UuidUse::Joined(at), uuid) => self.join_checked(&player, uuid, at, now),
            (
                UuidUse::LinkCode {
                    member,
                    token,
                    chat,
                },
                uuid,
            ) => self.link_code_found(member, token, chat, &player, uuid, now),
            (
                UuidUse::ForceLink {
                    admin,
                    member,
                    token,
                },
                uuid,
            ) => self.force_link_found(admin, member, token, &player, uuid),
            (UuidUse::Mute(until), uuid) => self.mute_found(uuid, until, now),
            (UuidUse::Unlink(requester), uuid) => self.unlink_found(requester, &player, uuid, now),
            (UuidUse::Stored, _) => vec![],
            (UuidUse::Hypixel(waiter), uuid) => {
                let outcomes = self.lookups.uuid_found(waiter, player, uuid, now);
                self.lookup_outcomes(outcomes, now)
            }
        }
    }

    // The adapter downloads a head by UUID, so a known UUID spares it a Mojang request.
    pub(super) fn head_uuids(&self, actions: &mut [Action]) {
        for action in actions {
            let card = match action {
                Action::PostCard { card, .. }
                | Action::PostJoinRequest { card, .. }
                | Action::PostSignUp { card, .. }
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

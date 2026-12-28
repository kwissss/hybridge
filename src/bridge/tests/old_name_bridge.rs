// A bridge with role sync, whose member list shows the old name of a member who renamed. It keeps a
// record of each kind about two members, so a test sees everything that it takes from them.
use super::auto_links::link;
use super::coleweight_gains::gained;
use super::members_page::{BRIDGE_ACCOUNT, fetches};
use super::name_changes::{members_with_dots, reconnect, role_syncs, synced_roles};
use super::*;

const DAY: u64 = 86_400;
pub(super) const GUILD_MEMBER: NonZeroU64 = NonZeroU64::new(900).unwrap();
const MEMBER_RANK: NonZeroU64 = NonZeroU64::new(901).unwrap();

// A stored name and its age in seconds. A name of more than 14 days finds no UUID.
pub(super) type Named = (PlayerUuid, &'static str, u64);
pub(super) const TOO_OLD: Named = (STEVE, "OldSteve", 15 * DAY);
pub(super) const NEW_NAME: Named = (STEVE, "Steve", DAY);

pub(super) fn guild_named(name: &str, members: &[PlayerUuid]) -> Event {
    let members: Vec<String> = (members.iter())
        .map(|uuid| format!(r#"{{"uuid":"{uuid}","rank":"Recruit","joined":1700000000000}}"#))
        .collect();
    let members = members.join(",");
    let ranks = r#"[{"name":"Member","priority":1},{"name":"Recruit","priority":2}]"#;
    let guild = format!(r#"{{"name":"{name}","members":[{members}],"ranks":{ranks}}}"#);
    let body = format!(r#"{{"success":true,"guild":{guild}}}"#);
    fetched(Fetch::Guild(BRIDGE_ACCOUNT), &body)
}

// The Hypixel API's answer about the guild that the member list names.
pub(super) fn guild_of(members: &[PlayerUuid]) -> Event {
    guild_named("Quiet Harbor Lanterns", members)
}

pub(super) fn refused_key() -> Event {
    let body = r#"{"success":false,"cause":"Invalid API key"}"#;
    fetched_with_limit(Fetch::Guild(BRIDGE_ACCOUNT), 403, body, None)
}

fn linked(uuid: PlayerUuid, member: u64) -> Link {
    Link {
        uuid,
        ..link(member, "Linked")
    }
}

// Steve and Bob are linked to these Discord members, and the bridge keeps a record of each kind
// about both.
pub(super) const STEVE_ON_DISCORD: u64 = 7;
pub(super) const BOB_ON_DISCORD: u64 = 8;

pub(super) fn kept(names: &[Named], last_seen: &[PlayerUuid]) -> Kept {
    let both = [STEVE, BOB];
    let member = || Rank::from("Member");
    Kept {
        links: vec![linked(STEVE, STEVE_ON_DISCORD), linked(BOB, BOB_ON_DISCORD)],
        player_names: (names.iter())
            .map(|(uuid, name, age)| PlayerName {
                uuid: *uuid,
                name: (*name).into(),
                at: wall(0) - Duration::from_secs(*age),
            })
            .collect(),
        last_seen: (last_seen.iter())
            .map(|uuid| Seen {
                uuid: *uuid,
                at: wall(0) - Duration::from_secs(DAY),
            })
            .collect(),
        rank_holds: both.to_vec(),
        skyblock_levels: both
            .map(|uuid| SkyBlockLevel {
                uuid,
                level: 200,
                at: wall(0),
            })
            .into(),
        given_ranks: both
            .map(|uuid| GivenRank {
                uuid,
                rank: member(),
            })
            .into(),
        grace_periods: both
            .map(|uuid| GracePeriod {
                uuid,
                rank: member(),
                place: 500,
                until: wall(DAY),
                met: None,
            })
            .into(),
        pending_demotions: both
            .map(|uuid| PendingDemotion {
                uuid,
                from: member(),
                to: "Recruit".into(),
                needed: 500,
                place: None,
            })
            .into(),
        // The gains of a player outside the guild stay for 30 days.
        coleweight: gained(&both.map(|uuid| (uuid, 31, 5.0))),
        ..guild_data_read()
    }
}

// The bridge with role sync, 2 minutes after its login.
pub(super) struct Bridge {
    core: Core,
    pub now: Instant,
    // Since the test last looked.
    pub actions: Vec<Action>,
}

impl Bridge {
    pub(super) fn new(start: (Settings, Kept)) -> Self {
        let (settings, kept) = start;
        let (mut core, now) = ready_core_with((synced_roles(settings), kept));
        core.handle(bot_has_role_sync_permissions(), now);
        Self {
            core,
            now: now + Duration::from_secs(120),
            actions: Vec::new(),
        }
    }

    // The role worker finishes each job at once.
    pub(super) fn handle(&mut self, event: Event) -> &mut Self {
        let mut events = vec![event];
        while let Some(event) = events.pop() {
            let actions = self.core.handle(event, self.now);
            let jobs = actions.iter().filter(|action| {
                matches!(
                    action,
                    Action::SyncRoles(_) | Action::ReadLinkedMembers { .. }
                )
            });
            events.extend(jobs.map(|_| Event::RoleJobDone));
            self.actions.extend(actions);
        }
        self
    }

    // A new login reads a member list with these names.
    pub(super) fn list(&mut self, names: &[&str]) -> &mut Self {
        let actions = reconnect(&mut self.core, &mut self.now);
        self.actions.extend(actions);
        self.listed(names)
    }

    pub(super) fn listed(&mut self, names: &[&str]) -> &mut Self {
        for event in members_with_dots(names, false) {
            self.handle(event);
        }
        self
    }

    // Mojang gives no player to the names that the bridge does not know.
    pub(super) fn list_with_old_names(&mut self, names: &[&str]) -> &mut Self {
        let before = self.actions.len();
        self.list(names);
        let answers: Vec<Event> = (fetches(&self.actions[before..]).into_iter())
            .filter_map(|fetch| match fetch {
                Fetch::UuidOfName(name) => Some(no_player(name)),
                Fetch::UuidsOfNames(_) => Some(fetched(fetch.clone(), "[]")),
                _ => None,
            })
            .collect();
        for answer in answers {
            self.handle(answer);
        }
        self
    }

    pub(super) fn wait(&mut self, time: Duration) -> &mut Self {
        for _ in 0..time.as_secs() {
            self.now += Duration::from_secs(1);
            self.handle(Event::Tick);
        }
        self
    }

    pub(super) fn forget(&mut self) -> &mut Self {
        self.actions.clear();
        self
    }

    pub(super) fn guild_data_reads(&self) -> usize {
        let asked = fetches(&self.actions).into_iter();
        asked
            .filter(|fetch| **fetch == Fetch::Guild(BRIDGE_ACCOUNT))
            .count()
    }

    pub(super) fn reads_the_list(&self) -> bool {
        (self.actions).contains(&Action::SendInGame("g members".into()))
    }

    pub(super) fn syncs_of(&self, member: u64) -> impl Iterator<Item = &MemberSync> {
        role_syncs(&self.actions)
            .into_iter()
            .filter_map(move |action| match action {
                Action::SyncRoles(sync) if sync.member.get() == member => Some(sync),
                _ => None,
            })
    }

    pub(super) fn gets_the_roles(&self, member: u64) -> bool {
        (self.syncs_of(member)).any(|sync| sync.add == [GUILD_MEMBER, MEMBER_RANK])
    }

    pub(super) fn loses_the_roles(&self, member: u64) -> bool {
        (self.syncs_of(member)).any(|sync| !sync.remove.is_empty())
    }

    // What the bridge took from the player: the roles, and each record that it deleted.
    pub(super) fn lost(&self, uuid: PlayerUuid) -> Vec<&'static str> {
        let member = if uuid == STEVE {
            STEVE_ON_DISCORD
        } else {
            BOB_ON_DISCORD
        };
        let mut lost: Vec<&str> = (self.loses_the_roles(member).then_some("roles"))
            .into_iter()
            .collect();
        for action in &self.actions {
            let Action::Save(part) = action else {
                continue;
            };
            let removed = match part {
                Part::LastSeen(changes) => &changes.removed,
                Part::RankHolds(changes) => &changes.removed,
                Part::SkyBlockLevels(changes) => &changes.removed,
                Part::GivenRanks(changes) => &changes.removed,
                Part::GracePeriods(changes) => &changes.removed,
                Part::PendingDemotions(changes) => &changes.removed,
                Part::Coleweight(ColeweightChange::Forgotten(removed)) => removed,
                _ => continue,
            };
            if removed.contains(&uuid) {
                lost.push(part.name());
            }
        }
        lost.sort_unstable();
        lost
    }
}

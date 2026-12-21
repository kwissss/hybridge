use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use rusqlite::params;

use super::{ReadError, Store, discord_id, player_uuid, sql_id, unix};
use crate::bridge::{Invite, Link, PlayerUuid, Rank, Refusal, WaitingRemovals};

impl Store {
    pub(super) fn links(&self) -> Result<Vec<Link>, ReadError> {
        self.rows(
            "links",
            "SELECT discord, uuid FROM links ORDER BY discord",
            [],
            |row| {
                let uuid = player_uuid(row.get(1)?);
                Ok(uuid
                    .zip(discord_id(row.get(0)?))
                    .map(|(uuid, discord)| Link { discord, uuid }))
            },
        )
    }

    pub(super) fn save_links(&self, links: &[Link]) -> rusqlite::Result<()> {
        self.write("links", |transaction| {
            transaction.execute("DELETE FROM links", [])?;
            let mut insert = transaction
                .prepare("INSERT OR REPLACE INTO links (discord, uuid) VALUES (?1, ?2)")?;
            for link in links {
                insert.execute(params![sql_id(link.discord), link.uuid])?;
            }
            Ok(())
        })
    }

    pub(super) fn link_notices(&self) -> Result<Vec<Link>, ReadError> {
        self.rows(
            "link notices",
            "SELECT discord, uuid FROM link_notices ORDER BY discord",
            [],
            |row| {
                let uuid = player_uuid(row.get(1)?);
                Ok(uuid
                    .zip(discord_id(row.get(0)?))
                    .map(|(uuid, discord)| Link { discord, uuid }))
            },
        )
    }

    pub(super) fn save_link_notices(&self, notices: &[Link]) -> rusqlite::Result<()> {
        self.write("link notices", |transaction| {
            transaction.execute("DELETE FROM link_notices", [])?;
            let mut insert = transaction
                .prepare("INSERT OR REPLACE INTO link_notices (discord, uuid) VALUES (?1, ?2)")?;
            for link in notices {
                insert.execute(params![sql_id(link.discord), link.uuid])?;
            }
            Ok(())
        })
    }

    pub(super) fn link_refusals(&self) -> Result<Vec<Refusal>, ReadError> {
        self.rows(
            "link refusals",
            "SELECT uuid, discord, named FROM link_refusals ORDER BY place",
            [],
            |row| {
                let (uuid, named) = (player_uuid(row.get(0)?), row.get(2)?);
                Ok(uuid
                    .zip(discord_id(row.get(1)?))
                    .map(|(uuid, member)| Refusal {
                        uuid,
                        member,
                        named,
                    }))
            },
        )
    }

    pub(super) fn save_link_refusals(&self, refusals: &[Refusal]) -> rusqlite::Result<()> {
        self.write("link refusals", |transaction| {
            transaction.execute("DELETE FROM link_refusals", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO link_refusals (uuid, discord, named, place) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (place, refusal) in (0_i64..).zip(refusals) {
                insert.execute(params![
                    refusal.uuid,
                    sql_id(refusal.member),
                    refusal.named,
                    place
                ])?;
            }
            Ok(())
        })
    }

    // The core has no clock of its own, so the store keeps each mute's end as Unix time and
    // the core gets the time left.
    pub(super) fn mutes(&self, now: SystemTime) -> Result<Vec<(PlayerUuid, Duration)>, ReadError> {
        let now = unix(now);
        self.rows(
            "mutes",
            "SELECT uuid, until FROM mutes WHERE until > ?1 ORDER BY place",
            [now],
            |row| {
                let until: i64 = row.get(1)?;
                let left = Duration::from_secs(until.saturating_sub(now).unsigned_abs());
                Ok(player_uuid(row.get(0)?).map(|uuid| (uuid, left)))
            },
        )
    }

    pub(super) fn save_mutes(
        &self,
        mutes: &[(PlayerUuid, Duration)],
        now: SystemTime,
    ) -> rusqlite::Result<()> {
        let now = unix(now);
        self.write("mutes", |transaction| {
            transaction.execute("DELETE FROM mutes", [])?;
            let mut insert = transaction
                .prepare("INSERT OR REPLACE INTO mutes (uuid, until, place) VALUES (?1, ?2, ?3)")?;
            for (place, (uuid, left)) in (0_i64..).zip(mutes) {
                let left = i64::try_from(left.as_secs()).unwrap_or(i64::MAX);
                insert.execute(params![uuid, now.saturating_add(left), place])?;
            }
            Ok(())
        })
    }

    pub(super) fn given_join_roles(&self) -> Result<Vec<(PlayerUuid, NonZeroU64)>, ReadError> {
        self.rows(
            "the given join roles",
            "SELECT uuid, role FROM given_join_roles ORDER BY place",
            [],
            |row| {
                let uuid = player_uuid(row.get(0)?);
                Ok(uuid.zip(discord_id(row.get(1)?)))
            },
        )
    }

    pub(super) fn save_given_join_roles(
        &self,
        given: &[(PlayerUuid, NonZeroU64)],
    ) -> rusqlite::Result<()> {
        self.write("the given join roles", |transaction| {
            transaction.execute("DELETE FROM given_join_roles", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO given_join_roles (uuid, role, place) VALUES (?1, ?2, ?3)",
            )?;
            for (place, (uuid, role)) in (0_i64..).zip(given) {
                insert.execute(params![uuid, sql_id(*role), place])?;
            }
            Ok(())
        })
    }

    // A row without a member is a role that the bridge no longer manages. A member's row names
    // in `unlinked` the player of the removed link, or none when the bridge no longer manages
    // the role.
    pub(super) fn waiting_role_removals(&self) -> Result<WaitingRemovals, ReadError> {
        let rows = self.rows(
            "the waiting role removals",
            "SELECT member, role, unlinked FROM waiting_role_removals ORDER BY place",
            [],
            |row| {
                let role = discord_id(row.get(1)?);
                let unlinked = match row.get::<_, Option<String>>(2)? {
                    None => Some(None),
                    Some(text) => player_uuid(text).map(Some),
                };
                Ok(match row.get::<_, Option<i64>>(0)? {
                    None => role.map(|role| (None, role)),
                    Some(member) => (discord_id(member).zip(unlinked))
                        .zip(role)
                        .map(|(member, role)| (Some(member), role)),
                })
            },
        )?;
        let mut waiting = WaitingRemovals::default();
        for (member, role) in rows {
            let roles = match member {
                None => &mut waiting.dropped,
                Some((member, unlinked)) => {
                    let at = (waiting.members.iter())
                        .position(|(m, _, u)| (*m, *u) == (member, unlinked));
                    match at {
                        Some(at) => &mut waiting.members[at].1,
                        None => {
                            waiting.members.push((member, Vec::new(), unlinked));
                            &mut waiting.members.last_mut().unwrap().1
                        }
                    }
                }
            };
            if !roles.contains(&role) {
                roles.push(role);
            }
        }
        Ok(waiting)
    }

    pub(super) fn save_waiting_role_removals(
        &self,
        waiting: &WaitingRemovals,
    ) -> rusqlite::Result<()> {
        let dropped = waiting.dropped.iter().map(|&role| (None, role, None));
        let members = (waiting.members.iter()).flat_map(|(member, roles, unlinked)| {
            roles.iter().map(|&role| (Some(*member), role, *unlinked))
        });
        let rows: Vec<(Option<NonZeroU64>, NonZeroU64, Option<PlayerUuid>)> =
            dropped.chain(members).collect();
        self.write("the waiting role removals", |transaction| {
            transaction.execute("DELETE FROM waiting_role_removals", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO waiting_role_removals (member, role, unlinked, place) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (place, (member, role, unlinked)) in (0_i64..).zip(rows) {
                insert.execute(params![member.map(sql_id), sql_id(role), unlinked, place])?;
            }
            Ok(())
        })
    }
}

impl Store {
    // An invite that ended while the bridge was off is gone at start.
    pub(super) fn invites(&self, now: SystemTime) -> Result<Vec<Invite>, ReadError> {
        let now = unix(now);
        self.rows(
            "invites",
            "SELECT uuid, officer, rank, until FROM invites WHERE until > ?1 ORDER BY place",
            [now],
            |row| {
                let until: i64 = row.get(3)?;
                let uuid = player_uuid(row.get(0)?);
                let rank: Option<String> = row.get(2)?;
                Ok(uuid
                    .zip(discord_id(row.get(1)?))
                    .map(|(uuid, officer)| Invite {
                        uuid,
                        officer,
                        rank: rank.map(Rank::from),
                        left: Duration::from_secs(until.saturating_sub(now).unsigned_abs()),
                    }))
            },
        )
    }

    pub(super) fn save_invites(&self, invites: &[Invite], now: SystemTime) -> rusqlite::Result<()> {
        let now = unix(now);
        self.write("invites", |transaction| {
            transaction.execute("DELETE FROM invites", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO invites (uuid, officer, rank, until, place) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (place, invite) in (0_i64..).zip(invites) {
                let left = i64::try_from(invite.left.as_secs()).unwrap_or(i64::MAX);
                insert.execute(params![
                    invite.uuid,
                    sql_id(invite.officer),
                    invite.rank.as_ref().map(Rank::as_str),
                    now.saturating_add(left),
                    place
                ])?;
            }
            Ok(())
        })
    }
}

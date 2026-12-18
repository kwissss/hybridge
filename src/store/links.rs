use std::time::{Duration, SystemTime};

use rusqlite::params;

use super::{Store, discord_id, sql_id, unix};
use crate::bridge::{Link, Refusal};

impl Store {
    pub(super) fn links(&self) -> Vec<Link> {
        self.rows(
            "links",
            "SELECT discord, uuid, minecraft FROM links ORDER BY rowid",
            [],
            |row| {
                let (uuid, minecraft) = (row.get(1)?, row.get(2)?);
                Ok(discord_id(row.get(0)?).map(|discord| Link {
                    discord,
                    uuid,
                    minecraft,
                }))
            },
        )
    }

    pub(super) fn save_links(&self, links: &[Link]) {
        self.write("links", |transaction| {
            transaction.execute("DELETE FROM links", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO links (discord, uuid, minecraft) VALUES (?1, ?2, ?3)",
            )?;
            for link in links {
                insert.execute(params![sql_id(link.discord), link.uuid, link.minecraft])?;
            }
            Ok(())
        });
    }

    pub(super) fn link_notices(&self) -> Vec<Link> {
        self.rows(
            "link notices",
            "SELECT discord, uuid, minecraft FROM link_notices ORDER BY rowid",
            [],
            |row| {
                let (uuid, minecraft) = (row.get(1)?, row.get(2)?);
                Ok(discord_id(row.get(0)?).map(|discord| Link {
                    discord,
                    uuid,
                    minecraft,
                }))
            },
        )
    }

    pub(super) fn save_link_notices(&self, notices: &[Link]) {
        self.write("link notices", |transaction| {
            transaction.execute("DELETE FROM link_notices", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO link_notices (discord, uuid, minecraft) \
                 VALUES (?1, ?2, ?3)",
            )?;
            for link in notices {
                insert.execute(params![sql_id(link.discord), link.uuid, link.minecraft])?;
            }
            Ok(())
        });
    }

    pub(super) fn link_refusals(&self) -> Vec<Refusal> {
        self.rows(
            "link refusals",
            "SELECT uuid, discord, named FROM link_refusals ORDER BY rowid",
            [],
            |row| {
                let (uuid, named) = (row.get(0)?, row.get(2)?);
                Ok(discord_id(row.get(1)?).map(|member| Refusal {
                    uuid,
                    member,
                    named,
                }))
            },
        )
    }

    pub(super) fn save_link_refusals(&self, refusals: &[Refusal]) {
        self.write("link refusals", |transaction| {
            transaction.execute("DELETE FROM link_refusals", [])?;
            let mut insert = transaction.prepare(
                "INSERT OR REPLACE INTO link_refusals (uuid, discord, named) \
                 VALUES (?1, ?2, ?3)",
            )?;
            for refusal in refusals {
                insert.execute(params![refusal.uuid, sql_id(refusal.member), refusal.named])?;
            }
            Ok(())
        });
    }

    // The core has no clock of its own, so the store keeps each mute's end as Unix time and
    // the core gets the time left.
    pub(super) fn mutes(&self, now: SystemTime) -> Vec<(String, Duration)> {
        let now = unix(now);
        self.rows(
            "mutes",
            "SELECT uuid, until FROM mutes WHERE until > ?1",
            [now],
            |row| {
                let until: i64 = row.get(1)?;
                Ok(Some((
                    row.get(0)?,
                    Duration::from_secs(until.saturating_sub(now).unsigned_abs()),
                )))
            },
        )
    }

    pub(super) fn save_mutes(&self, mutes: &[(String, Duration)], now: SystemTime) {
        let now = unix(now);
        self.write("mutes", |transaction| {
            transaction.execute("DELETE FROM mutes", [])?;
            let mut insert = transaction
                .prepare("INSERT OR REPLACE INTO mutes (uuid, until) VALUES (?1, ?2)")?;
            for (uuid, left) in mutes {
                let left = i64::try_from(left.as_secs()).unwrap_or(i64::MAX);
                insert.execute(params![uuid, now.saturating_add(left)])?;
            }
            Ok(())
        });
    }
}

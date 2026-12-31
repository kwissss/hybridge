// What the player history does while its volume is nearly full. hybridge.db is on the same volume, so
// the history leaves it the last space.
use std::time::SystemTime;

use rusqlite::Transaction;

use super::{delete_old, free_pages};
use crate::bridge::PlayerHistoryNews;
use crate::config::PlayerHistoryKeep;

// A quarter of the volume that the chart asks for. A delete needs free space for its journal, so the
// history must act long before the volume is full.
const LEFT_FREE: u64 = 64 << 20;

pub struct Room {
    keep: PlayerHistoryKeep,
    now: SystemTime,
    nearly_full: bool,
    // What the core hears about it.
    pub short: Option<PlayerHistoryNews>,
}

impl Room {
    pub fn new(keep: PlayerHistoryKeep, now: SystemTime, free: u64) -> Self {
        Self {
            keep,
            now,
            nearly_full: free < LEFT_FREE,
            short: None,
        }
    }

    // Whether a new record with so many bytes can go into the file. On a nearly full volume the file
    // must not grow, so the record takes the place of the oldest ones. No more of them go than it
    // needs, because another program can have filled the disk. The other records of the same answer
    // are from the same time, `at`, and stay.
    pub fn make(
        &mut self,
        transaction: &Transaction<'_>,
        bytes: usize,
        at: i64,
    ) -> rusqlite::Result<bool> {
        if !self.nearly_full {
            return Ok(true);
        }
        delete_old(transaction, self.keep, self.now)?;
        let page: i64 = transaction.query_row("PRAGMA page_size", [], |row| row.get(0))?;
        let needed = i64::try_from(bytes).unwrap_or(i64::MAX);
        let missing = needed - free_pages(transaction)? * page;
        if missing <= 0 {
            return Ok(true);
        }
        if self.keep == PlayerHistoryKeep::Forever {
            self.short = Some(PlayerHistoryNews::NothingStored);
            return Ok(false);
        }
        let stored: i64 = transaction.query_row(
            "SELECT coalesce(sum(length(data)), 0) FROM player_reads WHERE last_at < ?1",
            [at],
            |row| row.get(0),
        )?;
        // A history that is smaller than one record frees nothing worth its loss.
        if stored < missing {
            return Ok(true);
        }
        self.short = Some(PlayerHistoryNews::OldestDeleted);
        // Small records share a page, which is free only once all of them are gone. So the bytes
        // count, and not the free pages.
        let mut deleted = 0;
        while deleted < missing {
            deleted += transaction.query_row(
                "DELETE FROM player_reads
                 WHERE id = (SELECT id FROM player_reads WHERE last_at < ?1
                             ORDER BY last_at, id LIMIT 1)
                 RETURNING length(data)",
                [at],
                |row| row.get::<_, i64>(0),
            )?;
        }
        Ok(true)
    }
}

use std::time::{Duration, UNIX_EPOCH};

use rusqlite::{OptionalExtension, params};
use tracing::warn;

use super::{Store, discord_id, sql_id, unix};
use crate::bridge::MotdSchedule;

// A MOTD line holds no line break, so the lines are kept as one text.
fn lines(text: &str) -> Vec<String> {
    text.lines().map(String::from).collect()
}

impl Store {
    pub fn motd_schedule(&self) -> Option<MotdSchedule> {
        let time =
            |seconds: i64| UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or(0));
        self.connection()
            .query_row(
                "SELECT lines, start_at, end_at, officer, previous FROM motd_schedule",
                [],
                |row| {
                    let (text, start) = (row.get::<_, String>(0)?, row.get(1)?);
                    let end = row.get::<_, Option<i64>>(2)?;
                    let previous = row.get::<_, Option<String>>(4)?;
                    Ok(discord_id(row.get(3)?).map(|officer| MotdSchedule {
                        lines: lines(&text),
                        start: time(start),
                        end: end.map(time),
                        officer,
                        previous: previous.as_deref().map(lines),
                    }))
                },
            )
            .optional()
            .inspect_err(|err| warn!(error = %err, "cannot read the MOTD schedule"))
            .ok()
            .flatten()
            .flatten()
    }

    pub fn save_motd_schedule(&self, schedule: Option<&MotdSchedule>) {
        self.write("the MOTD schedule", |transaction| {
            transaction.execute("DELETE FROM motd_schedule", [])?;
            if let Some(schedule) = schedule {
                transaction.execute(
                    "INSERT INTO motd_schedule (id, lines, start_at, end_at, officer, previous) \
                     VALUES (1, ?1, ?2, ?3, ?4, ?5)",
                    params![
                        schedule.lines.join("\n"),
                        unix(schedule.start),
                        schedule.end.map(unix),
                        sql_id(schedule.officer),
                        schedule.previous.as_ref().map(|lines| lines.join("\n")),
                    ],
                )?;
            }
            Ok(())
        });
    }
}

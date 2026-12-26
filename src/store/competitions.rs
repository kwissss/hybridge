use std::collections::HashMap;
use std::time::SystemTime;

use rusqlite::params;

use super::coleweight::MEASURE;
use super::{ReadError, Store, discord_id, player_uuid, sql_id, time, unix};
use crate::bridge::{Competition, CompetitionChange, MessageRef, PlayerUuid, Stage};

// The IDs of competitions are Unix times, so they fit SQLite's signed integers.
fn sql(id: u64) -> i64 {
    i64::try_from(id).unwrap_or(i64::MAX)
}

fn id_of(id: i64) -> u64 {
    u64::try_from(id).unwrap_or_default()
}

fn by_competition<T, C: FromIterator<T>>(rows: Vec<(u64, T)>) -> HashMap<u64, C> {
    let mut groups: HashMap<u64, Vec<T>> = HashMap::new();
    for (id, row) in rows {
        groups.entry(id).or_default().push(row);
    }
    (groups.into_iter())
        .map(|(id, rows)| (id, rows.into_iter().collect()))
        .collect()
}

// The column takes no NULL, so 0 stands for no line.
fn line_due(seconds: i64) -> Option<SystemTime> {
    (seconds > 0).then(|| time(seconds))
}

impl Store {
    pub(super) fn competitions(&self) -> Result<Vec<Competition>, ReadError> {
        let sign_ups = self.rows(
            "the sign-ups of the competitions",
            "SELECT competition, uuid FROM competition_sign_ups",
            [],
            |row| {
                let id = id_of(row.get(0)?);
                Ok(player_uuid(row.get(1)?).map(|uuid| (id, uuid)))
            },
        )?;
        let removed_players = self.rows(
            "the removed players of the competitions",
            "SELECT competition, uuid FROM competition_removed_players",
            [],
            |row| {
                let id = id_of(row.get(0)?);
                Ok(player_uuid(row.get(1)?).map(|uuid| (id, uuid)))
            },
        )?;
        let standings = self.rows(
            "the results of the competitions",
            "SELECT competition, uuid, gain FROM competition_standings ORDER BY uuid",
            [],
            |row| {
                let (id, gain) = (id_of(row.get(0)?), row.get(2)?);
                Ok(player_uuid(row.get(1)?).map(|uuid| (id, (uuid, gain))))
            },
        )?;
        let mut sign_ups = by_competition(sign_ups);
        let mut removed_players = by_competition(removed_players);
        let mut standings: HashMap<u64, Vec<(PlayerUuid, f64)>> = by_competition(standings);
        self.rows(
            "the competitions",
            "SELECT id, name, first, last, first_set, stage, channel, message, post_due, \
             line_due, unread, sign_up_until FROM competitions WHERE measure = ?1 ORDER BY id",
            [MEASURE],
            |row| {
                let id = id_of(row.get(0)?);
                let word: String = row.get(5)?;
                let (channel, message): (Option<i64>, Option<i64>) = (row.get(6)?, row.get(7)?);
                let card = channel
                    .and_then(discord_id)
                    .zip(message.and_then(discord_id));
                let stage = Stage::ALL.into_iter().find(|stage| stage.name() == word);
                let competition = Competition {
                    id,
                    name: row.get(1)?,
                    first: time(row.get(2)?),
                    last: time(row.get(3)?),
                    sign_up_until: row.get::<_, Option<i64>>(11)?.map(time),
                    first_set: time(row.get(4)?),
                    stage: stage.unwrap_or(Stage::Planned),
                    sign_ups: sign_ups.remove(&id).unwrap_or_default(),
                    removed_players: removed_players.remove(&id).unwrap_or_default(),
                    card: card.map(|(channel, message)| MessageRef { channel, message }),
                    post_due: row.get(8)?,
                    line_due: line_due(row.get(9)?),
                    standings: standings.remove(&id).unwrap_or_default(),
                    unread: row.get(10)?,
                };
                Ok(stage.map(|_| competition))
            },
        )
    }

    pub(super) fn save_competitions(&self, change: &CompetitionChange) -> rusqlite::Result<()> {
        let removed = match change {
            CompetitionChange::Written(competition) => std::slice::from_ref(&competition.id),
            CompetitionChange::Removed(removed) => removed,
        };
        self.write("the competitions", |transaction| {
            for (table, column) in [
                ("competitions", "id"),
                ("competition_sign_ups", "competition"),
                ("competition_removed_players", "competition"),
                ("competition_standings", "competition"),
            ] {
                let mut delete =
                    transaction.prepare(&format!("DELETE FROM {table} WHERE {column} = ?1"))?;
                for id in removed {
                    delete.execute([sql(*id)])?;
                }
            }
            let CompetitionChange::Written(competition) = change else {
                return Ok(());
            };
            let id = sql(competition.id);
            transaction.execute(
                "INSERT INTO competitions (id, name, measure, first, last, first_set, stage, \
                 channel, message, post_due, line_due, unread, sign_up_until) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    competition.name,
                    MEASURE,
                    unix(competition.first),
                    unix(competition.last),
                    unix(competition.first_set),
                    competition.stage.name(),
                    competition.card.map(|card| sql_id(card.channel)),
                    competition.card.map(|card| sql_id(card.message)),
                    competition.post_due,
                    competition.line_due.map_or(0, unix),
                    competition.unread,
                    competition.sign_up_until.map(unix)
                ],
            )?;
            let mut insert = transaction
                .prepare("INSERT INTO competition_sign_ups (competition, uuid) VALUES (?1, ?2)")?;
            for uuid in &competition.sign_ups {
                insert.execute(params![id, uuid])?;
            }
            let mut insert = transaction.prepare(
                "INSERT INTO competition_removed_players (competition, uuid) VALUES (?1, ?2)",
            )?;
            for uuid in &competition.removed_players {
                insert.execute(params![id, uuid])?;
            }
            let mut insert = transaction.prepare(
                "INSERT INTO competition_standings (competition, uuid, gain) VALUES (?1, ?2, ?3)",
            )?;
            for (uuid, gain) in &competition.standings {
                insert.execute(params![id, uuid, gain])?;
            }
            Ok(())
        })
    }
}

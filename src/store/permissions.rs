use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id};
use crate::bridge::{Rank, RolePermissions};

impl Store {
    pub(super) fn role_permissions(&self) -> Result<Vec<RolePermissions>, ReadError> {
        let commands: Vec<(i64, String)> = self.rows(
            "role commands",
            "SELECT role, command FROM role_commands ORDER BY place",
            [],
            |row| Ok(Some((row.get(0)?, row.get(1)?))),
        )?;
        self.rows(
            "role permissions",
            "SELECT role, rank_ceiling FROM role_permissions ORDER BY place",
            [],
            |row| {
                let role: i64 = row.get(0)?;
                let rank_ceiling: Option<String> = row.get(1)?;
                Ok(discord_id(role).map(|id| RolePermissions {
                    role: id,
                    commands: commands
                        .iter()
                        .filter(|(of, _)| *of == role)
                        .map(|(_, command)| command.clone())
                        .collect(),
                    rank_ceiling: rank_ceiling.map(Rank::from),
                }))
            },
        )
    }

    pub(super) fn save_role_permissions(&self, rows: &[RolePermissions]) -> rusqlite::Result<()> {
        self.write("role permissions", |transaction| {
            transaction.execute("DELETE FROM role_permissions", [])?;
            transaction.execute("DELETE FROM role_commands", [])?;
            let mut role = transaction.prepare(
                "INSERT INTO role_permissions (role, rank_ceiling, place) VALUES (?1, ?2, ?3)",
            )?;
            let mut command = transaction.prepare(
                "INSERT OR REPLACE INTO role_commands (role, command, place) VALUES (?1, ?2, ?3)",
            )?;
            let mut places = 0_i64..;
            for (place, row) in (0_i64..).zip(rows) {
                role.execute(params![
                    sql_id(row.role),
                    row.rank_ceiling.as_ref().map(Rank::as_str),
                    place
                ])?;
                for (place, name) in places.by_ref().zip(&row.commands) {
                    command.execute(params![sql_id(row.role), name, place])?;
                }
            }
            Ok(())
        })
    }
}

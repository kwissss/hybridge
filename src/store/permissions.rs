use rusqlite::params;

use super::{Store, discord_id, sql_id};
use crate::bridge::RolePermissions;

impl Store {
    pub(super) fn role_permissions(&self) -> Vec<RolePermissions> {
        self.rows(
            "role permissions",
            "SELECT role, commands, rank_ceiling FROM role_permissions ORDER BY rowid",
            [],
            |row| {
                let commands: String = row.get(1)?;
                let rank_ceiling = row.get(2)?;
                Ok(discord_id(row.get(0)?).map(|role| RolePermissions {
                    role,
                    commands: commands.split_whitespace().map(String::from).collect(),
                    rank_ceiling,
                }))
            },
        )
    }

    pub(super) fn save_role_permissions(&self, rows: &[RolePermissions]) -> rusqlite::Result<()> {
        self.write("role permissions", |transaction| {
            transaction.execute("DELETE FROM role_permissions", [])?;
            let mut insert = transaction.prepare(
                "INSERT INTO role_permissions (role, commands, rank_ceiling) VALUES (?1, ?2, ?3)",
            )?;
            for row in rows {
                insert.execute(params![
                    sql_id(row.role),
                    row.commands.join(" "),
                    row.rank_ceiling
                ])?;
            }
            Ok(())
        })
    }
}

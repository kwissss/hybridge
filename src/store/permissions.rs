use rusqlite::params;

use super::{ReadError, Store, discord_id, sql_id};
use crate::bridge::{Rank, RolePermissions};

impl Store {
    pub(super) fn role_permissions(&self) -> Result<Vec<RolePermissions>, ReadError> {
        let commands: Vec<(i64, String, bool)> = self.rows(
            "role commands",
            "SELECT role, command, allowed FROM role_commands ORDER BY place",
            [],
            |row| Ok(Some((row.get(0)?, row.get(1)?, row.get(2)?))),
        )?;
        let named = |role: i64, allowed: bool| {
            commands
                .iter()
                .filter(|(of, _, on)| *of == role && *on == allowed)
                .map(|(_, command, _)| command.clone())
                .collect()
        };
        self.rows(
            "role permissions",
            "SELECT role, rank_ceiling FROM role_permissions ORDER BY place",
            [],
            |row| {
                let role: i64 = row.get(0)?;
                let rank_ceiling: Option<String> = row.get(1)?;
                Ok(discord_id(role).map(|id| RolePermissions {
                    role: id,
                    commands: named(role, true),
                    turned_off: named(role, false),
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
                "INSERT OR REPLACE INTO role_commands (role, command, allowed, place) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut places = 0_i64..;
            for (place, row) in (0_i64..).zip(rows) {
                role.execute(params![
                    sql_id(row.role),
                    row.rank_ceiling.as_ref().map(Rank::as_str),
                    place
                ])?;
                let named = (row.commands.iter().map(|name| (name, true)))
                    .chain(row.turned_off.iter().map(|name| (name, false)));
                for (place, (name, allowed)) in places.by_ref().zip(named) {
                    command.execute(params![sql_id(row.role), name, allowed, place])?;
                }
            }
            Ok(())
        })
    }
}

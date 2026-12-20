use rusqlite::params;

use super::{ReadError, Store};
use crate::bridge::Recommended;

impl Store {
    pub(super) fn recommended_pressed(&self) -> Result<Vec<Recommended>, ReadError> {
        self.rows(
            "the pressed recommended items",
            "SELECT item FROM recommended_pressed ORDER BY place",
            [],
            |row| Ok(Recommended::from_name(&row.get::<_, String>(0)?)),
        )
    }

    pub(super) fn save_recommended_pressed(&self, items: &[Recommended]) -> rusqlite::Result<()> {
        self.write("the pressed recommended items", |transaction| {
            transaction.execute("DELETE FROM recommended_pressed", [])?;
            let mut insert = transaction
                .prepare("INSERT INTO recommended_pressed (item, place) VALUES (?1, ?2)")?;
            for (place, item) in (0_i64..).zip(items) {
                insert.execute(params![item.name(), place])?;
            }
            Ok(())
        })
    }
}

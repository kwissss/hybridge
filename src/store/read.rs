use rusqlite::OptionalExtension;
use tracing::warn;

use super::{ReadError, Store};

impl Store {
    // A row for which `row` gives no value is left out. The warning holds no value of it, because a
    // row can hold a name or a message.
    pub(super) fn rows<T>(
        &self,
        what: &'static str,
        sql: &str,
        params: impl rusqlite::Params,
        mut row: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<Option<T>>,
    ) -> Result<Vec<T>, ReadError> {
        let mut left_out = 0_usize;
        let read = self
            .connection()
            .prepare(sql)
            .and_then(|mut statement| {
                statement
                    .query_map(params, |found| row(found))?
                    .inspect(|found| left_out += usize::from(matches!(found, Ok(None))))
                    .filter_map(Result::transpose)
                    .collect()
            })
            .map_err(|err| ReadError { what, err })?;
        if left_out > 0 {
            warn!(
                what,
                rows = left_out,
                "left out the rows that cannot be read"
            );
        }
        Ok(read)
    }

    // The row of a table that holds one row at most.
    pub(super) fn single<T>(
        &self,
        what: &'static str,
        sql: &str,
        row: impl FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, ReadError> {
        self.connection()
            .query_row(sql, [], row)
            .optional()
            .map_err(|err| ReadError { what, err })
    }
}

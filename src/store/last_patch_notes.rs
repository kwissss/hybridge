use std::time::SystemTime;

use super::{ReadError, Store, time, unix};

impl Store {
    pub(super) fn last_patch_notes(&self) -> Result<Option<SystemTime>, ReadError> {
        let at = self.single(
            "the last patch notes",
            "SELECT at FROM last_patch_notes",
            |row| row.get(0),
        )?;
        Ok(at.map(time))
    }

    pub(super) fn save_last_patch_notes(&self, at: Option<SystemTime>) -> rusqlite::Result<()> {
        self.write("the last patch notes", |transaction| {
            transaction.execute("DELETE FROM last_patch_notes", [])?;
            if let Some(at) = at {
                transaction.execute(
                    "INSERT INTO last_patch_notes (id, at) VALUES (1, ?1)",
                    [unix(at)],
                )?;
            }
            Ok(())
        })
    }
}

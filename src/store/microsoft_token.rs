use super::{ReadError, Store};

impl Store {
    pub fn microsoft_token(&self) -> Result<Option<String>, ReadError> {
        self.single(
            "the Microsoft token",
            "SELECT token FROM microsoft_token",
            |row| row.get(0),
        )
    }

    pub fn save_microsoft_token(&self, token: &str) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO microsoft_token (id, token) VALUES (1, ?1)",
                [token],
            )?;
            Ok(())
        });
    }

    // A refresh that started before /logout must not bring the old account back, so the
    // refreshed token replaces only the token that it came from.
    pub fn replace_microsoft_token(&self, old: &str, new: &str) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute(
                "UPDATE microsoft_token SET token = ?2 WHERE id = 1 AND token = ?1",
                [old, new],
            )?;
            Ok(())
        });
    }

    pub fn clear_microsoft_token(&self) {
        let _ = self.write("the Microsoft token", |transaction| {
            transaction.execute("DELETE FROM microsoft_token", [])?;
            Ok(())
        });
    }
}

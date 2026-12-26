use super::DATABASE;

// A save deletes the whole table and writes the core's state, so the start stops on a failed
// read instead of starting without the rows.
#[derive(Debug)]
pub struct ReadError {
    pub(super) what: &'static str,
    pub(super) err: rusqlite::Error,
}

impl ReadError {
    // The error alone, for a caller that retries and so cannot tell the admin to start again.
    pub fn cause(&self) -> &rusqlite::Error {
        &self.err
    }
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cannot read {} from {DATABASE}: {}. Start again, or restore the file from a backup \
             if the error stays",
            self.what, self.err
        )
    }
}

impl std::error::Error for ReadError {}

use std::time::Duration;

use twilight_http::error::{Error, ErrorType};

// Discord's server errors and network errors often pass within seconds, so a request gets three
// more tries before it fails.
const WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

pub(super) async fn retried<T, F>(mut attempt: impl FnMut() -> F) -> Result<T, Error>
where
    F: Future<Output = Result<T, Error>>,
{
    let mut waits = WAITS.iter();
    loop {
        let err = match attempt().await {
            Ok(done) => return Ok(done),
            Err(err) => err,
        };
        match waits.next().filter(|_| passes(&err)) {
            Some(wait) => tokio::time::sleep(*wait).await,
            None => return Err(err),
        }
    }
}

fn passes(err: &Error) -> bool {
    match err.kind() {
        ErrorType::RequestError | ErrorType::RequestTimedOut => true,
        ErrorType::Response { status, .. } => status.is_server_error(),
        _ => false,
    }
}

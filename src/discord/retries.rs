use std::time::Duration;

use twilight_http::error::{Error, ErrorType};

// Discord's server errors and network errors often pass within seconds, so a request that Discord did
// not take gets three more tries before it fails.
const WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Failure {
    TimedOut,
    Unreached,
    ServerError,
    Refused,
}

pub(super) async fn retried<T, F>(mut attempt: impl FnMut() -> F) -> Result<T, Error>
where
    F: Future<Output = Result<T, Error>>,
{
    let mut failures = Vec::new();
    loop {
        let err = match attempt().await {
            Ok(done) => return Ok(done),
            Err(err) => err,
        };
        failures.push(failure(&err));
        match wait_after(&failures) {
            Some(wait) => tokio::time::sleep(wait).await,
            None => return Err(err),
        }
    }
}

fn failure(err: &Error) -> Failure {
    match err.kind() {
        ErrorType::RequestTimedOut => Failure::TimedOut,
        ErrorType::RequestError => Failure::Unreached,
        ErrorType::Response { status, .. } if status.is_server_error() => Failure::ServerError,
        _ => Failure::Refused,
    }
}

// The wait before the next try after these failed tries, or None when the request fails. Each
// retried request is a POST, and one that timed out may have reached Discord, so a retry can post
// it twice. twilight has no `enforce_nonce` to stop that, so a timeout gets one more try only.
pub(super) fn wait_after(failures: &[Failure]) -> Option<Duration> {
    let (last, earlier) = failures.split_last()?;
    let passes = matches!(
        last,
        Failure::TimedOut | Failure::Unreached | Failure::ServerError
    );
    let retried_a_timeout = earlier.contains(&Failure::TimedOut);
    WAITS
        .get(earlier.len())
        .copied()
        .filter(|_| passes && !retried_a_timeout)
}

#[cfg(test)]
mod tests {
    use super::{Failure, wait_after};

    // The tries of a request that fails the same way each time.
    fn tries(failure: Failure) -> usize {
        let mut failures = vec![failure];
        while wait_after(&failures).is_some() {
            failures.push(failure);
        }
        failures.len()
    }

    #[test]
    fn a_timed_out_post_is_tried_twice() {
        assert_eq!(tries(Failure::TimedOut), 2);
    }

    #[test]
    fn a_post_with_a_server_error_is_tried_four_times() {
        assert_eq!(tries(Failure::ServerError), 4);
    }

    #[test]
    fn a_post_that_did_not_reach_discord_is_tried_four_times() {
        assert_eq!(tries(Failure::Unreached), 4);
    }

    #[test]
    fn a_refused_post_is_tried_once() {
        assert_eq!(tries(Failure::Refused), 1);
    }

    #[test]
    fn a_timeout_after_a_server_error_ends_the_post_after_one_more_try() {
        let failures = [Failure::ServerError, Failure::TimedOut];
        assert!(wait_after(&failures).is_some());
        let failures = [
            Failure::ServerError,
            Failure::TimedOut,
            Failure::ServerError,
        ];
        assert_eq!(wait_after(&failures), None);
    }
}

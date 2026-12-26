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
    // An error answer without JSON, such as a gateway's HTML page.
    ErrorPage,
    // An error answer that never ended. `send_counted` tried the request again already.
    Unfinished,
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
        failures.push(failure(err.kind()));
        match wait_after(&failures) {
            Some(wait) => tokio::time::sleep(wait).await,
            None => return Err(err),
        }
    }
}

pub(super) fn failure(kind: &ErrorType) -> Failure {
    match kind {
        ErrorType::RequestTimedOut => Failure::TimedOut,
        ErrorType::RequestError => Failure::Unreached,
        ErrorType::Response { status, .. } if status.is_server_error() => Failure::ServerError,
        // Discord refuses with JSON, so an error answer without it comes from a server in front of
        // Discord. twilight keeps no status for it.
        ErrorType::Parsing { .. } => Failure::ErrorPage,
        ErrorType::RequestCanceled => Failure::Unfinished,
        _ => Failure::Refused,
    }
}

// The wait before the next try after these failed tries, or None when the request fails. A
// POST that timed out or got an error page may have reached Discord, so a retry can post it twice.
// twilight has no `enforce_nonce` to stop that, so such a failure gets one more try only. A block
// of the IP address also comes as an error page, and more tries would hold up the post queue.
pub(super) fn wait_after(failures: &[Failure]) -> Option<Duration> {
    let (last, earlier) = failures.split_last()?;
    let passes = matches!(
        last,
        Failure::TimedOut | Failure::Unreached | Failure::ServerError | Failure::ErrorPage
    );
    let may_have_posted =
        (earlier.iter()).any(|failure| matches!(failure, Failure::TimedOut | Failure::ErrorPage));
    WAITS
        .get(earlier.len())
        .copied()
        .filter(|_| passes && !may_have_posted)
}

#[cfg(test)]
mod tests {
    use twilight_http::error::ErrorType;
    use twilight_http::response::StatusCode;

    use super::{Failure, failure, wait_after};

    // An error answer with Discord's JSON body.
    fn answered(status: StatusCode) -> ErrorType {
        let body = r#"{"code":0,"message":"an error"}"#;
        ErrorType::Response {
            body: body.into(),
            error: serde_json::from_str(body).expect("the body is an error of Discord"),
            status,
        }
    }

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

    #[test]
    fn a_post_with_an_error_page_that_is_not_json_is_tried_twice() {
        let body = b"<html><h1>502 Bad Gateway</h1></html>".to_vec();
        assert_eq!(tries(failure(&ErrorType::Parsing { body })), 2);
    }

    #[test]
    fn a_403_with_json_is_a_refusal() {
        assert!(failure(&answered(StatusCode::FORBIDDEN)) == Failure::Refused);
    }

    #[test]
    fn a_502_with_json_is_a_server_error() {
        let status = StatusCode::GATEWAY_UNAVAILABLE;
        assert!(failure(&answered(status)) == Failure::ServerError);
    }

    // The bridge cancels a request only when its error answer never ends.
    #[test]
    fn a_canceled_request_is_tried_once_and_is_no_refusal() {
        let canceled = failure(&ErrorType::RequestCanceled);
        assert!(canceled != Failure::Refused);
        assert_eq!(tries(canceled), 1);
    }
}

use std::error::Error as StdError;
use std::time::Duration;

use twilight_http::error::ErrorType;
use twilight_http::response::DeserializeBodyError;

use super::http::Error;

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
    // An error answer without JSON, such as a gateway's HTML page, or one that breaks off.
    ErrorPage,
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
        let Some(failure) = request_failure(&err) else {
            return Err(err);
        };
        failures.push(failure);
        match wait_after(&failures) {
            Some(wait) => tokio::time::sleep(wait).await,
            None => return Err(err),
        }
    }
}

// Discord refused the request, so another one would fail the same way.
pub(super) fn refused(err: &Error) -> bool {
    request_failure(err) == Some(Failure::Refused)
}

// None for an answer that cannot be read, because Discord took that request.
pub(super) fn request_failure(err: &Error) -> Option<Failure> {
    match err {
        Error::Request(err) => Some(failure(err.kind(), err.source())),
        Error::Answer(_) | Error::Text(_) => None,
    }
}

pub(super) fn failure(kind: &ErrorType, source: Option<&(dyn StdError + 'static)>) -> Failure {
    match kind {
        // The bridge cancels a request only when its error answer never ends.
        ErrorType::RequestTimedOut | ErrorType::RequestCanceled => Failure::TimedOut,
        // twilight reads an error answer inside the request, so one that breaks off has the kind of a
        // request without an answer. Only the source tells them apart.
        ErrorType::RequestError
            if source.is_some_and(|source| source.is::<DeserializeBodyError>()) =>
        {
            Failure::ErrorPage
        }
        ErrorType::RequestError => Failure::Unreached,
        ErrorType::Response { status, .. } if status.is_server_error() => Failure::ServerError,
        // Discord refuses with JSON, so an error answer without it comes from a server in front of
        // Discord. twilight keeps no status for it.
        ErrorType::Parsing { .. } => Failure::ErrorPage,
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
    use std::io;
    use std::time::Duration;

    use twilight_http::error::ErrorType;
    use twilight_http::response::StatusCode;

    use super::{Failure, failure, wait_after};
    use super::{refused, request_failure};
    use crate::discord::http::Error;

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
        assert_eq!(tries(failure(&ErrorType::Parsing { body }, None)), 2);
    }

    // An error answer that breaks off has another source here. Only twilight can make that one, so the
    // case has no test.
    #[test]
    fn a_request_that_got_no_answer_is_tried_four_times() {
        let source = io::Error::from(io::ErrorKind::ConnectionRefused);
        let unanswered = failure(&ErrorType::RequestError, Some(&source));
        assert_eq!(tries(unanswered), 4);
    }

    #[test]
    fn a_403_with_json_is_a_refusal() {
        assert!(failure(&answered(StatusCode::FORBIDDEN), None) == Failure::Refused);
    }

    #[test]
    fn a_502_with_json_is_a_server_error() {
        let status = StatusCode::GATEWAY_UNAVAILABLE;
        assert!(failure(&answered(status), None) == Failure::ServerError);
    }

    #[test]
    fn a_canceled_request_is_tried_twice_and_is_no_refusal() {
        let canceled = failure(&ErrorType::RequestCanceled, None);
        assert!(canceled != Failure::Refused);
        assert_eq!(tries(canceled), 2);
    }

    #[tokio::test]
    async fn an_answer_that_never_ends_is_not_tried_again_and_is_no_refusal() {
        let endless = std::future::pending::<()>();
        let answer = tokio::time::timeout(Duration::ZERO, endless).await;
        let err = Error::from(answer.expect_err("it never ends"));
        assert!(request_failure(&err).is_none());
        assert!(!refused(&err));
    }
}

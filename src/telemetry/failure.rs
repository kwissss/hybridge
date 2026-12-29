use azalea::auth::RefreshMicrosoftAuthTokenError;
use opentelemetry::trace::Status;
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;
use twilight_gateway::error::{ReceiveMessageError, ReceiveMessageErrorType};
use twilight_http::api_error::ApiError;
use twilight_http::error::ErrorType;
use twilight_http::response::DeserializeBodyError;

use super::root_end::mark_root;
use crate::discord::http::{self, Unreadable};

// The target of a log line that holds the full text of an error, which can hold a message or a name.
// The logs on stdout keep the line for the admin, and the trace and log exports drop it.
pub(crate) const FULL_ERROR: &str = "hybridge::full_error";

// Also for an error answer without JSON, such as a gateway's HTML page, because twilight keeps no
// HTTP status for it.
pub(crate) const NOT_THE_JSON: &str = "the answer is not the expected JSON";

const UNFINISHED: &str = "the answer did not end in time";

const OTHER: &str = "another error, whose full text only the logs on stdout hold";

// The text for an error in the exports, in its log line and in the error status. The Display of an error can hold a
// message or a name: twilight's appends the body of Discord's answer, and reqwest's the URL. So each
// kind of error says here what the exports name, and only a line on stdout holds the error's own text.
pub trait StatusText {
    fn status_text(&self) -> String;

    // Whether the error's own text can quote a secret, such as a token. Then it is on no output.
    fn quotes_a_secret(&self) -> bool {
        false
    }
}

impl<T: StatusText> StatusText for &T {
    fn status_text(&self) -> String {
        (*self).status_text()
    }

    fn quotes_a_secret(&self) -> bool {
        (*self).quotes_a_secret()
    }
}

impl StatusText for &'static str {
    fn status_text(&self) -> String {
        (*self).into()
    }
}

impl StatusText for ErrorType {
    fn status_text(&self) -> String {
        match self {
            Self::Response { error, status, .. } => {
                let code = match error {
                    ApiError::General(error) => {
                        format!(", Discord error code {}", error.code)
                    }
                    _ => String::new(),
                };
                format!("response error: status code {status}{code}")
            }
            Self::Parsing { .. } => NOT_THE_JSON.into(),
            Self::RequestTimedOut => "the request timed out".into(),
            // `limited` gives a canceled request only for an error answer that never ends.
            Self::RequestCanceled => UNFINISHED.into(),
            Self::RequestError => "the request failed".into(),
            Self::Unauthorized => "the token is not valid".into(),
            _ => "the request cannot be built".into(),
        }
    }
}

impl StatusText for twilight_http::Error {
    fn status_text(&self) -> String {
        self.kind().status_text()
    }
}

impl StatusText for DeserializeBodyError {
    fn status_text(&self) -> String {
        NOT_THE_JSON.into()
    }
}

impl StatusText for http::Error {
    fn status_text(&self) -> String {
        match self {
            Self::Request(err) => err.status_text(),
            Self::Answer(Unreadable::Body(err)) => err.status_text(),
            Self::Answer(Unreadable::Unfinished(_)) => UNFINISHED.into(),
            Self::Text(_) => OTHER.into(),
        }
    }
}

impl StatusText for reqwest::Error {
    fn status_text(&self) -> String {
        if self.is_timeout() {
            "the request timed out".into()
        } else {
            "the request failed".into()
        }
    }
}

// The gateway's error holds the whole event that it cannot read, such as an interaction with its
// token.
impl StatusText for ReceiveMessageErrorType {
    fn status_text(&self) -> String {
        match self {
            Self::Deserializing { .. } => "a gateway event is not the expected JSON".into(),
            Self::Reconnect => "cannot reconnect to the gateway".into(),
            _ => "cannot read from the gateway".into(),
        }
    }

    fn quotes_a_secret(&self) -> bool {
        matches!(self, Self::Deserializing { .. })
    }
}

impl StatusText for ReceiveMessageError {
    fn status_text(&self) -> String {
        self.kind().status_text()
    }

    fn quotes_a_secret(&self) -> bool {
        self.kind().quotes_a_secret()
    }
}

impl StatusText for RefreshMicrosoftAuthTokenError {
    fn status_text(&self) -> String {
        match self {
            Self::Http(err) => err.status_text(),
            Self::Json(_) => NOT_THE_JSON.into(),
        }
    }

    fn quotes_a_secret(&self) -> bool {
        matches!(self, Self::Json(_))
    }
}

impl StatusText for rusqlite::Error {
    fn status_text(&self) -> String {
        self.sqlite_error()
            .map_or_else(|| "the database failed".into(), ToString::to_string)
    }
}

impl StatusText for Box<dyn std::error::Error + Send + Sync> {
    fn status_text(&self) -> String {
        OTHER.into()
    }
}

// tracing-opentelemetry sets a span's error status only for an ERROR event, and a final failure
// logs at warn. A retried or expected failure, such as a refused nickname, leaves the status.
// The root span of the trace, such as the event's, takes the same status.
pub fn failed(err: &impl StatusText) {
    let status = Status::error(err.status_text());
    Span::current().set_status(status.clone());
    mark_root(status);
}

// Logs an error at the level, such as warn: a line with the status text for every output, and one
// with the full text for stdout only, unless the full text says no more or can quote a secret. A filter can drop a line
// but not a field, so the full text needs its own. A macro, so the first line keeps the caller's
// module as its target.
macro_rules! log_error {
    ($level:ident, $err:expr, $($rest:tt)+) => {{
        let err = &$err;
        let status = $crate::telemetry::StatusText::status_text(err);
        let full = err.to_string();
        ::tracing::$level!(error = status, $($rest)+);
        if !status.contains(&full) && !$crate::telemetry::StatusText::quotes_a_secret(err) {
            ::tracing::$level!(
                target: $crate::telemetry::FULL_ERROR,
                error = full,
                $($rest)+
            );
        }
    }};
}
pub(crate) use log_error;

// A final failure: a warning, and the error status on the current span and the root.
macro_rules! warn_failed {
    ($err:expr, $($rest:tt)+) => {{
        let err = &$err;
        $crate::telemetry::log_error!(warn, err, $($rest)+);
        $crate::telemetry::failed(err);
    }};
}
pub(crate) use warn_failed;

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;
    use std::time::Duration;

    use axum::http;
    use azalea::auth::RefreshMicrosoftAuthTokenError;
    use opentelemetry::trace::Status;
    use opentelemetry_sdk::logs::{InMemoryLogExporter, SdkLoggerProvider};
    use tracing_subscriber::layer::SubscriberExt;
    use twilight_gateway::error::ReceiveMessageErrorType;
    use twilight_http::error::ErrorType;
    use twilight_http::response::StatusCode;

    use super::{StatusText, failed};
    use crate::telemetry::logs;
    use crate::telemetry::test_spans::{exporting, finished, in_an_action, statuses};

    // The status text on the action's span and on the event's.
    fn marked(err: impl StatusText) -> [String; 2] {
        let (exporter, _guard) = exporting();
        in_an_action(|| failed(&err));
        let [(_, action), (_, event)] = <[_; 2]>::try_from(statuses(&exporter)).expect("two spans");
        [action, event].map(|status| match status {
            Status::Error { description } => description.into_owned(),
            status => panic!("{status:?}"),
        })
    }

    #[test]
    fn a_refused_request_marks_the_spans_without_the_body() {
        let body = r#"{"code":50035,"message":"Invalid value \"meet me at the hub\""}"#;
        let refused = ErrorType::Response {
            body: body.into(),
            error: serde_json::from_str(body).expect("the body is an error of Discord"),
            status: StatusCode::BAD_REQUEST,
        };
        let text = "response error: status code 400, Discord error code 50035";
        assert_eq!(marked(refused), [text, text]);
    }

    #[test]
    fn an_unreadable_answer_marks_the_spans_without_the_body() {
        let body = b"meet me at the hub".to_vec();
        let text = "the answer is not the expected JSON";
        assert_eq!(marked(ErrorType::Parsing { body }), [text, text]);
    }

    #[tokio::test]
    async fn an_answer_that_never_ends_marks_the_spans_with_that() {
        let endless = std::future::pending::<()>();
        let body = tokio::time::timeout(Duration::ZERO, endless).await;
        let body: crate::discord::http::Error = body.expect_err("it never ends").into();
        let text = "the answer did not end in time";
        assert_eq!(marked(body), [text, text]);
        assert_eq!(marked(ErrorType::RequestCanceled), [text, text]);
    }

    #[test]
    fn an_unknown_error_marks_the_spans_without_its_text() {
        let err: Box<dyn Error + Send + Sync> = "meet me at the hub".into();
        let text = "another error, whose full text only the logs on stdout hold";
        assert_eq!(marked(err), [text, text]);
    }

    fn failed_lookup() -> reqwest::Error {
        use reqwest::ResponseBuilderExt;
        let url = "https://api.minecraftservices.com/users/Steve";
        let response = http::Response::builder()
            .status(404)
            .url(url.parse().expect("the URL is valid"))
            .body("")
            .expect("the response is valid");
        reqwest::Response::from(response)
            .error_for_status()
            .expect_err("404 is an error")
    }

    #[test]
    fn a_failed_lookup_marks_the_spans_without_the_url() {
        let err = failed_lookup();
        assert!(err.to_string().contains("Steve"), "{err}");
        assert_eq!(marked(err), ["the request failed", "the request failed"]);
    }

    // twilight makes its error only from an answer of Discord, so the text here follows the
    // Display of twilight_http::Error.
    struct Refused(ErrorType);

    impl fmt::Display for Refused {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str(
                r#"response error: status code 403, error: {"message":"meet me at the hub"}"#,
            )
        }
    }

    impl StatusText for Refused {
        fn status_text(&self) -> String {
            self.0.status_text()
        }
    }

    fn refused() -> Refused {
        let body = r#"{"code":50013,"message":"meet me at the hub"}"#;
        Refused(ErrorType::Response {
            body: body.into(),
            error: serde_json::from_str(body).expect("the body is an error of Discord"),
            status: StatusCode::FORBIDDEN,
        })
    }

    // The spans, the events of the spans, and the logs that the exports send for the work.
    fn exported(work: impl Fn()) -> [String; 3] {
        let (exporter, guard) = exporting();
        in_an_action(&work);
        let spans = finished(&exporter);
        let events: Vec<_> = spans.iter().flat_map(|span| span.events.iter()).collect();
        let traces = [format!("{spans:?}"), format!("{events:?}")];
        drop(guard);
        let exporter = InMemoryLogExporter::default();
        let provider = SdkLoggerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry().with(logs(&provider));
        tracing::subscriber::with_default(subscriber, work);
        let logs = exporter
            .get_emitted_logs()
            .expect("the exporter keeps the logs");
        let [spans, events] = traces;
        [spans, events, format!("{logs:?}")]
    }

    #[test]
    fn the_exports_hold_the_status_of_a_refused_request_and_not_its_body() {
        for export in exported(|| warn_failed!(refused(), "cannot post")) {
            assert!(!export.contains("meet me at the hub"), "{export}");
            assert_eq!(export.matches("cannot post").count(), 1, "{export}");
            assert!(export.contains("status code 403"), "{export}");
        }
    }

    #[test]
    fn the_exports_hold_the_kind_of_a_failed_lookup_and_not_its_url() {
        for export in exported(|| warn_failed!(failed_lookup(), "cannot look up")) {
            assert!(!export.contains("Steve"), "{export}");
            assert_eq!(export.matches("cannot look up").count(), 1, "{export}");
            assert!(export.contains("the request failed"), "{export}");
        }
    }

    #[test]
    fn an_unreadable_gateway_event_marks_the_spans_without_the_event() {
        let event = r#"{"content":"meet me at the hub"}"#.into();
        let text = "a gateway event is not the expected JSON";
        assert_eq!(
            marked(ReceiveMessageErrorType::Deserializing { event }),
            [text, text]
        );
    }

    #[test]
    fn a_failed_token_refresh_marks_the_spans_without_the_url_or_the_answer() {
        let unreadable = serde_json::from_str::<u8>(r#""EwB4SECRET""#).expect_err("a string");
        let text = "the answer is not the expected JSON";
        assert_eq!(
            marked(RefreshMicrosoftAuthTokenError::Json(unreadable)),
            [text, text]
        );
        let text = "the request failed";
        assert_eq!(
            marked(RefreshMicrosoftAuthTokenError::Http(failed_lookup())),
            [text, text]
        );
    }
}

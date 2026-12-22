use opentelemetry::trace::Status;
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;
use twilight_http::api_error::ApiError;
use twilight_http::error::ErrorType;
use twilight_http::response::DeserializeBodyError;

use super::root_end::mark_root;

// Also for an error answer without JSON, such as a gateway's HTML page, because twilight keeps no
// HTTP status for it.
const NOT_THE_JSON: &str = "the answer is not the expected JSON";

// The text of the error status, which the trace export sends out. The Display of an error can hold a
// message or a name: twilight's appends the body of Discord's answer, and reqwest's the URL. So each
// kind of error says here what its status names, and only the log line holds the error's own text.
pub trait StatusText {
    fn status_text(&self) -> String;
}

impl<T: StatusText> StatusText for &T {
    fn status_text(&self) -> String {
        (*self).status_text()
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
            Self::RequestCanceled | Self::RequestError => "the request failed".into(),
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

impl StatusText for reqwest::Error {
    fn status_text(&self) -> String {
        if self.is_timeout() {
            "the request timed out".into()
        } else {
            "the request failed".into()
        }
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
        if let Some(err) = self.downcast_ref::<twilight_http::Error>() {
            err.status_text()
        } else if let Some(err) = self.downcast_ref::<DeserializeBodyError>() {
            err.status_text()
        } else {
            "another error, which the log describes".into()
        }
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

// A final failure: a warning, and the error status on the current span and the root. A macro, so
// the warning keeps the caller's module as its target.
macro_rules! warn_failed {
    ($err:expr, $($rest:tt)+) => {{
        let err = &$err;
        ::tracing::warn!(error = %err, $($rest)+);
        $crate::telemetry::failed(err);
    }};
}
pub(crate) use warn_failed;

#[cfg(test)]
mod tests {
    use std::error::Error;

    use axum::http;
    use opentelemetry::trace::Status;
    use twilight_http::error::ErrorType;
    use twilight_http::response::StatusCode;

    use super::{StatusText, failed};
    use crate::telemetry::test_spans::{exporting, in_an_action, statuses};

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

    #[test]
    fn an_unknown_error_marks_the_spans_without_its_text() {
        let err: Box<dyn Error + Send + Sync> = "meet me at the hub".into();
        let text = "another error, which the log describes";
        assert_eq!(marked(err), [text, text]);
    }

    #[test]
    fn a_failed_lookup_marks_the_spans_without_the_url() {
        use reqwest::ResponseBuilderExt;
        let url = "https://api.minecraftservices.com/users/Steve";
        let response = http::Response::builder()
            .status(404)
            .url(url.parse().expect("the URL is valid"))
            .body("")
            .expect("the response is valid");
        let err = reqwest::Response::from(response)
            .error_for_status()
            .expect_err("404 is an error");
        assert!(err.to_string().contains("Steve"), "{err}");
        assert_eq!(marked(err), ["the request failed", "the request failed"]);
    }
}

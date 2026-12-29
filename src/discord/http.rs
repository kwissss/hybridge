use std::fmt;
use std::future::{IntoFuture, pending};
use std::time::Duration;

use serde::de::DeserializeOwned;
use tokio::select;
use tokio::sync::watch;
use tokio::time::error::Elapsed;
use tokio::time::{Instant, sleep_until, timeout};
use tracing::{Instrument, debug};
use twilight_http::api_error::ApiError;
use twilight_http::error::{Error as TwilightError, ErrorType};
use twilight_http::request::{Request, TryIntoRequest};
use twilight_http::response::marker::ListBody;
use twilight_http::response::{DeserializeBodyError, DeserializeBodyErrorType, ResponseFuture};
use twilight_http::{Client, Response};

use crate::telemetry::{HttpRequest, Outcome};

const HOST: &str = "discord.com";
// twilight's own timeout of 10 seconds ends at the headers of an answer, and a body that never ends
// would hold up the queue of its request for good.
const BODY_LIMIT: Duration = Duration::from_secs(10);
// From the moment a try goes out. It is longer than twilight's timeout, so a try that is still not
// over has the headers of its answer.
const TRY_LIMIT: Duration = Duration::from_secs(12);
// The shortest time between two tries of one request. twilight sends a request again at once after a
// 429 for the whole bot or without a scope, and does not tell the wait that Discord names. The pause
// is no limit of Discord, so a try can still go out before that wait ends.
const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub enum Error {
    // Discord did not take the request, or nothing tells whether it did.
    Request(TwilightError),
    // Discord took the request, but its answer cannot be read.
    Answer(Unreadable),
    // No request failed, such as when the bridge's server is not known.
    Text(&'static str),
}

#[derive(Debug)]
pub enum Unreadable {
    Body(DeserializeBodyError),
    // The body did not end in time.
    Unfinished(Elapsed),
}

impl Error {
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Request(err) => status(err.kind()),
            _ => None,
        }
    }

    pub fn code(&self) -> Option<u64> {
        match self {
            Self::Request(err) => code(err.kind()),
            _ => None,
        }
    }

    // Whether the whole answer came and is not the expected JSON.
    pub fn is_unexpected_json(&self) -> bool {
        match self {
            Self::Answer(Unreadable::Body(err)) => is_unexpected_json(err.kind()),
            _ => false,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Request(err) => err.fmt(f),
            Self::Answer(Unreadable::Body(err)) => err.fmt(f),
            Self::Answer(Unreadable::Unfinished(err)) => err.fmt(f),
            Self::Text(text) => f.write_str(text),
        }
    }
}

impl From<TwilightError> for Error {
    fn from(err: TwilightError) -> Self {
        Self::Request(err)
    }
}

impl From<DeserializeBodyError> for Error {
    fn from(err: DeserializeBodyError) -> Self {
        Self::Answer(Unreadable::Body(err))
    }
}

impl From<Elapsed> for Error {
    fn from(err: Elapsed) -> Self {
        Self::Answer(Unreadable::Unfinished(err))
    }
}

impl From<&'static str> for Error {
    fn from(text: &'static str) -> Self {
        Self::Text(text)
    }
}

pub(super) fn status(kind: &ErrorType) -> Option<u16> {
    match kind {
        ErrorType::Response { status, .. } => Some(status.get()),
        _ => None,
    }
}

// Discord's own code of the error, which tells apart errors with the same status.
pub(super) fn code(kind: &ErrorType) -> Option<u64> {
    match kind {
        ErrorType::Response {
            error: ApiError::General(error),
            ..
        } => Some(error.code),
        _ => None,
    }
}

pub(super) fn is_unexpected_json(kind: &DeserializeBodyErrorType) -> bool {
    matches!(kind, DeserializeBodyErrorType::Deserializing)
}

// Sends a request whose answer the bridge does not use, also when Discord sends one.
pub async fn send<T: Unpin, R>(client: &Client, request: R) -> Result<(), Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    send_counted(client, request, None).await
}

// The span of a panel's request counts its components, so a slow edit can be matched to a large
// page.
pub async fn send_counted<T: Unpin, R>(
    client: &Client,
    request: R,
    components: Option<usize>,
) -> Result<(), Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    responded(client, request, components).await?;
    Ok(())
}

pub async fn read_answer<T, R>(client: &Client, request: R) -> Result<T, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    read_answer_counted(client, request, None).await
}

pub async fn read_answer_counted<T, R>(
    client: &Client,
    request: R,
    components: Option<usize>,
) -> Result<T, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    let response = responded(client, request, components).await?;
    read_body(response.model()).await
}

// An answer that is a list has a type of its own in twilight.
pub async fn read_list<T, R>(client: &Client, request: R) -> Result<Vec<T>, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<ListBody<T>>, TwilightError>>,
{
    let response = responded(client, request, None).await?;
    read_body(response.models()).await
}

// A builder's own IntoFuture does the same two steps, without the record.
async fn responded<T: Unpin, R>(
    client: &Client,
    request: R,
    components: Option<usize>,
) -> Result<Response<T>, TwilightError>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    let request = match request.try_into_request() {
        Ok(request) => request,
        Err(err) => {
            HttpRequest::start(HOST, "_OTHER", "_OTHER".into()).finish(Outcome::Invalid);
            return Err(err);
        }
    };
    let method = request.method().name();
    let route = template(request.path());
    let http = HttpRequest::start(HOST, method, route.clone());
    if let Some(body) = request.body() {
        http.body_size(body.len());
    }
    if let Some(count) = components {
        http.components(count);
    }
    let result = limited(client, &request).instrument(http.span()).await;
    let (outcome, status) = match &result {
        Ok(response) => {
            let status = response.status().get();
            (Outcome::Status(status), status.to_string())
        }
        Err(err) => match err.kind() {
            ErrorType::Response { status, .. } => {
                (Outcome::Status(status.get()), status.get().to_string())
            }
            ErrorType::RequestTimedOut | ErrorType::RequestCanceled => {
                (Outcome::Timeout, "timeout".into())
            }
            _ => (Outcome::Failed, "failed".into()),
        },
    };
    let duration = http.finish(outcome);
    debug!(
        method,
        route,
        status,
        duration_ms = duration.as_millis() as u64,
        "Discord request"
    );
    result
}

async fn read_body<T>(
    body: impl Future<Output = Result<T, DeserializeBodyError>>,
) -> Result<T, Error> {
    Ok(timeout(BODY_LIMIT, body).await??)
}

struct Try<T> {
    response: ResponseFuture<T>,
    // When it last went out. twilight sends it again after a 429.
    sent: watch::Receiver<Option<Instant>>,
}

impl<T> Try<T> {
    // Each turn that the rate limiter gives the request asks may_go_out, with the time when the
    // request last went out. twilight ends one that may not go out with RequestCanceled.
    fn new(
        client: &Client,
        request: &Request,
        may_go_out: impl Fn(Option<Instant>) -> bool + Send + 'static,
    ) -> Self {
        let mut response = client.request(request.clone());
        let (sender, sent) = watch::channel(None);
        response.set_pre_flight(move || {
            let last = *sender.borrow();
            let goes_out = may_go_out(last);
            if goes_out {
                sender.send_replace(Some(Instant::now()));
            }
            goes_out
        });
        Self { response, sent }
    }
}

// The rate limiter gives a request another turn only after a 429, so Discord did not take the try
// before, and the request can go out again.
async fn limited<T: Unpin>(
    client: &Client,
    request: &Request,
) -> Result<Response<T>, TwilightError> {
    let mut pause = FIRST_PAUSE;
    loop {
        let mut current = Try::new(client, request, move |last| {
            last.is_none_or(|last| last.elapsed() >= pause)
        });
        if let Some(result) = finished(client, request, &mut current).await {
            return result;
        }
        let last = *current.sent.borrow();
        if let Some(last) = last {
            sleep_until(last + pause).await;
        }
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

// None when the try got a turn before its pause was over. twilight reads an error answer inside the
// request and without a limit. A wait in the rate limiter has no limit here either, because Discord
// can ask for a long one.
async fn finished<T: Unpin>(
    client: &Client,
    request: &Request,
    current: &mut Try<T>,
) -> Option<Result<Response<T>, TwilightError>> {
    let mut limit = None;
    loop {
        let over = async {
            match limit {
                Some(limit) => sleep_until(limit).await,
                None => pending().await,
            }
        };
        select! {
            biased;
            result = &mut current.response => return unless_too_soon(result),
            Ok(()) = current.sent.changed() => {
                limit = Some(Instant::now() + TRY_LIMIT);
                continue;
            }
            () = over => {}
        }
        // The try reads an error answer, or it waits for a rate limit after a 429. The rate limiter
        // queues the requests of a bucket, so a copy that gets its turn first shows that the try no
        // longer waits there. The copy never goes out, because Discord may have taken the try. Only
        // at the bot's global limit can a copy pass a try that waits.
        let mut copy = Try::new(client, request, |_| false);
        select! {
            biased;
            result = &mut current.response => return unless_too_soon(result),
            Ok(()) = current.sent.changed() => {}
            result = &mut copy.response => return Some(result),
        }
        limit = Some(Instant::now() + TRY_LIMIT);
    }
}

fn unless_too_soon<T>(
    result: Result<Response<T>, TwilightError>,
) -> Option<Result<Response<T>, TwilightError>> {
    match result {
        Err(err) if matches!(err.kind(), ErrorType::RequestCanceled) => None,
        result => Some(result),
    }
}

// IDs are numbers, and interaction and webhook tokens are the only long parts of a path.
fn template(path: &str) -> String {
    let path = path.split('?').next().unwrap_or_default();
    let mut template = String::new();
    let mut previous = "";
    for part in path.split('/').filter(|part| !part.is_empty()) {
        template.push('/');
        template.push_str(if part.bytes().all(|byte| byte.is_ascii_digit()) {
            "{id}"
        } else if previous == "reactions" {
            "{emoji}"
        } else if part.len() > 32 {
            "{token}"
        } else {
            part
        });
        previous = part;
    }
    template
}

#[cfg(test)]
mod tests {
    use twilight_http::error::ErrorType;
    use twilight_http::response::{DeserializeBodyErrorType, StatusCode};

    use super::{code, is_unexpected_json, status};

    #[test]
    fn a_refused_request_gives_its_status_and_discords_code() {
        // The codes of an unknown member, an unknown message, and a channel full of webhooks.
        for (answered, body, expected) in [
            (
                StatusCode::NOT_FOUND,
                r#"{"code":10007,"message":"Unknown Member"}"#,
                (404, 10007),
            ),
            (
                StatusCode::NOT_FOUND,
                r#"{"code":10008,"message":"Unknown Message"}"#,
                (404, 10008),
            ),
            (
                StatusCode::BAD_REQUEST,
                r#"{"code":30007,"message":"Maximum number of webhooks reached (15)"}"#,
                (400, 30007),
            ),
        ] {
            let refused = ErrorType::Response {
                body: body.into(),
                error: serde_json::from_str(body).expect("the body is an error of Discord"),
                status: answered,
            };
            let (expected_status, expected_code) = expected;
            assert_eq!(status(&refused), Some(expected_status), "{body}");
            assert_eq!(code(&refused), Some(expected_code), "{body}");
        }
    }

    #[test]
    fn a_request_that_timed_out_has_no_status_and_no_code() {
        assert_eq!(status(&ErrorType::RequestTimedOut), None);
        assert_eq!(code(&ErrorType::RequestTimedOut), None);
    }

    #[test]
    fn only_a_whole_answer_that_cannot_be_decoded_is_unexpected_json() {
        let not_utf8 = DeserializeBodyErrorType::BodyNotUtf8 { bytes: vec![0xff] };
        for (kind, expected) in [
            (DeserializeBodyErrorType::Deserializing, true),
            (DeserializeBodyErrorType::Chunking, false),
            (not_utf8, false),
        ] {
            assert_eq!(is_unexpected_json(&kind), expected, "{kind:?}");
        }
    }
}

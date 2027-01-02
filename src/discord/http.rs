use std::fmt;
use std::future::{IntoFuture, pending};
use std::ops::Deref;
use std::sync::Arc;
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

// How a request or its answer failed. It holds only the kind of twilight's error, because a test
// cannot make the error.
pub(super) enum Ended<'a> {
    Request(&'a ErrorType),
    // The body of a good answer broke off or is not the expected JSON.
    UnreadableBody,
    // The body of a good answer did not end in time.
    UnfinishedBody,
}

// Whether a new client replaces the current one after a request of the client with the number `used`.
// Only an answer that does not come or does not end shows a dead connection: hyper itself drops a
// connection that breaks. Requests that fail together make one new client.
pub(super) fn replaces_client(used: u64, current: u64, ended: &Ended) -> bool {
    let without_end = match ended {
        Ended::Request(kind) => matches!(
            kind,
            ErrorType::RequestTimedOut | ErrorType::RequestCanceled
        ),
        Ended::UnreadableBody => false,
        Ended::UnfinishedBody => true,
    };
    without_end && used == current
}

#[derive(Clone)]
struct Numbered {
    number: u64,
    client: Arc<Client>,
}

// The client that sends the requests to Discord. twilight notices no dead HTTP/2 connection and has
// no setting for it, but a new client opens a connection of its own.
pub struct CurrentClient {
    // It only makes requests, so it stays the same and has no connection.
    builder: Client,
    token: String,
    current: watch::Sender<Numbered>,
}

impl CurrentClient {
    pub fn new(token: String) -> Self {
        let builder = Client::new(token.clone());
        let first = Numbered {
            number: 0,
            client: Arc::new(client_like(&builder, token.clone())),
        };
        Self {
            builder,
            token,
            current: watch::Sender::new(first),
        }
    }

    fn replace_after(&self, used: u64, ended: &Ended) {
        self.current.send_if_modified(|current| {
            let replaced = replaces_client(used, current.number, ended);
            if replaced {
                *current = Numbered {
                    number: current.number + 1,
                    client: Arc::new(client_like(&self.builder, self.token.clone())),
                };
            }
            replaced
        });
    }
}

// The request builders of twilight. Only `send` and the functions that read an answer send what they
// make.
impl Deref for CurrentClient {
    type Target = Client;

    fn deref(&self) -> &Client {
        &self.builder
    }
}

// A clone of a rate limiter shares its state, so a new client keeps all known limits.
fn client_like(client: &Client, token: String) -> Client {
    Client::builder()
        .token(token)
        .ratelimiter(client.ratelimiter().cloned())
        .build()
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
pub async fn send<T: Unpin, R>(client: &CurrentClient, request: R) -> Result<(), Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    send_counted(client, request, None).await
}

// The span of a panel's request counts its components, so a slow edit can be matched to a large
// page.
pub async fn send_counted<T: Unpin, R>(
    client: &CurrentClient,
    request: R,
    components: Option<usize>,
) -> Result<(), Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    responded(client, request, components).await?;
    Ok(())
}

pub async fn read_answer<T, R>(client: &CurrentClient, request: R) -> Result<T, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    read_answer_counted(client, request, None).await
}

pub async fn read_answer_counted<T, R>(
    client: &CurrentClient,
    request: R,
    components: Option<usize>,
) -> Result<T, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, TwilightError>>,
{
    let (response, used) = responded(client, request, components).await?;
    read_body(client, used, response.model()).await
}

// An answer that is a list has a type of its own in twilight.
pub async fn read_list<T, R>(client: &CurrentClient, request: R) -> Result<Vec<T>, Error>
where
    T: DeserializeOwned + Unpin,
    R: TryIntoRequest + IntoFuture<Output = Result<Response<ListBody<T>>, TwilightError>>,
{
    let (response, used) = responded(client, request, None).await?;
    read_body(client, used, response.models()).await
}

// Also gives the number of the client that the answer came from. A builder's own IntoFuture does the
// same two steps, without the record.
async fn responded<T: Unpin, R>(
    client: &CurrentClient,
    request: R,
    components: Option<usize>,
) -> Result<(Response<T>, u64), TwilightError>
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
        Ok((response, _)) => {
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
    client: &CurrentClient,
    used: u64,
    body: impl Future<Output = Result<T, DeserializeBodyError>>,
) -> Result<T, Error> {
    let read = timeout(BODY_LIMIT, body).await;
    match &read {
        Ok(Ok(_)) => {}
        Ok(Err(_)) => client.replace_after(used, &Ended::UnreadableBody),
        Err(_) => client.replace_after(used, &Ended::UnfinishedBody),
    }
    Ok(read??)
}

struct Try<T> {
    response: ResponseFuture<T>,
    // When it last went out. twilight sends it again after a 429.
    sent: watch::Receiver<Option<Instant>>,
}

impl<T> Try<T> {
    // twilight ends a request that may not go out with RequestCanceled.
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
// before, and the request can go out again. A try that still waits for its turn when its client is
// replaced goes out over the new one, because each request on a dead connection holds up its queue
// until it times out.
async fn limited<T: Unpin>(
    client: &CurrentClient,
    request: &Request,
) -> Result<(Response<T>, u64), TwilightError> {
    let mut pause = FIRST_PAUSE;
    loop {
        let Numbered {
            number,
            client: sender,
        } = client.current.borrow().clone();
        let newest = client.current.subscribe();
        let mut current = Try::new(&sender, request, move |last| {
            newest.borrow().number == number && last.is_none_or(|last| last.elapsed() >= pause)
        });
        if let Some(result) = finished(&sender, request, &mut current).await {
            // The try that timed out keeps its turn in the rate limiter until it is dropped, so the
            // next request of its queue already finds the new client.
            return result
                .inspect_err(|err| client.replace_after(number, &Ended::Request(err.kind())))
                .map(|response| (response, number));
        }
        let last = *current.sent.borrow();
        if let Some(last) = last {
            sleep_until(last + pause).await;
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
    }
}

// None when the try got a turn before its pause was over, or after its client was replaced. twilight
// reads an error answer inside the request and without a limit. A wait in the rate limiter has no
// limit here either, because Discord can ask for a long one.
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

    use super::{Ended, code, is_unexpected_json, replaces_client, status};

    #[test]
    fn only_an_answer_that_does_not_come_or_does_not_end_replaces_the_current_client() {
        let body = r#"{"code":0,"message":"an error"}"#;
        let refused = ErrorType::Response {
            body: body.into(),
            error: serde_json::from_str(body).expect("the body is an error of Discord"),
            status: StatusCode::GATEWAY_UNAVAILABLE,
        };
        let page = ErrorType::Parsing {
            body: b"<html></html>".to_vec(),
        };
        for (name, ended, expected) in [
            (
                "no answer",
                Ended::Request(&ErrorType::RequestTimedOut),
                true,
            ),
            (
                "an error answer that never ends",
                Ended::Request(&ErrorType::RequestCanceled),
                true,
            ),
            ("a good answer that never ends", Ended::UnfinishedBody, true),
            (
                "a lost connection",
                Ended::Request(&ErrorType::RequestError),
                false,
            ),
            ("an error answer", Ended::Request(&refused), false),
            ("an error page", Ended::Request(&page), false),
            (
                "a body that breaks off or is not JSON",
                Ended::UnreadableBody,
                false,
            ),
        ] {
            assert_eq!(replaces_client(3, 3, &ended), expected, "{name}");
            assert!(!replaces_client(2, 3, &ended), "{name}, on an old client");
        }
    }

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

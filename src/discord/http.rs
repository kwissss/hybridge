use std::future::{IntoFuture, pending};
use std::sync::Arc;
use std::time::Duration;

use tokio::select;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until, timeout};
use tracing::{Instrument, debug};
use twilight_http::api_error::ApiError;
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::{Request, TryIntoRequest};
use twilight_http::response::{DeserializeBodyError, ResponseFuture};
use twilight_http::{Client, Response};

use crate::telemetry::{HttpRequest, Outcome};

const HOST: &str = "discord.com";
// twilight's own timeout of 10 seconds ends at the headers of an answer, and a body that never ends
// would hold up the queue of its request for good.
const BODY_LIMIT: Duration = Duration::from_secs(10);
// From the moment a try goes out. It is longer than twilight's timeout, so a try that is still not
// over has the headers of its answer.
const TRY_LIMIT: Duration = Duration::from_secs(12);

pub fn status(err: &Error) -> Option<u16> {
    match err.kind() {
        ErrorType::Response { status, .. } => Some(status.get()),
        _ => None,
    }
}

// Discord's own code of the error, which tells apart errors with the same status.
pub fn code(err: &Error) -> Option<u64> {
    match err.kind() {
        ErrorType::Response {
            error: ApiError::General(error),
            ..
        } => Some(error.code),
        _ => None,
    }
}

// A builder's own IntoFuture does the same two steps, without the record.
pub async fn send<T: Unpin, R>(client: &Client, request: R) -> Result<Response<T>, Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, Error>>,
{
    send_counted(client, request, None).await
}

// The span of a panel's request counts its components, so a slow edit can be matched to a large
// page.
pub async fn send_counted<T: Unpin, R>(
    client: &Client,
    request: R,
    components: Option<usize>,
) -> Result<Response<T>, Error>
where
    R: TryIntoRequest + IntoFuture<Output = Result<Response<T>, Error>>,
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

// Reads the body of a good answer, from the response's `model()` or `models()`.
pub async fn read_body<T>(
    body: impl Future<Output = Result<T, DeserializeBodyError>>,
) -> Result<T, Box<dyn std::error::Error + Send + Sync>> {
    Ok(timeout(BODY_LIMIT, body).await??)
}

struct Try<T> {
    response: ResponseFuture<T>,
    // Each time that the rate limiter lets the request go out, also after a 429.
    sent: Arc<Notify>,
}

impl<T> Try<T> {
    // twilight ends a request that may not go out with RequestCanceled.
    fn new(client: &Client, request: &Request, may_go_out: bool) -> Self {
        let mut response = client.request(request.clone());
        let sent = Arc::new(Notify::new());
        let notify = sent.clone();
        response.set_pre_flight(move || {
            notify.notify_one();
            may_go_out
        });
        Self { response, sent }
    }
}

// Drops a try whose error answer never ends, which twilight reads without a limit, and fails the
// request with RequestCanceled at the second one. A wait for the rate limiter has no limit.
async fn limited<T: Unpin>(client: &Client, request: &Request) -> Result<Response<T>, Error> {
    let mut current = Try::new(client, request, true);
    let mut dropped = false;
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
            result = &mut current.response => return result,
            () = current.sent.notified() => {
                limit = Some(Instant::now() + TRY_LIMIT);
                continue;
            }
            () = over => {}
        }
        // The try reads an error answer, or it waits for a rate limit after a 429. The rate limiter
        // lets the requests of a bucket out in order, so a copy goes out first only when the try
        // no longer waits there.
        let mut copy = Try::new(client, request, !dropped);
        select! {
            biased;
            result = &mut current.response => return result,
            () = current.sent.notified() => {}
            result = &mut copy.response => return result,
            () = copy.sent.notified() => {
                current = copy;
                dropped = true;
            }
        }
        limit = Some(Instant::now() + TRY_LIMIT);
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

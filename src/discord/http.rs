use std::future::IntoFuture;

use tracing::{Instrument, debug};
use twilight_http::api_error::ApiError;
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::TryIntoRequest;
use twilight_http::{Client, Response};

use crate::telemetry::{HttpRequest, Outcome};

const HOST: &str = "discord.com";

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
    let result = client.request::<T>(request).instrument(http.span()).await;
    let (outcome, status) = match &result {
        Ok(response) => {
            let status = response.status().get();
            (Outcome::Status(status), status.to_string())
        }
        Err(err) => match err.kind() {
            ErrorType::Response { status, .. } => {
                (Outcome::Status(status.get()), status.get().to_string())
            }
            ErrorType::RequestTimedOut => (Outcome::Timeout, "timeout".into()),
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

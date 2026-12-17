use std::future::IntoFuture;

use tracing::Instrument;
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::TryIntoRequest;
use twilight_http::{Client, Response};

use crate::telemetry::{HttpRequest, Outcome};

const HOST: &str = "discord.com";

// A builder's own IntoFuture does the same two steps, without the record.
pub async fn send<T: Unpin, R>(client: &Client, request: R) -> Result<Response<T>, Error>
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
    let http = HttpRequest::start(HOST, request.method().name(), template(request.path()));
    let result = client.request::<T>(request).instrument(http.span()).await;
    http.finish(match &result {
        Ok(response) => Outcome::Status(response.status().get()),
        Err(err) => match err.kind() {
            ErrorType::Response { status, .. } => Outcome::Status(status.get()),
            ErrorType::RequestTimedOut => Outcome::Timeout,
            _ => Outcome::Failed,
        },
    });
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

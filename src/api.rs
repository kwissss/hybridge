use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, HeaderMap};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use tracing::{Instrument, Level};

use crate::answer_body::{ReadError, read_up_to, text};
use crate::bridge::{ApiResponse, ByKey, Fetch, Fetched, HypixelKey, NetworthTable, RateLimit};
use crate::networth::Networth;
use crate::telemetry::{self, HttpRequest, Outcome};

mod failed_reads;
pub mod price_tables;
mod requests;

use failed_reads::FailedReads;
use requests::{Carries, HYPIXEL, Method, OutsideRequest, request};

pub const LOWEST_BINS: &str = "https://lb.tricked.dev/lowestbins?type=auction&price=available";

// With it, the owner of an outside service can find the project.
const USER_AGENT_TEXT: &str = concat!(
    "Hybridge/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/kwissss/hybridge)"
);

// A member waits for the answer, so a slow API fails the lookup instead.
const TIMEOUT: Duration = Duration::from_secs(10);

const ANSWER_LIMIT_MIB: usize = 32;

#[derive(Clone)]
pub struct Api {
    client: Client,
    // reqwest keeps a custom header such as API-Key on a redirect to another host or to
    // plain HTTP, so the client that sends the key follows no redirect.
    hypixel: Client,
    keys: ByKey<String>,
    lowest_bins: Url,
    networth: Networth,
    failed_reads: FailedReads,
}

impl Api {
    pub fn new(keys: ByKey<String>, networth: Networth) -> Self {
        Self {
            client: Client::builder()
                .timeout(TIMEOUT)
                .build()
                .expect("the HTTP client has a valid configuration"),
            hypixel: Client::builder()
                .timeout(TIMEOUT)
                .redirect(Policy::none())
                .build()
                .expect("the HTTP client has a valid configuration"),
            keys,
            lowest_bins: Url::parse(LOWEST_BINS).expect("the default address is a URL"),
            networth,
            failed_reads: FailedReads::default(),
        }
    }

    // An operator can host the service of the lowest BINs.
    pub fn with_lowest_bins(self, lowest_bins: Url) -> Self {
        Self {
            lowest_bins,
            ..self
        }
    }

    // The key counts only where Hypixel asks for one.
    pub async fn fetch(&self, fetch: Fetch, key: HypixelKey) -> Fetched {
        let OutsideRequest {
            method,
            url,
            template,
            carries,
        } = request(&fetch, key, &self.lowest_bins);
        let host = url.host_str().unwrap_or_default().to_string();
        let (client, header) = match carries {
            Carries::ApiKey(key) => {
                let value = self.keys.of(key).as_str();
                (&self.hypixel, Some(("API-Key", value)))
            }
            Carries::UserAgent => (&self.client, Some(("User-Agent", USER_AGENT_TEXT))),
            Carries::Neither => (&self.client, None),
        };
        let (method, mut sent) = match method {
            Method::Get => ("GET", client.get(url)),
            Method::Post(body) => {
                let post = client.post(url).header(CONTENT_TYPE, "application/json");
                ("POST", post.body(body))
            }
        };
        if let Some((name, value)) = header {
            sent = sent.header(name, value);
        }
        let http = HttpRequest::start(&host, method, template);
        let span = http.span();
        let result = async {
            let response = sent.send().await?;
            let status = response.status().as_u16();
            let rate_limit = rate_limit(response.headers());
            let retry_after = retry_after(response.headers());
            let body = read_up_to(ANSWER_LIMIT_MIB, &host, response).await?;
            Ok::<_, ReadError>(ApiResponse {
                status,
                body: text(body),
                rate_limit,
                retry_after,
            })
        }
        .instrument(span.clone())
        .await;
        http.finish(match &result {
            Ok(response) => Outcome::Status(response.status),
            Err(ReadError::Request(err)) if err.is_timeout() => Outcome::Timeout,
            Err(_) => Outcome::Failed,
        });
        if let Ok(ApiResponse {
            rate_limit: Some(limit),
            ..
        }) = &result
            && host == HYPIXEL
        {
            telemetry::hypixel_rate_limit(key, limit.remaining);
        }
        if result.is_ok() {
            self.failed_reads.answered(&fetch);
        }
        // The log line goes on the request's span, and the error status on the fetch's own.
        let result = result.map_err(|err| {
            let level = self.failed_reads.failed(&fetch);
            span.in_scope(|| {
                if level == Level::WARN {
                    telemetry::log_error!(warn, err, ?fetch, "a lookup fetch failed");
                } else {
                    telemetry::log_error!(info, err, ?fetch, "a lookup fetch failed");
                }
            });
            telemetry::failed(&err);
            err.to_string()
        });
        let result = match result {
            Ok(response) if response.status == 200 => match networth_table(&fetch) {
                Some(table) => self.networth_table(table, &fetch, response).await,
                None if price_tables::rows_of(&fetch).is_some() => {
                    price_table(&fetch, response).await
                }
                None => Ok(response),
            },
            result => result,
        };
        Fetched { fetch, result }
    }

    // The engine keeps the table, so the core learns only that the read worked.
    async fn networth_table(
        &self,
        table: NetworthTable,
        fetch: &Fetch,
        mut response: ApiResponse,
    ) -> Result<ApiResponse, String> {
        let body = std::mem::take(&mut response.body);
        self.networth.load(table, body).await.map_err(|err| {
            telemetry::warn_failed!(err, ?fetch, "an answer has no table");
            err.to_string()
        })?;
        Ok(response)
    }
}

fn networth_table(fetch: &Fetch) -> Option<NetworthTable> {
    match fetch {
        Fetch::NetworthPrices => Some(NetworthTable::Prices),
        Fetch::NetworthItems => Some(NetworthTable::Items),
        _ => None,
    }
}

// The parse of a big answer takes long enough to hold up a worker thread.
async fn price_table(fetch: &Fetch, mut response: ApiResponse) -> Result<ApiResponse, String> {
    let (asked, body) = (fetch.clone(), std::mem::take(&mut response.body));
    let table = tokio::task::spawn_blocking(move || price_tables::table(&asked, &body))
        .await
        .expect("the parse does not panic");
    match table {
        Ok(body) => Ok(ApiResponse { body, ..response }),
        Err(err) => {
            telemetry::warn_failed!(err, ?fetch, "an answer has no table");
            Err(err.into())
        }
    }
}

fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse::<u64>().ok()
}

fn rate_limit(headers: &HeaderMap) -> Option<RateLimit> {
    Some(RateLimit {
        remaining: u32::try_from(number(headers, "RateLimit-Remaining")?).ok()?,
        reset: Duration::from_secs(number(headers, "RateLimit-Reset")?),
    })
}

// Retry-After can also give a date, which counts as no header.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    number(headers, "Retry-After").map(Duration::from_secs)
}

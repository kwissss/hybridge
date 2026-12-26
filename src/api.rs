use std::time::Duration;

use reqwest::header::{CONTENT_TYPE, HeaderMap, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use tracing::Instrument;

use crate::bridge::{ApiResponse, Fetch, Fetched, RateLimit, Source};
use crate::telemetry::{self, HttpRequest, Outcome};

pub mod price_tables;

const HYPIXEL: &str = "api.hypixel.net";
const MOJANG: &str = "api.minecraftservices.com";
const STATUS: &str = "status.hypixel.net";
const SOOPY: &str = "soopy.dev";
const COLEWEIGHT: &str = "ninjune.dev";

pub const LOWEST_BINS: &str = "https://lb.tricked.dev/lowestbins?type=auction&price=available";

// With it, the owner of an outside service can find the project.
const USER_AGENT_TEXT: &str = concat!(
    "Hybridge/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/kwissss/hybridge)"
);

// A member waits for the answer, so a slow API fails the lookup instead.
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Api {
    client: Client,
    // reqwest keeps a custom header such as API-Key on a redirect to another host or to
    // plain HTTP, so the client that sends the key follows no redirect.
    hypixel: Client,
    key: String,
    lowest_bins: Url,
}

impl Api {
    pub fn new(key: Option<String>) -> Self {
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
            key: key.unwrap_or_default(),
            lowest_bins: Url::parse(LOWEST_BINS).expect("the default address is a URL"),
        }
    }

    // An operator can host the service of the lowest BINs.
    pub fn with_lowest_bins(self, lowest_bins: Url) -> Self {
        Self {
            lowest_bins,
            ..self
        }
    }

    pub async fn fetch(&self, fetch: Fetch) -> Fetched {
        // The core checks the name and the UUID, so both are safe in a URL path. The template
        // leaves the player out, so the metric has few series.
        let (host, template, path) = match &fetch {
            Fetch::UuidOfName(name) => (
                MOJANG,
                "/minecraft/profile/lookup/name/{name}",
                format!("/minecraft/profile/lookup/name/{name}"),
            ),
            Fetch::UuidsOfNames(_) => (
                MOJANG,
                "/minecraft/profile/lookup/bulk/byname",
                "/minecraft/profile/lookup/bulk/byname".into(),
            ),
            Fetch::NameOfUuid(uuid) => (
                MOJANG,
                "/minecraft/profile/lookup/{uuid}",
                format!("/minecraft/profile/lookup/{uuid}"),
            ),
            Fetch::Player(uuid) => (HYPIXEL, "/v2/player", format!("/v2/player?uuid={uuid}")),
            // The smallest Hypixel endpoint that needs a key.
            Fetch::KeyCheck => (HYPIXEL, "/v2/punishmentstats", "/v2/punishmentstats".into()),
            Fetch::Profiles(uuid) => (
                HYPIXEL,
                "/v2/skyblock/profiles",
                format!("/v2/skyblock/profiles?uuid={uuid}"),
            ),
            Fetch::Guild(uuid) => (HYPIXEL, "/v2/guild", format!("/v2/guild?player={uuid}")),
            Fetch::HypixelStatus => (
                STATUS,
                "/api/v2/incidents.json",
                "/api/v2/incidents.json".into(),
            ),
            Fetch::HypixelMaintenance => (
                STATUS,
                "/api/v2/scheduled-maintenances.json",
                "/api/v2/scheduled-maintenances.json".into(),
            ),
            Fetch::SkyBlockVersion => (
                HYPIXEL,
                "/v2/resources/skyblock/skills",
                "/v2/resources/skyblock/skills".into(),
            ),
            Fetch::Election => (
                HYPIXEL,
                "/v2/resources/skyblock/election",
                "/v2/resources/skyblock/election".into(),
            ),
            Fetch::Soopy { .. } => (
                SOOPY,
                "/api/guildBot/runCommand",
                "/api/guildBot/runCommand".into(),
            ),
            Fetch::ItemNames => (
                HYPIXEL,
                "/v2/resources/skyblock/items",
                "/v2/resources/skyblock/items".into(),
            ),
            Fetch::Bazaar => (HYPIXEL, "/v2/skyblock/bazaar", "/v2/skyblock/bazaar".into()),
            // The service takes a UUID as the username.
            Fetch::Coleweight(uuid) => (
                COLEWEIGHT,
                "/api/coleweight",
                format!("/api/coleweight?username={uuid}"),
            ),
            Fetch::ColeweightLeaderboard => (
                COLEWEIGHT,
                "/api/coleweight-leaderboard",
                "/api/coleweight-leaderboard".into(),
            ),
            Fetch::ColeweightCosts => (COLEWEIGHT, "/api/cwinfo", "/api/cwinfo".into()),
            Fetch::LowestBins => (
                self.lowest_bins.host_str().unwrap_or_default(),
                self.lowest_bins.path(),
                String::new(),
            ),
        };
        let url = match &fetch {
            Fetch::LowestBins => self.lowest_bins.to_string(),
            _ => format!("https://{host}{path}"),
        };
        let (method, request) = match &fetch {
            Fetch::UuidsOfNames(names) => (
                "POST",
                self.client
                    .post(url)
                    .header(CONTENT_TYPE, "application/json")
                    .body(serde_json::to_string(names).expect("names serialize to JSON")),
            ),
            // A member typed the command, so it is encoded.
            Fetch::Soopy { user, command } => {
                let query = [("user", user), ("cmd", command)];
                let url = Url::parse_with_params(&url, query).expect("the URL is valid");
                let request = self.client.get(url);
                ("GET", request.header(USER_AGENT, USER_AGENT_TEXT))
            }
            Fetch::LowestBins
            | Fetch::Coleweight(_)
            | Fetch::ColeweightLeaderboard
            | Fetch::ColeweightCosts => (
                "GET",
                self.client.get(url).header(USER_AGENT, USER_AGENT_TEXT),
            ),
            _ if fetch.source() == Source::Hypixel => {
                ("GET", self.hypixel.get(url).header("API-Key", &self.key))
            }
            _ => ("GET", self.client.get(url)),
        };
        let http = HttpRequest::start(host, method, template.into());
        let span = http.span();
        let result = async {
            let response = request.send().await?;
            let status = response.status().as_u16();
            let rate_limit = rate_limit(response.headers());
            let retry_after = retry_after(response.headers());
            let body = response.text().await?;
            Ok::<_, reqwest::Error>(ApiResponse {
                status,
                body,
                rate_limit,
                retry_after,
            })
        }
        .instrument(span.clone())
        .await;
        http.finish(match &result {
            Ok(response) => Outcome::Status(response.status),
            Err(err) if err.is_timeout() => Outcome::Timeout,
            Err(_) => Outcome::Failed,
        });
        if let Ok(ApiResponse {
            rate_limit: Some(limit),
            ..
        }) = &result
            && host == HYPIXEL
        {
            telemetry::hypixel_rate_limit(limit.remaining);
        }
        // The warning goes on the request's span, and the error status on the fetch's own.
        let result = result.map_err(|err| {
            span.in_scope(|| telemetry::log_error!(warn, err, ?fetch, "a lookup fetch failed"));
            telemetry::failed(&err);
            err.to_string()
        });
        let result = match result {
            Ok(response) if has_table(&fetch) && response.status == 200 => {
                price_table(&fetch, response).await
            }
            result => result,
        };
        Fetched { fetch, result }
    }
}

fn has_table(fetch: &Fetch) -> bool {
    fetch.source() == Source::Prices || *fetch == Fetch::ColeweightLeaderboard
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

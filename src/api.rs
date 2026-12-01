use std::time::Duration;

use reqwest::Client;
use reqwest::header::HeaderMap;
use tracing::warn;

use crate::bridge::{ApiResponse, Fetch, Fetched, RateLimit};

// A member waits for the answer, so a slow API fails the lookup instead.
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Api {
    client: Client,
    key: String,
}

impl Api {
    pub fn new(key: Option<String>) -> Self {
        Self {
            client: Client::builder()
                .timeout(TIMEOUT)
                .build()
                .expect("the HTTP client has a valid configuration"),
            key: key.unwrap_or_default(),
        }
    }

    pub async fn fetch(&self, fetch: Fetch) -> Fetched {
        // The core checks the name and the UUID, so both are safe in a URL path.
        let request = match &fetch {
            Fetch::Uuid(name) => self.client.get(format!(
                "https://api.minecraftservices.com/minecraft/profile/lookup/name/{name}"
            )),
            Fetch::Player(uuid) => self
                .client
                .get(format!("https://api.hypixel.net/v2/player?uuid={uuid}"))
                .header("API-Key", &self.key),
            // The smallest Hypixel endpoint that needs a key.
            Fetch::KeyCheck => self
                .client
                .get("https://api.hypixel.net/v2/punishmentstats")
                .header("API-Key", &self.key),
            Fetch::Profiles(uuid) => self
                .client
                .get(format!(
                    "https://api.hypixel.net/v2/skyblock/profiles?uuid={uuid}"
                ))
                .header("API-Key", &self.key),
        };
        let result = async {
            let response = request.send().await?;
            let status = response.status().as_u16();
            let rate_limit = rate_limit(response.headers());
            let body = response.text().await?;
            Ok::<_, reqwest::Error>(ApiResponse {
                status,
                body,
                rate_limit,
            })
        }
        .await
        .map_err(|err| {
            warn!(error = %err, ?fetch, "a lookup fetch failed");
            err.to_string()
        });
        Fetched { fetch, result }
    }
}

fn rate_limit(headers: &HeaderMap) -> Option<RateLimit> {
    let number = |name: &str| headers.get(name)?.to_str().ok()?.trim().parse::<u64>().ok();
    Some(RateLimit {
        remaining: u32::try_from(number("RateLimit-Remaining")?).ok()?,
        reset: Duration::from_secs(number("RateLimit-Reset")?),
    })
}

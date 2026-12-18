use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use tracing::{Instrument, warn};

use crate::api::Api;
use crate::bridge::{Fetch, PlayerUuid, head, player_of};
use crate::telemetry::{HttpRequest, Outcome};

const HOST: &str = "mc-heads.net";
// Players change skins, so a head is downloaded again after a day.
const FRESH: Duration = Duration::from_secs(24 * 3600);
// Discord drops an interaction response after 3 seconds, and some cards answer a button.
const WAIT: Duration = Duration::from_secs(2);

// The thumbnail of a card.
pub enum Head {
    File(Vec<u8>),
    // Discord loads the head itself.
    Url(String),
    // The download failed, so the card shows no head.
    Missing,
}

pub struct Heads {
    client: Client,
    api: Api,
    // None when the temp directory cannot be written, such as under a read-only root
    // filesystem without a /tmp mount.
    dir: Option<PathBuf>,
}

impl Heads {
    pub fn new(api: Api) -> Self {
        let dir = std::env::temp_dir().join("hybridge-heads");
        let writable = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(dir.join("probe"), []))
            .inspect_err(|err| warn!(error = %err, "cannot cache heads in the temp directory"))
            .is_ok();
        Self {
            client: Client::builder()
                .timeout(WAIT)
                .build()
                .expect("the HTTP client has a valid configuration"),
            api,
            dir: writable.then_some(dir),
        }
    }

    // The core checked the name and the UUID, so both are safe in a URL path.
    pub async fn of(&self, player: &str, uuid: Option<PlayerUuid>) -> Head {
        let Some(dir) = &self.dir else {
            return Head::Url(head(player));
        };
        tokio::time::timeout(WAIT, self.cached(dir, player, uuid))
            .await
            .unwrap_or(Head::Missing)
    }

    // The cache goes by UUID, so a player who takes a free name does not get the old head.
    async fn cached(&self, dir: &Path, player: &str, uuid: Option<PlayerUuid>) -> Head {
        let uuid = match uuid {
            Some(uuid) => Some(uuid),
            None => {
                let fetched = self
                    .api
                    .fetch(Fetch::UuidOfName(player.to_ascii_lowercase()))
                    .await;
                let found = fetched.result.ok();
                found.and_then(|response| player_of(&response.body).map(|(uuid, _)| uuid))
            }
        };
        let Some(uuid) = uuid else {
            return Head::Url(head(player));
        };
        let file = dir.join(format!("{uuid}.png"));
        let fresh = tokio::fs::metadata(&file)
            .await
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age < FRESH));
        if fresh && let Ok(bytes) = tokio::fs::read(&file).await {
            return Head::File(bytes);
        }
        let Some(bytes) = self.download("/avatar/{uuid}", head(uuid.as_str())).await else {
            return Head::Missing;
        };
        if let Err(err) = tokio::fs::write(&file, &bytes).await {
            warn!(error = %err, "cannot cache a head");
        }
        Head::File(bytes)
    }

    // A head emoji is 128 by 128 pixels.
    pub async fn emoji_image(&self, uuid: PlayerUuid) -> Option<Vec<u8>> {
        self.download("/avatar/{uuid}/128", format!("{}/128", head(uuid.as_str())))
            .await
    }

    async fn download(&self, template: &str, url: String) -> Option<Vec<u8>> {
        let http = HttpRequest::start(HOST, "GET", template.into());
        let result = async {
            let response = self.client.get(url).send().await?;
            let status = response.status();
            Ok::<_, reqwest::Error>((status, response.bytes().await?))
        }
        .instrument(http.span())
        .await;
        http.finish(match &result {
            Ok((status, _)) => Outcome::Status(status.as_u16()),
            Err(err) if err.is_timeout() => Outcome::Timeout,
            Err(_) => Outcome::Failed,
        });
        match result {
            Ok((status, bytes)) if status.is_success() => Some(bytes.to_vec()),
            Ok((status, _)) => {
                warn!(%status, "cannot download a head");
                None
            }
            Err(err) => {
                warn!(error = %err, "cannot download a head");
                None
            }
        }
    }
}

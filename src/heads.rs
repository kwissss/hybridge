use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use sha2::{Digest, Sha256};
use tracing::{Instrument, warn};

use crate::answer_body::{ReadError, read_up_to};
use crate::bridge::{Art, Mayor, PlayerUuid, head, head_of_texture};
use crate::telemetry::{self, HttpRequest, Outcome};

const HOST: &str = "nmsr.nickac.dev";
// Players change skins, and the head service lets a face be cached for 4 hours.
const FRESH: Duration = Duration::from_secs(4 * 3600);
// Discord drops an interaction response after 3 seconds, and some cards answer a button.
const WAIT: Duration = Duration::from_secs(2);
const PICTURE_LIMIT_MIB: usize = 1;

// A short hash of an emoji's image, which build.rs takes of each mark in the same way.
pub fn art(image: &[u8]) -> Art {
    let hash = Sha256::digest(image);
    let hex: String = hash[..8].iter().map(|byte| format!("{byte:02x}")).collect();
    hex.into()
}

// The thumbnail of a card.
pub enum Head {
    File(Vec<u8>),
    // Discord loads the head itself.
    Url(String),
    // The download failed, so the card shows no head.
    Missing,
}

#[derive(Clone)]
pub struct Heads {
    client: Client,
    // None when the temp directory cannot be written, such as under a read-only root
    // filesystem without a /tmp mount.
    dir: Option<PathBuf>,
}

impl Heads {
    pub fn new() -> Self {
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
            dir: writable.then_some(dir),
        }
    }

    pub async fn of(&self, uuid: PlayerUuid) -> Head {
        let Some(dir) = &self.dir else {
            return Head::Url(head(uuid));
        };
        tokio::time::timeout(WAIT, self.cached(dir, uuid))
            .await
            .unwrap_or(Head::Missing)
    }

    // The cache goes by UUID, so a player who takes a free name does not get the old head.
    async fn cached(&self, dir: &Path, uuid: PlayerUuid) -> Head {
        let file = dir.join(format!("{uuid}.png"));
        let fresh = tokio::fs::metadata(&file)
            .await
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age < FRESH));
        if fresh && let Ok(bytes) = tokio::fs::read(&file).await {
            return Head::File(bytes);
        }
        let Some(bytes) = self.download("/face/{uuid}", head(uuid)).await else {
            return Head::Missing;
        };
        if let Err(err) = tokio::fs::write(&file, &bytes).await {
            warn!(error = %err, "cannot cache a head");
        }
        Head::File(bytes)
    }

    pub async fn emoji_image(&self, uuid: PlayerUuid) -> Option<Vec<u8>> {
        self.download("/face/{uuid}", head(uuid)).await
    }

    pub async fn mayor_image(&self, mayor: Mayor) -> Option<Vec<u8>> {
        self.download("/face/{texture}", head_of_texture(mayor.texture))
            .await
    }

    async fn download(&self, template: &str, url: String) -> Option<Vec<u8>> {
        let http = HttpRequest::start(HOST, "GET", template.into());
        let result = async {
            let response = self.client.get(url).send().await?;
            let status = response.status();
            let bytes = read_up_to(PICTURE_LIMIT_MIB, HOST, response).await?;
            Ok::<_, ReadError>((status, bytes))
        }
        .instrument(http.span())
        .await;
        http.finish(match &result {
            Ok((status, _)) => Outcome::Status(status.as_u16()),
            Err(ReadError::Request(err)) if err.is_timeout() => Outcome::Timeout,
            Err(_) => Outcome::Failed,
        });
        match result {
            Ok((status, bytes)) if status.is_success() => Some(bytes),
            Ok((status, _)) => {
                warn!(%status, "cannot download a head");
                None
            }
            Err(err) => {
                telemetry::log_error!(warn, err, "cannot download a head");
                None
            }
        }
    }
}

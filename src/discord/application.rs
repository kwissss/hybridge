use std::sync::Arc;

use tokio::sync::{OnceCell, SetOnce};
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

use super::http::{read_body, send};
use crate::telemetry;

// The posters share one, so Discord is asked for the ID at most once after a start.
pub struct Application {
    client: Arc<Client>,
    id: OnceCell<Id<ApplicationMarker>>,
    ready: SetOnce<()>,
}

impl Application {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            id: OnceCell::new(),
            ready: SetOnce::new(),
        }
    }

    // READY carries the ID, so the call is only the fallback for a post before READY.
    pub fn seed(&self, id: Id<ApplicationMarker>) {
        let _ = self.id.set(id);
        let _ = self.ready.set(());
    }

    // A call that can wait for READY, such as the listing at the start, makes no call for the ID.
    pub async fn ready(&self) {
        self.ready.wait().await;
    }

    pub(super) async fn id(&self) -> Option<Id<ApplicationMarker>> {
        let fetched = self
            .id
            .get_or_try_init(|| async {
                let response = send(&self.client, self.client.current_user_application()).await?;
                let application = read_body(response.model()).await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(application.id)
            })
            .await;
        fetched
            .inspect_err(|err| {
                telemetry::warn_failed!(err, "cannot read the Discord application");
            })
            .ok()
            .copied()
    }
}

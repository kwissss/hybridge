use std::sync::Arc;

use tokio::sync::OnceCell;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

use super::http::send;
use crate::telemetry;

// The posters share one, so Discord is asked for the ID at most once after a start.
pub struct Application {
    client: Arc<Client>,
    id: OnceCell<Id<ApplicationMarker>>,
}

impl Application {
    pub fn new(client: Arc<Client>) -> Self {
        Self {
            client,
            id: OnceCell::new(),
        }
    }

    // READY carries the ID, so the call is only the fallback for a post before READY.
    pub fn seed(&self, id: Id<ApplicationMarker>) {
        let _ = self.id.set(id);
    }

    pub(super) async fn id(&self) -> Option<Id<ApplicationMarker>> {
        let fetched = self
            .id
            .get_or_try_init(|| async {
                let response = send(&self.client, self.client.current_user_application()).await?;
                let application = response.model().await?;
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

use std::sync::Arc;

use tokio::sync::OnceCell;
use tracing::warn;
use twilight_http::Client;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;

use super::http::send;
use crate::telemetry;

// The posters share one, so Discord is asked for the ID once after a start.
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
                warn!(error = %err, "cannot read the Discord application");
                telemetry::failed(err);
            })
            .ok()
            .copied()
    }
}

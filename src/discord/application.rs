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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use twilight_http::Client;
    use twilight_model::id::Id;

    use super::Application;

    // Nothing listens on port 1, so a call to Discord fails at once.
    fn unreachable() -> Arc<Client> {
        Arc::new(
            Client::builder()
                .token("token".into())
                .proxy("127.0.0.1:1".into(), true)
                .build(),
        )
    }

    #[tokio::test]
    async fn the_id_from_ready_needs_no_call() {
        let application = Application::new(unreachable());
        application.seed(Id::new(77));
        assert_eq!(application.id().await, Some(Id::new(77)));
    }

    #[tokio::test]
    async fn without_ready_the_id_needs_a_call() {
        let application = Application::new(unreachable());
        assert_eq!(application.id().await, None);
    }
}

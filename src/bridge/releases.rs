use std::time::{Duration, Instant};

use serde_json::Value;

use super::cards::{GREEN, alert};
use super::version_notice::{is_plain, newer};
use super::{Action, AlertKind, ApiResponse, Core, Fetch, Part};

const READ_INTERVAL: Duration = Duration::from_secs(24 * 3600);
const RELEASES: &str = "https://github.com/kwissss/hybridge/releases/tag";

// The alert about a new release of Hybridge.
pub(super) struct Releases {
    next_read: Option<Instant>,
    // The newest version that an alert told about.
    told: Option<String>,
    // The version of the last good read, until an alert tells about it.
    waiting: Option<String>,
}

impl Releases {
    pub(super) fn new(told: Option<String>) -> Self {
        Self {
            next_read: None,
            told,
            waiting: None,
        }
    }
}

fn version_in(body: &str) -> Option<String> {
    let release: Value = serde_json::from_str(body).ok()?;
    let tag = release["tag_name"].as_str()?;
    is_plain(tag).then(|| tag.into())
}

impl Core {
    pub(super) fn releases_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.tell_release();
        if self.settings.update_check() && self.releases.next_read.is_none_or(|at| now >= at) {
            self.releases.next_read = Some(now + READ_INTERVAL);
            actions.extend(self.fetch(Fetch::LatestRelease, now));
        }
        actions
    }

    pub(super) fn release_fetched(
        &mut self,
        result: &Result<ApiResponse, String>,
    ) -> Option<Action> {
        // The adapter logged a request without an answer.
        let response = result.as_ref().ok()?;
        let version = (response.status == 200)
            .then(|| version_in(&response.body))
            .flatten();
        let Some(version) = version else {
            return Some(Action::LogUnreadRelease {
                status: response.status,
            });
        };
        // Also newer than the told one, because a release that is taken back leaves an older one
        // as the latest.
        let told = self.releases.told.as_deref();
        let new = newer(&version, self.settings.version())
            && told.is_none_or(|told| newer(&version, told));
        self.releases.waiting = new.then_some(version);
        None
    }

    fn tell_release(&mut self) -> Vec<Action> {
        let channel = self.settings.log_channel();
        if !channel.is_some_and(|channel| self.access().can_post_known(channel)) {
            return vec![];
        }
        let Some(version) = self.releases.waiting.take() else {
            return vec![];
        };
        let text = format!("Hybridge {version} is out. [View the release]({RELEASES}/{version})");
        self.releases.told = Some(version.clone());
        vec![
            Action::alert(AlertKind::NewRelease, alert(text, GREEN)),
            Action::Save(Part::ToldRelease(Some(version))),
        ]
    }
}

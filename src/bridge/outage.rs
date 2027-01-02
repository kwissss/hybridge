use std::collections::HashSet;

use super::discord_text::OutsideText;
use super::{Action, AlertKind, Core, RED, alert};

// The time without a connection to Hypixel, which starts anew at each change of the connection and
// at /logout.
#[derive(Default)]
pub(super) struct Outage {
    failed_tries: u32,
    posted: HashSet<String>,
}

impl Outage {
    pub(super) fn try_failed(&mut self) {
        self.failed_tries += 1;
    }

    // Nobody saw the alert, so the next try that fails like it posts again.
    pub(super) fn alert_lost(&mut self, text: &str) {
        self.posted.remove(text);
    }

    // What the alert about the new connection adds.
    pub(super) fn after_tries(&self) -> String {
        match self.failed_tries {
            0 => String::new(),
            1 => " after 1 failed try".into(),
            tries => format!(" after {tries} failed tries"),
        }
    }
}

impl Core {
    pub(super) fn connect_failed(&mut self, error: &str) -> Vec<Action> {
        self.connections.outage.try_failed();
        self.failure_alert(
            AlertKind::Problem,
            format!("Cannot connect to Hypixel: {}", OutsideText::from(error)),
        )
        .into_iter()
        .collect()
    }

    // The alert about a failed try, unless this outage posted the same text already. A session that
    // was in the game is no try, so its alert always posts and keeps no later one back.
    pub(super) fn failure_alert(&mut self, kind: AlertKind, text: String) -> Option<Action> {
        if !self.connections.minecraft() {
            // Without a log channel, nobody sees the alert.
            let posts = self.access().log_channel().is_some();
            let posted = &mut self.connections.outage.posted;
            if posted.contains(&text) {
                return None;
            }
            if posts {
                posted.insert(text.clone());
            }
        }
        Some(Action::alert(kind, alert(text, RED)))
    }
}

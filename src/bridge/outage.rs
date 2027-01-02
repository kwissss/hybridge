use std::collections::HashSet;

use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, Mark, RED};

// Why a try to get into the game failed. An outage posts an alert about each of them once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FailedTry {
    Connect(String),
    Closed(String),
    Login { problem: String, saved_login: bool },
    TokenUnread(String),
}

impl FailedTry {
    fn kind(&self) -> AlertKind {
        match self {
            FailedTry::Closed(_) => AlertKind::ConnectionClosed,
            _ => AlertKind::Problem,
        }
    }

    fn entry(&self) -> LogEntry {
        match self {
            FailedTry::Connect(error) => {
                LogEntry::new(Mark::Error, "Connection to Hypixel failed", RED)
                    .fact("Error", error_text(error))
            }
            FailedTry::Closed(reason) => closed_entry(reason),
            FailedTry::Login {
                problem,
                saved_login,
            } => {
                bridge_problem(problem).fact_if("What to do", saved_login.then_some(WRONG_ACCOUNT))
            }
            FailedTry::TokenUnread(problem) => bridge_problem(problem).fact(
                "What to do",
                "If this keeps happening, restore the database from a backup.",
            ),
        }
    }
}

pub(super) const WRONG_ACCOUNT: &str =
    "If you used the wrong account, run `/logout` to get a new link.";

// It takes the error plain and escapes it.
pub(super) fn bridge_problem(error: &str) -> LogEntry {
    LogEntry::new(Mark::Error, "Problem with the bridge", RED).fact("Error", error_text(error))
}

// The escaped error of a library or a service. Discord takes an address as it is, so an escaped `_`
// in it, as in the address of a login, would show its backslash and break the link.
fn error_text(error: &str) -> String {
    let escaped = OutsideText::from(error).to_string();
    let mut shown = String::with_capacity(escaped.len());
    let mut rest = escaped.as_str();
    while let Some(start) = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| rest.find(scheme))
        .min()
    {
        let (before, address) = rest.split_at(start);
        let end = address
            .find(|character: char| character.is_whitespace() || matches!(character, ')' | '<'))
            .unwrap_or(address.len());
        shown.push_str(before);
        shown.push_str(&address[..end].replace("\\_", "_"));
        rest = &address[end..];
    }
    shown + rest
}

// It takes Hypixel's reason plain and escapes it.
pub(super) fn closed_entry(reason: &str) -> LogEntry {
    LogEntry::new(Mark::Error, "Hypixel closed the connection", RED)
        .fact("Hypixel says", OutsideText::from(reason))
}

// The time without a connection to Hypixel, which starts anew at each change of the connection and
// at /logout.
#[derive(Default)]
pub(super) struct Outage {
    failed_tries: u32,
    posted: HashSet<FailedTry>,
}

impl Outage {
    pub(super) fn try_failed(&mut self) {
        self.failed_tries += 1;
    }

    // Nobody saw the alert, so the next try that fails like it posts again.
    pub(super) fn alert_lost(&mut self, failed: &FailedTry) {
        self.posted.remove(failed);
    }

    // For the alert about the new connection.
    pub(super) fn failed_tries(&self) -> Option<u32> {
        (self.failed_tries > 0).then_some(self.failed_tries)
    }
}

impl Core {
    pub(super) fn connect_failed(&mut self, error: String) -> Vec<Action> {
        self.connections.outage.try_failed();
        let alert = self.failure_alert(FailedTry::Connect(error));
        alert.into_iter().collect()
    }

    // The alert about a failed try, unless this outage posted the same one already. A session that
    // was in the game is no try, so its alert always posts and keeps no later one back.
    pub(super) fn failure_alert(&mut self, failed: FailedTry) -> Option<Action> {
        let (kind, entry) = (failed.kind(), failed.entry());
        if self.connections.minecraft() {
            return Some(Action::alert(kind, entry));
        }
        // Without a log channel, nobody sees the alert.
        let posts = self.access().log_channel().is_some();
        let posted = &mut self.connections.outage.posted;
        if posted.contains(&failed) {
            return None;
        }
        if !posts {
            return Some(Action::alert(kind, entry));
        }
        posted.insert(failed.clone());
        Some(Action::try_alert(failed, kind, entry))
    }
}

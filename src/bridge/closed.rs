use super::log_entry::LogEntry;
use super::outage::{FailedTry, closed_entry};
use super::{Action, AlertKind, Core, Mark, RED};

// One of Hypixel's reasons for a disconnect after which a new login cannot work.
pub struct Stop {
    // A part of Hypixel's text.
    text: &'static str,
    // For /config and the card "Bridge status".
    sentence: &'static str,
    // For the alert.
    reason: &'static str,
    to_do: &'static str,
}

const BANNED: Stop = Stop {
    text: "You are permanently banned",
    sentence: "The bridge account is banned, so Hybridge stops reconnecting. Use /reconnect after the ban ends.",
    reason: "The bridge account is banned.",
    to_do: "Run `/reconnect` after the ban ends.",
};

const BLOCKED: Stop = Stop {
    text: "Your account has been blocked",
    sentence: "Hypixel blocked the bridge account, so Hybridge stops reconnecting. Use /reconnect after the block ends.",
    reason: "Hypixel blocked the bridge account.",
    to_do: "Run `/reconnect` after the block ends.",
};

const STOPS: [Stop; 6] = [
    BANNED,
    Stop {
        text: "You are temporarily banned",
        ..BANNED
    },
    BLOCKED,
    Stop {
        text: "Your account is temporarily blocked",
        ..BLOCKED
    },
    // Two bridges with one account would log each other out without end.
    Stop {
        text: "You logged in from another location",
        sentence: "The bridge account logged in somewhere else, such as in another bridge, so Hybridge stops reconnecting. End the other login, then use /reconnect.",
        reason: "The bridge account logged in somewhere else, such as in another bridge.",
        to_do: "End the other login. Then run `/reconnect`.",
    },
    Stop {
        text: "of Minecraft is disabled on Hypixel",
        sentence: "Hypixel does not accept the Minecraft version of this Hybridge release, so Hybridge stops reconnecting. Update Hybridge, then restart it.",
        reason: "Hypixel does not accept the Minecraft version of this Hybridge release.",
        to_do: "Update Hybridge. Then restart it.",
    },
];

// The reason after which Hybridge stops reconnecting, because another login would only meet the
// same reason again.
pub fn stop_reason(reason: &str) -> Option<&'static Stop> {
    STOPS.iter().find(|stop| reason.contains(stop.text))
}

impl Core {
    pub(super) fn closed(&mut self, reason: String) -> Vec<Action> {
        let Some(stop) = stop_reason(&reason) else {
            let alert = self.failure_alert(FailedTry::Closed(reason));
            return alert.into_iter().collect();
        };
        self.connections.stop_reconnecting(stop.sentence);
        let stopped = LogEntry::new(Mark::Error, "Reconnecting stopped", RED)
            .fact("Reason", stop.reason)
            .fact("What to do", stop.to_do);
        vec![
            Action::alert(AlertKind::ConnectionClosed, closed_entry(&reason)),
            Action::alert(AlertKind::ReconnectsStopped, stopped),
        ]
    }
}

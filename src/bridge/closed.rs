use super::discord_text::OutsideText;
use super::{Action, AlertKind, Core, RED, alert};

// Hypixel's reasons for a disconnect after which a new login cannot work, with the alert.
const STOPS: [(&str, &str); 6] = [
    (
        "You are permanently banned",
        "The bridge account is banned, so Hybridge stops reconnecting. Use /reconnect after the ban ends.",
    ),
    (
        "You are temporarily banned",
        "The bridge account is banned, so Hybridge stops reconnecting. Use /reconnect after the ban ends.",
    ),
    (
        "Your account has been blocked",
        "Hypixel blocked the bridge account, so Hybridge stops reconnecting. Use /reconnect after the block ends.",
    ),
    (
        "Your account is temporarily blocked",
        "Hypixel blocked the bridge account, so Hybridge stops reconnecting. Use /reconnect after the block ends.",
    ),
    // Two bridges with one account would log each other out without end.
    (
        "You logged in from another location",
        "The bridge account logged in somewhere else, such as in another bridge, so Hybridge stops reconnecting. End the other login, then use /reconnect.",
    ),
    (
        "of Minecraft is disabled on Hypixel",
        "Hypixel does not accept the Minecraft version of this Hybridge release, so Hybridge stops reconnecting. Update Hybridge, then restart it.",
    ),
];

// The alert for a reason after which Hybridge stops reconnecting, because another login would
// only meet the same reason again.
pub fn stop_reason(reason: &str) -> Option<&'static str> {
    STOPS
        .iter()
        .find(|(text, _)| reason.contains(text))
        .map(|(_, alert)| *alert)
}

impl Core {
    pub(super) fn closed(&mut self, reason: &str) -> Vec<Action> {
        let mut actions = vec![Action::alert(
            AlertKind::ConnectionClosed,
            alert(
                format!(
                    "Hypixel closed the connection: {}",
                    OutsideText::from(reason)
                ),
                RED,
            ),
        )];
        if let Some(stop) = stop_reason(reason) {
            self.connections.stop_reconnecting(stop);
            actions.push(Action::alert(
                AlertKind::ReconnectsStopped,
                alert(stop.into(), RED),
            ));
        }
        actions
    }
}

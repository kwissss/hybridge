use std::time::{Duration, Instant};

use super::bridge_account::Probe;
use super::discord_text::OutsideText;
use super::stops::StopReason;

use super::{
    Action, AlertKind, Card, Core, GREEN, Mark, OFFLINE, ONLINE, RED, Side, YELLOW, alert, notice,
};

const RECONNECTING: &str = "The bridge is reconnecting.";
pub(super) const NOT_CONNECTED: &str = "The bridge is not connected to Hypixel.";
const RECONNECT_GRACE: Duration = Duration::from_secs(60);
// Hypixel sends a keepalive each second. A dead connection sends nothing and does not close,
// because azalea has no read timeout.
const SILENCE_LIMIT: Duration = Duration::from_secs(30);
// The client takes a reconnect on its next game tick, so a reconnect that brings neither a
// connect nor a disconnect for this long means that the client is stuck.
const STUCK_LIMIT: Duration = Duration::from_secs(120);
// Discord closes gateway sessions now and then and the session resumes within a second, so
// only a longer outage reaches the admins.
const DISCORD_ALERT_DELAY: Duration = Duration::from_secs(30);

// What admins and members learn about a change in the connections.
#[derive(Default)]
pub(super) struct Transition {
    alert: Option<Action>,
    readiness: Option<bool>,
    notice: Option<(&'static str, u32)>,
}

// The connections to Hypixel and Discord, and what admins and members were told about them.
#[derive(Default)]
pub(super) struct Connections {
    minecraft: bool,
    discord: bool,
    // Set by /reconnect and /logout, so members see a planned reconnect instead of an outage.
    reconnecting: bool,
    // A planned reconnect that takes longer than this becomes an outage for members.
    reconnect_deadline: Option<Instant>,
    discord_down_since: Option<Instant>,
    discord_down_alerted: bool,
    // The last notice that members saw in the guild channel said the bridge is online.
    announced_online: bool,
    // The last keepalive of the current session.
    heard: Option<Instant>,
    // When the core asked for a new session because Hypixel went silent.
    silence_reconnect: Option<Instant>,
    stuck: bool,
    // The sides that were up since the start. The first connect of each waits for the other,
    // and both get one alert.
    came_up: Vec<Side>,
}

impl Connections {
    pub(super) fn minecraft(&self) -> bool {
        self.minecraft
    }

    pub(super) fn discord(&self) -> bool {
        self.discord
    }

    pub(super) fn heard(&mut self, now: Instant) {
        self.heard = Some(now);
    }

    // True once when Hypixel went silent for too long, so the core asks for a new session.
    fn went_silent(&mut self, now: Instant) -> bool {
        let silent = self.minecraft
            && self.silence_reconnect.is_none()
            && self
                .heard
                .is_some_and(|heard| now.duration_since(heard) > SILENCE_LIMIT);
        if silent {
            self.silence_reconnect = Some(now);
        }
        silent
    }

    // True once when the reconnect after a silence brought no change.
    fn stuck(&mut self, now: Instant) -> bool {
        let stuck = !self.stuck
            && self
                .silence_reconnect
                .is_some_and(|asked| now.duration_since(asked) > STUCK_LIMIT);
        self.stuck |= stuck;
        stuck
    }

    pub(super) fn ready(&self) -> bool {
        self.minecraft && self.discord
    }

    // The next disconnect from Hypixel is planned, if the bridge is connected at all.
    pub(super) fn plan_reconnect(&mut self) -> bool {
        if self.minecraft {
            self.reconnecting = true;
        }
        self.minecraft
    }

    // None when nothing changed.
    pub(super) fn set(
        &mut self,
        side: Side,
        up: bool,
        logout: bool,
        account: Option<&OutsideText>,
        online: &str,
        now: Instant,
    ) -> Option<Transition> {
        let was_ready = self.ready();
        let connection = match side {
            Side::Minecraft => &mut self.minecraft,
            Side::Discord => &mut self.discord,
        };
        if *connection == up {
            return None;
        }
        *connection = up;
        if side == Side::Minecraft {
            // The watch starts with the session's first keepalive.
            self.heard = None;
            self.silence_reconnect = None;
            self.stuck = false;
        }
        let name = match side {
            Side::Minecraft => "Hypixel",
            Side::Discord => "Discord",
        };
        let planned = side == Side::Minecraft && !up && std::mem::take(&mut self.reconnecting);
        if side == Side::Minecraft {
            self.reconnect_deadline = planned.then(|| now + RECONNECT_GRACE);
        }
        let quiet = match (side, up) {
            (Side::Discord, false) => {
                self.discord_down_since = Some(now);
                true
            }
            (Side::Discord, true) => {
                self.discord_down_since.take().is_some()
                    && !std::mem::take(&mut self.discord_down_alerted)
            }
            (Side::Minecraft, _) => false,
        };
        let first = up && !self.came_up.contains(&side);
        if first {
            self.came_up.push(side);
        }
        let mut transition = Transition::default();
        if first {
            if self.came_up.len() == 2 {
                transition.alert = Some(Action::alert(
                    AlertKind::BackOnline,
                    back_online(account, online),
                ));
            }
        } else if !quiet {
            let (kind, card) = if up {
                let text = match (side, account) {
                    (Side::Minecraft, Some(account)) => {
                        format!("Connected to {name} as {account}.")
                    }
                    _ => format!("Connected to {name}."),
                };
                (AlertKind::Connected, alert(text, GREEN))
            } else if planned && logout {
                let text = "Logging out of Hypixel after /logout.";
                (AlertKind::LoggingOut, alert(text.into(), YELLOW))
            } else if planned {
                let text = "Reconnecting to Hypixel after /reconnect.";
                (AlertKind::Reconnecting, alert(text.into(), YELLOW))
            } else {
                (
                    AlertKind::Disconnected,
                    alert(format!("Disconnected from {name}."), RED),
                )
            };
            transition.alert = Some(Action::alert(kind, card));
        }
        let ready = self.ready();
        if ready == was_ready {
            return Some(transition);
        }
        transition.readiness = Some(ready);
        // Without Discord, the notice cannot reach the bridge channel. Members never saw a quick
        // Discord resume, so it gets no notice when their last notice said online.
        let unseen = side == Side::Discord && quiet && self.announced_online;
        if self.discord && !unseen {
            transition.notice = Some(if ready {
                (ONLINE, GREEN)
            } else if planned {
                (RECONNECTING, YELLOW)
            } else {
                (OFFLINE, RED)
            });
        }
        Some(transition)
    }

    // A planned reconnect that runs out, and a Discord outage that lasts.
    pub(super) fn tick(&mut self, now: Instant) -> Transition {
        let mut transition = Transition::default();
        if self
            .reconnect_deadline
            .take_if(|deadline| now >= *deadline)
            .is_some()
            && !self.minecraft
            && self.discord
        {
            transition.notice = Some((OFFLINE, RED));
        }
        if !self.discord_down_alerted
            && self
                .discord_down_since
                .is_some_and(|since| now.duration_since(since) >= DISCORD_ALERT_DELAY)
        {
            self.discord_down_alerted = true;
            let card = alert("Disconnected from Discord.".into(), RED);
            transition.alert = Some(Action::alert(AlertKind::Disconnected, card));
        }
        transition
    }

    fn noticed(&mut self, text: &str) {
        self.announced_online = text == ONLINE;
    }
}

fn back_online(account: Option<&OutsideText>, online: &str) -> Card {
    let hypixel = match account {
        Some(account) => format!("{online} Hypixel: {account}"),
        None => format!("{online} Hypixel"),
    };
    Card::titled(
        "Back online",
        &format!("{online} Discord\n{hypixel}"),
        GREEN,
    )
}

impl Core {
    pub(super) fn set_connection(&mut self, side: Side, up: bool, now: Instant) -> Vec<Action> {
        let logout = self.logout_reply.is_some();
        let account = self.bridge_account.name();
        let online = self.mark(Mark::Online);
        let first_discord =
            side == Side::Discord && up && !self.connections.came_up.contains(&side);
        let Some(transition) = self
            .connections
            .set(side, up, logout, account, &online, now)
        else {
            return vec![];
        };
        if side == Side::Minecraft && up {
            // Ranks and members can change while the bridge is away.
            self.member_list_on_login();
            self.shown_guild.read_once_in_guild();
            self.probe(Probe::First);
            // Limbo has no lobby chat, so the chat lines are mostly guild chat. It goes ahead
            // of the online line.
            self.send_queue.push_fixed_first("limbo");
            self.check_slots(now);
        }
        let mut actions: Vec<Action> = transition.alert.into_iter().collect();
        actions.extend(transition.readiness.map(Action::SetReadiness));
        if let Some((text, color)) = transition.notice {
            actions.extend(self.notice(text, color));
        }
        if first_discord {
            actions.extend(self.prepare_webhooks());
        }
        if side == Side::Minecraft && !up {
            let error = self.mark_reaction(Mark::Error);
            actions.extend(self.send_queue.connection_lost(error));
        }
        actions
    }

    pub(super) fn connection_tick(&mut self, now: Instant) -> Vec<Action> {
        let transition = self.connections.tick(now);
        let mut actions = Vec::new();
        if let Some((text, color)) = transition.notice {
            actions.extend(self.notice(text, color));
        }
        actions.extend(transition.alert);
        if self.connections.went_silent(now) {
            let text = "Hypixel stopped answering, so the bridge is reconnecting.";
            actions.push(Action::alert(
                AlertKind::GameSilent,
                alert(text.into(), YELLOW),
            ));
            actions.push(Action::ReconnectMinecraft);
        }
        if self.connections.stuck(now) {
            actions.push(Action::Stop(StopReason::MinecraftStuck));
        }
        actions
    }

    pub(super) fn notice(&mut self, text: &str, color: u32) -> Vec<Action> {
        self.connections.noticed(text);
        let text = match text {
            ONLINE => format!("{} {text}", self.mark(Mark::Online)),
            OFFLINE => format!("{} {text}", self.mark(Mark::Disconnected)),
            _ => text.into(),
        };
        match self.settings.guild_channel() {
            Some(channel) => self.post_card(channel, notice(text, color)),
            None => vec![],
        }
    }
}

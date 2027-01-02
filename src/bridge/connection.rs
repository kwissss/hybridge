use std::time::{Duration, Instant, SystemTime};

use super::bridge_account::Probe;
use super::cards::unix;
use super::discord_text::OutsideText;
use super::head_emojis::HEAD_GAP;
use super::log_entry::LogEntry;
use super::outage::Outage;
use super::silence_watch::{Silence, SilenceWatch};
use super::stops::StopReason;

use super::{Action, AlertKind, Core, GREEN, Mark, RED, Side, YELLOW, small_lines};

pub(super) const ONLINE: &str = "Bridge is online.";
pub(super) const OFFLINE: &str = "Bridge is offline.";
const RECONNECTING: &str = "Bridge is reconnecting.";
pub(super) const NOT_CONNECTED: &str = "The bridge is not connected to Hypixel.";
const RECONNECT_GRACE: Duration = Duration::from_secs(60);
// Discord closes gateway sessions now and then and the session resumes within a second, so
// only a longer outage reaches the admins.
const DISCORD_ALERT_DELAY: Duration = Duration::from_secs(30);

// What admins and members learn about a change in the connections.
#[derive(Default)]
pub(super) struct Transition {
    alert: Option<Action>,
    readiness: Option<bool>,
    notice: Option<&'static str>,
}

// The connections to Hypixel and Discord, and what admins and members were told about them.
#[derive(Default)]
pub(super) struct Connections {
    minecraft: bool,
    discord: bool,
    // The sentence about Hypixel's stop reason, after which only /reconnect or /logout starts a
    // session.
    stopped: Option<&'static str>,
    // The adapter waits before its next try. Otherwise a try runs, also at the start of the bridge.
    waiting: bool,
    // Set by /reconnect and /logout, so members see a planned reconnect instead of an outage.
    reconnecting: bool,
    // A planned reconnect that takes longer than this becomes an outage for members.
    reconnect_deadline: Option<Instant>,
    minecraft_down_since: Option<Instant>,
    discord_down_since: Option<Instant>,
    discord_down_alerted: bool,
    // The last notice that members saw in the guild channel said the bridge is online.
    announced_online: bool,
    silence: SilenceWatch,
    pub(super) outage: Outage,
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

    // The server can send a keepalive before the account is in the game, and nothing would reset the
    // watch when that login fails. Such a login has a time limit of its own in the adapter.
    pub(super) fn keepalive(&mut self, now: Instant) {
        if self.minecraft {
            self.silence.keepalive(now);
        }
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

    pub(super) fn wait_started(&mut self) {
        self.waiting = true;
    }

    // Whether the bridge waited until now. /reconnect and /logout end a wait before the adapter
    // says that the try started.
    pub(super) fn try_started(&mut self) -> bool {
        std::mem::take(&mut self.waiting)
    }

    pub(super) fn stop_reconnecting(&mut self, why: &'static str) {
        self.stopped = Some(why);
    }

    pub(super) fn stopped(&self) -> Option<&'static str> {
        self.stopped
    }

    pub(super) fn disconnected(&self) -> &'static str {
        self.stopped.unwrap_or("Not connected to Hypixel")
    }

    // Whether a stop reason held the bridge back until now.
    pub(super) fn end_stop(&mut self) -> bool {
        self.stopped.take().is_some()
    }

    // None when nothing changed.
    pub(super) fn set(
        &mut self,
        side: Side,
        up: bool,
        logout: bool,
        account: Option<&OutsideText>,
        at: SystemTime,
        now: Instant,
    ) -> Option<Transition> {
        let was_ready = self.ready();
        let (connection, down_since) = match side {
            Side::Minecraft => (&mut self.minecraft, &mut self.minecraft_down_since),
            Side::Discord => (&mut self.discord, &mut self.discord_down_since),
        };
        if *connection == up {
            // The adapter ends a /logout with a disconnect too, and that is no failed try.
            if side == Side::Minecraft && !up && !logout {
                self.outage.try_failed();
            }
            return None;
        }
        *connection = up;
        let since = std::mem::replace(down_since, (!up).then_some(now));
        let mut failed_tries = None;
        if side == Side::Minecraft {
            self.silence.reset();
            failed_tries = std::mem::take(&mut self.outage).failed_tries();
        }
        let planned = side == Side::Minecraft && !up && std::mem::take(&mut self.reconnecting);
        if side == Side::Minecraft {
            self.reconnect_deadline = planned.then(|| now + RECONNECT_GRACE);
        }
        let quiet = match (side, up) {
            (Side::Discord, false) => true,
            (Side::Discord, true) => {
                since.is_some() && !std::mem::take(&mut self.discord_down_alerted)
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
                transition.alert = Some(Action::alert(AlertKind::BackOnline, online(account)));
            }
        } else if !quiet {
            let (kind, entry) = if up {
                let offline = since.map(|since| offline(at - now.duration_since(since), at));
                (
                    AlertKind::Connected,
                    connected(side, account, offline, failed_tries),
                )
            } else if planned && logout {
                let entry = LogEntry::new(Mark::Warning, "Logging out of Hypixel", YELLOW)
                    .fact("Reason", "Somebody ran `/logout`.");
                (AlertKind::LoggingOut, entry)
            } else if planned {
                let entry = LogEntry::new(Mark::Warning, "Reconnecting to Hypixel", YELLOW)
                    .fact("Reason", "Somebody ran `/reconnect`.");
                (AlertKind::Reconnecting, entry)
            } else {
                (AlertKind::Disconnected, disconnected(side, account))
            };
            transition.alert = Some(Action::alert(kind, entry));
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
                ONLINE
            } else if planned {
                RECONNECTING
            } else {
                OFFLINE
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
            transition.notice = Some(OFFLINE);
        }
        if !self.discord_down_alerted
            && self
                .discord_down_since
                .is_some_and(|since| now.duration_since(since) >= DISCORD_ALERT_DELAY)
        {
            self.discord_down_alerted = true;
            let entry = disconnected(Side::Discord, None);
            transition.alert = Some(Action::alert(AlertKind::Disconnected, entry));
        }
        transition
    }

    fn noticed(&mut self, text: &str) {
        self.announced_online = text == ONLINE;
    }
}

fn online(account: Option<&OutsideText>) -> LogEntry {
    let hypixel = match account {
        Some(account) => format!("Connected as {account}"),
        None => "Connected".into(),
    };
    LogEntry::new(Mark::Online, "Bridge is online", GREEN)
        .fact("Hypixel", hypixel)
        .fact("Discord", "Connected")
}

fn connected(
    side: Side,
    account: Option<&OutsideText>,
    offline: Option<String>,
    failed_tries: Option<u32>,
) -> LogEntry {
    match side {
        Side::Minecraft => LogEntry::new(Mark::Online, "Connected to Hypixel", GREEN)
            .fact_if("Account", account)
            .fact_if("Offline", offline)
            .fact_if("Failed tries", failed_tries),
        Side::Discord => LogEntry::new(Mark::Online, "Connected to Discord", GREEN)
            .fact_if("Offline", offline)
            .fact(
                "Effect",
                "Hybridge sees messages, commands, and buttons on Discord again.",
            ),
    }
}

fn disconnected(side: Side, account: Option<&OutsideText>) -> LogEntry {
    match side {
        Side::Minecraft => {
            LogEntry::new(Mark::Error, "Disconnected from Hypixel", RED).fact_if("Account", account)
        }
        Side::Discord => LogEntry::new(Mark::Error, "Disconnected from Discord", RED).fact(
            "Effect",
            "Hybridge doesn't see messages, commands, and buttons on Discord.",
        ),
    }
}

// A time of day alone could mean any day, so a time of a day or more shows the dates.
fn offline(from: SystemTime, to: SystemTime) -> String {
    let day = Duration::from_secs(24 * 3600);
    let style = match to.duration_since(from) {
        Ok(time) if time >= day => "f",
        _ => "T",
    };
    format!("<t:{}:{style}> to <t:{}:{style}>", unix(from), unix(to))
}

impl Core {
    pub(super) fn set_connection(&mut self, side: Side, up: bool, now: Instant) -> Vec<Action> {
        if side == Side::Discord {
            self.end_groups();
        }
        let logout = self.login_replies.logout.is_some();
        let account = self.bridge_account.name();
        let at = self.wall_time(now);
        let first_discord =
            side == Side::Discord && up && !self.connections.came_up.contains(&side);
        let Some(transition) = self.connections.set(side, up, logout, account, at, now) else {
            return vec![];
        };
        if side == Side::Minecraft {
            self.join_links.wait_for_list();
        }
        if side == Side::Minecraft && up {
            self.last_seen_connected(now);
            self.send_queue.logged_in(now);
            self.bridge_account.connected();
            // Ranks and members can change while the bridge is away.
            self.member_list_on_login();
            self.shown_guild.read_once_in_guild();
            self.probe(Probe::First);
            // Limbo has no lobby chat, so the chat lines are mostly guild chat. Once the language
            // is known, `limbo` goes ahead of all other lines.
            self.login_language.logged_in(now);
            self.check_slots(now);
        }
        let mut actions: Vec<Action> = transition.alert.into_iter().collect();
        actions.extend(transition.readiness.map(Action::SetReadiness));
        if let Some(text) = transition.notice {
            actions.extend(self.notice(text));
        }
        if first_discord {
            actions.extend(self.prepare_webhooks());
        }
        if side == Side::Minecraft && !up {
            self.start_gap(now);
            self.limbo.disconnected();
            self.login_language.disconnected(&mut self.send_queue);
            actions.extend(self.message_privacy_disconnected(now));
            let error = self.mark_reaction(Mark::Error);
            actions.extend(self.send_queue.connection_lost(error, now));
            actions.extend(self.after_lines(now));
        }
        actions
    }

    pub(super) fn connection_tick(&mut self, now: Instant) -> Vec<Action> {
        let transition = self.connections.tick(now);
        let mut actions = Vec::new();
        if let Some(text) = transition.notice {
            actions.extend(self.notice(text));
        }
        actions.extend(transition.alert);
        match self.connections.silence.check(now) {
            Some(Silence::Reconnect) => {
                let entry = LogEntry::new(Mark::Error, "Hypixel stopped answering", RED)
                    .fact("Effect", "Hybridge is reconnecting to Hypixel.");
                actions.push(Action::alert(AlertKind::MinecraftSilent, entry));
                actions.push(Action::ReconnectMinecraft);
            }
            Some(Silence::Stop) => actions.push(Action::Stop(StopReason::MinecraftStuck)),
            None => {}
        }
        actions
    }

    pub(super) fn notice(&mut self, text: &str) -> Vec<Action> {
        self.connections.noticed(text);
        let mark = match text {
            ONLINE => self.mark(Mark::Online) + HEAD_GAP,
            OFFLINE => self.mark(Mark::Offline) + HEAD_GAP,
            RECONNECTING => self.mark(Mark::Warning) + HEAD_GAP,
            _ => String::new(),
        };
        let online = text == ONLINE;
        let text = if online {
            self.version_notice.online_notice()
        } else {
            text.into()
        };
        let Some(channel) = self.settings.guild_channel() else {
            return vec![];
        };
        let mut actions = self.post_card(channel, small_lines(&[format!("-# {mark}{text}")]));
        if online && !actions.is_empty() {
            actions.extend(self.online_notice_posted());
        }
        actions
    }
}

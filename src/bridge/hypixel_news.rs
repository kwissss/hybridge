use std::collections::HashSet;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::Value;

use super::cards::{GREEN, RED, YELLOW, alert};
use super::discord_text::OutsideText;
use super::fetch_queue::{ApiResponse, Fetch, Fetched};
use super::skyblock_election::Election;
use super::skyblock_events::SkyBlockEvents;
use super::{Action, Card, Chat, Core, Part};

const READ_INTERVAL: Duration = Duration::from_secs(300);
const STATUS_PAGE: &str = "https://status.hypixel.net";
// A version that Hypixel changed longer ago is old news, such as one from while the bridge was
// down or the news was off.
const NEW_VERSION: Duration = Duration::from_secs(24 * 3600);

pub(super) struct HypixelNews {
    next_read: Option<Instant>,
    updates: SeenUpdates,
    // Kept across a restart, so a version that came shortly before a start still posts.
    version: Option<String>,
    pub(super) skyblock_events: SkyBlockEvents,
}

// The IDs of the incident updates on the status page at the last read. Unknown until the first
// read after a start, which only fills it, so a restart posts no old update.
#[derive(Default)]
struct SeenUpdates(Option<HashSet<String>>);

impl SeenUpdates {
    fn is_new(&self, update: &str) -> bool {
        self.0.as_ref().is_some_and(|seen| !seen.contains(update))
    }
}

struct Update<'a> {
    incident: &'a str,
    name: &'a str,
    status: Status,
    body: &'a str,
}

enum Status {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
    // The status page has more, such as "in_progress" for maintenance.
    Other(String),
}

impl Status {
    fn new(status: &str) -> Self {
        match status {
            "investigating" => Status::Investigating,
            "identified" => Status::Identified,
            "monitoring" => Status::Monitoring,
            "resolved" => Status::Resolved,
            other => Status::Other(other.replace('_', " ")),
        }
    }

    fn color(&self) -> u32 {
        match self {
            Status::Investigating | Status::Identified => RED,
            Status::Resolved => GREEN,
            Status::Monitoring | Status::Other(_) => YELLOW,
        }
    }

    fn shown(&self) -> String {
        let words = match self {
            Status::Investigating => "Investigating",
            Status::Identified => "Identified",
            Status::Monitoring => "Monitoring",
            Status::Resolved => "Resolved",
            Status::Other(words) => words,
        };
        let mut chars = words.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    }
}

impl HypixelNews {
    pub(super) fn new(version: Option<String>) -> Self {
        Self {
            next_read: None,
            updates: SeenUpdates::default(),
            version,
            skyblock_events: SkyBlockEvents::default(),
        }
    }
}

impl Core {
    pub(super) fn news_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.skyblock_events_tick(now);
        // The status setting starts over when it comes back on, as after a restart.
        if !self.settings.hypixel_status() {
            self.news.updates = SeenUpdates::default();
        }
        if self.news.next_read.is_some_and(|at| now < at) {
            return actions;
        }
        self.news.next_read = Some(now + READ_INTERVAL);
        if self.settings.hypixel_status() {
            actions.extend(self.fetch(Fetch::HypixelStatus, now));
        }
        if self.settings.skyblock_updates() {
            actions.extend(self.fetch(Fetch::SkyBlockVersion, now));
        }
        if self.settings.new_mayor() || self.settings.election_opens() {
            actions.extend(self.fetch(Fetch::Election, now));
        }
        actions
    }

    // The status page and the API are outside the bridge, so a failed read only waits for the
    // next one.
    pub(super) fn news_fetched(&mut self, fetched: Fetched, now: Instant) -> Vec<Action> {
        let json = match fetched.result {
            Ok(ApiResponse {
                status: 200, body, ..
            }) => serde_json::from_str::<Value>(&body).ok(),
            _ => None,
        };
        if fetched.fetch == Fetch::Election {
            return self.election_read(json.as_ref().and_then(Election::read));
        }
        let Some(json) = json else {
            return vec![];
        };
        match fetched.fetch {
            Fetch::HypixelStatus if self.settings.hypixel_status() => self.status_read(&json),
            Fetch::SkyBlockVersion if self.settings.skyblock_updates() => {
                self.version_read(&json, now)
            }
            _ => vec![],
        }
    }

    fn status_read(&mut self, json: &Value) -> Vec<Action> {
        let Some(incidents) = json["incidents"].as_array() else {
            return vec![];
        };
        let mut seen = HashSet::new();
        let mut new = Vec::new();
        // The page lists the newest incident and the newest update first.
        for incident in incidents.iter().rev() {
            let (Some(id), Some(name), Some(updates)) = (
                incident["id"].as_str(),
                incident["name"].as_str(),
                incident["incident_updates"].as_array(),
            ) else {
                continue;
            };
            for update in updates.iter().rev() {
                let (Some(update_id), Some(status), Some(body)) = (
                    update["id"].as_str(),
                    update["status"].as_str(),
                    update["body"].as_str(),
                ) else {
                    continue;
                };
                seen.insert(update_id.to_string());
                if self.news.updates.is_new(update_id) {
                    new.push(Update {
                        incident: id,
                        name,
                        status: Status::new(status),
                        body,
                    });
                }
            }
        }
        self.news.updates = SeenUpdates(Some(seen));
        let mut actions = Vec::new();
        for update in new {
            let section = format!(
                "### {}\n**{}** · {}\n-# Hypixel status · [View the incident]({STATUS_PAGE}/incidents/{})",
                OutsideText::from(update.name),
                update.status.shown(),
                OutsideText::from(update.body),
                update.incident,
            );
            actions.extend(self.post_news(alert(section, update.status.color())));
            let body = update.body.split_whitespace().collect::<Vec<_>>().join(" ");
            // Pridge shows a line with ": " as a Discord message.
            let line = format!("Hypixel status | {} - {body}", update.name).replace(": ", " - ");
            self.answer_in_game(Some(Chat::Guild), line);
        }
        actions
    }

    fn version_read(&mut self, json: &Value, now: Instant) -> Vec<Action> {
        let Some(version) = json["version"].as_str() else {
            return vec![];
        };
        if self.news.version.as_deref() == Some(version) {
            return vec![];
        }
        let first = self.news.version.replace(version.into()).is_none();
        let mut actions = vec![Action::Save(Part::SkyBlockVersion(Some(version.into())))];
        let updated = json["lastUpdated"].as_u64();
        let updated = updated.map(|millis| UNIX_EPOCH + Duration::from_millis(millis));
        // Hypixel's clock can be ahead of the bridge's.
        let new = updated.is_some_and(|at| {
            (self.wall_time(now).duration_since(at)).map_or(true, |age| age < NEW_VERSION)
        });
        if first || !new {
            return actions;
        }
        let section = format!(
            "### SkyBlock was updated to {}\nServers may restart.",
            OutsideText::from(version)
        );
        actions.extend(self.post_news(alert(section, GREEN)));
        let line = format!("SkyBlock was updated to {version}. Servers may restart.");
        self.answer_in_game(Some(Chat::Guild), line);
        actions
    }

    pub(super) fn post_news(&mut self, card: Card) -> Vec<Action> {
        let Some(channel) = self.settings.guild_channel() else {
            return vec![];
        };
        self.post_card(channel, card)
    }
}

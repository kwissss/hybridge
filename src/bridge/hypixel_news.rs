use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::calendar::timestamp;
use super::cards::{GREEN, RED, YELLOW, alert, unix};
use super::discord_text::OutsideText;
use super::fetches::Fetch;
use super::patch_notes::PatchNotes;
use super::skyblock_election::Election;
use super::skyblock_events::SkyBlockEvents;
use super::{Action, Card, Chat, Core, Part};

const READ_INTERVAL: Duration = Duration::from_secs(300);
const STATUS_PAGE: &str = "https://status.hypixel.net";
// The words that name the parts of Hypixel that nobody plays on.
const OUTSIDE_THE_GAME: [&str; 6] = ["Forums", "Wiki", "Store", "Support", "Dashboard", "API"];
// A version or a thread of patch notes that is older is old news, such as one from while the bridge
// was down or the news was off.
pub(super) const OLD_NEWS: Duration = Duration::from_secs(24 * 3600);

// The cards in the guild channel and the lines in guild chat about Hypixel itself: incidents and
// maintenance on its status page, new SkyBlock versions, patch notes, and SkyBlock events.
pub(super) struct HypixelNews {
    next_read: Option<Instant>,
    // Apart, because each read replaces the updates of its own list.
    incident_updates: SeenUpdates,
    maintenance_updates: SeenUpdates,
    // Kept across a restart, so a version that came shortly before a start still posts.
    version: Option<String>,
    pub(super) patch_notes: PatchNotes,
    pub(super) skyblock_events: SkyBlockEvents,
}

// The IDs of the updates in one list of the status page at the last read. Unknown until the first
// read after a start, which only fills it, so a restart posts no old update.
#[derive(Default)]
struct SeenUpdates(Option<HashSet<String>>);

impl SeenUpdates {
    fn is_new(&self, update: &str) -> bool {
        self.0.as_ref().is_some_and(|seen| !seen.contains(update))
    }
}

// The status page has a list for each, and both have the same shape.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Listed {
    Incident,
    Maintenance,
}

struct Update<'a> {
    // The ID of its incident or maintenance.
    page: &'a str,
    name: &'a str,
    status: Status,
    body: &'a str,
    // The planned start and end of a maintenance.
    planned: Option<(u64, u64)>,
}

enum Status {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
    Scheduled,
    InProgress,
    Completed,
    // The status page has more, such as "verifying" for maintenance.
    Other(String),
}

impl Status {
    fn new(status: &str) -> Self {
        match status {
            "investigating" => Status::Investigating,
            "identified" => Status::Identified,
            "monitoring" => Status::Monitoring,
            "resolved" => Status::Resolved,
            "scheduled" => Status::Scheduled,
            "in_progress" => Status::InProgress,
            "completed" => Status::Completed,
            other => Status::Other(other.replace('_', " ")),
        }
    }

    fn color(&self) -> u32 {
        match self {
            Status::Investigating | Status::Identified | Status::InProgress => RED,
            Status::Resolved | Status::Completed => GREEN,
            Status::Monitoring | Status::Scheduled | Status::Other(_) => YELLOW,
        }
    }

    fn shown(&self) -> String {
        let words = match self {
            Status::Investigating => "Investigating",
            Status::Identified => "Identified",
            Status::Monitoring => "Monitoring",
            Status::Resolved => "Resolved",
            Status::Scheduled => "Scheduled",
            Status::InProgress => "In progress",
            Status::Completed => "Completed",
            Status::Other(words) => words,
        };
        let mut chars = words.chars();
        chars
            .next()
            .map(|first| first.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    }
}

// A maintenance names the components that it touches, but the one of the wiki has none, because
// the status page lists no wiki. Its name then says what it is about.
fn affects_playing(maintenance: &Value, name: &str) -> bool {
    let components: Vec<&str> = (maintenance["components"].as_array().into_iter().flatten())
        .filter_map(|component| component["name"].as_str())
        .collect();
    if components.is_empty() {
        return !outside_the_game(name);
    }
    !components.iter().all(|name| outside_the_game(name))
}

fn outside_the_game(name: &str) -> bool {
    name.split_whitespace()
        .any(|word| OUTSIDE_THE_GAME.contains(&word))
}

fn planned(entry: &Value) -> Option<(u64, u64)> {
    let time = |field: &str| entry[field].as_str().and_then(timestamp).map(unix);
    Some((time("scheduled_for")?, time("scheduled_until")?))
}

impl HypixelNews {
    pub(super) fn new(version: Option<String>, last_patch_notes: Option<SystemTime>) -> Self {
        Self {
            next_read: None,
            incident_updates: SeenUpdates::default(),
            maintenance_updates: SeenUpdates::default(),
            version,
            patch_notes: PatchNotes::new(last_patch_notes),
            skyblock_events: SkyBlockEvents::default(),
        }
    }
}

impl Core {
    pub(super) fn news_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.skyblock_events_tick(now);
        // The status setting starts over when it comes back on, as after a restart.
        if !self.settings.hypixel_status() {
            self.news.incident_updates = SeenUpdates::default();
            self.news.maintenance_updates = SeenUpdates::default();
        }
        if self.news.next_read.is_some_and(|at| now < at) {
            return actions;
        }
        self.news.next_read = Some(now + READ_INTERVAL);
        if self.settings.hypixel_status() {
            actions.extend(self.fetch(Fetch::HypixelStatus, now));
            actions.extend(self.fetch(Fetch::HypixelMaintenance, now));
        }
        if self.settings.skyblock_updates() {
            actions.extend(self.fetch(Fetch::SkyBlockVersion, now));
        }
        if self.settings.patch_notes() {
            actions.extend(self.fetch(Fetch::PatchNotes, now));
        }
        if self.settings.new_mayor() || self.settings.election_opens() {
            actions.extend(self.fetch(Fetch::Election, now));
        }
        actions
    }

    // The status page and the API are outside the bridge, so a failed read only waits for the
    // next one.
    pub(super) fn status_fetched(&mut self, body: Option<&str>, listed: Listed) -> Vec<Action> {
        let json = body.and_then(|body| serde_json::from_str::<Value>(body).ok());
        let Some(json) = json.filter(|_| self.settings.hypixel_status()) else {
            return vec![];
        };
        let list = match listed {
            Listed::Incident => "incidents",
            Listed::Maintenance => "scheduled_maintenances",
        };
        self.status_read(&json[list], listed)
    }

    pub(super) fn version_fetched(&mut self, body: Option<&str>, now: Instant) -> Vec<Action> {
        let json = body.and_then(|body| serde_json::from_str::<Value>(body).ok());
        let Some(json) = json.filter(|_| self.settings.skyblock_updates()) else {
            return vec![];
        };
        self.version_read(&json, now)
    }

    // The members who wait for the mayor or the Forge get an answer after a failed read too.
    pub(super) fn election_fetched(&mut self, body: Option<&str>, now: Instant) -> Vec<Action> {
        let json = body.and_then(|body| serde_json::from_str(body).ok());
        let election = json.as_ref().and_then(Election::read);
        let mut actions = self.election_read(election.as_ref(), now);
        actions.extend(self.mayor_read(election, now));
        actions.extend(self.forge_election_read(now));
        actions
    }

    fn status_read(&mut self, list: &Value, listed: Listed) -> Vec<Action> {
        let Some(list) = list.as_array() else {
            return vec![];
        };
        let (known, noun) = match listed {
            Listed::Incident => (&mut self.news.incident_updates, "incident"),
            Listed::Maintenance => (&mut self.news.maintenance_updates, "maintenance"),
        };
        let mut seen = HashSet::new();
        let mut new = Vec::new();
        // The page lists the newest entry and the newest update first.
        for entry in list.iter().rev() {
            let (Some(id), Some(name), Some(updates)) = (
                entry["id"].as_str(),
                entry["name"].as_str(),
                entry["incident_updates"].as_array(),
            ) else {
                continue;
            };
            let affects_playing = listed == Listed::Incident || affects_playing(entry, name);
            for update in updates.iter().rev() {
                let (Some(update_id), Some(status), Some(body)) = (
                    update["id"].as_str(),
                    update["status"].as_str(),
                    update["body"].as_str(),
                ) else {
                    continue;
                };
                seen.insert(update_id.to_string());
                if affects_playing && known.is_new(update_id) {
                    new.push(Update {
                        page: id,
                        name,
                        status: Status::new(status),
                        body,
                        planned: planned(entry),
                    });
                }
            }
        }
        *known = SeenUpdates(Some(seen));
        let mut actions = Vec::new();
        for update in new {
            let planned = update.planned.map_or(String::new(), |(start, end)| {
                format!("\n**Starts** · <t:{start}:f>, <t:{start}:R>\n**Ends** · <t:{end}:f>")
            });
            // The status page shows a maintenance under /incidents too.
            let section = format!(
                "**{}** · {}\n{}{planned}\n-# Hypixel status · [View the {noun}]({STATUS_PAGE}/incidents/{})",
                OutsideText::from(update.name),
                OutsideText::from(update.status.shown()),
                OutsideText::from(update.body),
                OutsideText::from(update.page),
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
            (self.wall_time(now).duration_since(at)).map_or(true, |age| age < OLD_NEWS)
        });
        if first || !new {
            return actions;
        }
        let section = format!(
            "SkyBlock was updated to **{}**. Servers may restart.",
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

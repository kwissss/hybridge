use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::Action;

// Lobby lines repeat all day, so each distinct line gets at most one entry a day.
const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

// Each private message from a player is a new line, so a flood of them would grow without end.
const MOST_LINES: usize = 1000;

struct Entry {
    logged: Instant,
    // The times the line came since its last entry.
    count: u32,
}

#[derive(Default)]
pub(super) struct Unhandled {
    lines: BTreeMap<String, Entry>,
}

impl Unhandled {
    pub(super) fn came(&mut self, line: String, now: Instant) -> Option<Action> {
        // Hypixel spaces and frames its output with blank and dashed lines, which say nothing.
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("----------") {
            return None;
        }
        if let Some(entry) = self.lines.get_mut(&line) {
            entry.count += 1;
            return None;
        }
        if self.lines.len() >= MOST_LINES
            && let Some(oldest) = (self.lines.iter())
                .min_by_key(|(_, entry)| entry.logged)
                .map(|(line, _)| line.clone())
        {
            self.lines.remove(&oldest);
        }
        self.lines.insert(
            line.clone(),
            Entry {
                logged: now,
                count: 0,
            },
        );
        Some(Action::LogUnhandled { line, count: 1 })
    }

    // A line that did not come again in its day is forgotten.
    pub(super) fn due(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        self.lines.retain(|line, entry| {
            if now.duration_since(entry.logged) < PERIOD {
                return true;
            }
            if entry.count == 0 {
                return false;
            }
            actions.push(Action::LogUnhandled {
                line: line.clone(),
                count: entry.count,
            });
            *entry = Entry {
                logged: now,
                count: 0,
            };
            true
        });
        actions
    }
}

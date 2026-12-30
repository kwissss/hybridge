use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::Action;
use super::chat_line::ClassifiedLine;

// Lobby lines repeat all day, so each distinct line gets at most one entry a day.
const PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

// Each private message from a player is a new line, so a flood of them would grow without end.
const MOST_LINES: usize = 1000;

// Hypixel greets the bridge account in Limbo after each login, where the bridge sends it.
const LIMBO_GREETING: [&str; 2] = ["You were spawned in Limbo.", "/limbo for more information."];

const WHITE: u32 = 0xFFFFFF;

const RED: u32 = 0xFF5555;

const DARK_RED: u32 = 0xAA0000;

// Hypixel broadcasts it to every player, with ban counts that change. A guild command in flight
// would take it for its own answer. A player's line cannot have its colors, so the words alone
// do not make it.
pub(super) fn watchdog_broadcast(line: &ClassifiedLine) -> bool {
    let (text, colors) = (line.text.as_str(), line.colors.as_slice());
    let counted = |start: &str, end: &str| {
        let count = text
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end));
        count.is_some_and(|count| {
            let runs = [
                (0, WHITE),
                (start.len(), RED),
                (text.len() - end.len(), WHITE),
            ];
            !count.is_empty() && colors == runs
        })
    };
    (text == "[WATCHDOG ANNOUNCEMENT]" && colors == [(0, DARK_RED)])
        || (text == "Blacklisted modifications are a bannable offense!" && colors == [(0, RED)])
        || counted("Watchdog has banned ", " players in the last 7 days.")
        || counted("Staff have banned an additional ", " in the last 7 days.")
}

struct Entry {
    logged: Instant,
    // The times the line came since its last entry.
    count: u32,
}

// The lines from the game that the bridge does not understand and that no guild command in flight
// takes. Also a refusal for speed that belongs to no guild command and no line in flight, and any
// other rejection that belongs to no chat line in flight.
#[derive(Default)]
pub(super) struct Unhandled {
    lines: BTreeMap<String, Entry>,
}

impl Unhandled {
    pub(super) fn came(&mut self, line: ClassifiedLine, now: Instant) -> Option<Action> {
        // A packet of boundaries only has no line to log.
        line.parts().next()?;
        let line = line.text;
        if LIMBO_GREETING.contains(&line.as_str()) {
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

use std::collections::VecDeque;
use std::time::{Duration, Instant};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
pub(super) const NO_ANSWER: &str = "Hypixel did not answer.";

// The kinds of guild command that wait for Hypixel's reply. Each keeps its own requests, oldest
// first; Awaiting keeps the order and the deadlines across all of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Waiter {
    Moderation,
    Query,
    Online,
    // One step of a MOTD save.
    Motd,
    // A join request that the bridge accepts on its own.
    Joining,
}

struct Entry {
    waiter: Waiter,
    line: String,
    // Set once the line goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
}

// Hypixel answers guild commands in order, so a reply belongs to the oldest command that went out.
#[derive(Default)]
pub(super) struct Awaiting {
    entries: VecDeque<Entry>,
}

impl Awaiting {
    pub(super) fn push(&mut self, waiter: Waiter, line: &str) {
        self.entries.push_back(Entry {
            waiter,
            line: line.into(),
            deadline: None,
        });
    }

    pub(super) fn sent(&mut self, line: &str, now: Instant) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.deadline.is_none() && entry.line == line)
        {
            entry.deadline = Some(now + REPLY_TIMEOUT);
        }
    }

    // The kinds whose oldest command went out, in the order Hypixel answers them.
    pub(super) fn order(&self) -> Vec<Waiter> {
        let mut order = Vec::new();
        let mut seen = Vec::new();
        for entry in &self.entries {
            if seen.contains(&entry.waiter) {
                continue;
            }
            seen.push(entry.waiter);
            if entry.deadline.is_some() {
                order.push(entry.waiter);
            }
        }
        order
    }

    // The oldest command of this kind got its reply.
    pub(super) fn done(&mut self, waiter: Waiter) {
        if let Some(index) = self.entries.iter().position(|entry| entry.waiter == waiter) {
            self.entries.remove(index);
        }
    }

    // The commands whose reply did not come in time, oldest first. Each kind gives up on its
    // oldest request for each one.
    pub(super) fn expired(&mut self, now: Instant) -> Vec<Waiter> {
        let mut expired = Vec::new();
        self.entries.retain(|entry| {
            let late = entry.deadline.is_some_and(|deadline| now >= deadline);
            if late {
                expired.push(entry.waiter);
            }
            !late
        });
        expired
    }
}

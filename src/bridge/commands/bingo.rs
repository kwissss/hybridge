use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::Definition;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::asking::Asking;
use crate::bridge::bold::bold;
use crate::bridge::cached::Cached;
use crate::bridge::data_ages::{DataTime, or_old};
use crate::bridge::directory::Player;
use crate::bridge::player_api::BingoEntry;
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, CommandAnswer, Core, Fetch, PlayerUuid, Requester};

pub const BINGO: Definition = Definition {
    // What Hypixel gives is about the player and not about a profile.
    takes_profile: false,
    ..lookup(
        "bingo",
        &[],
        "Bingo",
        "Show a player's Bingo points and their goals in the latest event",
        |core, invocation, now| {
            core.start_player_command(&BINGO, invocation, PlayerCommand::Bingo, true, now)
        },
    )
};

// A read of the event counts for this long.
const EVENT_COUNTS: Duration = Duration::from_secs(3600);

pub(in crate::bridge) struct BingoCommands {
    asking: Asking<(Requester, ShownName)>,
    // The answers that wait for the read of the event in flight.
    waiting: Vec<Found>,
    event: Cached<BingoEvent>,
}

impl Default for BingoCommands {
    fn default() -> Self {
        Self {
            asking: Asking::default(),
            waiting: Vec::new(),
            event: Cached::fresh_only(EVENT_COUNTS),
        }
    }
}

struct Found {
    requester: Requester,
    name: ShownName,
    entries: Vec<BingoEntry>,
    time: DataTime,
}

struct BingoEvent {
    id: u64,
    start: SystemTime,
    end: SystemTime,
    // Without those of the whole community, which no player completes alone.
    goals: usize,
}

impl BingoEvent {
    // None for an answer without a readable event, which counts as a failed read.
    fn read(body: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(body).ok()?;
        let time = |key: &str| Some(UNIX_EPOCH + Duration::from_millis(json[key].as_u64()?));
        Some(Self {
            id: json["id"].as_u64()?,
            start: time("start")?,
            end: time("end")?,
            goals: (json["goals"].as_array()?.iter())
                .filter(|goal| goal["tiers"].is_null())
                .count(),
        })
    }
}

impl Core {
    pub(super) fn bingo_of(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        self.lookup_commands
            .bingo
            .asking
            .push(uuid, (requester, name));
        self.ask_hypixel(Question::Bingo(uuid), cause, now)
    }

    pub(in crate::bridge) fn bingo_read(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Vec<BingoEntry>>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, name) in self.lookup_commands.bingo.asking.collect(uuid) {
            actions.extend(match or_old(read) {
                Ok((entries, time)) => {
                    let found = Found {
                        requester,
                        name,
                        entries: entries.clone(),
                        time,
                    };
                    self.bingo_found(found, now)
                }
                Err(text) => self.lookup_failure(&BINGO, requester, text.into()),
            });
        }
        actions
    }

    fn bingo_found(&mut self, found: Found, now: Instant) -> Vec<Action> {
        let event = self.lookup_commands.bingo.event.state(now);
        if event.is_missing() && !found.entries.is_empty() {
            self.lookup_commands.bingo.waiting.push(found);
            return self.fetch(Fetch::BingoEvent, now);
        }
        let line = bingo_line(
            found.name.plain(),
            &found.entries,
            event.ready(),
            self.wall_time(now),
        );
        let age = self.data_age(found.time, now);
        self.answer(found.requester, CommandAnswer::in_game(line).read_at(age))
    }

    // None after a failed read, which leaves the event out of the answers.
    pub(in crate::bridge) fn bingo_event_fetched(
        &mut self,
        body: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        let event = body.and_then(BingoEvent::read);
        self.lookup_commands.bingo.event.store(event, now);
        std::mem::take(&mut self.lookup_commands.bingo.waiting)
            .into_iter()
            .flat_map(|found| self.bingo_found(found, now))
            .collect()
    }
}

fn bingo_line(
    player: &str,
    entries: &[BingoEntry],
    event: Option<&BingoEvent>,
    wall: SystemTime,
) -> String {
    if entries.is_empty() {
        return format!("{player} has not played Bingo.");
    }
    let points = entries.iter().map(|entry| entry.points).sum();
    let events = entries.len() as u64;
    let mut line = format!(
        "{} has {} Bingo {} from {} {}",
        bold(player),
        bold(thousands(points)),
        noun(points, "point", "points"),
        thousands(events),
        noun(events, "event", "events"),
    );
    if let Some(goals) = event.and_then(|event| goals_text(entries, event, wall)) {
        line += &format!(", and {goals}");
    }
    line + "."
}

// None for an event that has not started, and for one that ended without the player.
fn goals_text(entries: &[BingoEntry], event: &BingoEvent, wall: SystemTime) -> Option<String> {
    if wall < event.start {
        return None;
    }
    let entry = entries.iter().find(|entry| entry.event == event.id);
    let goals = |done: usize| format!("{} of {} goals", bold(done), event.goals);
    if wall >= event.end {
        return entry.map(|entry| format!("{} in the last one", goals(entry.goals)));
    }
    Some(match entry.map_or(0, |entry| entry.goals) {
        0 => "no goals in the current one yet".into(),
        done => format!("{} in the current one", goals(done)),
    })
}

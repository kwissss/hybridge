use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::plural;
use super::cards::{RED, alert, unix};
use super::commands::Definition;
use super::discord_text::OutsideText;
use super::{Action, AlertKind, Core, Part};

const WINDOW: Duration = Duration::from_secs(24 * 3600);

// An officer's actions of one kind that count in the last 24 hours. Admins have no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyLimit {
    Kick,
    Mute,
    Ban,
}

impl DailyLimit {
    // The name in the store, which is also the command's name.
    pub fn name(self) -> &'static str {
        match self {
            DailyLimit::Kick => "kick",
            DailyLimit::Mute => "mute",
            DailyLimit::Ban => "ban",
        }
    }

    pub fn from_name(name: &str) -> Option<DailyLimit> {
        [DailyLimit::Kick, DailyLimit::Mute, DailyLimit::Ban]
            .into_iter()
            .find(|limit| limit.name() == name)
    }

    // The limit of an officer action, if it has one.
    pub(super) fn of(definition: &Definition) -> Option<DailyLimit> {
        [DailyLimit::Kick, DailyLimit::Mute, DailyLimit::Ban]
            .into_iter()
            .find(|limit| limit.name() == definition.name)
    }
}

// One action of an officer that counts against a daily limit.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitUse {
    pub officer: NonZeroU64,
    pub limit: DailyLimit,
    pub at: SystemTime,
}

#[derive(Default)]
pub struct LimitUses {
    list: Vec<LimitUse>,
}

impl LimitUses {
    pub fn new(list: Vec<LimitUse>) -> Self {
        Self { list }
    }
}

impl Core {
    fn limit_of(&self, limit: DailyLimit) -> Option<u16> {
        match limit {
            DailyLimit::Kick => self.settings.kick_limit(),
            DailyLimit::Mute => self.settings.mute_limit(),
            DailyLimit::Ban => self.settings.ban_limit(),
        }
    }

    // The officer's answer and the admins' alert when one more action goes over the limit.
    // None is the limit of an admin or of an action without one.
    pub(super) fn over_limit(
        &self,
        officer: NonZeroU64,
        limit: Option<DailyLimit>,
        command: &OutsideText,
        now: Instant,
    ) -> Option<(String, Action)> {
        let limit = limit?;
        let most = self.limit_of(limit)?;
        let wall = self.wall_time(now);
        let mut counted: Vec<SystemTime> = self
            .limit_uses
            .list
            .iter()
            .filter(|used| used.officer == officer && used.limit == limit)
            .filter(|used| wall < used.at + WINDOW)
            .map(|used| used.at)
            .collect();
        if counted.len() < usize::from(most) {
            return None;
        }
        counted.sort();
        // After a lower limit, more than one action must leave the window. A limit of 0 never
        // frees one.
        let next = counted.get(counted.len() - usize::from(most)).map_or(
            " Ask an admin to raise it.".into(),
            |at| {
                format!(
                    " You can {} again <t:{}:R>.",
                    limit.name(),
                    unix(*at + WINDOW)
                )
            },
        );
        let reached = format!("daily limit of {}", plural(u64::from(most), limit.name()));
        let answer = format!("You reached your {reached}.{next}");
        let text = format!("<@{officer}> reached the {reached}, so {command} did not run.");
        Some((
            answer,
            Action::alert(AlertKind::DailyLimit, alert(text, RED)),
        ))
    }

    pub(super) fn count_use(
        &mut self,
        officer: NonZeroU64,
        limit: Option<DailyLimit>,
        now: Instant,
    ) -> Option<Action> {
        let limit = limit?;
        let wall = self.wall_time(now);
        let list = &mut self.limit_uses.list;
        list.retain(|used| wall < used.at + WINDOW);
        list.push(LimitUse {
            officer,
            limit,
            at: wall,
        });
        Some(Action::Save(Part::LimitUses(list.clone())))
    }
}

use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::plural;
use super::cards::{RED, unix};
use super::log_entry::LogEntry;
use super::officer_actions::OfficerAction;
use super::{Action, AlertKind, Core, Mark, Part};

const WINDOW: Duration = Duration::from_secs(24 * 3600);

// An officer's actions of one kind that count in the last 24 hours. Admins have no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyLimit {
    Kick,
    Mute,
    Ban,
}

impl DailyLimit {
    // The name in the store.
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
        action: &OfficerAction,
        now: Instant,
    ) -> Option<(String, Action)> {
        let limit = action.limit?;
        let officer = action.officer.asker.id;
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
        let most = plural(u64::from(most), limit.name());
        let answer = format!("You reached your daily limit of {most}.{next}");
        let entry = LogEntry::new(Mark::Error, "Daily limit reached", RED)
            .uuid(action.player_uuid())
            .fact("Command", &action.command)
            .fact("By", format!("<@{officer}>"))
            .fact("Limit", format!("{most} in 24 hours"));
        Some((answer, Action::alert(AlertKind::DailyLimit, entry)))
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

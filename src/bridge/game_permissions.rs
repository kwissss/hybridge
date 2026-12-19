use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::member_list::ListAnnouncement;
use super::panel_pages::Area;
use super::{Action, Core};

// A guild permission that a feature which runs on its own needs, as `/g permissions` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum GamePermission {
    Invite,
    ChangeRanks,
    Kick,
}

impl GamePermission {
    pub(super) fn name(self) -> &'static str {
        match self {
            GamePermission::Invite => "Invite members",
            GamePermission::ChangeRanks => "Change ranks",
            GamePermission::Kick => "Kick Members",
        }
    }
}

const RETRY: Duration = Duration::from_secs(86_400);

// When Hypixel refused each permission to a feature that runs on its own. The feature stays off
// until it tries again.
#[derive(Default)]
pub(super) struct GameRefusals(HashMap<GamePermission, Instant>);

impl GameRefusals {
    fn has(&self, permission: GamePermission) -> bool {
        self.0.contains_key(&permission)
    }

    // Whether the permission was not refused before.
    fn refuse(&mut self, permission: GamePermission, now: Instant) -> bool {
        self.0.insert(permission, now).is_none()
    }

    fn due(&self, now: Instant) -> Vec<GamePermission> {
        self.0
            .iter()
            .filter(|&(_, &at)| now >= at + RETRY)
            .map(|(&permission, _)| permission)
            .collect()
    }

    fn all(&self) -> Vec<GamePermission> {
        self.0.keys().copied().collect()
    }

    fn forget(&mut self, permission: GamePermission) {
        self.0.remove(&permission);
    }
}

impl Core {
    pub(super) fn may_in_game(&self, permission: GamePermission) -> bool {
        !self.game_refusals.has(permission)
    }

    pub(super) fn forbidden_in_game(
        &mut self,
        permission: GamePermission,
        now: Instant,
    ) -> Vec<Action> {
        if !self.game_refusals.refuse(permission, now) {
            return vec![];
        }
        self.redraw_panels(|_| true)
    }

    pub(super) fn game_refusals_tick(&mut self, now: Instant) -> Vec<Action> {
        let due = self.game_refusals.due(now);
        self.try_again_in_game(&due, now)
    }

    // A new rank of the bridge account can hold the permissions.
    pub(super) fn rank_changed(
        &mut self,
        announcement: &ListAnnouncement,
        now: Instant,
    ) -> Vec<Action> {
        let changed = match announcement {
            ListAnnouncement::Changed(uuid) => self.bridge_account.uuid() == Some(*uuid),
            ListAnnouncement::Listed {
                account_rank_changed,
                ..
            } => *account_rank_changed,
            _ => false,
        };
        if !changed {
            return vec![];
        }
        let all = self.game_refusals.all();
        self.try_again_in_game(&all, now)
    }

    pub(super) fn check_again(&mut self, area: Area, now: Instant) -> Vec<Action> {
        let permissions: Vec<GamePermission> = self
            .disabled()
            .into_iter()
            .filter(|disabled| disabled.area == area)
            .filter_map(|disabled| disabled.permission)
            .collect();
        let before = self.able();
        for permission in permissions {
            self.game_refusals.forget(permission);
        }
        self.start_able(before, now)
    }

    fn try_again_in_game(&mut self, permissions: &[GamePermission], now: Instant) -> Vec<Action> {
        if permissions.is_empty() {
            return vec![];
        }
        let before = self.able();
        for permission in permissions {
            self.game_refusals.forget(*permission);
        }
        let mut actions = self.start_able(before, now);
        actions.extend(self.redraw_panels(|_| true));
        actions
    }
}

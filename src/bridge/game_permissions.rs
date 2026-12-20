use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::guild_reads::{Answer, GuildRead};
use super::member_list::ListAnnouncement;
use super::{Action, Core};

// The read of the guild permissions of the bridge account's rank.
struct PermissionsRead;

impl GuildRead for PermissionsRead {
    fn line(&self) -> String {
        "g mypermissions".into()
    }

    // A missing line would look like a missing permission.
    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        match answer {
            Some(answer) if answer.whole() => core.permissions_listed(&answer.lines(), now),
            _ => vec![],
        }
    }
}

// A guild permission that a feature which runs on its own, or a button of the member card,
// needs, as Hypixel names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum GamePermission {
    Invite,
    ChangeRanks,
    MuteMembers,
    Kick,
    ModifyMotd,
}

impl GamePermission {
    const ALL: [GamePermission; 5] = [
        GamePermission::Invite,
        GamePermission::ChangeRanks,
        GamePermission::MuteMembers,
        GamePermission::Kick,
        GamePermission::ModifyMotd,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            GamePermission::Invite => "Invite members",
            GamePermission::ChangeRanks => "Change ranks",
            GamePermission::MuteMembers => "Mute Members",
            GamePermission::Kick => "Kick Members",
            GamePermission::ModifyMotd => "Modify Guild MOTD",
        }
    }
}

// Hypixel's answer to g mypermissions: "{rank} Rank Permissions", then " - {name}" for each
// permission of the rank, or one line for a rank without any. None for any other answer.
fn listed<'a>(lines: &[&'a str]) -> Option<Vec<&'a str>> {
    let (heading, permissions) = lines.split_first()?;
    if !heading.ends_with(" Rank Permissions") {
        return None;
    }
    if permissions == ["Your rank does not have any permissions!"] {
        return Some(Vec::new());
    }
    permissions
        .iter()
        .map(|line| line.strip_prefix("- "))
        .collect()
}

const RETRY: Duration = Duration::from_secs(86_400);

// When Hypixel or a read of the permissions refused each permission to the bridge account. The
// features and member card buttons that need it stay off until it tries again.
#[derive(Default)]
pub(super) struct GameRefusals(HashMap<GamePermission, Instant>);

impl GameRefusals {
    fn has(&self, permission: GamePermission) -> bool {
        self.0.contains_key(&permission)
    }

    // Whether the permission was not refused before.
    fn refuse(&mut self, permission: GamePermission, now: Instant) {
        self.0.insert(permission, now);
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

    pub(super) fn forbidden_in_game(&mut self, permission: GamePermission, now: Instant) {
        self.game_refusals.refuse(permission, now);
    }

    // After a login or a join, the permissions are read once the member list shows the account
    // in a guild, since Hypixel refuses the read outside one.
    pub(super) fn read_permissions_once_in_guild(&mut self) {
        self.permissions_read_due = true;
    }

    pub(super) fn read_permissions_if_due(&mut self) {
        if self.bridge_account.in_guild() && std::mem::take(&mut self.permissions_read_due) {
            self.read_in_game(PermissionsRead);
        }
    }

    // A listed permission is granted, and a missing one is refused, so its feature stays off
    // before anything fails.
    pub(super) fn permissions_listed(&mut self, lines: &[&str], now: Instant) -> Vec<Action> {
        let Some(listed) = listed(lines) else {
            return vec![];
        };
        let before = self.able();
        for permission in GamePermission::ALL {
            if listed.contains(&permission.name()) {
                self.game_refusals.forget(permission);
            } else {
                self.game_refusals.refuse(permission, now);
            }
        }
        self.start_able(before, now)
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

    pub(super) fn check_again(
        &mut self,
        permissions: Vec<GamePermission>,
        now: Instant,
    ) -> Vec<Action> {
        let before = self.able();
        for permission in permissions {
            self.game_refusals.forget(permission);
        }
        if self.connections.minecraft() {
            self.read_in_game(PermissionsRead);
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
        self.start_able(before, now)
    }
}

use std::collections::HashMap;
use std::num::NonZeroU64;

use super::commands::{Definition, Level};
use super::{Core, Part, Rank};

// The command permissions and the rank ceiling of one Discord role.
#[derive(Debug, Clone, PartialEq)]
pub struct RolePermissions {
    pub role: NonZeroU64,
    // The names of the moderation commands that the role may use.
    pub commands: Vec<String>,
    pub rank_ceiling: Option<Rank>,
}

#[derive(Default)]
pub struct Permissions {
    roles: Vec<RolePermissions>,
    // The role that each open panel changes on the Permissions page.
    pub(super) picked: HashMap<NonZeroU64, NonZeroU64>,
}

impl Permissions {
    pub fn new(roles: Vec<RolePermissions>) -> Self {
        Self {
            roles,
            picked: HashMap::new(),
        }
    }

    // The roles belong to the bridge's old server. None when no role had a permission.
    pub(super) fn forget(&mut self) -> Option<Part> {
        let had = !self.roles.is_empty();
        *self = Permissions::default();
        had.then(|| Part::RolePermissions(Vec::new()))
    }

    pub(super) fn all(&self) -> &[RolePermissions] {
        &self.roles
    }

    pub(super) fn of(&self, role: NonZeroU64) -> Option<&RolePermissions> {
        self.roles.iter().find(|row| row.role == role)
    }

    // The changed row of the role, and the save of all rows. A role with neither commands nor
    // a rank ceiling has no row.
    pub(super) fn change(
        &mut self,
        role: NonZeroU64,
        change: impl FnOnce(&mut RolePermissions),
    ) -> Part {
        let index = match self.roles.iter().position(|row| row.role == role) {
            Some(index) => index,
            None => {
                self.roles.push(RolePermissions {
                    role,
                    commands: Vec::new(),
                    rank_ceiling: None,
                });
                self.roles.len() - 1
            }
        };
        change(&mut self.roles[index]);
        self.roles
            .retain(|row| !row.commands.is_empty() || row.rank_ceiling.is_some());
        Part::RolePermissions(self.roles.clone())
    }
}

impl Core {
    // The level that the member's roles give for this command. A role with the command's
    // permission makes its members officers for the command, with an officer's daily limit and
    // approval request.
    pub(super) fn level_for(&self, roles: &[NonZeroU64], definition: &Definition) -> Level {
        let level = self.level_of(roles);
        let permitted = roles.iter().any(|&role| {
            self.permissions
                .of(role)
                .is_some_and(|row| row.commands.iter().any(|name| name == definition.name))
        });
        if definition.level == Level::Officer && permitted {
            level.max(Level::Officer)
        } else {
            level
        }
    }

    // The highest of the rank ceilings of the member's roles, by the order of the guild's
    // ranks. None when no role has one.
    pub(super) fn rank_ceiling(&self, roles: &[NonZeroU64]) -> Option<&Rank> {
        let ranks = self.guild_ranks();
        roles
            .iter()
            .filter_map(|&role| self.permissions.of(role)?.rank_ceiling.as_ref())
            .max_by_key(|&ceiling| ranks.place(ceiling))
    }
}

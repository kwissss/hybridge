use std::collections::HashMap;
use std::num::NonZeroU64;

use super::commands::{Definition, Level};
use super::{Core, Part, Rank};

// The command permissions and the rank ceiling of one Discord role.
#[derive(Debug, Clone, PartialEq)]
pub struct RolePermissions {
    pub role: NonZeroU64,
    // The names of the commands that the page turned on for the role.
    pub commands: Vec<String>,
    // The names of the moderation commands that the page turned off for an officer role.
    pub turned_off: Vec<String>,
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

    // The changed row of the role, and the save of all rows. A role with no commands, none
    // turned off, and no rank ceiling has no row.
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
                    turned_off: Vec::new(),
                    rank_ceiling: None,
                });
                self.roles.len() - 1
            }
        };
        change(&mut self.roles[index]);
        self.roles.retain(|row| {
            !row.commands.is_empty() || !row.turned_off.is_empty() || row.rank_ceiling.is_some()
        });
        Part::RolePermissions(self.roles.clone())
    }
}

impl Core {
    // The level that the member's roles give for this command. A role that allows a command
    // above the member's level makes them an officer or admin for it, with that level's daily
    // limit and approval request. Admins always have every command.
    pub(super) fn level_for(&self, roles: &[NonZeroU64], definition: &Definition) -> Level {
        let level = self.level_of(roles);
        if level == Level::Admin || definition.level == Level::Everyone {
            level
        } else if roles.iter().any(|&role| self.allows(role, definition)) {
            level.max(definition.level)
        } else {
            Level::Everyone
        }
    }

    // An officer role has each moderation command until the page turns it off. Another role,
    // or an admin command such as /forcelink, needs the page to turn the command on.
    pub(super) fn allows(&self, role: NonZeroU64, definition: &Definition) -> bool {
        let row = self.permissions.of(role);
        let listed = |names: &[String]| names.iter().any(|name| name == definition.name);
        if self.is_officer_role(role) && definition.level == Level::Officer {
            !row.is_some_and(|row| listed(&row.turned_off))
        } else {
            row.is_some_and(|row| listed(&row.commands))
        }
    }

    // The refusal of a command that the member's roles don't allow.
    pub(super) fn level_text(&self, roles: &[NonZeroU64], definition: &Definition) -> String {
        if self.level_of(roles) >= definition.level {
            format!("Your roles can't use /{}.", definition.name)
        } else {
            format!(
                "Only {} can use /{}.",
                definition.level.members(),
                definition.name
            )
        }
    }

    pub(super) fn is_officer_role(&self, role: NonZeroU64) -> bool {
        self.settings.officer_roles().contains(&role)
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

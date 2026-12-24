use std::num::NonZeroU64;

use super::Core;
use super::answer_style::{and_list, plural};

// The roles that fit on the page. The longest line of one role is about 230 characters.
const ROLES: usize = 10;

impl Core {
    // What each role below admin can do, and what holds for every officer.
    pub(super) fn staff_summary(&self) -> String {
        let mut lines = Vec::new();
        if self.settings.officer_roles().is_empty() {
            lines.push("No officer role is set.".into());
        }
        let roles = self.staff_roles();
        lines.extend(roles.iter().take(ROLES).map(|&role| self.role_line(role)));
        if roles.len() > ROLES {
            let more = plural((roles.len() - ROLES) as u64, "more role");
            lines.push(format!("And {more}."));
        }
        lines.push(self.limits_line());
        lines.extend(self.approvals_line());
        lines.push("-# Admins have every command and no limits.".into());
        lines.join("\n")
    }

    // The officer roles, then the other roles with command permissions or a rank ceiling. A
    // role that is an admin role too gives its members the admin level.
    fn staff_roles(&self) -> Vec<NonZeroU64> {
        let others = (self.permissions.all().iter())
            .map(|row| row.role)
            .filter(|&role| !self.is_officer_role(role));
        (self.settings.officer_roles().iter().copied())
            .chain(others)
            .filter(|role| !self.settings.admin_roles().contains(role))
            .collect()
    }

    fn limits_line(&self) -> String {
        let limits = [
            (self.settings.kick_limit(), "kick"),
            (self.settings.mute_limit(), "mute"),
            (self.settings.ban_limit(), "ban"),
        ];
        let limited: Vec<String> = limits
            .iter()
            .filter_map(|&(most, action)| Some(plural(most?.into(), action)))
            .collect();
        let unlimited: Vec<String> = limits
            .iter()
            .filter(|(most, _)| most.is_none())
            .map(|(_, action)| format!("{action}s"))
            .collect();
        let list = |items: &[String]| {
            let items: Vec<&str> = items.iter().map(String::as_str).collect();
            and_list(&items)
        };
        let mut parts = Vec::new();
        if !limited.is_empty() {
            parts.push(format!("{} a day", list(&limited)));
        }
        if !unlimited.is_empty() {
            parts.push(format!("no limit for {}", list(&unlimited)));
        }
        format!("Each officer: {}", parts.join(", "))
    }

    // None when no action needs a second officer.
    fn approvals_line(&self) -> Option<String> {
        let needed: Vec<&str> = [
            (self.settings.kick_approval(), "kicks"),
            (self.settings.ban_approval(), "bans"),
            (self.settings.demote_approval(), "demotions"),
        ]
        .into_iter()
        .filter_map(|(on, actions)| on.then_some(actions))
        .collect();
        (!needed.is_empty()).then(|| format!("A second officer approves: {}", and_list(&needed)))
    }
}

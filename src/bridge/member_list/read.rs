// The read of the member list, which comes as Hypixel's online list format, rank by rank.
use std::time::{Duration, Instant};

use super::ListWanted;
use crate::bridge::guild_reads::{Answer, GuildRead};
use crate::bridge::{Action, Core};

pub(super) struct MemberListRead {
    // How often the bridge account had left a guild when the read was asked for.
    pub(super) leaves: u32,
}

impl GuildRead for MemberListRead {
    fn kind(&self) -> &'static str {
        "g members"
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let before_leave = self.leaves != core.bridge_account.leaves();
        match answer {
            Some(answer) => core.member_list_read(&answer, before_leave, now),
            None => core.member_list_failed(now),
        }
    }
}

impl Core {
    // For a feature that needs the online dots more often than the refresh reads them.
    pub(in crate::bridge) fn keep_member_list_newer(&mut self, than: Duration, now: Instant) {
        let old = (self.member_list.read_at).is_none_or(|at| now - at >= than);
        let can_read = self.connections.minecraft() && self.bridge_account.may_read_member_list();
        if old && can_read {
            self.want_member_list(ListWanted::Fresh, now);
        }
    }
}

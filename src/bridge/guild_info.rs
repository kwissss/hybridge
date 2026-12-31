use std::time::Instant;

use super::guild_reads::{Answer, GuildRead};
use super::officer_actions::OfficerAction;
use super::officer_replies::Reply;
use super::{Action, Core};

pub(super) const INFO_LINE: &str = "g info";

// A read of the guild info, which teaches the bridge the guild's name, level, and age first, so
// what it is for reads them.
pub(super) enum GuildInfoRead {
    // The overview shows the guild's level and age.
    Overview,
    // The waitlist reads the free slots.
    FreeSlots,
    // The guild's name goes into the confirmation of /leave.
    Leave(Box<OfficerAction>, Reply),
}

impl GuildRead for GuildInfoRead {
    fn kind(&self) -> &'static str {
        INFO_LINE
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let lines = answer.as_ref().map(Answer::lines);
        if let Some(lines) = &lines {
            core.shown_guild.informed(lines);
        }
        match *self {
            GuildInfoRead::Overview => vec![],
            GuildInfoRead::FreeSlots => core.slots_read(lines.as_deref().unwrap_or_default(), now),
            GuildInfoRead::Leave(leave, reply) => {
                core.leave_guild_named(leave, reply, lines.is_some(), now)
            }
        }
    }

    fn asked(&self) -> bool {
        matches!(self, GuildInfoRead::Leave(..))
    }

    fn by_officer(&self) -> bool {
        matches!(self, GuildInfoRead::Leave(..))
    }

    fn failed(self: Box<Self>, core: &mut Core, reason: &str, _: Instant) -> Vec<Action> {
        match *self {
            GuildInfoRead::Leave(leave, reply) => core.leave_failed(&leave, reply, reason),
            GuildInfoRead::Overview | GuildInfoRead::FreeSlots => Vec::new(),
        }
    }
}

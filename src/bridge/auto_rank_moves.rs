use std::time::Instant;

use super::answer_style::and_list;
use super::audit_entries::{CommandEntry, RankMove};
use super::auto_ranks::Promotion;
use super::commands::guild::{self, LineError, Reply};
use super::commands::set_rank::SETRANK;
use super::commands::{Definition, replies};
use super::guild_commands::{EntryCommand, Outcome};
use super::in_game::GameLine;
use super::requester::Caller;
use super::shown_name::ShownName;
use super::{Action, Core, PendingDemotion, PlayerUuid, Rank};

const FEATURE: &str = "Automatic ranks";

// An officer can give the member another rank while the line is out, and the line of that is
// not the answer.
struct AutoMove {
    entry: CommandEntry,
    uuid: PlayerUuid,
    to: Rank,
    demotion: bool,
}

impl EntryCommand for AutoMove {
    fn definition(&self) -> &'static Definition {
        self.entry.definition
    }

    fn player(&self) -> &str {
        &self.entry.player
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        Some(self.uuid)
    }

    fn succeeded(&self, reply: &Reply) -> bool {
        (guild::of(self.entry.definition).succeeded)(reply)
            && reply.line.ends_with(&format!(" to {}", self.to.as_str()))
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        if matches!(&outcome, Outcome::Failed(reply) if replies::no_such_rank(reply)) {
            actions.extend(core.guild_rank_missing(&self.to));
        }
        if self.demotion {
            actions.extend(core.demotion_answered(self.uuid, &outcome, now));
        } else {
            core.rank_records.promotion_answered(self.uuid, &outcome);
        }
        let entry = self.entry.outcome_entry(outcome, core.guild_ranks());
        actions.push(Action::audit(entry));
        actions
    }
}

fn auto_move(
    name: &ShownName,
    uuid: PlayerUuid,
    to: Rank,
    demotion: bool,
    by: Option<Caller>,
    reason: String,
) -> AutoMove {
    let by = match by {
        Some(caller) => format!("{FEATURE}, asked by {caller}"),
        None => FEATURE.into(),
    };
    AutoMove {
        entry: CommandEntry::own(&SETRANK, name.plain(), to.as_str(), uuid, by, reason),
        uuid,
        to,
        demotion,
    }
}

impl Core {
    pub(super) fn rank_line(
        &self,
        name: &ShownName,
        uuid: PlayerUuid,
        to: &Rank,
    ) -> Result<GameLine, LineError> {
        self.guild_line(&SETRANK, name.plain(), Some(uuid), to.as_str())
    }

    pub(super) fn promote(&mut self, promotions: Vec<Promotion>, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for promotion in promotions {
            let reason = format!(
                "{} asks for {}.",
                promotion.to,
                and_list(&promotion.rule.conditions())
            );
            let line = self.rank_line(&promotion.name, promotion.uuid, &promotion.to);
            let (uuid, to) = (promotion.uuid, promotion.to);
            let promote = auto_move(
                &promotion.name,
                uuid,
                to.clone(),
                false,
                promotion.by,
                reason,
            );
            match line {
                Ok(line) => {
                    let queued = self.run_in_game(line, promote);
                    self.rank_records.promotion_queued(uuid, queued, to);
                }
                refused => actions.extend(self.run_or_fail(refused, promote, now)),
            }
        }
        actions
    }

    // The demotion is saved before its line goes out, so a restart in between leaves no rank hold.
    pub(super) fn demote(&mut self, demotion: PendingDemotion, now: Instant) -> Vec<Action> {
        let name = self.shown_name(&demotion.uuid);
        let line = self.rank_line(&name, demotion.uuid, &demotion.to);
        let uuid = demotion.uuid;
        let demote = auto_move(
            &name,
            uuid,
            demotion.to.clone(),
            true,
            None,
            demotion.reason(),
        );
        match line {
            Ok(line) => {
                let queued = self.run_in_game(line, demote);
                self.rank_records.demotion_queued(demotion, queued)
            }
            refused => self.run_or_fail(refused, demote, now),
        }
    }

    // For a demotion whose answer the bridge did not see.
    pub(super) fn demotion_entry(&self, demotion: &PendingDemotion) -> Action {
        let name = self.shown_name(&demotion.uuid);
        let (from, to) = (demotion.from.clone(), demotion.to.clone());
        let entry = (RankMove::Down)
            .entry(Some(demotion.uuid), name, from, to)
            .fact("By", FEATURE)
            .fact("Reason", demotion.reason());
        Action::audit(entry)
    }
}

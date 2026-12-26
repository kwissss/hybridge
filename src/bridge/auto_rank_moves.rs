use std::time::Instant;

use super::audit_entries::{OwnAudited, moderation_entry};
use super::auto_ranks::Promotion;
use super::cards::GREEN;
use super::chat_line::Notification;
use super::commands::Definition;
use super::commands::guild::{self, LineError, Reply, SETRANK};
use super::in_game::GameLine;
use super::rank_graces::PendingDemotion;
use super::runner::{EntryCommand, Outcome};
use super::shown_name::ShownName;
use super::{Action, Core, PlayerUuid, Rank};

// An officer can give the member another rank while the line is out, and the line of that is
// not the answer.
struct AutoMove {
    entry: OwnAudited,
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

    fn succeeded(&self, reply: &Reply) -> bool {
        (guild::of(self.entry.definition).succeeded)(reply)
            && reply.line.ends_with(&format!(" to {}", self.to.as_str()))
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.demotion {
            actions.extend(core.demotion_answered(self.uuid, &outcome, now));
        } else if !matches!(outcome, Outcome::Answered(_)) {
            // A later promotion of the member to the same rank is then somebody else's.
            core.auto_ranks.promoting.remove(&self.uuid);
        }
        actions.extend(Box::new(self.entry).answered(core, outcome, now));
        actions
    }
}

fn auto_move(
    name: &ShownName,
    uuid: PlayerUuid,
    to: Rank,
    demotion: bool,
    reason: String,
) -> AutoMove {
    let done = match demotion {
        true => "Member demoted",
        false => "Member promoted",
    };
    AutoMove {
        entry: OwnAudited {
            definition: &SETRANK,
            titles: ("Automatic rank", done),
            player: name.plain().to_string(),
            uuid: Some(uuid),
            reason,
        },
        uuid,
        to,
        demotion,
    }
}

impl Core {
    pub(super) fn rank_line(&self, name: &ShownName, to: &Rank) -> Result<GameLine, LineError> {
        self.guild_line(&SETRANK, name.plain(), to.as_str())
    }

    pub(super) fn promote(&mut self, promotions: Vec<Promotion>, now: Instant) -> Vec<Action> {
        self.auto_ranks.promoting.clear();
        let mut actions = Vec::new();
        for promotion in promotions {
            let reason = format!(
                "From {} to {}, whose rule asks for {}.",
                promotion.from,
                promotion.to,
                promotion.rule.conditions().join(" and ")
            );
            let line = self.rank_line(&promotion.name, &promotion.to);
            let (uuid, to) = (promotion.uuid, promotion.to);
            let promote = auto_move(&promotion.name, uuid, to.clone(), false, reason);
            match line {
                Ok(line) => {
                    let queued = self.run_in_game(line, promote);
                    self.auto_ranks.promoting.insert(uuid, (queued, to));
                }
                refused => actions.extend(self.run_or_fail(refused, promote, now)),
            }
        }
        actions
    }

    // The demotion is saved before its line goes out, so a restart in between leaves no rank hold.
    pub(super) fn demote(&mut self, demotion: PendingDemotion, now: Instant) -> Vec<Action> {
        let name = self.shown_name(&demotion.uuid);
        let line = self.rank_line(&name, &demotion.to);
        let uuid = demotion.uuid;
        let demote = auto_move(&name, uuid, demotion.to.clone(), true, demotion.reason());
        match line {
            Ok(line) => {
                let queued = self.run_in_game(line, demote);
                self.demotion_queued(demotion, queued)
            }
            refused => self.run_or_fail(refused, demote, now),
        }
    }

    // For a demotion whose answer the bridge did not see.
    pub(super) fn demotion_entry(&self, demotion: &PendingDemotion) -> Action {
        let name = self.shown_name(&demotion.uuid);
        let text = format!(
            "{name} was demoted from {} to {}.",
            demotion.from, demotion.to
        );
        let facts = [("Player", name.to_string()), ("Reason", demotion.reason())];
        moderation_entry("Member demoted", &text, GREEN, Some(demotion.uuid), &facts)
    }

    // The line of a rank change names nobody who made it, so a change that the bridge sent is
    // told by the member and the new rank.
    pub(super) fn rank_moved(
        &mut self,
        kind: Notification,
        uuid: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        match kind {
            Notification::Promoted | Notification::Demoted => {
                let rank = self.listed_rank(uuid).cloned();
                if let Some(rank) = &rank
                    && self.demotion_went_out(uuid, rank)
                {
                    return self.demotion_confirmed(uuid, now);
                }
                let own = match self.auto_ranks.promoting.remove(&uuid) {
                    Some((queued, to)) => {
                        let own =
                            rank.as_ref() == Some(&to) && !self.runner.waits_to_go_out(queued);
                        // The run chose its promotion for the old rank. Later, it would undo a
                        // demotion, or lower a member whom an officer promoted higher.
                        self.withdraw(queued);
                        own
                    }
                    None => false,
                };
                actions.extend(self.given_rank_changed(uuid, rank.filter(|_| own)));
            }
            Notification::LeftGuild | Notification::Kicked | Notification::JoinedGuild => {
                actions.extend(self.given_rank_changed(uuid, None));
            }
            _ => {}
        }
        actions.extend(self.rank_hold_notification(kind, uuid));
        actions
    }
}

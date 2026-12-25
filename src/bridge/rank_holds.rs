use super::chat_line::Notification;
use super::member_list::Membership;
use super::shown_name::ShownName;
use super::sync_runs::first_named;
use super::{Action, Core, Part, PlayerUuid, RowChanges};

impl Core {
    // The line of a demotion is the same for /demote, /setrank, and a demotion in the game. The
    // hold also starts while automatic ranks are off, so it counts once an admin turns them on.
    pub(super) fn rank_hold_notification(
        &mut self,
        kind: Notification,
        uuid: PlayerUuid,
    ) -> Vec<Action> {
        // The run chose its promotion for the old rank. Later, it would undo a demotion, or lower a
        // member whom an officer promoted higher.
        if matches!(kind, Notification::Promoted | Notification::Demoted)
            && let Some(queued) = self.auto_ranks.promoting.remove(&uuid)
        {
            self.withdraw(queued);
        }
        match kind {
            Notification::Demoted if !self.bridge_account.is(uuid) => self.hold(uuid),
            // A promotion by anyone and a leave end the hold. The bridge can miss a leave while it
            // is offline, so a join ends it too.
            Notification::Promoted
            | Notification::LeftGuild
            | Notification::Kicked
            | Notification::JoinedGuild => self.holds_ended(vec![uuid]),
            _ => vec![],
        }
    }

    fn hold(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        if !self.auto_ranks.holds.insert(uuid) {
            return vec![];
        }
        vec![Action::Save(Part::RankHolds(RowChanges {
            written: vec![uuid],
            removed: vec![],
        }))]
    }

    // A hold stays while its member's membership is not known yet.
    pub(super) fn holds_outside(&mut self) -> Vec<Action> {
        let gone = (self.auto_ranks.holds.iter().copied())
            .filter(|uuid| self.membership(*uuid) == Membership::Outside)
            .collect();
        self.holds_ended(gone)
    }

    fn holds_ended(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let ended = uuids
            .into_iter()
            .filter(|uuid| self.auto_ranks.holds.remove(uuid))
            .collect();
        RowChanges::removed(ended, Part::RankHolds)
    }

    // The preview lists each held member of the ladder, so this text can name only the first.
    pub(super) fn holds_text(&self) -> Option<String> {
        let mut held: Vec<ShownName> = (self.auto_ranks.holds.iter())
            .map(|uuid| self.shown_name(uuid))
            .collect();
        held.sort_by_key(|name| name.sort_key());
        let names = held.iter().map(ToString::to_string).collect();
        (!held.is_empty()).then(|| {
            format!(
                "### On hold\nThese members were demoted, so automatic ranks skip them until \
                 somebody promotes them.\n{}",
                first_named(names)
            )
        })
    }
}

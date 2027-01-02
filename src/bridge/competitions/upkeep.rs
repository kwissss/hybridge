use std::num::NonZeroU64;
use std::time::SystemTime;

use crate::bridge::cards::GREEN;
use crate::bridge::deleted_messages::forget_deleted;
use crate::bridge::{Action, Core, HISTORY_KEPT, Part, PlayerUuid};

use super::cards::{closed, closed_card};
use super::{CompetitionChange, Competitions, Stage};

impl Competitions {
    // The players whose names a result, a sign-up, or the page shows.
    pub(in crate::bridge) fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.all.iter().flat_map(|competition| {
            let ended = competition.standings.iter().map(|(uuid, _)| *uuid);
            let removed = competition.removed_players.iter().copied();
            competition
                .sign_ups
                .iter()
                .copied()
                .chain(ended)
                .chain(removed)
        })
    }
}

impl Core {
    pub(super) fn forget_old_results(&mut self, wall: SystemTime) -> Option<Action> {
        let old = (self.competitions.all)
            .extract_if(.., |one| {
                one.stage == Stage::Ended && one.end() + HISTORY_KEPT <= wall
            })
            .map(|competition| competition.id);
        let old: Vec<u64> = old.collect();
        let removed = CompetitionChange::Removed(old.clone());
        (!old.is_empty()).then_some(Action::Save(Part::Competitions(removed)))
    }

    // The commands still work, and the next stage posts a card of its own.
    pub(in crate::bridge) fn competition_cards_deleted(
        &mut self,
        messages: &[NonZeroU64],
    ) -> Vec<Action> {
        (self.competitions.results).retain(|(_, result)| !messages.contains(&result.message));
        let changed = (self.competitions.all.iter_mut()).filter_map(|one| {
            forget_deleted([&mut one.card].into_iter(), messages).then_some(one.id)
        });
        let changed: Vec<u64> = changed.collect();
        let saves = changed.into_iter();
        saves
            .filter_map(|id| self.competitions.change(id, |_| {}))
            .collect()
    }

    // The bridge leaves the Discord server, and the competitions belong to the guild. Only a bot
    // that is still on the server can close the cards there.
    pub(in crate::bridge) fn competitions_moved(&mut self, on_server: bool) -> Vec<Action> {
        let text = "This competition moved to another Discord server.";
        let mut actions = Vec::new();
        for competition in &self.competitions.all {
            if let Some(tag) = self.competitions.posting.remove(&competition.id) {
                self.posts.ended(tag, closed_card(competition, text, GREEN));
            }
            let card = competition.card.filter(|_| on_server);
            actions.extend(card.map(|card| closed(competition, card, text, GREEN)));
        }
        self.competitions.shown.clear();
        self.competitions.results.clear();
        self.competitions.refused.clear();
        let open: Vec<u64> = self.open_competitions().map(|one| one.id).collect();
        actions.extend(open.into_iter().filter_map(|id| {
            self.competitions.change(id, |competition| {
                competition.card = None;
                competition.post_due = true;
            })
        }));
        actions
    }
}

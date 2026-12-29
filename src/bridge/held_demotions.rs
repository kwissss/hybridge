// A demotion that waits, because a rank whose place in the guild is not known could be the right one.
use super::cards::{YELLOW, alert};
use super::coleweight::meets_place;
use super::disabled::notice;
use super::rank_records::GracePeriod;
use super::{Action, AlertKind, Core, Mark, Rank, RankRule};

#[derive(Default)]
pub(super) struct HeldDemotions {
    // The unknown rank that held back a demotion in the last run.
    waits_for: Option<Rank>,
    // The rank of the last alert.
    alerted: Option<Rank>,
}

impl Core {
    // One alert until the place of its rank is known, also when a run in between holds back nobody.
    pub(super) fn demotions_held(
        &mut self,
        rules: &[RankRule],
        waits_for: Option<Rank>,
    ) -> Option<Action> {
        let held = &self.auto_ranks.held;
        let alerted = (held.alerted.clone()).filter(|rank| self.is_unplaced(rules, rank));
        let new = waits_for.clone().filter(|_| alerted.is_none());
        self.auto_ranks.held = HeldDemotions {
            waits_for,
            alerted: alerted.or_else(|| new.clone()),
        };
        let rank = new?;
        let text = if self.settings.lookups() {
            "Automatic ranks hold back a demotion, because Hybridge doesn't know the guild's \
             ranks. Open the Automatic ranks page in `/config` to read them."
                .into()
        } else {
            format!(
                "Automatic ranks hold back a demotion, because nobody holds {rank}, so Hybridge \
                 can't tell which ranks are below it. Give {rank} to a member, or take it off the ladder."
            )
        };
        Some(Action::alert(
            AlertKind::AutoDemotionHeld,
            alert(text, YELLOW),
        ))
    }

    // For the page, whose opening reads the guild. While that read runs, nothing is wrong yet.
    pub(super) fn held_demotion_line(&self) -> Option<String> {
        let rank = self.auto_ranks.held.waits_for.as_ref()?;
        if !self.demotes_for_places()
            || !self.is_unplaced(&self.auto_ranks.rules, rank)
            || self.guild_data.asking()
        {
            return None;
        }
        let why = if self.settings.lookups() {
            "until Hybridge can read the guild's ranks. Open this page again in 5 minutes.".into()
        } else {
            format!(
                "because nobody holds {rank}, so Hybridge can't tell which ranks are below it. \
                 Give {rank} to a member, or take it off the ladder."
            )
        };
        Some(notice(&self.mark(Mark::Warning), "A demotion waits", &why))
    }

    fn is_unplaced(&self, rules: &[RankRule], rank: &Rank) -> bool {
        self.unplaced(rules).any(|rule| rule.rank == *rank)
    }

    // Whether the next run could not demote the member whose grace period is over. The last place
    // that the bridge read counts at any age, because the run reads it again.
    pub(super) fn demotion_waits(&self, grace: &GracePeriod) -> bool {
        let place = self.global_places.last_read(grace.uuid);
        !meets_place(place, grace.place)
            && (self.unplaced_below(&self.auto_ranks.rules, place)).is_some()
    }
}

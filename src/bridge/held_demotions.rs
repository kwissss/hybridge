// Promotions and demotions that wait, because the place of a rank in the guild is not known.
use super::cards::{YELLOW, alert};
use super::coleweight::meets_place;
use super::disabled::notice;
use super::rank_records::GracePeriod;
use super::rank_rule::has_conditions;
use super::{Action, AlertKind, Core, Mark, Rank, RankRule};

const READ_AGAIN: &str =
    "until Hybridge can read the guild's ranks. Open this page again in 5 minutes.";

#[derive(Default)]
pub(super) struct HeldDemotions {
    // The unknown rank that held back a demotion in the last run.
    waits_for: Option<Rank>,
    // The rank of the last alert.
    alerted: Option<Rank>,
}

impl Core {
    // One alert until the place of its rank is known, also when a run in between holds back nobody.
    // `waits_for` is the unknown rank that held back a demotion.
    pub(super) fn ranks_held(
        &mut self,
        rules: &[RankRule],
        waits_for: Option<Rank>,
    ) -> Option<Action> {
        let held = &self.auto_ranks.held;
        let alerted = (held.alerted.clone()).filter(|rank| self.is_unplaced(rules, rank));
        let new = (waits_for.clone())
            .or_else(|| self.never_given(rules))
            .filter(|_| alerted.is_none());
        self.auto_ranks.held = HeldDemotions {
            waits_for,
            alerted: alerted.or_else(|| new.clone()),
        };
        let rank = new?;
        let text = if self.settings.lookups() {
            "Automatic ranks can hold back promotions and demotions, because Hybridge doesn't \
             know the guild's ranks. Open the Automatic ranks page in `/config` to read them."
                .into()
        } else {
            format!(
                "Automatic ranks hold back a demotion, because nobody holds {rank}, so Hybridge \
                 can't tell which ranks are below it. Give {rank} to a member, or take it off the ladder."
            )
        };
        Some(Action::alert(
            AlertKind::AutoRankUnknown,
            alert(text, YELLOW),
        ))
    }

    // A rank that the daily run would give if it knew the rank's place. Without a key nothing can
    // name the ranks, so there it is no problem to report.
    fn never_given(&self, rules: &[RankRule]) -> Option<Rank> {
        if !self.settings.lookups() {
            return None;
        }
        let rule = self.unplaced(rules).find(|rule| {
            has_conditions(rule)
                && rule.given_daily()
                && (rule.global_place.is_none() || self.settings.coleweight())
        })?;
        Some(rule.rank.clone())
    }

    // For the page, whose opening reads the guild. While that read runs, nothing is wrong yet.
    pub(super) fn held_ranks_line(&self) -> Option<String> {
        self.held_demotion_line().or_else(|| {
            if !self.settings.auto_ranks() || self.guild_data.asking() {
                return None;
            }
            self.never_given(&self.auto_ranks.rules)?;
            Some(notice(
                &self.mark(Mark::Warning),
                "Promotions wait",
                READ_AGAIN,
            ))
        })
    }

    fn held_demotion_line(&self) -> Option<String> {
        let rank = self.auto_ranks.held.waits_for.as_ref()?;
        if !self.demotes_for_places()
            || !self.is_unplaced(&self.auto_ranks.rules, rank)
            || self.guild_data.asking()
        {
            return None;
        }
        let why = if self.settings.lookups() {
            READ_AGAIN.into()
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

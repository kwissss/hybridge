use std::time::{Duration, Instant};

use super::answer_style::thousands;
use super::coleweight::{Coleweight, Reading, no_answer};
use super::join_cards::{JoinCheck, Progress};
use super::lookup_answers::needed;
use super::lookups::{Profile, Question};
use super::{Action, Core, PlayerUuid};

// Officers see a request this long after it at the latest, and an answer that is still missing
// then accepts nobody.
const WAITS: Duration = Duration::from_secs(3);

pub(super) type FoundLevel = Result<Progress, String>;
// None when the player's SkyBlock API is hidden.
pub(super) type FoundColeweight = Result<Option<Coleweight>, String>;

// What the bridge looks up about the player of a join request.
pub(super) enum Part<T> {
    NotLookedUp,
    ToAsk,
    Asked,
    Found(T),
}

impl<T> Part<T> {
    fn needed(needed: bool) -> Self {
        if needed {
            Part::ToAsk
        } else {
            Part::NotLookedUp
        }
    }

    fn missing(&self) -> bool {
        matches!(self, Part::ToAsk | Part::Asked)
    }

    // Whether this part must be asked now, which happens once.
    fn take_ask(&mut self) -> bool {
        let asks = matches!(self, Part::ToAsk);
        if asks {
            *self = Part::Asked;
        }
        asks
    }

    fn found(&mut self, found: impl FnOnce() -> T) {
        if self.missing() {
            *self = Part::Found(found());
        }
    }
}

enum Step {
    // Auto-accept asks only for what a minimum needs.
    AutoAccept,
    // The card shows both parts.
    Card(JoinCheck),
}

struct Pending {
    player: String,
    uuid: PlayerUuid,
    until: Instant,
    step: Step,
    level: Part<FoundLevel>,
    coleweight: Part<FoundColeweight>,
}

#[derive(Default)]
pub(super) struct JoinChecks(Vec<Pending>);

pub(super) fn waits_until(requested: Instant) -> Instant {
    requested + WAITS
}

impl Core {
    pub(super) fn auto_accept_checks(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        self.joining.checks.0.push(Pending {
            player: player.into(),
            uuid,
            until,
            step: Step::AutoAccept,
            level: Part::needed(self.settings.min_level() > 0),
            coleweight: Part::needed(self.settings.max_coleweight_place().is_some()),
        });
        self.join_checks_tick(now)
    }

    pub(super) fn join_card_checks(
        &mut self,
        player: &str,
        uuid: PlayerUuid,
        check: JoinCheck,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        self.joining.checks.0.push(Pending {
            player: player.into(),
            uuid,
            until,
            step: Step::Card(check),
            level: Part::needed(self.settings.lookups()),
            coleweight: Part::needed(self.settings.coleweight()),
        });
        self.join_checks_tick(now)
    }

    // An answer that still counts comes while its question is asked, so the list is read again
    // after each step.
    pub(super) fn join_checks_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        loop {
            let pending = &mut self.joining.checks.0;
            if let Some(check) = pending.iter_mut().find_map(|check| {
                let uuid = check.uuid;
                check.level.take_ask().then_some(uuid)
            }) {
                actions.extend(self.ask_hypixel(Question::Profile(check), now));
            } else if let Some(uuid) = pending.iter_mut().find_map(|check| {
                let uuid = check.uuid;
                check.coleweight.take_ask().then_some(uuid)
            }) {
                actions.extend(self.ask_coleweight(uuid, now));
            } else if let Some((index, taken)) = self.join_check_ends(now) {
                let pending = self.joining.checks.0.remove(index);
                actions.extend(self.join_check_ended(pending, taken, now));
            } else {
                return actions;
            }
        }
    }

    // The first check that needs no more waiting, with the outcome of auto-accept, which a card
    // does not have.
    fn join_check_ends(&self, now: Instant) -> Option<(usize, Result<String, String>)> {
        let mut pending = self.joining.checks.0.iter().enumerate();
        pending.find_map(|(index, check)| {
            let ended = match check.step {
                Step::AutoAccept => self.auto_accept_outcome(check, now),
                Step::Card(_) => (now >= check.until
                    || !check.level.missing() && !check.coleweight.missing())
                .then(|| Ok(String::new())),
            };
            Some((index, ended?))
        })
    }

    fn join_check_ended(
        &mut self,
        pending: Pending,
        outcome: Result<String, String>,
        now: Instant,
    ) -> Vec<Action> {
        let Pending { player, uuid, .. } = pending;
        match (pending.step, outcome) {
            (Step::Card(check), _) => {
                self.post_join_card(&player, check, pending.level, pending.coleweight, now)
            }
            (Step::AutoAccept, Ok(reason)) => self.accept_on_own(&player, uuid, reason, now),
            (Step::AutoAccept, Err(why)) => self.not_taken(&player, uuid, &why, pending.until, now),
        }
    }

    // The reason for accepting the player, or why the officers decide. None while an answer that
    // can still change the outcome is on its way.
    fn auto_accept_outcome(
        &self,
        pending: &Pending,
        now: Instant,
    ) -> Option<Result<String, String>> {
        let Some(link) = self.link_of_uuid(pending.uuid) else {
            return Some(Err("they have no linked Discord account".into()));
        };
        let level = self.level_outcome(&pending.level);
        let place = self.place_outcome(&pending.coleweight);
        let late = match (&level, &place) {
            (Some(Err(why)), _) | (_, Some(Err(why))) => return Some(Err(why.clone())),
            (Some(Ok(level)), Some(Ok(place))) => {
                let member = link.discord;
                return Some(Ok(match (level, place) {
                    (Some(level), Some(place)) => {
                        format!("Linked to <@{member}>, not banned, {level}, and {place}.")
                    }
                    (Some(one), None) | (None, Some(one)) => {
                        format!("Linked to <@{member}>, not banned, and {one}.")
                    }
                    (None, None) => format!("Linked to <@{member}>, and not banned."),
                }));
            }
            (None, None) => "the SkyBlock level and the coleweight",
            (None, _) => "the SkyBlock level",
            (_, None) => "the coleweight",
        };
        (now >= pending.until).then(|| Err(format!("{late} didn't come in time")))
    }

    // None while the level is missing, and no text when no level is needed.
    fn level_outcome(&self, level: &Part<FoundLevel>) -> Option<Result<Option<String>, String>> {
        let min = self.settings.min_level();
        Some(match level {
            Part::NotLookedUp => Ok(None),
            Part::ToAsk | Part::Asked => return None,
            Part::Found(Err(_)) => Err("Hybridge couldn't check the SkyBlock level".into()),
            Part::Found(Ok(Progress { level, .. })) if *level < u64::from(min) => Err(format!(
                "their SkyBlock level is {level}, below the minimum of {min}"
            )),
            Part::Found(Ok(Progress { level, .. })) => {
                Ok(Some(format!("SkyBlock level {level} of at least {min}")))
            }
        })
    }

    fn place_outcome(
        &self,
        coleweight: &Part<FoundColeweight>,
    ) -> Option<Result<Option<String>, String>> {
        let read = match coleweight {
            Part::NotLookedUp => return Some(Ok(None)),
            Part::ToAsk | Part::Asked => return None,
            Part::Found(read) => read,
        };
        // An admin can remove the minimum while the answer is on its way.
        let Some(max) = self.settings.max_coleweight_place() else {
            return Some(Ok(None));
        };
        let max_place = thousands(u64::from(max));
        Some(match read {
            Err(_) => Err("Hybridge couldn't check the coleweight".into()),
            Ok(None) => {
                Err("their SkyBlock API is hidden, so their coleweight place isn't known".into())
            }
            Ok(Some(Coleweight { place, .. })) => {
                let at = thousands(u64::from(*place));
                if *place > max {
                    Err(format!(
                        "they're at global place {at} of the coleweight leaderboard, and the minimum is {max_place}"
                    ))
                } else {
                    Ok(Some(format!(
                        "global place {at} with a minimum of {max_place}"
                    )))
                }
            }
        })
    }

    pub(super) fn join_level_found(
        &mut self,
        uuid: PlayerUuid,
        profile: &Result<Option<Profile>, String>,
        now: Instant,
    ) -> Vec<Action> {
        for check in self.join_checks_of(uuid) {
            let player = check.player.clone();
            (check.level).found(|| needed(profile, &player).map(Progress::of));
        }
        let mut actions = self.join_checks_tick(now);
        actions.extend(self.late_join_level(uuid, profile));
        actions
    }

    pub(super) fn join_coleweight_found(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
        now: Instant,
    ) -> Vec<Action> {
        let found = match reading {
            Reading::Good(read) => Ok(Some(read.clone())),
            Reading::Hidden => Ok(None),
            Reading::Failed => Err(no_answer()),
        };
        for check in self.join_checks_of(uuid) {
            check.coleweight.found(|| found.clone());
        }
        let mut actions = self.join_checks_tick(now);
        actions.extend(self.late_join_coleweight(uuid, &found));
        actions
    }

    // The player is in the guild, so nobody decides about the request any more.
    pub(super) fn drop_join_checks(&mut self, uuid: PlayerUuid) {
        self.joining.checks.0.retain(|check| check.uuid != uuid);
    }

    fn join_checks_of(&mut self, uuid: PlayerUuid) -> impl Iterator<Item = &mut Pending> {
        let pending = self.joining.checks.0.iter_mut();
        pending.filter(move |check| check.uuid == uuid)
    }
}

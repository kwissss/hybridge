use std::time::{Duration, Instant};

use super::answer_style::thousands;
use super::coleweight::{Coleweight, Reading, meets_place, no_answer, top};
use super::join_card_facts::Progress;
use super::join_cards::JoinCheck;
use super::joining::Decision;
use super::player_api::ActiveProfiles;
use super::questions::{PlayerRead, Question, Read};
use super::{Action, Cause, Core, PlayerUuid};

// Officers see a request this long after it at the latest, and an answer that is still missing
// then accepts nobody.
const WAITS: Duration = Duration::from_secs(3);

// None when the player has no SkyBlock profile.
pub(super) type FoundLevel = Result<Read<Option<Progress>>, String>;
// None when the player's SkyBlock API is hidden.
pub(super) type FoundColeweight = Result<Option<Coleweight>, String>;

// What the bridge looks up about the player of a join request.
pub(super) enum Wanted<T> {
    NotLookedUp,
    ToAsk,
    Asked,
    Found(T),
}

impl<T> Wanted<T> {
    fn needed(needed: bool) -> Self {
        if needed {
            Wanted::ToAsk
        } else {
            Wanted::NotLookedUp
        }
    }

    fn need_if(&mut self, needed: bool) {
        if needed && matches!(self, Wanted::NotLookedUp) {
            *self = Wanted::ToAsk;
        }
    }

    fn missing(&self) -> bool {
        matches!(self, Wanted::ToAsk | Wanted::Asked)
    }

    // Whether this part must be asked now, which happens once.
    fn take_ask(&mut self) -> bool {
        let asks = matches!(self, Wanted::ToAsk);
        if asks {
            *self = Wanted::Asked;
        }
        asks
    }

    fn found(&mut self, found: impl FnOnce() -> T) {
        if self.missing() {
            *self = Wanted::Found(found());
        }
    }
}

struct Pending {
    player: String,
    uuid: PlayerUuid,
    until: Instant,
    level: Wanted<FoundLevel>,
    coleweight: Wanted<FoundColeweight>,
}

impl Pending {
    fn missing(&self) -> bool {
        self.level.missing() || self.coleweight.missing()
    }
}

#[derive(Default)]
pub(super) struct JoinChecks {
    // They ask only for what a minimum needs.
    auto_accepts: Vec<Pending>,
    // A card shows both parts.
    cards: Vec<(Pending, JoinCheck)>,
}

impl JoinChecks {
    fn all(&mut self) -> impl Iterator<Item = &mut Pending> {
        let cards = self.cards.iter_mut().map(|(pending, _)| pending);
        self.auto_accepts.iter_mut().chain(cards)
    }

    fn next_ask(&mut self, take_ask: impl Fn(&mut Pending) -> bool) -> Option<PlayerUuid> {
        self.all()
            .find_map(|check| take_ask(check).then_some(check.uuid))
    }
}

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
        self.joining.checks.auto_accepts.push(Pending {
            player: player.into(),
            uuid,
            until,
            level: Wanted::NotLookedUp,
            coleweight: Wanted::NotLookedUp,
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
        let pending = Pending {
            player: player.into(),
            uuid,
            until,
            level: Wanted::needed(self.settings.lookups()),
            coleweight: Wanted::needed(self.settings.coleweight()),
        };
        self.joining.checks.cards.push((pending, check));
        self.join_checks_tick(now)
    }

    // An admin can set a minimum while an auto-accept waits. While its lookup can't run,
    // `join_decision` leaves the request to the officers.
    fn mark_new_minimums(&mut self) {
        let settings = &self.settings;
        let level = settings.min_level() > 0 && settings.reads_outside_guild();
        let place = settings.max_coleweight_place().is_some() && settings.coleweight();
        for check in &mut self.joining.checks.auto_accepts {
            check.level.need_if(level);
            check.coleweight.need_if(place);
        }
    }

    // An answer that still counts comes while its question is asked, so the list is read again
    // after each step.
    pub(super) fn join_checks_tick(&mut self, now: Instant) -> Vec<Action> {
        self.mark_new_minimums();
        let mut actions = Vec::new();
        loop {
            let checks = &mut self.joining.checks;
            if let Some(uuid) = checks.next_ask(|check| check.level.take_ask()) {
                let cause = Cause::JoinRequest(self.named_player(uuid));
                // A failed !level must not leave a request to the officers.
                let question = Question::Profile(uuid);
                actions.extend(self.ask_hypixel_despite_failure(question, cause, now));
            } else if let Some(uuid) = checks.next_ask(|check| check.coleweight.take_ask()) {
                actions.extend(self.ask_coleweight(uuid, now));
            } else if let Some((index, outcome)) = self.auto_accept_ends(now) {
                let Pending {
                    player,
                    uuid,
                    until,
                    ..
                } = self.joining.checks.auto_accepts.remove(index);
                let decision = match (self.join_decision(uuid, now), outcome) {
                    (Decision::Minimums, Ok(reason)) => Decision::Accept(reason),
                    (Decision::Minimums, Err(why)) => Decision::not_taken(uuid, &why),
                    (decision, _) => decision,
                };
                actions.extend(self.join_decided(&player, uuid, decision, until, now));
            } else if let Some(index) = (self.joining.checks.cards.iter())
                .position(|(pending, _)| now >= pending.until || !pending.missing())
            {
                let (pending, check) = self.joining.checks.cards.remove(index);
                let Pending {
                    player,
                    level,
                    coleweight,
                    ..
                } = pending;
                actions.extend(self.post_join_card(&player, check, level, coleweight, now));
            } else {
                return actions;
            }
        }
    }

    // The first auto-accept that needs no more waiting.
    fn auto_accept_ends(&self, now: Instant) -> Option<(usize, Result<String, String>)> {
        let mut pending = self.joining.checks.auto_accepts.iter().enumerate();
        pending.find_map(|(index, check)| Some((index, self.auto_accept_outcome(check, now)?)))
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
    fn level_outcome(&self, level: &Wanted<FoundLevel>) -> Option<Result<Option<String>, String>> {
        let min = self.settings.min_level();
        // An admin can remove the minimum while the answer is on its way.
        if min == 0 {
            return Some(Ok(None));
        }
        let read = match level {
            Wanted::NotLookedUp => return Some(Ok(None)),
            Wanted::ToAsk | Wanted::Asked => return None,
            Wanted::Found(read) => read,
        };
        Some(match read.as_ref().map(|read| &read.found) {
            Err(_) => Err("Hybridge couldn't check the SkyBlock level".into()),
            Ok(None) => Err("they have no SkyBlock profile".into()),
            Ok(Some(Progress { level, .. })) if *level < u64::from(min) => Err(format!(
                "their SkyBlock level is {level}, below the minimum of {min}"
            )),
            Ok(Some(Progress { level, .. })) => {
                Ok(Some(format!("SkyBlock level {level} of at least {min}")))
            }
        })
    }

    fn place_outcome(
        &self,
        coleweight: &Wanted<FoundColeweight>,
    ) -> Option<Result<Option<String>, String>> {
        // An admin can remove the minimum while the answer is on its way.
        let Some(max) = self.settings.max_coleweight_place() else {
            return Some(Ok(None));
        };
        let read = match coleweight {
            Wanted::NotLookedUp => return Some(Ok(None)),
            Wanted::ToAsk | Wanted::Asked => return None,
            Wanted::Found(read) => read,
        };
        Some(match read {
            Err(_) => Err("Hybridge couldn't check the coleweight".into()),
            Ok(None) => {
                Err("their SkyBlock API is hidden, so their coleweight place isn't known".into())
            }
            Ok(Some(Coleweight { place, .. })) => {
                let at = thousands(u64::from(*place));
                let top = top(max);
                if meets_place(Some(*place), max) {
                    Ok(Some(format!("coleweight place {at} in {top}")))
                } else {
                    Err(format!(
                        "they're at coleweight place {at}, and the guild asks for {top}"
                    ))
                }
            }
        })
    }

    pub(super) fn join_level_found(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let found = match read {
            Ok(read) => Ok(Read {
                found: (read.found.as_ref()).map(|found| Progress::of(found.best())),
                at: read.at,
            }),
            Err(failed) => Err(failed.text.clone()),
        };
        for check in self.join_checks_of(uuid) {
            check.level.found(|| found.clone());
        }
        let mut actions = self.join_checks_tick(now);
        actions.extend(self.late_join_level(uuid, &found));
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
        let checks = &mut self.joining.checks;
        checks.auto_accepts.retain(|pending| pending.uuid != uuid);
        checks.cards.retain(|(pending, _)| pending.uuid != uuid);
    }

    fn join_checks_of(&mut self, uuid: PlayerUuid) -> impl Iterator<Item = &mut Pending> {
        self.joining
            .checks
            .all()
            .filter(move |check| check.uuid == uuid)
    }
}

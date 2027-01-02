use std::time::{Duration, Instant};

use super::answer_style::{and_list, thousands};
use super::coleweight::{Coleweight, Reading, top};
use super::guild_minimums::{Check, LevelAnswer, PlaceAnswer};
use super::join_card_facts::Progress;
use super::join_cards::JoinCheck;
use super::joining::Decision;
use super::player_api::ActiveProfiles;
use super::questions::{PlayerRead, Question, Read};
use super::ranked_name::RankedName;
use super::{Action, Cause, Core, PlayerUuid};

// Officers see a request this long after it at the latest, and an answer that is still missing
// then accepts nobody.
const WAITS: Duration = Duration::from_secs(3);

// None when the player has no SkyBlock profile.
pub(super) type FoundLevel = Result<Read<Option<Progress>>, String>;
// None when the player's SkyBlock API is hidden.
pub(super) type FoundColeweight = Result<Option<Coleweight>, String>;

// Why auto-accept did not take a player. None when the card shows the reason, such as a missed
// requirement. An answer that failed or came too late has a text, because the card asks again and
// can then show a player who meets everything.
type NotTaken = Option<&'static str>;

// How the player meets a minimum, with no text when none counts, or why they are not taken.
type Outcome = Result<Option<String>, NotTaken>;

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

    // None while an answer is missing that a minimum still needs, and no text when no minimum
    // needs one or nothing was looked up.
    fn outcome(&self, needed: bool, judge: impl FnOnce(&T) -> Outcome) -> Option<Outcome> {
        match self {
            Wanted::Found(found) => Some(judge(found)),
            Wanted::ToAsk | Wanted::Asked if needed => None,
            Wanted::ToAsk | Wanted::Asked | Wanted::NotLookedUp => Some(Ok(None)),
        }
    }

    fn found(&mut self, found: impl FnOnce() -> T) {
        if self.missing() {
            *self = Wanted::Found(found());
        }
    }
}

struct Pending {
    player: RankedName,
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
    // They ask for what the card shows.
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
        player: RankedName,
        uuid: PlayerUuid,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        self.joining.checks.auto_accepts.push(Pending {
            player,
            uuid,
            until,
            level: Wanted::NotLookedUp,
            coleweight: Wanted::NotLookedUp,
        });
        self.join_checks_tick(now)
    }

    pub(super) fn join_card_checks(
        &mut self,
        player: RankedName,
        uuid: PlayerUuid,
        check: JoinCheck,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        let pending = Pending {
            player,
            uuid,
            until,
            level: Wanted::needed(self.settings.card_reads_level()),
            coleweight: Wanted::needed(self.settings.card_reads_place()),
        };
        self.joining.checks.cards.push((pending, check));
        self.join_checks_tick(now)
    }

    // An admin can set or remove a minimum while a request waits. While the lookup of a minimum
    // can't run, `join_decision` leaves the request to the officers.
    fn mark_new_minimums(&mut self) {
        let settings = &self.settings;
        let level = settings.level_check() == Check::Runs;
        let place = settings.place_check() == Check::Runs;
        for check in &mut self.joining.checks.auto_accepts {
            check.level.need_if(level);
            check.coleweight.need_if(place);
        }
        let (level, place) = (settings.card_reads_level(), settings.card_reads_place());
        for (check, _) in &mut self.joining.checks.cards {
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
                    (Decision::Minimums, Err(not_taken)) => Decision::Officers(JoinCheck {
                        not_taken,
                        ..JoinCheck::unbanned(uuid)
                    }),
                    (decision, _) => decision,
                };
                actions.extend(self.join_decided(player, uuid, decision, until, now));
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
                actions.extend(self.post_join_card(player, check, level, coleweight, now));
            } else {
                return actions;
            }
        }
    }

    // The first auto-accept that needs no more waiting.
    fn auto_accept_ends(&self, now: Instant) -> Option<(usize, Result<String, NotTaken>)> {
        let mut pending = self.joining.checks.auto_accepts.iter().enumerate();
        pending.find_map(|(index, check)| Some((index, self.auto_accept_outcome(check, now)?)))
    }

    // The reason for accepting the player, or why the officers decide. None while an answer that
    // can still change the outcome is on its way.
    fn auto_accept_outcome(
        &self,
        pending: &Pending,
        now: Instant,
    ) -> Option<Result<String, NotTaken>> {
        let Some(link) = self.link_of_uuid(pending.uuid) else {
            return Some(Err(None));
        };
        let level = self.level_outcome(&pending.level);
        let place = self.place_outcome(&pending.coleweight);
        let late = match (&level, &place) {
            (Some(Err(why)), _) | (_, Some(Err(why))) => return Some(Err(*why)),
            (Some(Ok(level)), Some(Ok(place))) => {
                let player = self.shown_name(&pending.uuid);
                let linked = format!("{player} is linked to <@{}>", link.discord);
                let met: Vec<&str> = [level, place]
                    .into_iter()
                    .flatten()
                    .map(String::as_str)
                    .collect();
                return Some(Ok(match met[..] {
                    [] => format!("{linked} and isn't banned."),
                    _ => format!(
                        "{linked}, isn't banned, and meets the requirements: {}.",
                        and_list(&met)
                    ),
                }));
            }
            (None, None) => "didn't get the SkyBlock level and the Coleweight in time",
            (None, _) => "didn't get the SkyBlock level in time",
            (_, None) => "didn't get the Coleweight in time",
        };
        (now >= pending.until).then_some(Err(Some(late)))
    }

    fn level_outcome(&self, level: &Wanted<FoundLevel>) -> Option<Outcome> {
        let needed = self.settings.level_check() != Check::NotNeeded;
        level.outcome(needed, |read| {
            let level = (read.as_ref()).map(|read| read.found.as_ref().map(|found| found.level));
            match self.settings.judge_level(level) {
                LevelAnswer::NoMinimum => Ok(None),
                LevelAnswer::Met { level, min } => {
                    Ok(Some(format!("SkyBlock level {min} (has {level})")))
                }
                LevelAnswer::Below { .. } | LevelAnswer::NoProfile { .. } => Err(None),
                LevelAnswer::Failed { .. } => Err(Some("couldn't check the SkyBlock level")),
            }
        })
    }

    fn place_outcome(&self, coleweight: &Wanted<FoundColeweight>) -> Option<Outcome> {
        let needed = self.settings.place_check() != Check::NotNeeded;
        let at = |place: u32| thousands(u64::from(place));
        coleweight.outcome(needed, |read| match self.settings.judge_place(read) {
            PlaceAnswer::NoMinimum => Ok(None),
            PlaceAnswer::Met { place, lowest } => Ok(Some(format!(
                "Coleweight place in {} (has {})",
                top(lowest),
                at(place)
            ))),
            PlaceAnswer::NotMet { .. } | PlaceAnswer::HiddenApi { .. } => Err(None),
            PlaceAnswer::Failed { .. } => Err(Some("couldn't check the Coleweight")),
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
        let found = reading.found();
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

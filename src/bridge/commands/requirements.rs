use std::time::{Duration, Instant};

use super::coleweight::COLEWEIGHT;
use super::player_commands::PlayerCommand;
use super::{Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::asking::Asking;
use crate::bridge::bans::until_text;
use crate::bridge::cards::{GREEN, RED, YELLOW, hypixel_read};
use crate::bridge::coleweight::{Reading, no_answer};
use crate::bridge::directory::Player;
use crate::bridge::guild_minimums::{Check, LevelAnswer, NoLevel, PlaceAnswer};
use crate::bridge::lookup_answers::NO_API_KEY;
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::questions::{PlayerRead, Question, Read};
use crate::bridge::{Action, Card, Cause, CommandAnswer, Core, Mark, PlayerUuid, Requester};

pub const REQUIREMENTS: Definition = Definition {
    category: Some(Category::Guild),
    arguments: &[OPTIONAL_PLAYER],
    ..Definition::new(
        "requirements",
        "Requirements",
        "Check a player against the guild's minimums",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Discord(requirements),
    )
};

const NO_MINIMUMS: &str = "This guild has no minimums.";

#[derive(Default)]
pub(in crate::bridge) struct RequirementChecks {
    asking_level: Asking<PendingCheck>,
    asking_place: Asking<PendingCheck>,
}

struct PendingCheck {
    requester: Requester,
    player: Player,
    for_officer: bool,
    cause: Cause,
    // None until the read ended. The level in it is None without a SkyBlock profile.
    level: Option<Result<Read<Option<u64>>, String>>,
    place: Option<Reading>,
}

fn requirements(core: &mut Core, mut invocation: Invocation, now: Instant) -> Vec<Action> {
    let for_officer = invocation.level >= Level::Officer;
    let no_minimums = core.settings.level_check() == Check::NotNeeded
        && core.settings.place_check() == Check::NotNeeded;
    // An officer who names a player still learns of a ban.
    if no_minimums && !(for_officer && invocation.argument().is_some()) {
        let card = Card::titled(REQUIREMENTS.title, NO_MINIMUMS, GREEN);
        let answer = CommandAnswer::on_discord(card).private();
        return core.answer(invocation.requester, answer);
    }
    invocation.requester = invocation.requester.private();
    let invocation = match core.with_mentioned(invocation) {
        Ok(invocation) => invocation,
        Err(refusal) => return refusal,
    };
    let command = PlayerCommand::Requirements { for_officer };
    core.start_player_command(&REQUIREMENTS, invocation, command, false, now)
}

impl Core {
    pub(super) fn requirements_of(
        &mut self,
        requester: Requester,
        player: Player,
        for_officer: bool,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let check = PendingCheck {
            requester,
            player,
            for_officer,
            cause,
            level: None,
            place: None,
        };
        self.requirements_step(check, now)
    }

    // An admin can set a minimum while a read is on its way, so each answer comes back here.
    fn requirements_step(&mut self, check: PendingCheck, now: Instant) -> Vec<Action> {
        let uuid = check.player.uuid;
        // The Guild key alone reads a guild member, and the answer about anybody else says so.
        let reads_level = matches!(
            self.settings.level_check(),
            Check::Runs | Check::CannotRun(NoLevel::GuildKeyAlone)
        );
        if check.level.is_none() && reads_level {
            let cause = check.cause.clone();
            self.requirement_checks.asking_level.push(uuid, check);
            return self.ask_hypixel(Question::Profile(uuid), cause, now);
        }
        if check.place.is_none() && self.settings.place_check() == Check::Runs {
            self.requirement_checks.asking_place.push(uuid, check);
            return self.ask_coleweight(uuid, now);
        }
        self.requirements_answer(check, now)
    }

    pub(in crate::bridge) fn requirements_level_found(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for mut check in self.requirement_checks.asking_level.collect(uuid) {
            check.level = Some(match read {
                Ok(read) => Ok(Read {
                    found: read.found.as_ref().map(|found| found.best().level),
                    at: read.at,
                }),
                Err(failed) => Err(failed.text.clone()),
            });
            actions.extend(self.requirements_step(check, now));
        }
        actions
    }

    pub(in crate::bridge) fn requirements_place_found(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for mut check in self.requirement_checks.asking_place.collect(uuid) {
            check.place = Some(reading.clone());
            actions.extend(self.requirements_step(check, now));
        }
        actions
    }

    fn requirements_answer(&mut self, check: PendingCheck, now: Instant) -> Vec<Action> {
        let PendingCheck {
            requester,
            player: Player { uuid, name },
            for_officer,
            level,
            place,
            ..
        } = check;
        let level = level.unwrap_or_else(|| Err(NO_API_KEY.into()));
        let place = place.unwrap_or(Reading::Failed);
        let mut lines = Vec::new();
        let level_found = level.as_ref().map(|read| read.found);
        lines.extend(match self.settings.judge_level(level_found) {
            LevelAnswer::NoMinimum => None,
            LevelAnswer::Met { level, min } => Some((
                Mark::Success,
                format!("SkyBlock level {level}, needs {min}"),
            )),
            LevelAnswer::Below { level, min } => {
                Some((Mark::Error, format!("SkyBlock level {level}, needs {min}")))
            }
            LevelAnswer::NoProfile { min } => Some((
                Mark::Error,
                format!("No SkyBlock profile, needs level {min}"),
            )),
            LevelAnswer::Failed { min } => {
                let why = level.as_ref().err().map_or("", String::as_str);
                let text = format!("SkyBlock level not checked, needs {min}. {why}");
                Some((Mark::Warning, text))
            }
        });
        let at = |place: u32| format!("#{}", thousands(place.into()));
        let not_checked = |lowest: u32, why: String| {
            let lowest = at(lowest);
            let text = format!("Coleweight place not checked, needs {lowest} or better. {why}");
            Some((Mark::Warning, text))
        };
        let placed = |place: u32, lowest: u32| {
            let (place, lowest) = (at(place), at(lowest));
            format!("Coleweight place {place}, needs {lowest} or better")
        };
        lines.extend(match self.settings.judge_place(&place.found()) {
            PlaceAnswer::NoMinimum => None,
            PlaceAnswer::Met { place, lowest } => Some((Mark::Success, placed(place, lowest))),
            PlaceAnswer::NotMet { place, lowest } => Some((Mark::Error, placed(place, lowest))),
            PlaceAnswer::HiddenApi { lowest } => {
                not_checked(lowest, format!("{name}'s SkyBlock API is hidden."))
            }
            PlaceAnswer::Failed { lowest } => {
                let why = self.switched_off(&COLEWEIGHT).unwrap_or_else(no_answer);
                not_checked(lowest, why)
            }
        });
        let has = |wanted: Mark| lines.iter().any(|(mark, _)| *mark == wanted);
        let (color, summary) = if lines.is_empty() {
            (GREEN, NO_MINIMUMS.into())
        } else if has(Mark::Warning) {
            (YELLOW, "Hybridge can't check everything.".into())
        } else if has(Mark::Error) {
            (RED, format!("{name} doesn't meet the minimums yet."))
        } else {
            (GREEN, format!("{name} meets the minimums."))
        };
        if let Some(ban) = self.bans.of(uuid).filter(|_| for_officer) {
            let until = until_text(ban);
            lines.push((
                Mark::Banned,
                format!("{name} is banned from the guild{until}."),
            ));
        }
        let mut text = format!("**{}**\n{summary}", REQUIREMENTS.title);
        for (mark, line) in lines {
            text.push_str(&format!("\n{} {line}", self.mark(mark)));
        }
        let shows_level = self.settings.level_check() != Check::NotNeeded;
        if let Some(read) = level.ok().filter(|_| shows_level)
            && let Some(age) = self.data_age(read.at, now)
        {
            text.push_str(&format!("\n-# {}", hypixel_read(age.read_at)));
        }
        let card = Card::in_depth(color, Some(uuid), vec![text], Vec::new());
        self.answer(requester, CommandAnswer::on_discord(card))
    }
}

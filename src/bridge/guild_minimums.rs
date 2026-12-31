use super::Settings;
use super::coleweight::{Coleweight, meets_place};

// Whether a minimum needs a check of a player outside the guild, and whether that check can run.
#[derive(PartialEq)]
pub(super) enum Check<Why> {
    NotNeeded,
    Runs,
    CannotRun(Why),
}

#[derive(PartialEq)]
pub(super) enum NoLevel {
    NoKey,
    // It reads only guild members.
    GuildKeyAlone,
}

pub(super) enum LevelAnswer {
    NoMinimum,
    Met { level: u64, min: u16 },
    Below { level: u64, min: u16 },
    NoProfile { min: u16 },
    Failed { min: u16 },
}

pub(super) enum PlaceAnswer {
    NoMinimum,
    Met { place: u32, lowest: u32 },
    NotMet { place: u32, lowest: u32 },
    HiddenApi { lowest: u32 },
    Failed { lowest: u32 },
}

impl Settings {
    pub(super) fn level_check(&self) -> Check<NoLevel> {
        if self.min_level() == 0 {
            Check::NotNeeded
        } else if self.reads_outside_guild() {
            Check::Runs
        } else if self.lookups() {
            Check::CannotRun(NoLevel::GuildKeyAlone)
        } else {
            Check::CannotRun(NoLevel::NoKey)
        }
    }

    // The place can't be read while coleweight is off.
    pub(super) fn place_check(&self) -> Check<()> {
        match self.max_coleweight_place() {
            None => Check::NotNeeded,
            Some(_) if self.coleweight() => Check::Runs,
            Some(_) => Check::CannotRun(()),
        }
    }

    // An admin can change a minimum while the answer is on its way, so both judge by the settings
    // of now. An answer counts also when its check could no longer run.
    pub(super) fn judge_level<E>(&self, level: Result<Option<u64>, E>) -> LevelAnswer {
        let min = self.min_level();
        match level {
            _ if min == 0 => LevelAnswer::NoMinimum,
            Err(_) => LevelAnswer::Failed { min },
            Ok(None) => LevelAnswer::NoProfile { min },
            Ok(Some(level)) if level < u64::from(min) => LevelAnswer::Below { level, min },
            Ok(Some(level)) => LevelAnswer::Met { level, min },
        }
    }

    pub(super) fn judge_place<E>(&self, read: &Result<Option<Coleweight>, E>) -> PlaceAnswer {
        let Some(lowest) = self.max_coleweight_place() else {
            return PlaceAnswer::NoMinimum;
        };
        match read {
            Err(_) => PlaceAnswer::Failed { lowest },
            Ok(None) => PlaceAnswer::HiddenApi { lowest },
            Ok(Some(Coleweight { place, .. })) => match meets_place(Some(*place), lowest) {
                true => PlaceAnswer::Met {
                    place: *place,
                    lowest,
                },
                false => PlaceAnswer::NotMet {
                    place: *place,
                    lowest,
                },
            },
        }
    }
}

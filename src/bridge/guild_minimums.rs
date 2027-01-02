use super::Settings;
use super::coleweight::{Coleweight, meets_place};

// The player is outside the guild, so a Guild key alone cannot check them.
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
    Met { level: u64, min: u32 },
    Below { level: u64, min: u32 },
    NoProfile { min: u32 },
    Failed { min: u32 },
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

    // The place can't be read while Coleweight is off.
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
        LevelAnswer::of(self.min_level().into(), level)
    }

    pub(super) fn judge_place<E>(&self, read: &Result<Option<Coleweight>, E>) -> PlaceAnswer {
        PlaceAnswer::of(self.max_coleweight_place(), read)
    }
}

impl LevelAnswer {
    // A minimum of 0 asks for nothing.
    pub(super) fn of<E>(min: u32, level: Result<Option<u64>, E>) -> Self {
        match level {
            _ if min == 0 => Self::NoMinimum,
            Err(_) => Self::Failed { min },
            Ok(None) => Self::NoProfile { min },
            Ok(Some(level)) if level < min.into() => Self::Below { level, min },
            Ok(Some(level)) => Self::Met { level, min },
        }
    }
}

impl PlaceAnswer {
    pub(super) fn of<E>(lowest: Option<u32>, read: &Result<Option<Coleweight>, E>) -> Self {
        let Some(lowest) = lowest else {
            return Self::NoMinimum;
        };
        match read {
            Err(_) => Self::Failed { lowest },
            Ok(None) => Self::HiddenApi { lowest },
            Ok(Some(Coleweight { place, .. })) => match meets_place(Some(*place), lowest) {
                true => Self::Met {
                    place: *place,
                    lowest,
                },
                false => Self::NotMet {
                    place: *place,
                    lowest,
                },
            },
        }
    }
}

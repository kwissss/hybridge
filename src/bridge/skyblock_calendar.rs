use std::time::{Duration, SystemTime, UNIX_EPOCH};

// SkyBlock year 1 started at this Unix time.
const YEAR_1: Duration = Duration::from_secs(1_560_275_700);
const DAY: Duration = Duration::from_secs(20 * 60);
const DAYS_IN_MONTH: u64 = 31;
const MONTHS_IN_YEAR: u64 = 12;
// Autumn and Late Winter as months after Early Spring, the first month of the year.
const AUTUMN: u64 = 7;
const LATE_WINTER: u64 = 11;

// A day of the SkyBlock calendar, as the days since the start of year 1.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct SkyBlockDay(u64);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Festival {
    Fishing,
    Spooky,
    SeasonOfJerry,
}

impl Festival {
    // Each festival takes three SkyBlock days, which is an hour.
    pub(super) const LENGTH: Duration = Duration::from_secs(3 * DAY.as_secs());

    pub(super) fn name(self) -> &'static str {
        match self {
            Festival::Fishing => "Fishing Festival",
            Festival::Spooky => "Spooky Festival",
            Festival::SeasonOfJerry => "Season of Jerry",
        }
    }
}

impl SkyBlockDay {
    pub(super) fn at(time: SystemTime) -> Self {
        let since = time.duration_since(UNIX_EPOCH + YEAR_1).unwrap_or_default();
        Self(since.as_secs() / DAY.as_secs())
    }

    pub(super) fn start(self) -> SystemTime {
        UNIX_EPOCH + YEAR_1 + Duration::from_secs(self.0 * DAY.as_secs())
    }

    // The festival whose first day this is. The Fishing Festival also needs Marina's perk.
    pub(super) fn festival(self) -> Option<Festival> {
        let month = self.0 / DAYS_IN_MONTH % MONTHS_IN_YEAR;
        let day = self.0 % DAYS_IN_MONTH + 1;
        match (month, day) {
            (_, 1) => Some(Festival::Fishing),
            (AUTUMN, 29) => Some(Festival::Spooky),
            (LATE_WINTER, 24) => Some(Festival::SeasonOfJerry),
            _ => None,
        }
    }
}

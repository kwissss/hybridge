use std::time::{Duration, SystemTime, UNIX_EPOCH};

// SkyBlock year 1 started at this Unix time.
const YEAR_1: Duration = Duration::from_secs(1_560_275_700);
const DAY: Duration = Duration::from_secs(20 * 60);
const DAYS_IN_MONTH: u64 = 31;
const MONTHS_IN_YEAR: u64 = 12;
const DAYS_IN_YEAR: u64 = DAYS_IN_MONTH * MONTHS_IN_YEAR;
// Autumn and Late Winter as months after Early Spring, the first month of the year.
const AUTUMN: u64 = 7;
const LATE_WINTER: u64 = 11;
// Voting opens on day 27 of Late Summer, and it ends on day 27 of Late Spring in the next year. Each
// number is the days of the year before that day.
const VOTE_OPENS: u64 = 5 * DAYS_IN_MONTH + 26;
const VOTE_ENDS: u64 = 2 * DAYS_IN_MONTH + 26;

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

// The vote for the next mayor that opens in a SkyBlock year.
#[derive(Clone, Copy)]
pub(super) struct MayorVote {
    year: u64,
}

impl MayorVote {
    // The vote that is open at the time, or else the next one.
    pub(super) fn open_or_next(time: SystemTime) -> Self {
        let day = SkyBlockDay::at(time).0;
        let ended = (day + DAYS_IN_YEAR - VOTE_ENDS) / DAYS_IN_YEAR;
        // Year 1 has the first vote.
        Self { year: ended.max(1) }
    }

    pub(super) fn opens(self) -> SystemTime {
        SkyBlockDay((self.year - 1) * DAYS_IN_YEAR + VOTE_OPENS).start()
    }

    // When the winner takes office.
    pub(super) fn ends(self) -> SystemTime {
        SkyBlockDay(self.year * DAYS_IN_YEAR + VOTE_ENDS).start()
    }

    // The first vote from this one on with a special candidate, and the name of the candidate.
    pub(super) fn next_special(self) -> Option<(Self, &'static str)> {
        (self.year..).find_map(|year| Some((Self { year }, special_candidate(year)?)))
    }
}

// The turns come from https://hypixelskyblock.minecraft.wiki/w/Mayor_Election and not from Hypixel's
// API. Scorpius had the years that 24 divides, and since December 2026 he can't run.
fn special_candidate(year: u64) -> Option<&'static str> {
    match year % 24 {
        8 => Some("Derpy"),
        16 => Some("Jerry"),
        _ => None,
    }
}

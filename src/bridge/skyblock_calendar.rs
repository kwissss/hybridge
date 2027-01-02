use std::ops::Range;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// SkyBlock year 1 started at this Unix time.
const YEAR_1: Duration = Duration::from_secs(1_560_275_700);
const DAY: Duration = Duration::from_secs(20 * 60);
const THREE_DAYS: Duration = Duration::from_secs(3 * DAY.as_secs());
const DAYS_IN_MONTH: u64 = 31;
const MONTHS_IN_YEAR: u64 = 12;
const DAYS_IN_YEAR: u64 = DAYS_IN_MONTH * MONTHS_IN_YEAR;
// Months after Early Spring, the first month of the year.
const EARLY_SUMMER: u64 = 3;
const AUTUMN: u64 = 7;
const EARLY_WINTER: u64 = 9;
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
    pub(super) const LENGTH: Duration = THREE_DAYS;

    pub(super) const fn name(self) -> &'static str {
        match self {
            Festival::Fishing => "Fishing Festival",
            Festival::Spooky => "Spooky Festival",
            Festival::SeasonOfJerry => "Season of Jerry",
        }
    }

    pub(super) const fn icon(self) -> &'static str {
        match self {
            Festival::Fishing => "🎣",
            Festival::Spooky => "🎃",
            Festival::SeasonOfJerry => "🎁",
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

    fn month_and_day(self) -> (u64, u64) {
        let month = self.0 / DAYS_IN_MONTH % MONTHS_IN_YEAR;
        (month, self.0 % DAYS_IN_MONTH + 1)
    }

    // The festival whose first day this is. The Fishing Festival also needs Marina's perk.
    pub(super) fn festival(self) -> Option<Festival> {
        match self.month_and_day() {
            (_, 1) => Some(Festival::Fishing),
            (AUTUMN, 29) => Some(Festival::Spooky),
            (LATE_WINTER, 24) => Some(Festival::SeasonOfJerry),
            _ => None,
        }
    }
}

// An event at its next time, or at the time that runs now.
pub(super) struct CalendarEvent {
    pub(super) name: &'static str,
    pub(super) start: SystemTime,
    pub(super) end: SystemTime,
}

// The name, the length, and whether the event starts on a day.
type EventRule = (&'static str, Duration, fn(SkyBlockDay) -> bool);

// An event without a length never shows as running. A year has 372 days, which 3 divides, so an event
// of every third day keeps its days of the year and its minute of the hour.
const EVENTS: [EventRule; 9] = [
    ("Dark Auction", Duration::ZERO, |day| day.0 % 3 == 0),
    ("Jacob's Contest", DAY, |day| day.0 % 3 == 1),
    (
        "Cult of the Fallen Star",
        // 6 SkyBlock hours.
        Duration::from_secs(DAY.as_secs() / 4),
        |day| matches!(day.month_and_day().1, 7 | 14 | 21 | 28),
    ),
    (Festival::Spooky.name(), Festival::LENGTH, |day| {
        day.festival() == Some(Festival::Spooky)
    }),
    (Festival::SeasonOfJerry.name(), Festival::LENGTH, |day| {
        day.festival() == Some(Festival::SeasonOfJerry)
    }),
    ("Traveling Zoo", THREE_DAYS, |day| {
        matches!(day.month_and_day(), (EARLY_SUMMER | EARLY_WINTER, 1))
    }),
    ("New Year Celebration", THREE_DAYS, |day| {
        day.month_and_day() == (LATE_WINTER, 29)
    }),
    ("Mayor voting opens", Duration::ZERO, |day| {
        day.0 % DAYS_IN_YEAR == VOTE_OPENS
    }),
    ("Mayor voting ends", Duration::ZERO, |day| {
        day.0 % DAYS_IN_YEAR == VOTE_ENDS
    }),
];

// Each event that runs at the time or starts until the limit, the soonest first.
pub(super) fn calendar_events(time: SystemTime, limit: SystemTime) -> Vec<CalendarEvent> {
    // An event that still runs started at most two days before today.
    let first = SkyBlockDay::at(time).0.saturating_sub(2);
    let mut events: Vec<CalendarEvent> = (EVENTS.iter())
        .filter_map(|&(name, length, starts_on)| {
            (first..)
                .map(SkyBlockDay)
                .take_while(|day| day.start() <= limit)
                .filter(|day| starts_on(*day))
                .map(|day| CalendarEvent {
                    name,
                    start: day.start(),
                    end: day.start() + length,
                })
                .find(|event| event.end > time)
        })
        .collect();
    events.sort_by_key(|event| event.start);
    events
}

// The mild or the extreme weather of the public islands. Each one lasts a SkyBlock day.
pub(super) struct Weather {
    pub(super) extreme: bool,
    pub(super) start: SystemTime,
    pub(super) end: SystemTime,
}

// The mild and the extreme weather that run at the time or start next, the soonest first. Every
// third day has weather, and every third weather is extreme, by
// https://hypixelskyblock.minecraft.wiki/w/Weather.
pub(super) fn next_weathers(time: SystemTime) -> [Weather; 2] {
    let next = |extreme: bool| {
        let mut day = SkyBlockDay::at(time);
        while day.0 % 3 != 2 || (day.0 % 9 == 8) != extreme {
            day.0 += 1;
        }
        let start = day.start();
        Weather {
            extreme,
            start,
            end: start + DAY,
        }
    };
    let mut weathers = [next(false), next(true)];
    weathers.sort_by_key(|weather| weather.start);
    weathers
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

    // The end of the vote that is open at the time.
    pub(super) fn open_end(time: SystemTime) -> Option<SystemTime> {
        let vote = Self::open_or_next(time);
        (vote.opens() <= time).then(|| vote.ends())
    }

    pub(super) fn opens(self) -> SystemTime {
        SkyBlockDay((self.year - 1) * DAYS_IN_YEAR + VOTE_OPENS).start()
    }

    // When the winner takes office.
    pub(super) fn ends(self) -> SystemTime {
        SkyBlockDay(self.year * DAYS_IN_YEAR + VOTE_ENDS).start()
    }

    // The time in office of the winner of this year's vote.
    pub(super) fn term(year: u64) -> Range<SystemTime> {
        Self { year }.ends()..Self { year: year + 1 }.ends()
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

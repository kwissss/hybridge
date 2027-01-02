use super::coleweight::{coleweight, hidden};
use super::coleweight_gains::Days;
use super::coleweight_rounds::weighs;
use super::*;

// What Alex shows on the days between two good reads of the profile Apple.
#[derive(Debug, Clone, Copy)]
enum Away {
    OtherProfile,
    Hidden,
}

// Alex has 100 on Apple on day 0, and 140 on the day after so many days away. Nobody else gains.
fn back_after(days_away: u32, away: Away) -> Days {
    let mut days = Days::new();
    days.round(0, |uuid| weighs(uuid, 100.0, "Apple"));
    for day in 1..=days_away {
        days.round(day, |uuid| match away {
            _ if uuid != ALEX => weighs(uuid, 100.0, "Apple"),
            Away::OtherProfile => weighs(ALEX, 10.0, "Banana"),
            Away::Hidden => fetched(coleweight(ALEX), &hidden()),
        });
    }
    days.round(days_away + 1, back);
    days
}

fn back(uuid: PlayerUuid) -> Event {
    weighs(uuid, if uuid == ALEX { 140.0 } else { 100.0 }, "Apple")
}

#[test]
fn a_gain_after_a_long_gap_counts_for_the_whole_period() {
    for (days_away, command, period) in [
        (1, "!cw week", 7),
        (5, "!cw week", 7),
        (14, "!cw week", 7),
        (70, "!cw month", 30),
    ] {
        for away in [Away::OtherProfile, Away::Hidden] {
            let mut days = back_after(days_away, away);
            let gained = format!("Top Coleweight ({period}d), #1 Alex +40");
            for later in 0..period {
                if later > 0 {
                    days.round(days_away + 1 + later, back);
                }
                let line = days.asks(command);
                let history = match days_away + 1 + later {
                    known if known < period => format!(" ({known}d)"),
                    _ => String::new(),
                };
                assert_eq!(
                    line,
                    format!("{gained}{history}"),
                    "{days_away} {away:?} {later}"
                );
            }
            days.round(days_away + 1 + period, back);
            assert_eq!(
                days.asks(command),
                format!("Nobody gained Coleweight in the last {period} days."),
                "{days_away} {away:?}"
            );
        }
    }
}

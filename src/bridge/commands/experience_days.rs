use std::time::Duration;

use crate::bridge::answer_style::thousands;
use crate::bridge::calendar::named_date;

const DAY: Duration = Duration::from_secs(86_400);

// Hypixel's list of the guild experience by day, which /g info and /g member show alike.
pub(super) struct ExperienceDays<'a> {
    // Each day as Hypixel names it, without the year, and today first.
    days: Vec<(&'a str, u64)>,
}

impl<'a> ExperienceDays<'a> {
    // None for a line in another form, and for a list with a gap, where a line is missing.
    pub(super) fn read(lines: &[&'a str]) -> Option<Self> {
        let (today, earlier) = lines.split_first()?;
        let ("Today", experience) = day_line(today)? else {
            return None;
        };
        let mut days = vec![("Today", experience)];
        let mut after = None;
        for line in earlier {
            let (day, experience) = day_line(line)?;
            let date = named_date(day)?;
            if after.is_some_and(|after| date + DAY != after) {
                return None;
            }
            after = Some(date);
            days.push((day.rsplit_once(' ')?.0, experience));
        }
        Some(Self { days })
    }

    // None for more days than the sum names.
    pub(super) fn week(&self) -> Option<u64> {
        if self.days.len() > 7 {
            return None;
        }
        (self.days.iter()).try_fold(0u64, |sum, (_, experience)| sum.checked_add(*experience))
    }

    pub(super) fn section(&self) -> String {
        let mut text = "**Guild experience by day**".to_string();
        for (day, experience) in &self.days {
            text.push_str(&match experience {
                0 => format!("\n{day} · 0"),
                _ => format!("\n{day} · **{}**", thousands(*experience)),
            });
        }
        text
    }
}

// "Dec 31 2026:   3149 Guild Experience"
fn day_line(line: &str) -> Option<(&str, u64)> {
    let (day, experience) = line.strip_suffix(" Guild Experience")?.split_once(':')?;
    Some((day, number(experience.trim())?))
}

// A number as Hypixel writes it, with or without commas.
pub(super) fn number(text: &str) -> Option<u64> {
    let digits = text.replace(',', "");
    let all_digits = digits.bytes().all(|byte| byte.is_ascii_digit());
    all_digits.then(|| digits.parse().ok()).flatten()
}

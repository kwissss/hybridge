use std::time::Duration;

use super::answer_style::{and_list, plural};

pub(super) const UNREADABLE: &str =
    "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month.";

const UNITS: [(&[&str], u64); 6] = [
    (&["s", "sec", "second", "seconds"], 1),
    (&["m", "min", "minute", "minutes"], 60),
    (&["h", "hr", "hour", "hours"], 3600),
    (&["d", "day", "days"], 86_400),
    (&["w", "week", "weeks"], 7 * 86_400),
    // A month counts as 30 days.
    (&["mo", "month", "months"], 30 * 86_400),
];

// A plain duration, such as "2 weeks", "1h30m", or "90 minutes".
pub(super) fn parse(text: &str) -> Option<Duration> {
    let text = text.to_ascii_lowercase();
    let mut rest = text.trim_start();
    let mut total: u64 = 0;
    while !rest.is_empty() {
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let number: u64 = rest[..digits].parse().ok()?;
        rest = rest[digits..].trim_start();
        let letters = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let unit = &rest[..letters];
        let seconds = UNITS
            .iter()
            .find(|(names, _)| names.contains(&unit))
            .map(|(_, seconds)| seconds)?;
        total = total.checked_add(number.checked_mul(*seconds)?)?;
        rest = rest[letters..].trim_start();
    }
    (total > 0).then(|| Duration::from_secs(total))
}

// The longest start of the text that reads as a duration, and the rest. Without one, the whole
// text is the duration, so that its answer says it is unreadable.
pub(super) fn split(text: &str) -> (String, String) {
    let words: Vec<&str> = text.split_whitespace().collect();
    (1..=words.len())
        .rev()
        .find(|&count| parse(&words[..count].join(" ")).is_some())
        .map_or((text.into(), String::new()), |count| {
            (words[..count].join(" "), words[count..].join(" "))
        })
}

// Hypixel takes one number and one unit, and it reads "1mo" as one minute. So the duration
// goes as one number of the largest unit that fits it exactly.
pub(super) fn hypixel(duration: Duration) -> String {
    let seconds = duration.as_secs();
    match [(86_400, 'd'), (3600, 'h'), (60, 'm')]
        .into_iter()
        .find(|(size, _)| seconds.is_multiple_of(*size))
    {
        Some((size, unit)) => format!("{}{unit}", seconds / size),
        None => format!("{seconds}s"),
    }
}

// "1 hour", or "2 days, 3 hours, and 4 minutes".
pub(super) fn in_words(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let parts: Vec<String> = [
        (seconds / 86_400, "day"),
        (seconds / 3600 % 24, "hour"),
        (seconds / 60 % 60, "minute"),
        (seconds % 60, "second"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, unit)| plural(count, unit))
    .collect();
    and_list(&parts)
}

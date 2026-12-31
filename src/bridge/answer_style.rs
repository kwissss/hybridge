use std::borrow::Borrow;
use std::time::Duration;

pub fn plural(count: u64, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

// For a count in bold or with commas, or a plural that is not the noun with an s.
pub fn noun(count: u64, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

// "A", "A and B", or "A, B, and C".
pub fn and_list(items: &[impl Borrow<str>]) -> String {
    listed(items, "and")
}

// "A", "A or B", or "A, B, or C".
pub fn or_list(items: &[impl Borrow<str>]) -> String {
    listed(items, "or")
}

fn listed(items: &[impl Borrow<str>], conjunction: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.borrow().into(),
        [first, second] => format!("{} {conjunction} {}", first.borrow(), second.borrow()),
        [others @ .., last] => format!("{}, {conjunction} {}", others.join(", "), last.borrow()),
    }
}

pub fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

// "1st", "2nd", "11th", or "1,021st".
pub fn ordinal(number: u64) -> String {
    let ending = match (number % 100, number % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{}{ending}", thousands(number))
}

// "1,726.85" with at most two decimals, and no zero at the end.
pub fn decimals(number: f64) -> String {
    hundredths((number * 100.0).round() as u64)
}

// The same for a number that counts hundredths.
pub fn hundredths(number: u64) -> String {
    let whole = thousands(number / 100);
    match number % 100 {
        0 => whole,
        rest if rest % 10 == 0 => format!("{whole}.{}", rest / 10),
        rest => format!("{whole}.{rest:02}"),
    }
}

// "675", "33.6K", "1.4M", "2.1B", or "1.2T", with at most one decimal.
pub fn shortened(number: u64) -> String {
    let (unit, suffix) = match number {
        0..1_000 => return number.to_string(),
        // From here on, the thousands round to 1000K.
        1_000..999_950 => (1_000, "K"),
        999_950..999_950_000 => (1_000_000, "M"),
        999_950_000..999_950_000_000 => (1_000_000_000, "B"),
        _ => (1_000_000_000_000, "T"),
    };
    let tenths = (number + unit / 20) / (unit / 10);
    match tenths % 10 {
        0 => format!("{}{suffix}", tenths / 10),
        tenth => format!("{}.{tenth}{suffix}", tenths / 10),
    }
}

pub fn duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    let parts = [
        (seconds / 86_400, "d"),
        (seconds / 3600 % 24, "h"),
        (seconds / 60 % 60, "m"),
        (seconds % 60, "s"),
    ];
    let first = parts.iter().position(|&(value, _)| value > 0).unwrap_or(3);
    let shown: Vec<String> = parts[first..]
        .iter()
        .take(2)
        .enumerate()
        .filter(|&(i, &(value, _))| i == 0 || value > 0)
        .map(|(_, (value, unit))| format!("{value}{unit}"))
        .collect();
    shown.join(" ")
}

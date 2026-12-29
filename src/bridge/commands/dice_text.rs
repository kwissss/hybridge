use crate::bridge::answer_style::{plural, shortened, thousands};

pub(super) fn way_and_amount(profit: i64) -> String {
    let way = if profit < 0 { "down" } else { "up" };
    format!("{way} {}", shortened(profit.unsigned_abs()))
}

pub(super) fn up_or_down(profit: i64) -> String {
    format!("{} coins", way_and_amount(profit))
}

pub(super) fn sixes(count: u64) -> String {
    match count {
        0 => "no sixes".into(),
        1 => "1 six".into(),
        _ => format!("{} sixes", thousands(count)),
    }
}

pub(super) fn rolls(count: u64) -> String {
    match count {
        1 => plural(count, "roll"),
        _ => format!("{} rolls", thousands(count)),
    }
}

pub(super) fn dyes(count: u64) -> String {
    match count {
        0 => "no dyes".into(),
        1 => "1 dye".into(),
        _ => format!("{} dyes", thousands(count)),
    }
}

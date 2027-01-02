use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::auto_ranks::DAY;
use super::components::Paging;
use super::{Button, ButtonKind};

// The page that a member reads on a private card.
struct Reading {
    page: usize,
    at: Instant,
}

// The private cards with a list over pages, such as the full standings, by the ID of the
// interaction that opened each one.
#[derive(Default)]
pub(super) struct PrivatePages(HashMap<NonZeroU64, Reading>);

impl PrivatePages {
    // None for a card that is too old, or from before a restart.
    pub(super) fn page(&self, card: NonZeroU64) -> Option<usize> {
        self.0.get(&card).map(|reading| reading.page)
    }

    pub(super) fn keep(&mut self, card: NonZeroU64, page: usize, now: Instant) {
        (self.0).retain(|_, reading| now.saturating_duration_since(reading.at) < DAY);
        self.0.insert(card, Reading { page, at: now });
    }
}

// Previous and Next, for a list longer than one page. The ID comes from the action, which
// Paging::turned reads back.
pub(super) fn turn_buttons(paging: &Paging, id: impl Fn(&str) -> String) -> Vec<Button> {
    let button = |action, label, disabled| Button {
        id: id(action),
        label,
        kind: ButtonKind::Grey,
        emoji: None,
        disabled,
    };
    if paging.pages() == 1 {
        return Vec::new();
    }
    vec![
        button("prev", "Previous", paging.number() == 1),
        button("next", "Next", paging.number() == paging.pages()),
    ]
}

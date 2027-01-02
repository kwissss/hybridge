use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::action_contents::Place;
use super::blank_marks::BlankMarked;
use super::head_emojis::{Ready, put_head};
use super::{Action, CardHead, Core, PlayerUuid};

// A new head takes a few hundred milliseconds, and a post goes without it after this long.
const WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct HeldPosts {
    // In order. A later post to the same place waits behind them.
    held: VecDeque<Held>,
}

struct Held {
    place: Place,
    action: Action,
    waits: Option<HeadWait>,
    until: Instant,
}

// What a card waits for before it goes out, which only the core sees.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum HeadWait {
    // The player's head emoji at the start of the first section. The core puts it in the text
    // before the card goes out, or leaves it out.
    Emoji(PlayerUuid),
    // The card of the guild notification with this number, which waits for its player's UUID.
    Notification(u64),
    // The card of relayed lines whose chat line with this number waits for its author's UUID.
    ChatLine(u64),
    // Like ChatLine, for a card of the card look with the large head, as its thumbnail.
    ChatLineThumbnail(u64),
    // The heads of these players stand in the rows of the card. It does not wait for them, and
    // the missing ones start to upload once it goes out.
    Rows(Vec<PlayerUuid>),
}

impl Core {
    // The lookup of a guild notification or a chat line gives its held card the head and the
    // sections that needed the UUID. A card that went out after the 5 seconds goes without them.
    pub(super) fn held_card_found(
        &mut self,
        waits: HeadWait,
        player: Option<PlayerUuid>,
        sections: Vec<String>,
    ) {
        let mut held = self.held_posts.held.iter_mut();
        let Some(held) = held.find(|held| held.waits.as_ref() == Some(&waits)) else {
            return;
        };
        let Some(card) = held.action.card_mut() else {
            return;
        };
        held.waits = match waits {
            HeadWait::ChatLineThumbnail(_) => {
                card.head = player.map(CardHead::Thumbnail);
                None
            }
            HeadWait::Emoji(_) | HeadWait::Notification(_) | HeadWait::ChatLine(_) => {
                player.map(HeadWait::Emoji)
            }
            HeadWait::Rows(_) => None,
        };
        card.sections.extend(sections);
    }

    // A post, DM, or relayed card goes out once its player's head emoji is in its text, or
    // without the head when there is none. A card post to a channel goes with the blank mark
    // while its head uploads. A reply to an interaction has a deadline, so it
    // only takes a head that exists.
    pub(super) fn hold_posts(
        &mut self,
        actions: Vec<Action>,
        stopping: bool,
        now: Instant,
    ) -> Vec<Action> {
        let mut out = Vec::new();
        let mut blocked = Vec::new();
        for held in std::mem::take(&mut self.held_posts.held) {
            let late = stopping || now >= held.until;
            self.hold_or_post(held, late, now, &mut blocked, &mut out);
        }
        for mut action in actions {
            let waits = action.card_mut().and_then(|card| card.waits.take());
            let Some(place) = action.place() else {
                // Without a place, the action has a deadline or edits a post that went out.
                self.ready(&mut action, waits, true, now, &mut out);
                out.push(action);
                continue;
            };
            let held = Held {
                place,
                action,
                waits,
                until: now + WAIT,
            };
            self.hold_or_post(held, stopping, now, &mut blocked, &mut out);
        }
        out
    }

    fn hold_or_post(
        &mut self,
        mut held: Held,
        late: bool,
        now: Instant,
        blocked: &mut Vec<Place>,
        out: &mut Vec<Action>,
    ) {
        if !blocked.contains(&held.place) {
            if self.ready(&mut held.action, held.waits.clone(), late, now, out) {
                out.push(held.action);
                return;
            }
            match self.post_with_blank_mark(held.action, held.waits.as_ref()) {
                BlankMarked::Posted(post) => {
                    out.push(post);
                    return;
                }
                BlankMarked::Waits(action) => held.action = action,
            }
        }
        blocked.push(held.place);
        self.held_posts.held.push_back(held);
    }

    // Places the head emoji in the action's card or leaves it out, and says whether the action
    // can go. It cannot while the head is on the way and the action is not late.
    fn ready(
        &mut self,
        action: &mut Action,
        waits: Option<HeadWait>,
        late: bool,
        now: Instant,
        out: &mut Vec<Action>,
    ) -> bool {
        let Some(card) = action.card_mut() else {
            return true;
        };
        match self.head_for(waits, now, out) {
            Ready::Head(head) => put_head(card, &head),
            Ready::Waiting => return late,
            Ready::Without => {}
        }
        true
    }

    fn head_for(&mut self, waits: Option<HeadWait>, now: Instant, out: &mut Vec<Action>) -> Ready {
        match waits {
            Some(HeadWait::Emoji(uuid)) => self.head_emoji(uuid, now, out),
            Some(HeadWait::Rows(players)) => self.upload_row_heads(players, now, out),
            // The lookup of a notification also gives sections such as "Invited by", and the
            // large head is no emoji, so both wait with or without the list of emojis.
            Some(HeadWait::Notification(_) | HeadWait::ChatLineThumbnail(_)) => Ready::Waiting,
            Some(HeadWait::ChatLine(_)) if self.head_emojis.listed.is_some() => Ready::Waiting,
            Some(HeadWait::ChatLine(_)) | None => Ready::Without,
        }
    }
}

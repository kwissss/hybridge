use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::action_contents::Place;
use super::blank_marks::BlankMarkPost;
use super::head_emojis::{Ready, put_head};
use super::head_places::{fill_awaited, with_heads};
use super::marks::Mark;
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

// One pass over the posts at the end of an event.
struct Pass {
    stopping: bool,
    now: Instant,
    blocked: Vec<Place>,
    out: Vec<Action>,
}

// What became of an action whose heads the core looked for.
enum Filled {
    // With each head in its place.
    Goes(Action),
    // As it came, because its head is on the way.
    Waits(Action),
}

// What a card waits for before it goes out, which only the core sees.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum HeadWait {
    // The player's head emoji at the start of the first section. The core puts it in the text
    // before the card goes out, or leaves it out.
    Emoji(PlayerUuid),
    // The card of the guild notification with this number, which waits for its player's UUID. The
    // head goes into the awaited place of the text, or to the start when the text has none.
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
            HeadWait::Notification(_) if fill_awaited(card, player) => None,
            HeadWait::Emoji(_) | HeadWait::Notification(_) | HeadWait::ChatLine(_) => {
                player.map(HeadWait::Emoji)
            }
            HeadWait::Rows(_) => None,
        };
        card.sections.extend(sections);
    }

    // A post, DM, or relayed card goes out once its player's head emoji is in its text, or
    // without the head when there is none. A card post to a channel goes with the blank mark
    // while a head uploads. A reply to an interaction has a deadline, so it only takes a head that
    // exists. No post waits for a head that has a place in the text.
    pub(super) fn hold_posts(
        &mut self,
        actions: Vec<Action>,
        stopping: bool,
        now: Instant,
    ) -> Vec<Action> {
        let mut pass = Pass {
            stopping,
            now,
            blocked: Vec::new(),
            out: Vec::new(),
        };
        for held in std::mem::take(&mut self.held_posts.held) {
            self.hold_or_post(held, &mut pass);
        }
        for mut action in actions {
            let waits = action.card_mut().and_then(|card| card.waits.take());
            let Some(place) = action.place() else {
                // Without a place, the action has a deadline or edits a post that went out.
                let (Filled::Goes(action) | Filled::Waits(action)) =
                    self.with_heads_in(action, waits.as_ref(), true, &mut pass);
                pass.out.push(action);
                continue;
            };
            let held = Held {
                place,
                action,
                waits,
                until: now + WAIT,
            };
            self.hold_or_post(held, &mut pass);
        }
        pass.out
    }

    fn hold_or_post(&mut self, mut held: Held, pass: &mut Pass) {
        if !pass.blocked.contains(&held.place) {
            let late = pass.stopping || pass.now >= held.until;
            match self.with_heads_in(held.action, held.waits.as_ref(), late, pass) {
                Filled::Goes(action) => {
                    pass.out.push(action);
                    return;
                }
                Filled::Waits(action) => held.action = action,
            }
        }
        pass.blocked.push(held.place);
        self.held_posts.held.push_back(held);
    }

    // The action waits while the head at the start is on the way, unless it is late or the blank
    // mark can stand in for the head.
    fn with_heads_in(
        &mut self,
        mut action: Action,
        waits: Option<&HeadWait>,
        late: bool,
        pass: &mut Pass,
    ) -> Filled {
        let blank = self.mark(Mark::Blank);
        // The edit after the blank mark would never come during a stop.
        let pings = action
            .blank_mark_pings()
            .filter(|_| !pass.stopping && !blank.is_empty())
            .map(<[_]>::to_vec);
        let mut missing = Vec::new();
        let (start, start_head) = match (self.head_for(waits, pass), waits) {
            (Ready::Head(head), Some(&HeadWait::Emoji(uuid))) => (Some(uuid), Some(head)),
            (Ready::Waiting, Some(&HeadWait::Emoji(uuid))) if !late && pings.is_some() => {
                missing.push(uuid);
                (Some(uuid), Some(blank.clone()))
            }
            (Ready::Waiting, _) if !late => return Filled::Waits(action),
            _ => (None, None),
        };
        let Some(card) = action.card_mut() else {
            return Filled::Goes(action);
        };
        let mut filled = with_heads(card, |uuid| {
            match self.head_for(Some(&HeadWait::Emoji(uuid)), pass) {
                Ready::Head(head) => Some(head),
                Ready::Waiting if pings.is_some() => {
                    missing.push(uuid);
                    Some(blank.clone())
                }
                Ready::Waiting | Ready::Without => None,
            }
        });
        self.put_icon(&mut filled, start_head.is_some());
        if let Some(head) = start_head {
            put_head(&mut filled, &head);
        }
        let before = std::mem::replace(card, filled);
        let (Some(pings), false) = (pings, missing.is_empty()) else {
            return Filled::Goes(action);
        };
        let blank = BlankMarkPost {
            card: before,
            start,
            missing,
            pings,
        };
        Filled::Goes(self.tagged_for_edit(action, blank))
    }

    fn head_for(&mut self, waits: Option<&HeadWait>, pass: &mut Pass) -> Ready {
        match waits {
            Some(&HeadWait::Emoji(uuid)) if pass.stopping => {
                (self.head_there(uuid, pass.now)).map_or(Ready::Without, Ready::Head)
            }
            Some(&HeadWait::Emoji(uuid)) => self.head_emoji(uuid, pass.now, &mut pass.out),
            // No upload starts during a stop.
            Some(HeadWait::Rows(_)) if pass.stopping => Ready::Without,
            Some(HeadWait::Rows(players)) => {
                self.upload_row_heads(players.clone(), pass.now, &mut pass.out)
            }
            // The lookup of a notification also gives sections such as "Invited by", and the
            // large head is no emoji, so both wait with or without the list of emojis.
            Some(HeadWait::Notification(_) | HeadWait::ChatLineThumbnail(_)) => Ready::Waiting,
            Some(HeadWait::ChatLine(_)) if self.head_emojis.listed.is_some() => Ready::Waiting,
            Some(HeadWait::ChatLine(_)) | None => Ready::Without,
        }
    }
}

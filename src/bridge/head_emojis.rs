use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::directory::Waiting;
use super::{Action, Card, CardHead, ChatPost, Core, PlayerUuid, Post, RelayedLines, Response};

// Between a head emoji and the bold name after it.
pub const HEAD_GAP: &str = "\u{2002}";
// The characters of a head emoji and the gap: "<:", the UUID, ":", an ID of up to 20 digits,
// ">", and the gap.
pub const HEAD_ROOM: usize = 2 + 32 + 1 + 20 + 1 + 1;
// Discord lets an application own 2000 emojis.
const EMOJI_LIMIT: usize = 2000;
// A new head takes a few hundred milliseconds, and a post goes without it after this long.
const WAIT: Duration = Duration::from_secs(5);

// An emoji of the application, as Discord lists it.
#[derive(Debug, PartialEq)]
pub struct HeadEmoji {
    pub name: String,
    pub id: NonZeroU64,
}

#[derive(Default)]
pub(super) struct HeadEmojis {
    // None until the adapter lists the application's emojis at the start, and for the whole
    // run when the list failed, because a second emoji of a name would follow.
    listed: Option<Listed>,
    // Posts that wait for a head, in order. A later post to the same place waits behind them.
    held: VecDeque<Held>,
    next: u64,
    // A held post waits for the UUID of its player, by the post's number.
    pub(super) finding: Waiting<u64>,
}

#[derive(Default)]
struct Listed {
    // By UUID.
    heads: HashMap<PlayerUuid, Emoji>,
    // Emojis that are no heads count against the limit and stay.
    others: usize,
    uploading: HashSet<PlayerUuid>,
    // An upload that failed is not tried again until the next start.
    failed: HashSet<PlayerUuid>,
}

struct Emoji {
    id: NonZeroU64,
    // None for a head that no card showed in this run, which goes first when the limit is near.
    used: Option<Instant>,
}

struct Held {
    number: u64,
    place: Place,
    action: Action,
    until: Instant,
    // The player directory answered, with or without a UUID.
    found: bool,
}

// Where a post goes, so posts to one place keep their order.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Channel(NonZeroU64),
    Dm(NonZeroU64),
}

enum Ready {
    Head(PlayerUuid, NonZeroU64),
    Without,
    Waiting,
}

impl Core {
    pub(super) fn head_emojis_listed(&mut self, emojis: Option<Vec<HeadEmoji>>) {
        let Some(emojis) = emojis else {
            return;
        };
        let mut listed = Listed::default();
        for emoji in emojis {
            if let Some(uuid) = PlayerUuid::parse(&emoji.name) {
                let head = Emoji {
                    id: emoji.id,
                    used: None,
                };
                listed.heads.insert(uuid, head);
            } else {
                listed.others += 1;
            }
        }
        self.head_emojis.listed = Some(listed);
    }

    pub(super) fn head_emoji_uploaded(&mut self, uuid: PlayerUuid, emoji: Option<NonZeroU64>) {
        let Some(listed) = &mut self.head_emojis.listed else {
            return;
        };
        listed.uploading.remove(&uuid);
        match emoji {
            Some(id) => {
                listed.heads.insert(uuid, Emoji { id, used: None });
            }
            None => {
                listed.failed.insert(uuid);
            }
        }
    }

    pub(super) fn head_player_found(&mut self, number: u64) {
        let mut held = self.head_emojis.held.iter_mut();
        if let Some(held) = held.find(|held| held.number == number) {
            held.found = true;
        }
    }

    // The lookup of a guild notification or a chat line gives its held card the head and the
    // sections that needed the UUID. A card that went out after the 5 seconds goes without them.
    pub(super) fn held_card_found(
        &mut self,
        waits: CardHead,
        head: Option<CardHead>,
        sections: Vec<String>,
    ) {
        let waits = Some(waits);
        let mut held = self.head_emojis.held.iter_mut();
        let card =
            held.find_map(|held| card_of(&mut held.action).filter(|card| card.head == waits));
        if let Some(card) = card {
            card.head = head;
            card.sections.extend(sections);
        }
    }

    // A post, DM, or relayed card goes out once its player's head emoji is in its text, or
    // without the head when there is none. A reply to an interaction has a deadline, so it
    // only takes a head that exists.
    pub(super) fn place_head_emojis(
        &mut self,
        actions: Vec<Action>,
        stopping: bool,
        now: Instant,
    ) -> Vec<Action> {
        let mut out = Vec::new();
        let mut blocked = Vec::new();
        for mut held in std::mem::take(&mut self.head_emojis.held) {
            let late = stopping || now >= held.until;
            if !blocked.contains(&held.place)
                && self.ready(&mut held.action, held.found, late, now, &mut out)
            {
                out.push(held.action);
                continue;
            }
            blocked.push(held.place);
            self.head_emojis.held.push_back(held);
        }
        for mut action in actions {
            let Some(place) = place_of(&action) else {
                // Without a place, the action has a deadline or edits a post that went out.
                self.ready(&mut action, true, true, now, &mut out);
                out.push(action);
                continue;
            };
            if !blocked.contains(&place) && self.ready(&mut action, false, stopping, now, &mut out)
            {
                out.push(action);
                continue;
            }
            blocked.push(place);
            let number = self.head_emojis.next;
            self.head_emojis.next += 1;
            if let Some(CardHead::Emoji(player)) =
                card_of(&mut action).and_then(|card| card.head.as_ref())
                && self.uuid_of(player).is_none()
            {
                let player = player.clone();
                self.head_emojis.finding.push(&player, number);
                out.extend(self.find_uuid(&player, now));
            }
            self.head_emojis.held.push_back(Held {
                number,
                place,
                action,
                until: now + WAIT,
                found: false,
            });
        }
        out
    }

    // Places the head emoji in the action's card or leaves it out, and says whether the action
    // can go. It cannot while the head is on the way and the action is not late.
    fn ready(
        &mut self,
        action: &mut Action,
        found: bool,
        late: bool,
        now: Instant,
        out: &mut Vec<Action>,
    ) -> bool {
        let Some(card) = card_of(action) else {
            return true;
        };
        match self.head_for(card, found, now, out) {
            Ready::Head(uuid, id) => put_head(card, uuid, id),
            Ready::Waiting if !late => return false,
            Ready::Without | Ready::Waiting => {
                if !matches!(card.head, Some(CardHead::Thumbnail(_))) {
                    card.head = None;
                }
            }
        }
        true
    }

    fn head_for(&mut self, card: &Card, found: bool, now: Instant, out: &mut Vec<Action>) -> Ready {
        // A notification card waits for its lookup, which also gives sections such as
        // "Invited by", with or without the list of emojis.
        if let Some(CardHead::Notification(_)) = card.head {
            return Ready::Waiting;
        }
        if self.head_emojis.listed.is_none() {
            return Ready::Without;
        }
        let uuid = match &card.head {
            Some(CardHead::ChatLine(_)) => return Ready::Waiting,
            Some(CardHead::Emoji(player)) => match self.uuid_of(player) {
                Some(uuid) => uuid,
                None if found => return Ready::Without,
                None => return Ready::Waiting,
            },
            Some(CardHead::Uuid(uuid)) => *uuid,
            Some(CardHead::Thumbnail(_) | CardHead::Notification(_)) | None => {
                return Ready::Without;
            }
        };
        let Some(listed) = &mut self.head_emojis.listed else {
            return Ready::Without;
        };
        if let Some(emoji) = listed.heads.get_mut(&uuid) {
            emoji.used = Some(now);
            return Ready::Head(uuid, emoji.id);
        }
        if listed.failed.contains(&uuid) {
            return Ready::Without;
        }
        if !listed.uploading.contains(&uuid) {
            match listed.room() {
                Some(replaces) => {
                    listed.uploading.insert(uuid);
                    out.push(Action::UploadHeadEmoji { uuid, replaces });
                }
                None => {
                    listed.failed.insert(uuid);
                    return Ready::Without;
                }
            }
        }
        Ready::Waiting
    }
}

impl Listed {
    // Room for one more head: Some(None) when there is room, Some(the emoji to delete first)
    // when the least recently used head must go, or None when only other emojis fill the app.
    fn room(&mut self) -> Option<Option<NonZeroU64>> {
        if self.heads.len() + self.others + self.uploading.len() < EMOJI_LIMIT {
            return Some(None);
        }
        let oldest = self.heads.iter().min_by_key(|(_, emoji)| emoji.used);
        let oldest = oldest.map(|(uuid, _)| *uuid)?;
        self.heads.remove(&oldest).map(|emoji| Some(emoji.id))
    }
}

// A heading keeps its marks at the start of the line, so the head goes after them.
fn put_head(card: &mut Card, uuid: PlayerUuid, id: NonZeroU64) {
    card.head = None;
    let Some(first) = card.sections.first_mut() else {
        return;
    };
    let marks = first.len() - first.trim_start_matches('#').len();
    let at = if marks > 0 && first[marks..].starts_with(' ') {
        marks + 1
    } else {
        0
    };
    first.insert_str(at, &format!("<:{uuid}:{id}>{HEAD_GAP}"));
}

fn place_of(action: &Action) -> Option<Place> {
    match action {
        Action::PostCard { channel, .. }
        | Action::Reply { channel, .. }
        | Action::PostChat(ChatPost { channel, .. })
        | Action::Post {
            post: Post::Card { channel, .. } | Post::Chat(ChatPost { channel, .. }),
            ..
        }
        | Action::Alert {
            channel: Some(channel),
            ..
        }
        | Action::Audit {
            channel: Some(channel),
            ..
        } => Some(Place::Channel(*channel)),
        Action::Post {
            post: Post::Dm { member, .. },
            ..
        }
        | Action::DirectMessage { member, .. } => Some(Place::Dm(*member)),
        _ => None,
    }
}

fn card_of(action: &mut Action) -> Option<&mut Card> {
    match action {
        Action::PostCard { card, .. }
        | Action::Reply { card, .. }
        | Action::Alert { card, .. }
        | Action::Audit { card, .. }
        | Action::DirectMessage { card, .. }
        | Action::EditMessage { card, .. }
        | Action::EditResponse { card, .. }
        | Action::Post {
            post: Post::Card { card, .. } | Post::Dm { card, .. },
            ..
        }
        | Action::Respond {
            response:
                Response::Card(card) | Response::UpdateCard(card) | Response::PrivateCard(card),
            ..
        } => Some(card),
        Action::PostChat(ChatPost {
            lines: RelayedLines::Card(card),
            ..
        })
        | Action::Post {
            post:
                Post::Chat(ChatPost {
                    lines: RelayedLines::Card(card),
                    ..
                }),
            ..
        } => Some(card),
        _ => None,
    }
}

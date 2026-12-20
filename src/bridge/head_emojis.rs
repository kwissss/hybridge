use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Action, Card, CardHead, ChatPost, Core, PlayerUuid, Post, RelayedLines, Response};

// Between a head emoji and the bold name after it.
pub const HEAD_GAP: &str = "\u{2002}";
// Discord lets an application own 2000 emojis.
const EMOJI_LIMIT: usize = 2000;
// A new head takes a few hundred milliseconds, and a post goes without it after this long.
const WAIT: Duration = Duration::from_secs(5);
// Players change skins, so a head emoji is uploaded again after a day.
const FRESH: Duration = Duration::from_secs(24 * 3600);
// A Discord ID holds its creation time in the bits above the lowest 22, as milliseconds since
// 2015-01-01.
const DISCORD_EPOCH: Duration = Duration::from_millis(1_420_070_400_000);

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
}

#[derive(Default)]
struct Listed {
    // By UUID.
    heads: HashMap<PlayerUuid, Emoji>,
    // Emojis that are no heads count against the limit and stay.
    others: usize,
    uploading: HashSet<PlayerUuid>,
    marks_uploading: usize,
    // An upload that failed is not tried again until the next start.
    failed: HashSet<PlayerUuid>,
}

struct Emoji {
    id: NonZeroU64,
    // None for a head that no card showed in this run, which goes first when the limit is near.
    used: Option<Instant>,
}

struct Held {
    place: Place,
    action: Action,
    waits: Option<HeadWait>,
    until: Instant,
}

// What a card waits for before it goes out, which only the core sees.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    pub(super) fn head_emojis_listed(&mut self, emojis: Option<&[HeadEmoji]>) {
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

    // A mark always gets a place, so when the app is full, the least recently used head makes
    // room for it: Some(the head to delete first, if one must go), or None without the list or
    // when no head is left to make room.
    pub(super) fn room_for_mark(&mut self) -> Option<Option<NonZeroU64>> {
        let listed = self.head_emojis.listed.as_mut()?;
        let room = listed.room()?;
        listed.marks_uploading += 1;
        Some(room)
    }

    // A mark that the app has now counts against the limit and stays.
    pub(super) fn mark_upload_ended(&mut self, added: bool) {
        if let Some(listed) = &mut self.head_emojis.listed {
            listed.marks_uploading = listed.marks_uploading.saturating_sub(1);
            listed.others += usize::from(added);
        }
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

    // The lookup of a guild notification or a chat line gives its held card the head and the
    // sections that needed the UUID. A card that went out after the 5 seconds goes without them.
    pub(super) fn held_card_found(
        &mut self,
        waits: HeadWait,
        player: Option<PlayerUuid>,
        sections: Vec<String>,
    ) {
        let mut held = self.head_emojis.held.iter_mut();
        let Some(held) = held.find(|held| held.waits == Some(waits)) else {
            return;
        };
        let Some(card) = card_of(&mut held.action) else {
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
        };
        card.sections.extend(sections);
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
                && self.ready(&mut held.action, held.waits, late, now, &mut out)
            {
                out.push(held.action);
                continue;
            }
            blocked.push(held.place);
            self.head_emojis.held.push_back(held);
        }
        for mut action in actions {
            let waits = card_of(&mut action).and_then(|card| card.waits.take());
            let Some(place) = place_of(&action) else {
                // Without a place, the action has a deadline or edits a post that went out.
                self.ready(&mut action, waits, true, now, &mut out);
                out.push(action);
                continue;
            };
            if !blocked.contains(&place) && self.ready(&mut action, waits, stopping, now, &mut out)
            {
                out.push(action);
                continue;
            }
            blocked.push(place);
            self.head_emojis.held.push_back(Held {
                place,
                action,
                waits,
                until: now + WAIT,
            });
        }
        out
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
        let Some(card) = card_of(action) else {
            return true;
        };
        match self.head_for(waits, now, out) {
            Ready::Head(uuid, id) => put_head(card, uuid, id),
            Ready::Waiting => return late,
            Ready::Without => {}
        }
        true
    }

    fn head_for(&mut self, waits: Option<HeadWait>, now: Instant, out: &mut Vec<Action>) -> Ready {
        // A notification card waits for its lookup, which also gives sections such as
        // "Invited by", with or without the list of emojis, and a card of the card look with the
        // large head waits for the UUID of its thumbnail.
        if let Some(HeadWait::Notification(_) | HeadWait::ChatLineThumbnail(_)) = waits {
            return Ready::Waiting;
        }
        if self.head_emojis.listed.is_none() {
            return Ready::Without;
        }
        let uuid = match waits {
            Some(HeadWait::ChatLine(_)) => return Ready::Waiting,
            Some(HeadWait::Emoji(uuid)) => uuid,
            Some(HeadWait::Notification(_) | HeadWait::ChatLineThumbnail(_)) | None => {
                return Ready::Without;
            }
        };
        let wall = self.wall_time(now);
        let Some(listed) = &mut self.head_emojis.listed else {
            return Ready::Without;
        };
        if let Some(emoji) = listed.heads.get_mut(&uuid) {
            emoji.used = Some(now);
            let id = emoji.id;
            if wall.duration_since(made(id)).is_ok_and(|age| age >= FRESH) {
                listed.heads.remove(&uuid);
                listed.uploading.insert(uuid);
                out.push(Action::UploadHeadEmoji {
                    uuid,
                    replaces: Some(id),
                });
            }
            return Ready::Head(uuid, id);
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
    // Room for one more emoji: Some(None) when there is room, Some(the emoji to delete first)
    // when the least recently used head must go, or None when only other emojis fill the app.
    fn room(&mut self) -> Option<Option<NonZeroU64>> {
        let taken = self.heads.len() + self.others + self.uploading.len() + self.marks_uploading;
        if taken < EMOJI_LIMIT {
            return Some(None);
        }
        let oldest = self.heads.iter().min_by_key(|(_, emoji)| emoji.used);
        let oldest = oldest.map(|(uuid, _)| *uuid)?;
        self.heads.remove(&oldest).map(|emoji| Some(emoji.id))
    }
}

fn made(id: NonZeroU64) -> SystemTime {
    UNIX_EPOCH + DISCORD_EPOCH + Duration::from_millis(id.get() >> 22)
}

// A heading keeps its marks at the start of the line, so the head goes after them.
fn put_head(card: &mut Card, uuid: PlayerUuid, id: NonZeroU64) {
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

// Every card that leaves the core passes here, so a new action names its card or says it has none.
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
        } => Some(card),
        Action::PostChat(ChatPost { lines, .. })
        | Action::Post {
            post: Post::Chat(ChatPost { lines, .. }),
            ..
        } => match lines {
            RelayedLines::Card(card) | RelayedLines::PlayerCard { card, .. } => Some(card),
            RelayedLines::Embeds(_) | RelayedLines::Player { .. } => None,
        },
        Action::Respond { response, .. } => match response {
            Response::Card(card) | Response::UpdateCard(card) | Response::PrivateCard(card) => {
                Some(card)
            }
            Response::Deferred { .. }
            | Response::Modal { .. }
            | Response::Suggestions(_)
            | Response::Unchanged => None,
        },
        Action::SetReadiness(_)
        | Action::SendInGame(_)
        | Action::PrepareWebhook(_)
        | Action::AddReaction { .. }
        | Action::RemoveReaction { .. }
        | Action::Save(_)
        | Action::LinkNotice { .. }
        | Action::FindMember { .. }
        | Action::SyncRoles { .. }
        | Action::ReadMemberRoles { .. }
        | Action::ReadNicknames { .. }
        | Action::UploadHeadEmoji { .. }
        | Action::UploadMark { .. }
        | Action::DeleteMessage { .. }
        | Action::SetAccountState(_)
        | Action::RelayedToGame(_)
        | Action::LogUnhandled { .. }
        | Action::PanelRespond { .. }
        | Action::EditPanel { .. }
        | Action::SaveSetting(_)
        | Action::ForgetSettings(_)
        | Action::RecordChange(_)
        | Action::ReconnectMinecraft
        | Action::Logout
        | Action::Fetch(_) => None,
    }
}

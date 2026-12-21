use std::collections::{HashMap, HashSet, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::blank_marks::BlankMarked;
use super::emoji_slots::Room;
use super::head_names::{HeadName, emoji_name, head_of};
use super::{
    Action, Art, Card, CardHead, ChatPost, Core, Part, PlayerUuid, Post, RelayedLines, Response,
};

// Between a head emoji and the bold name after it.
pub const HEAD_GAP: &str = "\u{2002}";
// A new head takes a few hundred milliseconds, and a post goes without it after this long.
const WAIT: Duration = Duration::from_secs(5);
// Players change skins, and the head service lets a face be cached for 4 hours, so the bridge
// then downloads the face again.
const FRESH: Duration = Duration::from_secs(4 * 3600);
// A Discord ID holds its creation time in the bits above the lowest 22, as milliseconds since
// 2015-01-01.
const DISCORD_EPOCH: Duration = Duration::from_millis(1_420_070_400_000);

// An emoji of the application, as Discord lists it.
#[derive(Debug, PartialEq)]
pub struct HeadEmoji {
    pub name: String,
    pub id: NonZeroU64,
}

// The art of a head emoji that the bridge uploaded, with when the bridge uploaded it or last
// found the player's face the same.
#[derive(Debug, Clone, PartialEq)]
pub struct HeadArt {
    pub emoji: NonZeroU64,
    pub art: Art,
    pub checked: SystemTime,
}

// The answer to Action::UploadHeadEmoji.
#[derive(Debug, Clone, PartialEq)]
pub enum HeadUpload {
    Uploaded { emoji: NonZeroU64, art: Art },
    // The face has the art of the player's head emoji, so nothing was uploaded.
    Same,
    Failed,
}

pub(super) struct HeadEmojis {
    // The kept art until the list, by the emoji's ID.
    art: HashMap<NonZeroU64, HeadArt>,
    // None until the adapter lists the application's emojis at the start, and for the whole
    // run when the list failed, because a second emoji of a name would follow.
    pub(super) listed: Option<Listed>,
    // Posts that wait for a head, in order. A later post to the same place waits behind them.
    held: VecDeque<Held>,
}

#[derive(Default)]
pub(super) struct Listed {
    // By UUID.
    pub(super) heads: HashMap<PlayerUuid, Emoji>,
    // Emojis that are no heads count against the limit and stay.
    pub(super) others: usize,
    pub(super) uploading: HashSet<PlayerUuid>,
    // By the player whose face a check downloads, the head that goes if the face changed. It
    // stays until the answer, and no card shows it meanwhile.
    pub(super) making_room: HashMap<PlayerUuid, PlayerUuid>,
    pub(super) marks_uploading: usize,
    // An upload that failed is not tried again until the next start.
    failed: HashSet<PlayerUuid>,
}

pub(super) struct Emoji {
    pub(super) id: NonZeroU64,
    // None for a head that no card showed in this run, which goes first when the limit is near.
    pub(super) used: Option<Instant>,
    name: HeadName,
    // None for an emoji whose art the bridge does not know.
    art: Option<Art>,
    checked: SystemTime,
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
pub(super) enum Place {
    Channel(NonZeroU64),
    Dm(NonZeroU64),
}

pub(super) enum Ready {
    // The head emoji as a card's text shows it.
    Head(String),
    Without,
    Waiting,
}

impl HeadEmojis {
    pub(super) fn new(art: Vec<HeadArt>) -> Self {
        Self {
            art: art.into_iter().map(|head| (head.emoji, head)).collect(),
            listed: None,
            held: VecDeque::new(),
        }
    }
}

impl Core {
    pub(super) fn head_emojis_listed(&mut self, emojis: Option<&[HeadEmoji]>) -> Vec<Action> {
        let Some(emojis) = emojis else {
            return Vec::new();
        };
        let mut kept = std::mem::take(&mut self.head_emojis.art);
        let mut listed = Listed::default();
        let mut actions = Vec::new();
        for emoji in emojis {
            let Some((uuid, name)) = head_of(&emoji.name) else {
                listed.others += 1;
                continue;
            };
            let art = kept.remove(&emoji.id);
            let head = Emoji {
                id: emoji.id,
                used: None,
                name,
                checked: art
                    .as_ref()
                    .map_or_else(|| made(emoji.id), |art| art.checked),
                art: art.map(|art| art.art),
            };
            // A delete that failed after an upload leaves an emoji of each name, and the newer
            // one has the player's face.
            let older = match listed.heads.get(&uuid) {
                Some(other) if other.id > head.id => head.id,
                _ => match listed.heads.insert(uuid, head) {
                    Some(other) => other.id,
                    None => continue,
                },
            };
            actions.push(Action::DeleteEmoji { emoji: older });
        }
        self.head_emojis.listed = Some(listed);
        actions
    }

    // A new face replaces the old emoji only once it is up, so a failed upload leaves the old
    // head, and the next check comes after FRESH.
    pub(super) fn head_emoji_uploaded(
        &mut self,
        uuid: PlayerUuid,
        upload: HeadUpload,
        now: Instant,
    ) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Some(listed) = &mut self.head_emojis.listed else {
            return Vec::new();
        };
        listed.uploading.remove(&uuid);
        // The adapter deletes it before an upload, and a failure can come after the delete.
        if let Some(room) = listed.making_room.remove(&uuid)
            && upload != HeadUpload::Same
        {
            listed.heads.remove(&room);
        }
        let mut actions = Vec::new();
        match (upload, listed.heads.get_mut(&uuid)) {
            (HeadUpload::Uploaded { emoji, art }, Some(old)) => {
                actions.push(Action::DeleteEmoji { emoji: old.id });
                old.id = emoji;
                old.name = old.name.other();
                old.art = Some(art);
                old.checked = wall;
            }
            (HeadUpload::Uploaded { emoji, art }, None) => {
                let head = Emoji {
                    id: emoji,
                    used: None,
                    name: HeadName::First,
                    art: Some(art),
                    checked: wall,
                };
                listed.heads.insert(uuid, head);
            }
            (HeadUpload::Same | HeadUpload::Failed, Some(old)) => old.checked = wall,
            (HeadUpload::Same | HeadUpload::Failed, None) => {
                listed.failed.insert(uuid);
                return actions;
            }
        }
        let mut art: Vec<HeadArt> = (listed.heads.values())
            .filter_map(|head| {
                Some(HeadArt {
                    emoji: head.id,
                    art: head.art.clone()?,
                    checked: head.checked,
                })
            })
            .collect();
        art.sort_unstable_by_key(|head| head.emoji);
        actions.push(Action::Save(Part::HeadArt(art)));
        actions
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
    // without the head when there is none. A card post to a channel goes with the blank mark
    // while its head uploads. A reply to an interaction has a deadline, so it
    // only takes a head that exists.
    pub(super) fn place_head_emojis(
        &mut self,
        actions: Vec<Action>,
        stopping: bool,
        now: Instant,
    ) -> Vec<Action> {
        let mut out = Vec::new();
        let mut blocked = Vec::new();
        for held in std::mem::take(&mut self.head_emojis.held) {
            let late = stopping || now >= held.until;
            self.place_held(held, late, now, &mut blocked, &mut out);
        }
        for mut action in actions {
            let waits = card_of(&mut action).and_then(|card| card.waits.take());
            let Some(place) = place_of(&action) else {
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
            self.place_held(held, stopping, now, &mut blocked, &mut out);
        }
        out
    }

    fn place_held(
        &mut self,
        mut held: Held,
        late: bool,
        now: Instant,
        blocked: &mut Vec<Place>,
        out: &mut Vec<Action>,
    ) {
        if !blocked.contains(&held.place) {
            if self.ready(&mut held.action, held.waits, late, now, out) {
                out.push(held.action);
                return;
            }
            match self.post_with_blank_mark(held.action, held.waits) {
                BlankMarked::Posted(post) => {
                    out.push(post);
                    return;
                }
                BlankMarked::Waits(action) => held.action = action,
            }
        }
        blocked.push(held.place);
        self.head_emojis.held.push_back(held);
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
            Ready::Head(head) => put_head(card, &head),
            Ready::Waiting => return late,
            Ready::Without => {}
        }
        true
    }

    pub(super) fn head_for(
        &mut self,
        waits: Option<HeadWait>,
        now: Instant,
        out: &mut Vec<Action>,
    ) -> Ready {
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
        if listed.making_room.values().any(|room| *room == uuid) {
            return Ready::Without;
        }
        if let Some(emoji) = listed.heads.get_mut(&uuid) {
            emoji.used = Some(now);
            if listed.uploading.contains(&uuid) {
                return Ready::Waiting;
            }
            let name = emoji_name(uuid, emoji.name);
            let head = Ready::Head(format!("<:{name}:{}>", emoji.id));
            if wall
                .duration_since(emoji.checked)
                .is_ok_and(|age| age < FRESH)
            {
                return head;
            }
            let name = emoji_name(uuid, emoji.name.other());
            let current_art = emoji.art.clone();
            // The new face needs a place of its own while the old emoji stays.
            listed.uploading.insert(uuid);
            let replaces = match listed.full() {
                false => None,
                true => match listed.least_used() {
                    Some(room) => {
                        listed.making_room.insert(uuid, room);
                        listed.heads.get(&room).map(|emoji| emoji.id)
                    }
                    None => {
                        listed.uploading.remove(&uuid);
                        if let Some(emoji) = listed.heads.get_mut(&uuid) {
                            emoji.checked = wall;
                        }
                        return head;
                    }
                },
            };
            out.push(Action::UploadHeadEmoji {
                uuid,
                name,
                replaces,
                current_art,
            });
            return Ready::Waiting;
        }
        if listed.failed.contains(&uuid) {
            return Ready::Without;
        }
        if !listed.uploading.contains(&uuid) {
            let replaces = match listed.room() {
                Room::Free => None,
                Room::Replacing(head) => Some(head),
                Room::Full => {
                    listed.failed.insert(uuid);
                    return Ready::Without;
                }
            };
            listed.uploading.insert(uuid);
            out.push(Action::UploadHeadEmoji {
                uuid,
                name: emoji_name(uuid, HeadName::First),
                replaces,
                current_art: None,
            });
        }
        Ready::Waiting
    }
}

fn made(id: NonZeroU64) -> SystemTime {
    UNIX_EPOCH + DISCORD_EPOCH + Duration::from_millis(id.get() >> 22)
}

// A heading keeps its marks at the start of the line, so the head goes after them.
pub(super) fn put_head(card: &mut Card, emoji: &str) {
    let Some(first) = card.sections.first_mut() else {
        return;
    };
    let marks = first.len() - first.trim_start_matches('#').len();
    let at = if marks > 0 && first[marks..].starts_with(' ') {
        marks + 1
    } else {
        0
    };
    first.insert_str(at, &format!("{emoji}{HEAD_GAP}"));
}

pub(super) fn place_of(action: &Action) -> Option<Place> {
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
pub(super) fn card_of(action: &mut Action) -> Option<&mut Card> {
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
        | Action::SetCommands { .. }
        | Action::AddReaction { .. }
        | Action::Save(_)
        | Action::LinkNotice { .. }
        | Action::FindMember { .. }
        | Action::SyncRoles { .. }
        | Action::ReadMemberRoles { .. }
        | Action::ReadNicknames { .. }
        | Action::ReadServerMembers { .. }
        | Action::UploadHeadEmoji { .. }
        | Action::DeleteEmoji { .. }
        | Action::UploadMark { .. }
        | Action::DeleteMessage { .. }
        | Action::SetAccountState(_)
        | Action::RelayedToGame(_)
        | Action::LogUnhandled { .. }
        | Action::LogCutList(_)
        | Action::PanelRespond { .. }
        | Action::EditPanel { .. }
        | Action::SaveSetting(_)
        | Action::ForgetSettings(_)
        | Action::RecordChange(_)
        | Action::ReconnectMinecraft
        | Action::Stop(_)
        | Action::Logout
        | Action::Fetch(_) => None,
    }
}

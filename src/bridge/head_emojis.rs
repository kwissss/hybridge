use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::emoji_slots::Room;
use super::head_names::{HeadName, emoji_name, head_of};
use super::{Action, Art, Card, Core, Part, PlayerUuid};

// Between a head emoji and the bold name after it.
pub const HEAD_GAP: &str = "\u{2002}";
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
    // The marks and the heads of mayors that upload.
    pub(super) others_uploading: usize,
    // An upload that failed is not tried again until the next start.
    pub(super) failed: HashSet<PlayerUuid>,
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

pub(super) enum Ready {
    // The head emoji as a card's text shows it.
    Head(String),
    Without,
    Waiting,
}

impl HeadEmojis {
    // The player has no head yet, and it is on the way.
    pub(super) fn on_the_way(&self, uuid: PlayerUuid) -> bool {
        self.listed.as_ref().is_some_and(|listed| {
            listed.uploading.contains(&uuid) && !listed.heads.contains_key(&uuid)
        })
    }

    pub(super) fn new(art: Vec<HeadArt>) -> Self {
        Self {
            art: art.into_iter().map(|head| (head.emoji, head)).collect(),
            listed: None,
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

    // The player's head emoji as a card's text shows it, if the app has it. Asks for no upload.
    pub(super) fn head_shown(&self, uuid: PlayerUuid) -> Option<String> {
        let listed = self.head_emojis.listed.as_ref()?;
        if listed.making_room.values().any(|room| *room == uuid) {
            return None;
        }
        let emoji = listed.heads.get(&uuid)?;
        let name = emoji_name(uuid, emoji.name);
        Some(format!("<:{name}:{}>", emoji.id))
    }

    // Like head_shown, for a card that takes the head, so it goes later when the limit is near.
    pub(super) fn head_there(&mut self, uuid: PlayerUuid, now: Instant) -> Option<String> {
        let head = self.head_shown(uuid)?;
        let listed = self.head_emojis.listed.as_mut()?;
        listed.heads.get_mut(&uuid)?.used = Some(now);
        Some(head)
    }

    // The player's head emoji as a card's text shows it, or its upload when a card needs it for
    // the first time or its check is due.
    pub(super) fn head_emoji(
        &mut self,
        uuid: PlayerUuid,
        now: Instant,
        out: &mut Vec<Action>,
    ) -> Ready {
        let wall = self.wall_time(now);
        let there = self.head_there(uuid, now);
        let Some(listed) = &mut self.head_emojis.listed else {
            return Ready::Without;
        };
        if listed.making_room.values().any(|room| *room == uuid) {
            return Ready::Without;
        }
        if let Some(head) = there
            && let Some(emoji) = listed.heads.get_mut(&uuid)
        {
            let head = Ready::Head(head);
            // The old head shows while its check runs, so no post waits for the check.
            if listed.uploading.contains(&uuid)
                || wall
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
            return head;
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

pub(super) fn made(id: NonZeroU64) -> SystemTime {
    UNIX_EPOCH + DISCORD_EPOCH + Duration::from_millis(id.get() >> 22)
}

// A heading and small text keep their marks at the start of the line, so the head goes after them.
pub(super) fn put_head(card: &mut Card, emoji: &str) {
    let Some(first) = card.sections.first_mut() else {
        return;
    };
    let marks = match first.starts_with("-#") {
        true => 2,
        false => first.len() - first.trim_start_matches('#').len(),
    };
    let at = if marks > 0 && first[marks..].starts_with(' ') {
        marks + 1
    } else {
        0
    };
    first.insert_str(at, &format!("{emoji}{HEAD_GAP}"));
}

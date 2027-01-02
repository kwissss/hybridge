use std::num::NonZeroU64;

use super::head_emojis::Listed;
use super::{Core, PlayerUuid};

// Discord lets an application own 2000 emojis.
const EMOJI_LIMIT: usize = 2000;

// The place for one more emoji.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Room {
    Free,
    // The least recently used head, which is deleted first.
    Replacing(NonZeroU64),
    // Without the list, or when only other emojis and heads that get a new face fill the app.
    Full,
}

// The places of the app's emojis, which the heads of the players and the mayors and the marks share.
impl Core {
    // A mark of other art goes before the built art takes its name, so it frees its own place.
    pub(super) fn mark_replaced(&mut self) {
        if let Some(listed) = &mut self.head_emojis.listed {
            listed.others = listed.others.saturating_sub(1);
            listed.others_uploading += 1;
        }
    }

    // A mark always gets a place, so when the app is full, the least recently used head makes
    // room for it.
    pub(super) fn room_for_mark(&mut self) -> Room {
        let Some(listed) = self.head_emojis.listed.as_mut() else {
            return Room::Full;
        };
        let room = listed.room();
        if room != Room::Full {
            listed.others_uploading += 1;
        }
        room
    }

    // A mayor takes only a free place, so no player's head goes for one.
    pub(super) fn room_for_mayor(&mut self) -> bool {
        let Some(listed) = self
            .head_emojis
            .listed
            .as_mut()
            .filter(|listed| !listed.full())
        else {
            return false;
        };
        listed.others_uploading += 1;
        true
    }

    // A mark or a mayor that the app has now counts against the limit and stays.
    pub(super) fn upload_ended(&mut self, added: bool) {
        if let Some(listed) = &mut self.head_emojis.listed {
            listed.others_uploading = listed.others_uploading.saturating_sub(1);
            listed.others += usize::from(added);
        }
    }
}

impl Listed {
    pub(super) fn room(&mut self) -> Room {
        if !self.full() {
            return Room::Free;
        }
        let oldest = self
            .least_used()
            .and_then(|oldest| self.heads.remove(&oldest));
        oldest.map_or(Room::Full, |emoji| Room::Replacing(emoji.id))
    }

    // A head that makes room for a check still counts until the answer, with its check.
    pub(super) fn full(&self) -> bool {
        let taken = self.heads.len() + self.others + self.uploading.len() + self.others_uploading;
        taken - self.making_room.len() >= EMOJI_LIMIT
    }

    pub(super) fn least_used(&self) -> Option<PlayerUuid> {
        let held = |uuid: &PlayerUuid| {
            self.uploading.contains(uuid) || self.making_room.values().any(|room| room == uuid)
        };
        let heads = self.heads.iter().filter(|(uuid, _)| !held(uuid));
        let oldest = heads.min_by_key(|(_, emoji)| emoji.used);
        oldest.map(|(uuid, _)| *uuid)
    }
}

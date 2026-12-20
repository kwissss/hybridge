use std::num::NonZeroU64;

use super::head_emojis::Listed;
use super::{Core, PlayerUuid};

// Discord lets an application own 2000 emojis.
const EMOJI_LIMIT: usize = 2000;

// The places of the app's emojis, which the heads and the marks share.
impl Core {
    // A mark of other art goes before the built art takes its name, so it frees its own place.
    pub(super) fn mark_replaced(&mut self) {
        if let Some(listed) = &mut self.head_emojis.listed {
            listed.others = listed.others.saturating_sub(1);
            listed.marks_uploading += 1;
        }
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
}

impl Listed {
    // Room for one more emoji: Some(None) when there is room, Some(the emoji to delete first)
    // when the least recently used head must go, or None when only other emojis and heads that
    // get a new face fill the app.
    pub(super) fn room(&mut self) -> Option<Option<NonZeroU64>> {
        if !self.full() {
            return Some(None);
        }
        let oldest = self.least_used()?;
        self.heads.remove(&oldest).map(|emoji| Some(emoji.id))
    }

    // A head that makes room for a check still counts until the answer, with its check.
    pub(super) fn full(&self) -> bool {
        let taken = self.heads.len() + self.others + self.uploading.len() + self.marks_uploading;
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

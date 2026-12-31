use std::collections::HashMap;
use std::num::NonZeroU64;

use super::emoji_slots::Room;
use super::{Action, Art, Core, HeadEmoji, Part};

// The art of each image in assets/emojis, by its name, which build.rs makes.
include!(concat!(env!("OUT_DIR"), "/emoji_art.rs"));

// Each mark's variant, its name, and the Unicode emoji that shows until its upload is done. A
// head emoji's name is a UUID, so these names never take a head's place.
macro_rules! marks {
    ($($mark:ident: $name:literal, $fallback:literal;)*) => {
        // An emoji of the app that the bridge uploads at the start.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Mark {
            $($mark,)*
        }

        impl Mark {
            pub const ALL: [Mark; [$(Mark::$mark),*].len()] = [$(Mark::$mark),*];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Mark::$mark => $name,)*
                }
            }

            fn fallback(self) -> &'static str {
                match self {
                    $(Mark::$mark => $fallback,)*
                }
            }
        }
    };
}

marks! {
    SetupDone: "setup_done", "✅";
    SetupToDo: "setup_todo", "⬜";
    // The first required step that is not done.
    SetupNext: "setup_next", "⬜";
    Online: "online", "🟢";
    Offline: "offline", "⚫";
    Disconnected: "disconnected", "🔴";
    Success: "success", "✅";
    Warning: "warning", "⚠️";
    Error: "error", "❌";
    Banned: "banned", "🚫";
    Link: "link", "🔗";
    JoinRequest: "request", "📨";
    SkyBlockLevel: "level", "📈";
    Joined: "joined", "✅";
    Kicked: "kicked", "👢";
    Left: "left", "🚪";
    // The page marks, before the name of each page of the panel, in the color of its topic:
    // blurple for Members, sky blue for Chat, light red for Staff, and slate for Bridge.
    PageMembers: "page_members", "👥";
    PageChat: "page_chat", "🗨️";
    PageStaff: "page_staff", "👮";
    PageBridge: "page_bridge", "🌉";
    PageMemberList: "page_member_list", "📋";
    PageJoining: "page_joining", "🚪";
    PageBans: "page_bans", "🚫";
    PagePurge: "page_purge", "🧹";
    PageAutoRanks: "page_auto_ranks", "📈";
    PageCompetitions: "page_competitions", "🏆";
    PageRoleSync: "page_role_sync", "🎭";
    PageRankRoles: "page_rank_roles", "🏷️";
    PageNicknames: "page_nicknames", "📛";
    PageAccess: "page_access", "🛡️";
    PagePermissions: "page_permissions", "🎚️";
    PageLimits: "page_limits", "⏱️";
    PageChannels: "page_channels", "💬";
    PageMessages: "page_messages", "📨";
    PageCommands: "page_commands", "⌨️";
    PageChips: "page_chips", "🪙";
    PageChatLook: "page_chat_look", "🎨";
    PageNotifications: "page_notifications", "📣";
    PageMotd: "page_motd", "📝";
    PageNews: "page_news", "📰";
    PageHypixel: "page_hypixel", "🔑";
    // A fully transparent emoji, which holds the place of a head emoji that is still on the way.
    // A post waits for its head while the app lacks the blank mark, so its fallback never shows.
    Blank: "blank", "";
}

impl Mark {
    // Each mark has an image, which the build checks.
    pub fn art(self) -> &'static str {
        let art = EMOJI_ART.iter().find(|(name, _)| *name == self.name());
        art.map_or("", |(_, art)| art)
    }
}

// The emoji of a reaction: a Unicode emoji, or a mark that the app has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionEmoji {
    Unicode(&'static str),
    Mark(Mark, NonZeroU64),
}

pub(super) struct Marks {
    ids: HashMap<Mark, NonZeroU64>,
    // The kept art of the uploaded marks, by the emoji's ID.
    art: HashMap<NonZeroU64, Art>,
}

impl Marks {
    pub(super) fn new(art: Vec<(NonZeroU64, Art)>) -> Self {
        Self {
            ids: HashMap::new(),
            art: art.into_iter().collect(),
        }
    }
}

impl Core {
    // Without the list, an upload could make a second emoji of a name, so the bridge keeps the
    // Unicode emojis for the run. The heads must be listed first, so the uploads count against
    // the limit.
    pub(super) fn marks_listed(&mut self, emojis: Option<&[HeadEmoji]>) -> Vec<Action> {
        let Some(emojis) = emojis else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        for mark in Mark::ALL {
            let found = emojis.iter().find(|emoji| emoji.name == mark.name());
            let art = found.and_then(|emoji| self.marks.art.get(&emoji.id));
            match found {
                Some(emoji) if art.is_some_and(|art| art.as_str() == mark.art()) => {
                    self.marks.ids.insert(mark, emoji.id);
                }
                // Art from an older version, or art that the bridge does not know, goes, and the
                // built art takes its name.
                Some(emoji) => {
                    self.mark_replaced();
                    actions.push(Action::UploadMark {
                        mark,
                        replaces: Some(emoji.id),
                    });
                }
                None => {
                    let replaces = match self.room_for_mark() {
                        Room::Free => None,
                        Room::Replacing(head) => Some(head),
                        Room::Full => continue,
                    };
                    actions.push(Action::UploadMark { mark, replaces });
                }
            }
        }
        actions
    }

    pub(super) fn mark_uploaded(&mut self, mark: Mark, emoji: Option<NonZeroU64>) -> Vec<Action> {
        self.mark_upload_ended(emoji.is_some());
        let Some(id) = emoji else {
            return Vec::new();
        };
        self.marks.ids.insert(mark, id);
        let mut art: Vec<(NonZeroU64, Art)> = (self.marks.ids.iter())
            .map(|(mark, id)| (*id, mark.art().into()))
            .collect();
        art.sort_unstable_by_key(|(id, _)| *id);
        vec![Action::Save(Part::MarkArt(art))]
    }

    pub(super) fn mark(&self, mark: Mark) -> String {
        match self.marks.ids.get(&mark) {
            Some(id) => format!("<:{}:{id}>", mark.name()),
            None => mark.fallback().into(),
        }
    }

    pub(super) fn mark_reaction(&self, mark: Mark) -> ReactionEmoji {
        match self.marks.ids.get(&mark) {
            Some(&id) => ReactionEmoji::Mark(mark, id),
            None => ReactionEmoji::Unicode(mark.fallback()),
        }
    }
}

use std::collections::HashMap;
use std::num::NonZeroU64;

use super::{Action, Core, HeadEmoji, Part};

// The art of each image in assets/emojis, by its name, which build.rs makes.
include!(concat!(env!("OUT_DIR"), "/emoji_art.rs"));

// An emoji of the app that the bridge uploads at the start, with the Unicode emoji that shows
// until the upload is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    SetupDone,
    SetupToDo,
    // The first required step that is not done.
    SetupNext,
    Online,
    Offline,
    Disconnected,
    Success,
    Warning,
    Error,
    Banned,
    Link,
    JoinRequest,
    SkyBlockLevel,
    Joined,
    Kicked,
    Left,
    // The page marks, before the name of each page of the panel, in the color of its topic.
    PageMembers,
    PageChat,
    PageStaff,
    PageBridge,
    PageMemberList,
    PageJoining,
    PageBans,
    PagePurge,
    PageAutoRanks,
    PageRoleSync,
    PageRankRoles,
    PageNicknames,
    PageAccess,
    PagePermissions,
    PageLimits,
    PageChannels,
    PageMessages,
    PageChatLook,
    PageNotifications,
    PageMotd,
    PageNews,
    PageHypixel,
    // A fully transparent emoji, which holds the place of a head emoji that is still on the way.
    Blank,
}

impl Mark {
    pub const ALL: [Mark; 39] = [
        Mark::SetupDone,
        Mark::SetupToDo,
        Mark::SetupNext,
        Mark::Online,
        Mark::Offline,
        Mark::Disconnected,
        Mark::Success,
        Mark::Warning,
        Mark::Error,
        Mark::Banned,
        Mark::Link,
        Mark::JoinRequest,
        Mark::SkyBlockLevel,
        Mark::Joined,
        Mark::Kicked,
        Mark::Left,
        Mark::PageMembers,
        Mark::PageChat,
        Mark::PageStaff,
        Mark::PageBridge,
        Mark::PageMemberList,
        Mark::PageJoining,
        Mark::PageBans,
        Mark::PagePurge,
        Mark::PageAutoRanks,
        Mark::PageRoleSync,
        Mark::PageRankRoles,
        Mark::PageNicknames,
        Mark::PageAccess,
        Mark::PagePermissions,
        Mark::PageLimits,
        Mark::PageChannels,
        Mark::PageMessages,
        Mark::PageChatLook,
        Mark::PageNotifications,
        Mark::PageMotd,
        Mark::PageNews,
        Mark::PageHypixel,
        Mark::Blank,
    ];

    // A head emoji's name is a UUID, so these names never take a head's place.
    pub const fn name(self) -> &'static str {
        match self {
            Mark::SetupDone => "setup_done",
            Mark::SetupToDo => "setup_todo",
            Mark::SetupNext => "setup_next",
            Mark::Online => "online",
            Mark::Offline => "offline",
            Mark::Disconnected => "disconnected",
            Mark::Success => "success",
            Mark::Warning => "warning",
            Mark::Error => "error",
            Mark::Banned => "banned",
            Mark::Link => "link",
            Mark::JoinRequest => "request",
            Mark::SkyBlockLevel => "level",
            Mark::Joined => "joined",
            Mark::Kicked => "kicked",
            Mark::Left => "left",
            Mark::PageMembers => "page_members",
            Mark::PageChat => "page_chat",
            Mark::PageStaff => "page_staff",
            Mark::PageBridge => "page_bridge",
            Mark::PageMemberList => "page_member_list",
            Mark::PageJoining => "page_joining",
            Mark::PageBans => "page_bans",
            Mark::PagePurge => "page_purge",
            Mark::PageAutoRanks => "page_auto_ranks",
            Mark::PageRoleSync => "page_role_sync",
            Mark::PageRankRoles => "page_rank_roles",
            Mark::PageNicknames => "page_nicknames",
            Mark::PageAccess => "page_access",
            Mark::PagePermissions => "page_permissions",
            Mark::PageLimits => "page_limits",
            Mark::PageChannels => "page_channels",
            Mark::PageMessages => "page_messages",
            Mark::PageChatLook => "page_chat_look",
            Mark::PageNotifications => "page_notifications",
            Mark::PageMotd => "page_motd",
            Mark::PageNews => "page_news",
            Mark::PageHypixel => "page_hypixel",
            Mark::Blank => "blank",
        }
    }

    // Each mark has an image, which the build checks.
    pub fn art(self) -> &'static str {
        let art = EMOJI_ART.iter().find(|(name, _)| *name == self.name());
        art.map_or("", |(_, art)| art)
    }

    fn fallback(self) -> &'static str {
        match self {
            Mark::SetupDone | Mark::Success | Mark::Joined => "✅",
            Mark::SetupToDo | Mark::SetupNext => "⬜",
            Mark::Online => "🟢",
            Mark::Offline => "⚫",
            Mark::Disconnected => "🔴",
            Mark::Warning => "⚠️",
            Mark::Error => "❌",
            Mark::Banned | Mark::PageBans => "🚫",
            Mark::Link => "🔗",
            Mark::JoinRequest | Mark::PageMessages => "📨",
            Mark::SkyBlockLevel | Mark::PageAutoRanks => "📈",
            Mark::Kicked => "👢",
            Mark::Left | Mark::PageJoining => "🚪",
            Mark::PageMembers => "👥",
            Mark::PageChat => "🗨️",
            Mark::PageStaff => "👮",
            Mark::PageBridge => "🌉",
            Mark::PageMemberList => "📋",
            Mark::PagePurge => "🧹",
            Mark::PageRoleSync => "🎭",
            Mark::PageRankRoles => "🏷️",
            Mark::PageNicknames => "📛",
            Mark::PageAccess => "🛡️",
            Mark::PagePermissions => "🎚️",
            Mark::PageLimits => "⏱️",
            Mark::PageChannels => "💬",
            Mark::PageChatLook => "🎨",
            Mark::PageNotifications => "📣",
            Mark::PageMotd => "📝",
            Mark::PageNews => "📰",
            Mark::PageHypixel => "🔑",
            // A post waits for its head while the app lacks the blank mark, so this never shows.
            Mark::Blank => "",
        }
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
    art: HashMap<NonZeroU64, String>,
}

impl Marks {
    pub(super) fn new(art: Vec<(NonZeroU64, String)>) -> Self {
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
                Some(emoji) if art.is_some_and(|art| art == mark.art()) => {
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
                None => actions.extend(
                    self.room_for_mark()
                        .map(|replaces| Action::UploadMark { mark, replaces }),
                ),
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
        let mut art: Vec<(NonZeroU64, String)> = (self.marks.ids.iter())
            .map(|(mark, id)| (*id, mark.art().into()))
            .collect();
        art.sort_unstable();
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

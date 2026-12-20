use std::collections::HashMap;
use std::num::NonZeroU64;

use super::{Action, Core, HeadEmoji};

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
    Request,
    Level,
    Joined,
    Kicked,
    Left,
}

impl Mark {
    pub const ALL: [Mark; 16] = [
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
        Mark::Request,
        Mark::Level,
        Mark::Joined,
        Mark::Kicked,
        Mark::Left,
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
            Mark::Request => "request",
            Mark::Level => "level",
            Mark::Joined => "joined",
            Mark::Kicked => "kicked",
            Mark::Left => "left",
        }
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
            Mark::Banned => "🚫",
            Mark::Link => "🔗",
            Mark::Request => "📨",
            Mark::Level => "📈",
            Mark::Kicked => "👢",
            Mark::Left => "🚪",
        }
    }
}

// The emoji of a reaction: a Unicode emoji, or a mark that the app has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionEmoji {
    Unicode(&'static str),
    Mark(Mark, NonZeroU64),
}

#[derive(Default)]
pub(super) struct Marks(HashMap<Mark, NonZeroU64>);

impl Core {
    // Without the list, an upload could make a second emoji of a name, so the bridge keeps the
    // Unicode emojis for the run.
    pub(super) fn marks_listed(&mut self, emojis: Option<&[HeadEmoji]>) -> Vec<Action> {
        let Some(emojis) = emojis else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        for mark in Mark::ALL {
            match emojis.iter().find(|emoji| emoji.name == mark.name()) {
                Some(emoji) => {
                    self.marks.0.insert(mark, emoji.id);
                }
                None => actions.push(Action::UploadMark(mark)),
            }
        }
        actions
    }

    pub(super) fn mark_uploaded(&mut self, mark: Mark, emoji: Option<NonZeroU64>) {
        if let Some(id) = emoji {
            self.marks.0.insert(mark, id);
            self.other_emoji_added();
        }
    }

    pub(super) fn mark(&self, mark: Mark) -> String {
        match self.marks.0.get(&mark) {
            Some(id) => format!("<:{}:{id}>", mark.name()),
            None => mark.fallback().into(),
        }
    }

    pub(super) fn mark_reaction(&self, mark: Mark) -> ReactionEmoji {
        match self.marks.0.get(&mark) {
            Some(&id) => ReactionEmoji::Mark(mark, id),
            None => ReactionEmoji::Unicode(mark.fallback()),
        }
    }
}

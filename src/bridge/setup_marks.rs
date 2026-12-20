use std::collections::HashMap;
use std::num::NonZeroU64;

use super::{Action, Core, HeadEmoji};

// A mark of the setup checklist: an emoji of the app that the bridge uploads at the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupMark {
    Done,
    ToDo,
    // The first required step that is not done.
    Next,
}

impl SetupMark {
    pub const ALL: [SetupMark; 3] = [SetupMark::Done, SetupMark::ToDo, SetupMark::Next];

    // A head emoji's name is a UUID, so these names never take a head's place.
    pub const fn name(self) -> &'static str {
        match self {
            SetupMark::Done => "setup_done",
            SetupMark::ToDo => "setup_todo",
            SetupMark::Next => "setup_next",
        }
    }

    fn fallback(self) -> &'static str {
        match self {
            SetupMark::Done => "✅",
            SetupMark::ToDo | SetupMark::Next => "⬜",
        }
    }
}

#[derive(Default)]
pub(super) struct SetupMarks(HashMap<SetupMark, NonZeroU64>);

impl Core {
    // Without the list, an upload could make a second emoji of a name, so the checklist keeps
    // the plain marks for the run.
    pub(super) fn setup_marks_listed(&mut self, emojis: Option<&[HeadEmoji]>) -> Vec<Action> {
        let Some(emojis) = emojis else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        for mark in SetupMark::ALL {
            match emojis.iter().find(|emoji| emoji.name == mark.name()) {
                Some(emoji) => {
                    self.setup_marks.0.insert(mark, emoji.id);
                }
                None => actions.push(Action::UploadSetupMark(mark)),
            }
        }
        actions
    }

    pub(super) fn setup_mark_uploaded(&mut self, mark: SetupMark, emoji: Option<NonZeroU64>) {
        if let Some(id) = emoji {
            self.setup_marks.0.insert(mark, id);
            self.other_emoji_added();
        }
    }

    pub(super) fn setup_mark(&self, mark: SetupMark) -> String {
        match self.setup_marks.0.get(&mark) {
            Some(id) => format!("<:{}:{id}>", mark.name()),
            None => mark.fallback().into(),
        }
    }
}

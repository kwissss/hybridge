use super::connection::ONLINE;
use super::in_game::GameLine;
use super::{Action, Chat, Core, Part};

pub(super) const VERSION: &str = env!("CARGO_PKG_VERSION");

// After an update, the first online notice and the first online line of the run each name the
// new version.
pub(super) struct VersionNotice {
    version: &'static str,
    notice_due: bool,
    line_due: bool,
    // The store holds another version, or none.
    unsaved: bool,
}

impl VersionNotice {
    pub(super) fn new(announced: Option<&str>, version: &'static str) -> Self {
        let updated = announced.is_some_and(|announced| newer(version, announced));
        Self {
            version,
            notice_due: updated,
            line_due: updated,
            unsaved: announced != Some(version),
        }
    }

    // Both texts with a version end without a period, which would read as a part of the version.
    pub(super) fn online_notice(&self) -> String {
        if self.notice_due {
            format!("Bridge is online · updated to {}", self.version)
        } else {
            ONLINE.into()
        }
    }

    // The line that goes out now, so one that waits through a reconnect keeps the version for it.
    fn online_line(&mut self) -> GameLine {
        let text = if std::mem::take(&mut self.line_due) {
            format!("{ONLINE} Updated to version {}", self.version)
        } else {
            ONLINE.into()
        };
        GameLine::chat(Chat::Guild, &text, &[])
    }

    // The version is saved with the first online notice or online line that goes out, so a stop
    // before both loses no announcement.
    fn save(&mut self) -> Option<Action> {
        std::mem::take(&mut self.unsaved)
            .then(|| Action::Save(Part::AnnouncedVersion(Some(self.version.into()))))
    }
}

// A text with a part that is no number is no version to compare, so it is never newer.
pub(super) fn newer(version: &str, than: &str) -> bool {
    match (numbers(version), numbers(than)) {
        (Some(version), Some(than)) => version > than,
        _ => false,
    }
}

// Whether the text has only numbers with dots between them, such as 0.4.0.
pub(super) fn is_plain(version: &str) -> bool {
    // The parse of a number also takes one that starts with a plus sign.
    !version.contains('+') && numbers(version).is_some()
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

impl Core {
    pub(super) fn online_notice_posted(&mut self) -> Option<Action> {
        self.version_notice.notice_due = false;
        self.version_notice.save()
    }

    pub(super) fn online_line_sent(&mut self) -> (GameLine, Option<Action>) {
        let line = self.version_notice.online_line();
        (line, self.version_notice.save())
    }
}

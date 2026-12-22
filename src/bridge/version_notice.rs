use super::in_game::GameLine;
use super::{Action, Chat, Core, ONLINE, ONLINE_LINE, Part};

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

    // Without a period at the end, which would read as a part of the version.
    fn online(&self, named: bool) -> String {
        if named {
            format!("{ONLINE} Updated to version {}", self.version)
        } else {
            ONLINE.into()
        }
    }

    pub(super) fn online_notice(&self) -> String {
        self.online(self.notice_due)
    }

    pub(super) fn online_line(&mut self) -> GameLine {
        let named = std::mem::take(&mut self.line_due);
        GameLine::chat(Chat::Guild, &self.online(named), &[])
    }

    // The version is saved with the first online notice or online line that goes out, so a stop
    // before both loses no announcement.
    fn save(&mut self) -> Option<Action> {
        std::mem::take(&mut self.unsaved)
            .then(|| Action::Save(Part::AnnouncedVersion(Some(self.version.into()))))
    }
}

// Whether the text is an online line, with or without the version.
pub(super) fn is_online_line(line: &str) -> bool {
    line.starts_with(ONLINE_LINE)
}

// A text with a part that is no number is no version to compare, so it is never newer.
fn newer(version: &str, than: &str) -> bool {
    match (numbers(version), numbers(than)) {
        (Some(version), Some(than)) => version > than,
        _ => false,
    }
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

impl Core {
    pub(super) fn online_notice_posted(&mut self) -> Option<Action> {
        self.version_notice.notice_due = false;
        self.version_notice.save()
    }

    pub(super) fn line_went_out(&mut self, line: &GameLine) -> Option<Action> {
        is_online_line(line.as_str())
            .then(|| self.version_notice.save())
            .flatten()
    }
}

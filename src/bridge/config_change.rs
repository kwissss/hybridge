use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::YELLOW;
use super::feature_starts::Able;
use super::panel::Change;
use super::panel_pages::Area;
use super::setting::{Key, SettingValue};
use super::{Action, Card, CardHead, Core, Part, Press};
use crate::config::Source;

// A change on /config, ready to record: what changed, as it reads after "changed the", the
// closed panel's text of the change, the facts of the audit entry, the change history's row,
// and the saves.
struct Recorded {
    what: String,
    page: Area,
    shown: String,
    facts: Vec<(&'static str, String)>,
    change: Change,
    saves: Vec<Action>,
}

// Every change on /config goes through `change` or `change_kept`, so that each one shows in the
// closed panel's summary, the change history, and the audit log, and starts again the features
// that run with it.
impl Core {
    pub(super) fn change(
        &mut self,
        panel: NonZeroU64,
        key: Key,
        new: SettingValue,
        by: &Press,
        now: Instant,
    ) -> Vec<Action> {
        if self.settings.locked(key).is_some() {
            return vec![];
        }
        let old = self.settings.get(key);
        if old == new {
            return vec![];
        }
        let able = self.able();
        let (shown, facts) = change_texts(&old, &new);
        let change = Change {
            at: self.wall_time(now),
            member: by.user,
            setting: key.name().into(),
            old: key.stored(&old),
            new: key.stored(&new),
        };
        let source = if change.new.is_some() {
            Source::Discord
        } else {
            Source::Default
        };
        self.settings.set(key, new);
        self.settings.set_source(key, source);
        if key == Key::AutoLink {
            self.auto_link_changed();
        }
        let recorded = Recorded {
            what: key.label().into(),
            page: key.page(),
            shown,
            facts,
            saves: vec![Action::SaveSetting(change.clone())],
            change,
        };
        self.record(panel, by, able, recorded, now)
    }

    // A change of kept state on a page, such as the rank rules. `edit` makes the change and
    // gives the text before and after it, with the part to save, or None when nothing changed.
    pub(super) fn change_kept(
        &mut self,
        panel: NonZeroU64,
        by: &Press,
        now: Instant,
        what: String,
        page: Area,
        edit: impl FnOnce(&mut Core) -> Option<(String, String, Part)>,
    ) -> Vec<Action> {
        let able = self.able();
        let Some((before, after, part)) = edit(self) else {
            return vec![];
        };
        let change = Change {
            at: self.wall_time(now),
            member: by.user,
            setting: what.clone(),
            old: Some(before.clone()),
            new: Some(after.clone()),
        };
        let recorded = Recorded {
            what,
            page,
            shown: format!("{before} → {after}"),
            facts: vec![("Before", before), ("After", after)],
            saves: vec![Action::Save(part), Action::RecordChange(change.clone())],
            change,
        };
        self.record(panel, by, able, recorded, now)
    }

    fn record(
        &mut self,
        panel: NonZeroU64,
        by: &Press,
        able: Able,
        recorded: Recorded,
        now: Instant,
    ) -> Vec<Action> {
        let Recorded {
            what,
            page,
            shown,
            facts,
            change,
            mut saves,
        } = recorded;
        let summary = format!("<@{}> changed the {what}: {shown}", by.user);
        self.panels.record(panel, summary, change);
        let mut title = what;
        title[..1].make_ascii_uppercase();
        saves.push(setting_entry(by, &title, page, facts));
        saves.extend(self.start_able(able, now));
        saves
    }
}

// The closed panel's text of the change, and the facts of the audit entry.
fn change_texts(old: &SettingValue, new: &SettingValue) -> (String, Vec<(&'static str, String)>) {
    if let (SettingValue::Words(before), SettingValue::Words(after))
    | (SettingValue::Answers(before), SettingValue::Answers(after)) = (old, new)
    {
        let added = after.iter().filter(|text| !before.contains(text)).count();
        let removed = before.iter().filter(|text| !after.contains(text)).count();
        let facts = vec![
            ("Added", added.to_string()),
            ("Removed", removed.to_string()),
        ];
        return (format!("{added} added, {removed} removed"), facts);
    }
    let (old, new) = (old.describe(), new.describe());
    (
        format!("{old} → {new}"),
        vec![("Before", old), ("After", new)],
    )
}

// The audit entry of an admin's change on the panel, beside the admin's avatar.
fn setting_entry(by: &Press, setting: &str, page: Area, facts: Vec<(&str, String)>) -> Action {
    Action::audit(Card::entry(
        YELLOW,
        Some(CardHead::Picture(by.avatar.clone())),
        "Setting changed",
        &format!("{setting} · {}", page.path()),
        &facts,
        &format!("By <@{}>", by.user),
    ))
}

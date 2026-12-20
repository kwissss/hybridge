use std::num::NonZeroU64;

use super::answer_style::plural;
use super::commands::Level;
use super::components::{Paging, Parts};
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, PagePress};
use super::panel_view::{Block, Style, page_button};
use super::setting::{Key, SettingValue};
use super::settings_pages::{sync_page, sync_page_opened};
use super::sync_runs::RunKind;
use super::{Action, Core, NamedMember, NicknameRead};

pub(super) static PAGE: Page = Page {
    opened: |core, panel, now| {
        core.role_sync.preview = None;
        sync_page_opened(core, panel, now)
    },
    control: |core, pressed| core.nicknames_control(pressed),
    back: |core, _| {
        core.role_sync
            .preview
            .as_ref()
            .map(|_| Control::Page(Area::Nicknames, "cancel".into()))
    },
    ..Page::new(
        "nicknames",
        Level::Admin,
        Blocks::Own(|core, panel, _| core.nicknames_page(panel)),
    )
};

// The preview of nickname sync before it turns on, which waits for the read of the linked
// members' names on the Discord server.
#[derive(Default)]
pub(super) struct NicknamePreview {
    read: Option<NicknameRead>,
    page: usize,
}

// Who the preview would rename, by Discord ID with the row, and how many it leaves out.
#[derive(Default)]
struct Judged {
    renamed: Vec<(NonZeroU64, String)>,
    named_right: usize,
    exempt: usize,
    refused: usize,
    not_on_server: usize,
}

impl Core {
    // Turning nickname sync on in the panel shows the preview first. A variable that sets it
    // skips the preview.
    pub(super) fn nickname_preview_wanted(&self) -> bool {
        !self.settings.sync_nicknames() && self.settings.locked(Key::SyncNicknames).is_none()
    }

    pub(super) fn preview_nicknames(&mut self) -> Vec<Action> {
        self.role_sync.preview = Some(NicknamePreview::default());
        vec![Action::ReadNicknames {
            channel: None,
            members: self.links.all().iter().map(|link| link.discord).collect(),
        }]
    }

    pub(super) fn nicknames_read(&mut self, read: NicknameRead) {
        if let Some(preview) = self.role_sync.preview.as_mut() {
            preview.read = Some(read);
        }
    }

    fn judge_nicknames(&self, members: &[NamedMember]) -> Judged {
        let exempt = self.settings.nickname_exempt_roles();
        let access = self.access();
        let mut judged = Judged::default();
        let mut renamed = Vec::new();
        for link in self.links.all() {
            let Some(found) = members.iter().find(|found| found.member == link.discord) else {
                judged.not_on_server += 1;
                continue;
            };
            let name = self.link_name(link);
            if found.roles.iter().any(|role| exempt.contains(role)) {
                judged.exempt += 1;
            } else if found.name == name.plain() {
                judged.named_right += 1;
            } else if found.owner
                || access.above_bot(&found.roles)
                || self.nickname_refused_before(link.discord)
            {
                judged.refused += 1;
            } else {
                let row = format!("{} → {name}", OutsideText::from(found.name.as_str()));
                renamed.push((name.plain().to_ascii_lowercase(), link.discord, row));
            }
        }
        renamed.sort();
        judged.renamed = renamed
            .into_iter()
            .map(|(_, member, row)| (member, row))
            .collect();
        judged
    }

    fn nicknames_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let Some(preview) = &self.role_sync.preview else {
            return sync_page(self, panel, Area::Nicknames, HEADING);
        };
        let mut parts = Parts::from(vec![Block::Text(HEADING.into())]);
        let members = match &preview.read {
            None => {
                parts.push(Block::Text(
                    "-# Reading the members' nicknames from Discord…".into(),
                ));
                return parts;
            }
            Some(NicknameRead::Failed) => {
                parts.push(Block::Text(
                    "Discord didn't send the members' nicknames. Go back and try again.".into(),
                ));
                return parts;
            }
            Some(NicknameRead::Members(members)) => members,
        };
        let judged = self.judge_nicknames(members);
        let count = judged.renamed.len();
        let paging = preview_paging(&judged, preview.page);
        let mut lines = vec![match count {
            1 => "**1 member would be renamed.** Check the list, then confirm.".to_string(),
            count => format!("**{count} members would be renamed.** Check the list, then confirm."),
        }];
        lines.extend(
            paging
                .shown(&judged.renamed)
                .iter()
                .map(|(_, row)| row.clone()),
        );
        lines.extend(paging.line());
        lines.extend(left_out(&judged));
        parts.push(Block::Text(lines.join("\n")));
        parts.extend(paging.buttons(panel, Area::Nicknames));
        let label = match count {
            0 => "Turn on".to_string(),
            count => format!("Rename {}", plural(count as u64, "member")),
        };
        parts.push(Block::Buttons(vec![page_button(
            panel,
            Area::Nicknames,
            "rename",
            &label,
            Style::Primary,
        )]));
        parts
    }

    fn nicknames_control(&mut self, pressed: &PagePress) -> Answer {
        let Some(preview) = &self.role_sync.preview else {
            return self.sync_run_control(pressed.action);
        };
        let Some(NicknameRead::Members(members)) = &preview.read else {
            if pressed.action == "cancel" {
                self.role_sync.preview = None;
            }
            return Answer::Redraw(vec![]);
        };
        let judged = self.judge_nicknames(members);
        if let Some(page) = preview_paging(&judged, preview.page).turned(pressed.action) {
            if let Some(preview) = self.role_sync.preview.as_mut() {
                preview.page = page;
            }
            return Answer::Redraw(vec![]);
        }
        match pressed.action {
            "cancel" => {
                self.role_sync.preview = None;
                Answer::Redraw(vec![])
            }
            "rename" if self.sync_running() => Answer::Refusal(
                "Role sync is running. Stop it or wait for it to end, then try again.".into(),
            ),
            "rename" => {
                self.role_sync.preview = None;
                Answer::Redraw(self.turn_nicknames_on(judged, pressed))
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn turn_nicknames_on(&mut self, judged: Judged, pressed: &PagePress) -> Vec<Action> {
        let on = SettingValue::Flag(true);
        let (panel, press, now) = (pressed.panel, pressed.press, pressed.now);
        let mut actions = self.change(panel, Key::SyncNicknames, on, press, now);
        // Without Manage Nicknames, the renames wait for the sync run that the permission starts.
        if self.can_run(Feature::NicknameSync) {
            let members = judged.renamed.into_iter().map(|(member, _)| member);
            actions.extend(self.start_sync_run(RunKind::Nicknames, members.collect(), &[]));
        }
        actions
    }
}

const HEADING: &str = "## Nicknames";

fn preview_paging(judged: &Judged, page: usize) -> Paging {
    Paging::new(judged.renamed.iter().map(|(_, row)| row.len() + 1), page)
}

// A grey line for each group of members whom the preview leaves out.
fn left_out(judged: &Judged) -> Vec<String> {
    let line = |count: usize, one: &str, many: &str| {
        (count > 0).then(|| {
            let text = if count == 1 { one } else { many };
            format!("-# {} {text}", plural(count as u64, "member"))
        })
    };
    [
        line(
            judged.named_right,
            "is named right already.",
            "are named right already.",
        ),
        line(
            judged.exempt,
            "has a role that keeps their nickname.",
            "have a role that keeps their nickname.",
        ),
        line(
            judged.refused,
            "can't be renamed, because they own the server or have a role above the bot's.",
            "can't be renamed, because they own the server or have a role above the bot's.",
        ),
        line(
            judged.not_on_server,
            "isn't on the Discord server.",
            "aren't on the Discord server.",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

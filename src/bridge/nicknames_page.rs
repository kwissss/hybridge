use std::num::NonZeroU64;

use super::answer_style::plural;
use super::commands::Level;
use super::components::{Paging, Parts};
use super::disabled::Feature;
use super::discord_text::OutsideText;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, PagePress};
use super::panel_view::{Block, Style, page_button};
use super::role_sync_pages::{sync_page, sync_page_opened};
use super::setting::{Key, SettingValue};
use super::sync_runs::RunKind;
use super::{Action, Core, Mark, NamedMember, NicknameRead};

pub(super) static PAGE: Page = Page {
    opened: sync_page_opened,
    control: |core, pressed| core.nicknames_control(pressed),
    back: |core, panel| {
        core.nickname_preview(panel)
            .map(|_| Control::Page(Area::Nicknames, "cancel".into()))
    },
    ..Page::new(
        "nicknames",
        Level::Admin,
        Mark::PageNicknames,
        Blocks::Own(|core, panel, _| core.nicknames_page(panel)),
    )
};

// The preview of nickname sync before it turns on, which waits for the read of the linked
// members' names on the Discord server.
#[derive(Default)]
struct NicknamePreview {
    read: Option<NicknameRead>,
    page: usize,
}

#[derive(Default)]
pub(super) struct NicknamesView {
    preview: Option<NicknamePreview>,
}

// Who the preview would rename, by Discord ID with the row, and how many it leaves out.
#[derive(Default)]
struct Renames {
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

    pub(super) fn preview_nicknames(&mut self, panel: NonZeroU64) -> Vec<Action> {
        let Some(view) = self.panels.view_mut::<NicknamesView>(panel) else {
            return vec![];
        };
        view.preview = Some(NicknamePreview::default());
        if self.server_left() {
            self.nicknames_read(NicknameRead::Failed);
            return vec![];
        }
        vec![Action::ReadNicknames {
            server: None,
            members: self.links.all().iter().map(|link| link.discord).collect(),
        }]
    }

    pub(super) fn nicknames_read(&mut self, read: NicknameRead) {
        let views = self.panels.views_mut::<NicknamesView>();
        for preview in views.filter_map(|view| view.preview.as_mut()) {
            preview.read.get_or_insert_with(|| read.clone());
        }
    }

    fn nickname_preview(&self, panel: NonZeroU64) -> Option<&NicknamePreview> {
        self.panels.view::<NicknamesView>(panel)?.preview.as_ref()
    }

    fn drop_nickname_preview(&mut self, panel: NonZeroU64) {
        if let Some(view) = self.panels.view_mut::<NicknamesView>(panel) {
            view.preview = None;
        }
    }

    fn renames(&self, members: &[NamedMember]) -> Renames {
        let exempt = self.settings.nickname_exempt_roles();
        let reach = self.bot_reach();
        let mut renames = Renames::default();
        let mut renamed = Vec::new();
        for link in self.links.all() {
            let Some(found) = members.iter().find(|found| found.member == link.discord) else {
                renames.not_on_server += 1;
                continue;
            };
            let name = self.link_name(link);
            if found.roles.iter().any(|role| exempt.contains(role)) {
                renames.exempt += 1;
            } else if found.name == name.plain() {
                renames.named_right += 1;
            } else if !reach.can_rename(link.discord, Some(&found.roles)) {
                renames.refused += 1;
            } else {
                let row = format!("{} → {name}", OutsideText::from(found.name.as_str()));
                renamed.push((name.plain().to_ascii_lowercase(), link.discord, row));
            }
        }
        renamed.sort();
        renames.renamed = renamed
            .into_iter()
            .map(|(_, member, row)| (member, row))
            .collect();
        renames
    }

    fn nicknames_page(&self, panel: NonZeroU64) -> Parts<'_> {
        let Some(preview) = self.nickname_preview(panel) else {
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
        let renames = self.renames(members);
        let count = renames.renamed.len();
        let paging = preview_paging(&renames, preview.page);
        let mut lines = vec![match count {
            1 => "**1 member would be renamed.** Check the list, then confirm.".to_string(),
            count => format!("**{count} members would be renamed.** Check the list, then confirm."),
        }];
        lines.extend(
            paging
                .shown(&renames.renamed)
                .iter()
                .map(|(_, row)| row.clone()),
        );
        lines.extend(paging.line());
        lines.extend(left_out(&renames));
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
        let panel = pressed.panel;
        let Some(preview) = self.nickname_preview(panel) else {
            return self.sync_run_control(pressed.action);
        };
        let Some(NicknameRead::Members(members)) = &preview.read else {
            if pressed.action == "cancel" {
                self.drop_nickname_preview(panel);
            }
            return Answer::Redraw(vec![]);
        };
        let renames = self.renames(members);
        if let Some(page) = preview_paging(&renames, preview.page).turned(pressed.action) {
            let view = self.panels.view_mut::<NicknamesView>(panel);
            if let Some(preview) = view.and_then(|view| view.preview.as_mut()) {
                preview.page = page;
            }
            return Answer::Redraw(vec![]);
        }
        match pressed.action {
            "cancel" => {
                self.drop_nickname_preview(panel);
                Answer::Redraw(vec![])
            }
            "rename" if self.sync_running() => Answer::Refusal(
                "A sync run is going. Stop it or wait until it ends, then try again.".into(),
            ),
            "rename" => {
                self.drop_nickname_preview(panel);
                Answer::Redraw(self.turn_nicknames_on(renames, pressed))
            }
            _ => Answer::Redraw(vec![]),
        }
    }

    fn turn_nicknames_on(&mut self, renames: Renames, pressed: &PagePress) -> Vec<Action> {
        let on = SettingValue::Flag(true);
        let (panel, press, now) = (pressed.panel, pressed.press, pressed.now);
        let mut actions = self.change(panel, Key::SyncNicknames, on, press, now);
        // Without Manage Nicknames, the renames wait for the sync run that the permission starts.
        if self.can_run(Feature::NicknameSync) {
            let members = renames.renamed.into_iter().map(|(member, _)| member);
            actions.extend(self.start_sync_run(RunKind::Nicknames, members.collect(), &[]));
        }
        actions
    }
}

const HEADING: &str = "## Nicknames";

fn preview_paging(renames: &Renames, page: usize) -> Paging {
    Paging::of_rows(renames.renamed.iter().map(|(_, row)| row), page)
}

fn left_out(renames: &Renames) -> Vec<String> {
    let line = |count: usize, one: &str, many: &str| {
        (count > 0).then(|| {
            let text = if count == 1 { one } else { many };
            format!("-# {} {text}", plural(count as u64, "member"))
        })
    };
    [
        line(
            renames.named_right,
            "is named right already.",
            "are named right already.",
        ),
        line(
            renames.exempt,
            "has a role that keeps their nickname.",
            "have a role that keeps their nickname.",
        ),
        line(
            renames.refused,
            "can't be renamed, because they own the server or have a role above the bot's.",
            "can't be renamed, because they own the server or have a role above the bot's.",
        ),
        line(
            renames.not_on_server,
            "isn't on the Discord server.",
            "aren't on the Discord server.",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

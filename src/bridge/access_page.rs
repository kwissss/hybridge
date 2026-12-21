use super::Mark;
use super::commands::Level;
use super::components::Parts;
use super::panel_pages::{Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Access\nOfficers {} · Admins {}",
                core.shown(Key::OfficerRoles),
                core.shown(Key::AdminRoles),
            )
        },
        button: "Edit",
    }),
    ..Page::new(
        "access",
        Level::Admin,
        Mark::PageAccess,
        Blocks::Own(|core, panel, _| {
            let mut parts = Parts::from(vec![
                Block::Text("## Access\nWho can use officer and admin commands.".into()),
                Block::Divider { big: false },
            ]);
            parts.settings(core.setting_fields(panel, Area::Access));
            parts.push(Block::Section {
                text: core.with_page_mark(
                    Area::Permissions,
                    "**Command permissions**\nTurns single commands on or off for a role.",
                ),
                button: button(
                    panel,
                    Control::Area(Area::Permissions),
                    "Edit",
                    Style::Secondary,
                ),
            });
            parts
        }),
    )
};

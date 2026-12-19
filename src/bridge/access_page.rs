use super::commands::Level;
use super::panel_pages::{Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### Access\nOfficers {} · Admins {}",
                core.shown(Key::OfficerRoles),
                core.shown(Key::AdminRoles),
            )
        },
        button: "Edit",
    }),
    ..Page::new(
        "access",
        Level::Admin,
        Blocks::Own(|core, panel, _| {
            let mut blocks = vec![
                Block::Text("## Access\nWho can use officer and admin commands.".into()),
                Block::Divider { big: false },
            ];
            blocks.extend(core.setting_fields(panel, Area::Access));
            blocks.push(Block::Section {
                text: "**Command permissions**\nGives a role single moderation commands.".into(),
                button: button(
                    panel,
                    Control::Area(Area::Permissions),
                    "Edit",
                    Style::Secondary,
                ),
            });
            blocks
        }),
    )
};

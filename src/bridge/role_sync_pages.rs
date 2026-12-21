use std::num::NonZeroU64;
use std::time::Instant;

use super::commands::Level;
use super::components::Parts;
use super::member_list::missing_list_line;
use super::panel_pages::{Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, PanelButton, Style, button};
use super::setting::Key;
use super::settings_pages::EDIT;
use super::{Action, Core, Mark};

pub(super) static ROLES: Page = Page {
    summary: Some(Summary {
        text: |core, _| roles_summary(core),
        button: EDIT,
    }),
    opened: sync_page_opened,
    control: |core, pressed| core.sync_run_control(pressed.action),
    ..Page::new(
        "roles",
        Level::Admin,
        Blocks::Own(|core, panel, _| {
            let mut parts = sync_page(
                core,
                panel,
                Area::Roles,
                "## Role sync\nRoles follow linked accounts.",
            );
            parts.extend([
                rank_roles_section(core, panel),
                Block::Section {
                    text: format!(
                        "{} **Nicknames**\nNicknames become Minecraft names.",
                        core.mark(Mark::PageNicknames)
                    ),
                    button: button(
                        panel,
                        Control::Area(Area::Nicknames),
                        EDIT,
                        Style::Secondary,
                    ),
                },
            ]);
            parts
        }),
    )
};

fn rank_roles_section(core: &Core, panel: NonZeroU64) -> Block {
    let mut text = format!(
        "{} **Rank roles**\nEach guild rank gets its own role.",
        core.mark(Mark::PageRankRoles)
    );
    let closed = core.page_closed(Area::RankRoles);
    if let Some(why) = closed {
        text.push('\n');
        text.push_str(&missing_list_line(why));
    }
    Block::Section {
        text,
        button: PanelButton {
            disabled: closed.is_some(),
            ..button(
                panel,
                Control::Area(Area::RankRoles),
                EDIT,
                Style::Secondary,
            )
        },
    }
}

pub(super) static RANK_ROLES: Page = Page {
    needs_member_list: true,
    opened: sync_page_opened,
    control: |core, pressed| core.sync_run_control(pressed.action),
    ..Page::new(
        "rank_roles",
        Level::Admin,
        Blocks::Own(|core, panel, _| {
            sync_page(
                core,
                panel,
                Area::RankRoles,
                "## Rank roles\nLinked members in the guild get the role of their rank.",
            )
        }),
    )
};

pub(super) fn sync_page<'a>(
    core: &'a Core,
    panel: NonZeroU64,
    area: Area,
    heading: &str,
) -> Parts<'a> {
    let mut parts = Parts::from(vec![Block::Text(heading.into())]);
    parts.extend(core.sync_run_blocks(panel, area));
    parts.push(Block::Divider { big: false });
    parts.settings(core.setting_fields(panel, area));
    parts
}

pub(super) fn sync_page_opened(core: &mut Core, _: NonZeroU64, _: Instant) -> Vec<Action> {
    core.forget_ended_sync_run();
    Vec::new()
}

fn roles_summary(core: &Core) -> String {
    let ranks = core.guild_ranks().ranks();
    let set = core.settings.rank_roles();
    let rank_count = if ranks.is_empty() {
        format!("{} set", set.len())
    } else {
        let count = ranks
            .iter()
            .filter(|rank| set.iter().any(|(name, _)| name == *rank))
            .count();
        format!("{count} of {}", ranks.len())
    };
    format!(
        "### {} Role sync\nVerified {} · Guild member {} · Join {} · Ranks {rank_count}\nNicknames {} · Auto-link {}",
        core.mark(Mark::PageRoleSync),
        core.shown(Key::VerifiedRole),
        core.shown(Key::GuildMemberRoles),
        core.shown(Key::JoinRoles),
        core.shown(Key::SyncNicknames),
        core.shown(Key::AutoLink),
    )
}

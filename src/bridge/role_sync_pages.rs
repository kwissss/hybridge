use std::num::NonZeroU64;

use super::commands::Level;
use super::components::Parts;
use super::panel_pages::{Area, Blocks, Control, Page, PageOpened, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;
use super::settings_pages::EDIT;
use super::{Action, Cause, Core, Mark};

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
        Mark::PageRoleSync,
        Blocks::Own(|core, panel, _| {
            let mut heading = "## Role sync\nRoles follow linked accounts.".to_owned();
            if core.discord_access.joins_unseen {
                heading.push_str(
                    "\n-# A member who rejoins the Discord server gets their roles at the next \
                    sync. To give them back at once, turn on the Server Members intent under Bot \
                    in the Discord Developer Portal, then restart the bridge.",
                );
            }
            let mut parts = sync_page(core, panel, Area::Roles, &heading);
            parts.extend([
                rank_roles_section(core, panel),
                Block::Section {
                    text: core.with_page_mark(
                        Area::Nicknames,
                        "**Nicknames**\nNicknames become Minecraft names.",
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
    core.section_opening(
        panel,
        Area::RankRoles,
        core.with_page_mark(
            Area::RankRoles,
            "**Rank roles**\nEach guild rank gets its own role.",
        ),
        EDIT,
    )
}

pub(super) static RANK_ROLES: Page = Page {
    needs_member_list: true,
    opened: |core, opened| {
        core.forget_ended_sync_run();
        core.read_guild_ranks(Cause::RankRoles(opened.by), opened.now)
    },
    control: |core, pressed| core.sync_run_control(pressed.action),
    ..Page::new(
        "rank_roles",
        Level::Admin,
        Mark::PageRankRoles,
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

pub(super) fn sync_page_opened(core: &mut Core, _: &PageOpened) -> Vec<Action> {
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
        "Role sync\nVerified {} · Guild member {} · Join {} · Ranks {rank_count}\nNicknames {}",
        core.shown(Key::VerifiedRole),
        core.shown(Key::GuildMemberRoles),
        core.shown(Key::JoinRoles),
        core.shown(Key::SyncNicknames),
    )
}

use super::panel::{open, panel_of, panel_press, text};
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};

// A role that is neither an officer role nor an admin role.
const HELPER_ROLE: u64 = 30;

const ADMINS: &str = "-# Admins have every command and no limits.";

fn role(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

fn row(id: u64, commands: &[&str], turned_off: &[&str], ceiling: Option<&str>) -> RolePermissions {
    let names = |names: &[&str]| names.iter().map(|&name| name.into()).collect();
    RolePermissions {
        role: role(id),
        commands: names(commands),
        turned_off: names(turned_off),
        rank_ceiling: ceiling.map(Rank::from),
    }
}

fn with_roles(role_permissions: Vec<RolePermissions>) -> Kept {
    Kept {
        role_permissions,
        ..Kept::default()
    }
}

fn staff_page(core: &mut Core, now: Instant) -> Panel {
    open(core, now);
    panel_of(&core.handle(panel_press("area:staff", &[], "t2"), now)).clone()
}

// The text between the page's heading and its first section.
fn summary(core: &mut Core, now: Instant) -> String {
    let page = staff_page(core, now);
    let above: Vec<String> = page
        .blocks
        .iter()
        .skip(1)
        .take_while(|block| !matches!(block, Block::Section { .. }))
        .filter_map(|block| match block {
            Block::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    above.join("\n")
}

#[test]
fn an_officer_role_without_changes_is_on_the_staff_page() {
    let (mut core, now) = ready_core();
    assert_eq!(
        summary(&mut core, now),
        format!(
            "<@&21> · every moderation command · no rank ceiling\n\
             Each officer: 10 kicks, 20 mutes, and 5 bans a day\n\
             {ADMINS}"
        )
    );
}

#[test]
fn a_changed_officer_role_and_another_role_with_commands_show_what_they_can_do() {
    let kept = with_roles(vec![
        row(HELPER_ROLE, &["mute", "unmute"], &[], None),
        row(OFFICER_ROLE, &[], &["ban"], Some("Elite")),
    ]);
    let (mut core, now) = ready_core_with(kept);
    assert_eq!(
        summary(&mut core, now),
        format!(
            "<@&21> · every moderation command but /ban · gives ranks up to Elite\n\
             <@&30> · /mute, /unmute · no rank ceiling\n\
             Each officer: 10 kicks, 20 mutes, and 5 bans a day\n\
             {ADMINS}"
        )
    );
}

#[test]
fn without_an_officer_role_the_staff_page_says_so_and_still_lists_the_other_roles() {
    let kept = with_roles(vec![row(HELPER_ROLE, &["mute"], &[], None)]);
    let (mut core, now) = ready_core_with((settings().with_officer_roles(Vec::new()), kept));
    let shown = summary(&mut core, now);
    assert!(
        shown.starts_with("No officer role is set.\n<@&30> · /mute · no rank ceiling\nEach"),
        "{shown}"
    );
}

#[test]
fn an_admin_role_is_not_on_the_staff_page() {
    let settings = settings().with_officer_roles(vec![role(ADMIN_ROLE), role(OFFICER_ROLE)]);
    let kept = with_roles(vec![row(ADMIN_ROLE, &["forcelink"], &[], None)]);
    let (mut core, now) = ready_core_with((settings, kept));
    let shown = summary(&mut core, now);
    assert!(
        shown.starts_with("<@&21> · every moderation command · no rank ceiling\nEach"),
        "{shown}"
    );
}

#[test]
fn the_staff_page_shows_ten_roles_and_counts_the_rest() {
    let page = |officers: u64| {
        let roles = (101..=100 + officers).map(role).collect();
        let kept = with_roles(vec![row(HELPER_ROLE, &["mute"], &[], None)]);
        let (mut core, now) = ready_core_with((settings().with_officer_roles(roles), kept));
        summary(&mut core, now)
    };
    let line = |id: u64| format!("<@&{id}> · every moderation command · no rank ceiling\n");
    let helper = "<@&30> · /mute · no rank ceiling\n";
    let nine: String = (101..=109).map(line).collect();
    let ten = format!("{nine}{}", line(110));
    for (officers, expected) in [
        (9, format!("{nine}{helper}Each")),
        (10, format!("{ten}And 1 more role.\nEach")),
        (12, format!("{ten}And 3 more roles.\nEach")),
    ] {
        let shown = page(officers);
        assert!(shown.starts_with(&expected), "{officers}: {shown}");
    }
}

#[test]
fn the_limits_line_names_the_actions_without_a_limit() {
    for (kicks, mutes, bans, expected) in [
        (
            Some(1),
            None,
            Some(0),
            "Each officer: 1 kick and 0 bans a day, no limit for mutes",
        ),
        (
            None,
            Some(20),
            None,
            "Each officer: 20 mutes a day, no limit for kicks and bans",
        ),
        (
            None,
            None,
            None,
            "Each officer: no limit for kicks, mutes, and bans",
        ),
    ] {
        let settings = settings()
            .with_kick_limit(kicks)
            .with_mute_limit(mutes)
            .with_ban_limit(bans);
        let (mut core, now) = ready_core_with(settings);
        let shown = summary(&mut core, now);
        assert!(shown.contains(&format!("\n{expected}\n")), "{shown}");
    }
}

#[test]
fn the_staff_page_names_the_actions_that_a_second_officer_approves() {
    for (kick, ban, demote, expected) in [
        (false, false, false, None),
        (false, true, false, Some("bans")),
        (true, true, true, Some("kicks, bans, and demotions")),
    ] {
        let settings = settings()
            .with_kick_approval(kick)
            .with_ban_approval(ban)
            .with_demote_approval(demote);
        let (mut core, now) = ready_core_with(settings);
        let line = expected.map_or(String::new(), |actions| {
            format!("A second officer approves: {actions}\n")
        });
        let expected =
            format!("Each officer: 10 kicks, 20 mutes, and 5 bans a day\n{line}{ADMINS}");
        let shown = summary(&mut core, now);
        assert!(shown.ends_with(&expected), "{shown}");
    }
}

#[test]
fn a_change_on_a_page_below_shows_on_the_staff_page() {
    let (mut core, now) = ready_core();
    staff_page(&mut core, now);
    for (control, values) in [
        ("area:permissions", &[][..]),
        ("permissions:role", &["21"]),
        ("permissions:command:ban", &[]),
        ("area:limits", &[]),
        ("toggle:approval.kick", &[]),
    ] {
        core.handle(panel_press(control, values, "t3"), now);
    }
    let shown = summary(&mut core, now);
    assert!(
        shown.starts_with("<@&21> · every moderation command but /ban · no rank ceiling\n"),
        "{shown}"
    );
    assert!(
        shown.contains("\nA second officer approves: kicks\n"),
        "{shown}"
    );
}

// Ten roles with the longest line that a role can have, and one more.
#[test]
fn the_longest_staff_page_is_within_discords_limits() {
    let moderation = [
        "mute", "unmute", "invite", "kick", "promote", "demote", "setrank", "accept", "ban",
        "unban", "history", "log", "slow",
    ];
    let ids = || (0..11).map(|n| u64::MAX - n);
    let kept = with_roles(
        ids()
            .map(|id| {
                row(
                    id,
                    &["forcelink"],
                    &moderation,
                    Some("_A_Long_Guild_Rank_Name_"),
                )
            })
            .collect(),
    );
    let settings = settings()
        .with_officer_roles(ids().map(role).collect())
        .with_kick_approval(true)
        .with_ban_approval(true)
        .with_demote_approval(true);
    let (mut core, now) = ready_core_with((settings, kept));
    super::marks::list_long_marks(&mut core, now);
    let page = staff_page(&mut core, now);
    let shown = text(&page);
    assert!(shown.contains("And 1 more role."), "{shown}");
    assert!(shown.contains(" and /forcelink · gives ranks"), "{shown}");
    assert!(shown.chars().count() <= 4000, "{}", shown.chars().count());
    assert!(component_count(&page) <= COMPONENTS);
}

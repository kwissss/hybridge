use super::auto_ranks::{members, rule};
use super::invite_ranks::ranked_guild;
use super::members_page::{feed, four_members};
use super::panel::{panel_of, panel_press, text};
use super::purge::{admin_opens, buttons};
use super::setting_entries::audits;
use super::*;

// The Purge page is open, and the member list with Guild Master, Officer, and Member came.
fn ranks_read(start: impl Start) -> (Core, Instant) {
    ranks_read_from(start, four_members())
}

pub(super) fn ranks_read_from(start: impl Start, list: Vec<Event>) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, list, later);
    (core, later)
}

// The options of the rank ceiling menu for role 30, as (label, value).
fn ceiling_menu(core: &mut Core, now: Instant) -> Option<(Vec<(String, String)>, String)> {
    core.handle(panel_press("area:permissions", &[], "c1"), now);
    let picked = core.handle(panel_press("permissions:role", &["30"], "c2"), now);
    panel_of(&picked)
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Select(Select::Choice {
                options, selected, ..
            }) if selected.starts_with("rank:") || selected == "none" => {
                Some((options.clone(), selected.clone()))
            }
            _ => None,
        })
}

fn option(label: &str, value: &str) -> (String, String) {
    (label.to_string(), value.to_string())
}

pub(super) fn rank_buttons<'a>(panel: &'a Panel, action: &str) -> Vec<(&'a str, Style)> {
    buttons(panel)
        .into_iter()
        .filter(|(_, id, _)| id.contains(action))
        .map(|(label, _, style)| (label, style))
        .collect()
}

fn role(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

#[test]
fn a_protected_rank_in_another_case_shows_once_as_chosen_and_its_button_removes_it() {
    let (mut core, now) = ranks_read(settings().with_protected_ranks(vec!["officer".into()]));
    let page = core.handle(panel_press("area:purge", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&page), ":protect:"),
        [
            ("Guild Master", Style::Secondary),
            ("Officer", Style::Success),
            ("Member", Style::Secondary)
        ]
    );
    let actions = core.handle(panel_press("purge:protect:Officer", &[], "b2"), now);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before** · officer\n**After** · none"]
    );
    let actions = core.handle(panel_press("purge:protect:member", &[], "b3"), now);
    assert_eq!(
        audits(&actions),
        ["Protected ranks · Members › Purge\n**Before** · none\n**After** · Member"]
    );
}

#[test]
fn a_rank_role_in_another_case_shows_once_and_a_new_role_replaces_it() {
    let start = settings().with_rank_roles(vec![("officer".into(), role(5))]);
    let (mut core, now) = ranks_read(start);
    let page = core.handle(panel_press("area:rank_roles", &[], "b1"), now);
    let menus: Vec<(&str, &[NonZeroU64])> = panel_of(&page)
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Select(Select::Roles {
                placeholder,
                selected,
                ..
            }) if placeholder.starts_with("Role for") => {
                Some((placeholder.as_str(), selected.as_slice()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        menus,
        [
            ("Role for Guild Master", &[][..]),
            ("Role for Officer", &[role(5)][..]),
            ("Role for Member", &[][..]),
        ]
    );
    let actions = core.handle(panel_press("rank:Officer", &["6"], "b2"), now);
    assert_eq!(
        audits(&actions),
        [
            "Rank roles · Members › Role sync › Rank roles\n**Before** · officer <@&5>\n**After** · Officer <@&6>"
        ]
    );
}

#[test]
fn the_roles_summary_counts_a_rank_role_from_a_variable_in_another_case() {
    let start = settings()
        .with_rank_roles(vec![("officer".into(), role(5))])
        .with_sources(vec![(
            Key::RankRoles,
            Source::Env {
                var: "HYBRIDGE__DISCORD__RANK_ROLES".into(),
            },
        )]);
    let (mut core, now) = ranks_read(start);
    let topic = core.handle(panel_press("area:members_topic", &[], "b1"), now);
    let shown = text(panel_of(&topic));
    assert!(shown.contains(" · Ranks 1 of 3\n"), "{shown}");
}

#[test]
fn a_rank_ceiling_in_another_case_is_the_chosen_guild_rank() {
    let kept = Kept {
        role_permissions: vec![RolePermissions {
            role: role(30),
            commands: Vec::new(),
            turned_off: Vec::new(),
            rank_ceiling: Some("officer".into()),
        }],
        ..Kept::default()
    };
    let (mut core, now) = ranks_read((settings(), kept));
    assert_eq!(
        ceiling_menu(&mut core, now),
        Some((
            vec![
                option("No rank ceiling", "none"),
                option("Officer", "rank:Officer"),
                option("Member", "rank:Member"),
            ],
            "rank:Officer".into()
        ))
    );
}

#[test]
fn a_rank_rule_in_another_case_shows_once_as_chosen_and_its_button_removes_it() {
    let start = (
        settings(),
        members(vec![rule("member", None, Some(30), None)]),
    );
    let (mut core, now) = ranks_read(start);
    let page = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&page), ":choose:"),
        [("Officer", Style::Secondary), ("Member", Style::Success)]
    );
    let actions = core.handle(panel_press("auto_ranks:choose:Member", &[], "b2"), now);
    assert_eq!(
        rank_buttons(panel_of(&actions), ":choose:"),
        [("Officer", Style::Secondary), ("Member", Style::Secondary)]
    );
}

#[test]
fn while_offline_without_a_list_the_rank_pages_say_what_they_need() {
    let (mut core, now) = ready_core();
    admin_opens(&mut core, now);
    let mut actions = core.handle(Event::Disconnected(Side::Minecraft), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(3)));
    let redrawn = actions.iter().rev().find_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(panel),
        _ => None,
    });
    let purge = text(redrawn.expect("the purge page redraws"));
    core.handle(panel_press("area:permissions", &[], "b2"), now);
    let permissions = text(panel_of(
        &core.handle(panel_press("permissions:role", &["30"], "b3"), now),
    ));
    for shown in [purge, permissions] {
        assert!(
            shown.contains("-# Needs the bridge account connected to Hypixel"),
            "{shown}"
        );
        assert!(!shown.contains("Reading the guild's ranks"), "{shown}");
    }
}

// The bridge account is Staff in a guild of six ranks.
#[test]
fn the_permissions_and_automatic_ranks_pages_offer_only_ranks_below_the_bridge_account() {
    let (mut core, now) = ranks_read_from(settings(), ranked_guild());
    let below = [
        ("Officer", Style::Secondary),
        ("Veteran", Style::Secondary),
        ("Senior Member", Style::Secondary),
        ("Member", Style::Secondary),
    ];
    let auto_ranks = core.handle(panel_press("area:auto_ranks", &[], "b2"), now);
    assert_eq!(rank_buttons(panel_of(&auto_ranks), ":choose:"), below);
    assert_eq!(
        ceiling_menu(&mut core, now),
        Some((
            vec![
                option("No rank ceiling", "none"),
                option("Officer", "rank:Officer"),
                option("Veteran", "rank:Veteran"),
                option("Senior Member", "rank:Senior Member"),
                option("Member", "rank:Member"),
            ],
            "none".into()
        ))
    );
}

#[test]
fn rank_roles_offer_every_rank_with_guild_master() {
    let (mut core, now) = ranks_read_from(settings(), ranked_guild());
    let page = core.handle(panel_press("area:rank_roles", &[], "b1"), now);
    let menus: Vec<&str> = panel_of(&page)
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Select(Select::Roles { placeholder, .. })
                if placeholder.starts_with("Role for") =>
            {
                Some(placeholder.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        menus,
        [
            "Role for Guild Master",
            "Role for Staff",
            "Role for Officer",
            "Role for Veteran",
            "Role for Senior Member",
            "Role for Member",
        ]
    );
}

#[test]
fn a_stored_rank_that_is_no_longer_offered_still_shows_as_chosen() {
    let kept = Kept {
        role_permissions: vec![RolePermissions {
            role: role(30),
            commands: Vec::new(),
            turned_off: Vec::new(),
            rank_ceiling: Some("Guild Master".into()),
        }],
        ..Kept::default()
    };
    let start = settings().with_protected_ranks(vec!["Elder".into()]);
    let (mut core, now) = ranks_read_from((start, kept), ranked_guild());
    let purge = core.handle(panel_press("area:purge", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&purge), ":protect:"),
        [
            ("Guild Master", Style::Secondary),
            ("Staff", Style::Secondary),
            ("Officer", Style::Secondary),
            ("Veteran", Style::Secondary),
            ("Senior Member", Style::Secondary),
            ("Member", Style::Secondary),
            ("Elder", Style::Success),
        ]
    );
    assert_eq!(
        ceiling_menu(&mut core, now),
        Some((
            vec![
                option("No rank ceiling", "none"),
                option("Officer", "rank:Officer"),
                option("Veteran", "rank:Veteran"),
                option("Senior Member", "rank:Senior Member"),
                option("Member", "rank:Member"),
                option("Guild Master", "rank:Guild Master"),
            ],
            "rank:Guild Master".into()
        ))
    );
}

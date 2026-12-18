use super::auto_ranks::{members, rule};
use super::joining_page::audit_texts;
use super::members_page::{feed, four_members};
use super::panel::{click, panel_of, text};
use super::purge::{admin_opens, buttons};
use super::*;

// The Purge page is open, and the member list with Guild Master, Officer, and Member came.
fn ranks_read(start: impl Start) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, four_members(), later);
    (core, later)
}

fn rank_buttons<'a>(panel: &'a Panel, action: &str) -> Vec<(&'a str, Style)> {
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
    let page = core.handle(click("area:purge", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&page), ":protect:"),
        [
            ("Guild Master", Style::Secondary),
            ("Officer", Style::Success),
            ("Member", Style::Secondary),
        ]
    );
    let actions = core.handle(click("purge:protect:Officer", &[], "b2"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the protected ranks from officer to none."]
    );
    let actions = core.handle(click("purge:protect:member", &[], "b3"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the protected ranks from none to Member."]
    );
}

#[test]
fn a_rank_role_in_another_case_shows_once_and_a_new_role_replaces_it() {
    let start = settings().with_rank_roles(vec![("officer".into(), role(5))]);
    let (mut core, now) = ranks_read(start);
    let page = core.handle(click("area:rank_roles", &[], "b1"), now);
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
    let actions = core.handle(click("rank:Officer", &["6"], "b2"), now);
    assert_eq!(
        audit_texts(&actions),
        ["<@7> changed the rank roles from officer <@&5> to Officer <@&6>."]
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
    let topic = core.handle(click("area:members_topic", &[], "b1"), now);
    let shown = text(panel_of(&topic));
    assert!(shown.contains(" · Ranks 1 of 3\n"), "{shown}");
}

#[test]
fn a_rank_ceiling_in_another_case_is_the_chosen_guild_rank() {
    let kept = Kept {
        role_permissions: vec![RolePermissions {
            role: role(30),
            commands: Vec::new(),
            rank_ceiling: Some("officer".into()),
        }],
        ..Kept::default()
    };
    let (mut core, now) = ranks_read((settings(), kept));
    core.handle(click("area:permissions", &[], "b1"), now);
    let picked = core.handle(click("permissions:role", &["30"], "b2"), now);
    let menu = panel_of(&picked)
        .blocks
        .iter()
        .find_map(|block| match block {
            Block::Select(Select::Choice {
                options, selected, ..
            }) if selected.starts_with("rank:") => Some((options.clone(), selected.clone())),
            _ => None,
        });
    let option = |label: &str, value: &str| (label.to_string(), value.to_string());
    assert_eq!(
        menu,
        Some((
            vec![
                option("No rank ceiling", "none"),
                option("Guild Master", "rank:Guild Master"),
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
    let page = core.handle(click("area:auto_ranks", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&page), ":choose:"),
        [
            ("Guild Master", Style::Secondary),
            ("Officer", Style::Secondary),
            ("Member", Style::Success),
        ]
    );
    let actions = core.handle(click("auto_ranks:choose:Member", &[], "b2"), now);
    assert_eq!(
        rank_buttons(panel_of(&actions), ":choose:"),
        [
            ("Guild Master", Style::Secondary),
            ("Officer", Style::Secondary),
            ("Member", Style::Secondary),
        ]
    );
}

#[test]
fn while_offline_the_rank_pages_wait_for_the_connection() {
    let (mut core, now) = ready_core();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let purge = text(panel_of(&admin_opens(&mut core, now)));
    let auto_ranks = text(panel_of(
        &core.handle(click("area:auto_ranks", &[], "b1"), now),
    ));
    core.handle(click("area:permissions", &[], "b2"), now);
    let permissions = text(panel_of(
        &core.handle(click("permissions:role", &["30"], "b3"), now),
    ));
    for shown in [purge, auto_ranks, permissions] {
        assert!(
            shown.contains("The guild's ranks show once the bridge is connected to Hypixel."),
            "{shown}"
        );
        assert!(!shown.contains("Reading the guild's ranks"), "{shown}");
    }
}

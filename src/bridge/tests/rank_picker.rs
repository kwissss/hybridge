use super::auto_ranks::{members, rule};
use super::invite_ranks::ranked_guild;
use super::joining_page::audit_texts;
use super::members_page::{feed, four_members, list_of, listed};
use super::panel::{click, panel_of, text};
use super::purge::{admin_opens, buttons};
use super::*;

// The Purge page is open, and the member list with Guild Master, Officer, and Member came.
fn ranks_read(start: impl Start) -> (Core, Instant) {
    ranks_read_from(start, four_members())
}

fn ranks_read_from(start: impl Start, list: Vec<Event>) -> (Core, Instant) {
    let (mut core, now) = ready_core_with(start);
    let opened = admin_opens(&mut core, now);
    sends_over_time(&mut core, opened, now);
    let later = now + Duration::from_secs(6);
    feed(&mut core, list, later);
    (core, later)
}

// The options of the rank ceiling menu for role 30, as (label, value).
fn ceiling_menu(core: &mut Core, now: Instant) -> Option<(Vec<(String, String)>, String)> {
    core.handle(click("area:permissions", &[], "c1"), now);
    let picked = core.handle(click("permissions:role", &["30"], "c2"), now);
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
        [("Officer", Style::Success), ("Member", Style::Secondary)]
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
    let page = core.handle(click("area:auto_ranks", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&page), ":choose:"),
        [("Officer", Style::Secondary), ("Member", Style::Success)]
    );
    let actions = core.handle(click("auto_ranks:choose:Member", &[], "b2"), now);
    assert_eq!(
        rank_buttons(panel_of(&actions), ":choose:"),
        [("Officer", Style::Secondary), ("Member", Style::Secondary)]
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

// The bridge account is Staff in a guild of six ranks.
#[test]
fn the_purge_permissions_and_automatic_ranks_pages_offer_only_ranks_below_the_bridge_account() {
    let (mut core, now) = ranks_read_from(settings(), ranked_guild());
    let below = [
        ("Officer", Style::Secondary),
        ("Veteran", Style::Secondary),
        ("Senior Member", Style::Secondary),
        ("Member", Style::Secondary),
    ];
    let purge = core.handle(click("area:purge", &[], "b1"), now);
    assert_eq!(rank_buttons(panel_of(&purge), ":protect:"), below);
    let auto_ranks = core.handle(click("area:auto_ranks", &[], "b2"), now);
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
    let page = core.handle(click("area:rank_roles", &[], "b1"), now);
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
            rank_ceiling: Some("Guild Master".into()),
        }],
        ..Kept::default()
    };
    let start = settings().with_protected_ranks(vec!["Guild Master".into()]);
    let (mut core, now) = ranks_read_from((start, kept), ranked_guild());
    let purge = core.handle(click("area:purge", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&purge), ":protect:"),
        [
            ("Officer", Style::Secondary),
            ("Veteran", Style::Secondary),
            ("Senior Member", Style::Secondary),
            ("Member", Style::Secondary),
            ("Guild Master", Style::Success),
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

// The member list does not hold the bridge account.
#[test]
fn while_the_bridge_accounts_rank_is_unknown_the_pages_offer_the_ranks_below_guild_master() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[MVP++] Notch ●  ", &[false]),
        line(""),
        line("                             -- Officer --"),
        listed("[VIP] Steve ●  ", &[true]),
        line(""),
        line("                             -- Member --"),
        listed("[MVP+] Alex ●  ", &[false]),
    ]);
    let (mut core, now) = ranks_read_from(settings(), list);
    let purge = core.handle(click("area:purge", &[], "b1"), now);
    assert_eq!(
        rank_buttons(panel_of(&purge), ":protect:"),
        [("Officer", Style::Secondary), ("Member", Style::Secondary)]
    );
}
